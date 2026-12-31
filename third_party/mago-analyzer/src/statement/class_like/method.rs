use std::rc::Rc;

use mago_allocator::Arena;
use mago_codex::context::ScopeContext;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::union::TUnion;
use mago_php_version::feature::Feature;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::ascii_lowercase_word;
use mago_word::concat_word;
use mago_word::word;

use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::reference::ReferenceOrigin;

use mago_span::HasSpan;
use mago_syntax::cst::Method;
use mago_syntax::cst::MethodBody;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::statement::attributes::AttributeTarget;
use crate::statement::attributes::analyze_attributes;
use crate::statement::function_like::FunctionLikeBody;
use crate::statement::function_like::analyze_function_like;
use crate::statement::function_like::check_function_like_types;
use crate::statement::function_like::check_unused_function_template_parameters;
use crate::statement::function_like::unused_parameter;
use crate::utils::missing_type_hints;

/// PHPStan's `ClassMethodHandler` and `MutatingScope::rememberConstructorScope()`: the constructor's end scope, merged
/// with the scope of each of its `return` statements, keeps the type of every `$this->prop` fetch whose properties are
/// all native readonly (`isReadonlyPropertyFetch($expr, true)`), and the class's instance methods start from it. A
/// class with custom serialization (`__sleep()`, `__serialize()`, `__unserialize()`, or `Serializable` with its own
/// `unserialize()`) keeps nothing, and neither does a PHP version without readonly properties.
fn remember_constructor_scope<A>(
    context: &Context<'_, '_, A>,
    artifacts: &mut AnalysisArtifacts,
    method_artifacts: &AnalysisArtifacts,
    method_block_context: &BlockContext<'_>,
    class_like_metadata: &ClassLikeMetadata,
) where
    A: Arena,
{
    if !context.settings.version.is_supported(Feature::ReadonlyProperties) {
        return;
    }

    let class = class_like_metadata.name.as_bytes();
    let custom_serialization = [b"__sleep".as_slice(), b"__serialize", b"__unserialize"]
        .iter()
        .any(|method| context.codebase.method_exists(class, method))
        || (context.codebase.is_instance_of(class, b"Serializable")
            && context.codebase.method_exists(class, b"unserialize"));
    if custom_serialization {
        return;
    }

    let mut exits: Vec<&WordMap<Rc<TUnion>>> = method_artifacts.constructor_return_locals.iter().collect();
    if !method_block_context.flags.has_returned() && !method_block_context.variable_state.impossible {
        exits.push(&method_block_context.locals);
    }
    let Some((first, rest)) = exits.split_first() else {
        return;
    };

    let mut remembered = Vec::new();
    for (access_id, ty) in first.iter() {
        if !is_readonly_this_fetch(context, class_like_metadata, first, *access_id) {
            continue;
        }

        let mut merged = (**ty).clone();
        let mut in_every_exit = true;
        for exit in rest {
            let Some(other) = exit.get(access_id) else {
                in_every_exit = false;
                break;
            };
            merged = combine_union_types(&merged, other, context.codebase, context.settings.combiner_options());
        }

        if in_every_exit {
            remembered.push((*access_id, Rc::new(merged)));
        }
    }

    artifacts.constructor_readonly_properties.insert(class_like_metadata.name, remembered);
}

/// `MutatingScope::isReadonlyPropertyFetch($expr, true)`: `$this->a->b` with every property native readonly.
fn is_readonly_this_fetch<A>(
    context: &Context<'_, '_, A>,
    class_like_metadata: &ClassLikeMetadata,
    locals: &WordMap<Rc<TUnion>>,
    access_id: Word,
) -> bool
where
    A: Arena,
{
    let Some(path) = access_id.as_bytes().strip_prefix(b"$this->") else {
        return false;
    };

    let mut class = class_like_metadata.name;
    let mut prefix = b"$this".to_vec();
    for segment in path.split(|byte| *byte == b'-') {
        let segment = segment.strip_prefix(b">").unwrap_or(segment);
        if segment.is_empty() || !segment.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_' || *byte >= 0x80) {
            return false;
        }

        let mut property_name = b"$".to_vec();
        property_name.extend_from_slice(segment);
        let Some(property) = context.codebase.get_declaring_property(class.as_bytes(), &property_name) else {
            return false;
        };
        if !property.flags.is_native_readonly() || property.flags.is_static() {
            return false;
        }

        prefix.extend_from_slice(b"->");
        prefix.extend_from_slice(segment);
        let prefix_type = locals
            .get(&word(&prefix))
            .map(|ty| (**ty).clone())
            .or_else(|| property.type_metadata.as_ref().map(|metadata| metadata.type_union.clone()));
        if let Some(named) = prefix_type.as_ref().and_then(TUnion::get_single_named_object) {
            class = named.name;
        } else if prefix.len() < access_id.as_bytes().len() {
            return false;
        }
    }

    true
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Method<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_attributes(
            context,
            block_context,
            artifacts,
            self.attribute_lists.as_slice(),
            AttributeTarget::Method,
        )?;

        let Some(class_like_metadata) = block_context.scope.get_class_like() else {
            tracing::error!(
                "Attempted to analyze method `{}` without class-like context.",
                mago_bytes::BytesDisplay(self.name.value)
            );

            return Ok(());
        };

        let lowercase_method_name = ascii_lowercase_word(self.name.value);
        if context.settings.diff
            && context.codebase.safe_symbol_members.contains(&(class_like_metadata.name, lowercase_method_name))
        {
            return Ok(());
        }

        let Some(method_metadata) =
            context.codebase.get_method_by_id(&MethodIdentifier::new(class_like_metadata.name, lowercase_method_name))
        else {
            tracing::error!(
                "Failed to find method metadata for `{}` in class `{}`.",
                mago_bytes::BytesDisplay(self.name.value),
                class_like_metadata.original_name
            );

            return Ok(());
        };

        // Skip duplicate methods; semantics reports the error
        if context.codebase.declaration_span(method_metadata.span) != self.span() {
            return Ok(());
        }

        if let MethodBody::Concrete(concrete_body) = &self.body {
            let mut scope =
                ScopeContext::new(ReferenceOrigin::Symbol((class_like_metadata.name, method_metadata.name)));
            // NodeScopeResolver walks a trait's methods in the context of its using class: `self`, `static` and
            // `$this` are that class
            scope.set_class_like(Some(
                context
                    .settings
                    .trait_context_class
                    .filter(|_| class_like_metadata.kind.is_trait())
                    .and_then(|class| context.codebase.get_class_like(class.as_bytes()))
                    .unwrap_or(class_like_metadata),
            ));
            scope.set_function_like(Some(method_metadata));
            scope.set_static(self.is_static());

            let mut method_block_context = BlockContext::new(scope, context.settings.register_super_globals);

            method_block_context.flags.set_collect_initializations(true);

            // PHPStan's rememberConstructorScope: instance methods and hooks read a readonly property with
            // the types its constructor assignments were given.
            if !self.is_static()
                && lowercase_method_name.as_bytes() != b"__construct"
                && let Some(remembered) = artifacts.constructor_readonly_properties.get(&class_like_metadata.name)
            {
                for (access_id, ty) in remembered {
                    method_block_context.locals.insert(*access_id, Rc::clone(ty));
                }
            }

            let track_markers = !context.settings.property_initialization_observations.is_empty();
            let constructor = lowercase_method_name.as_bytes() == b"__construct";
            if track_markers && !constructor && !self.is_static() {
                method_block_context
                    .variable_state
                    .property_initializations
                    .clone_from(&block_context.variable_state.property_initializations);
            }

            let method_artifacts = analyze_function_like(
                context,
                artifacts,
                &mut method_block_context,
                method_metadata,
                &self.parameter_list,
                FunctionLikeBody::Statements(concrete_body.statements.as_slice(), concrete_body.span()),
                None,
                None,
            )?;

            if track_markers && constructor {
                let mut exits: Vec<_> = method_artifacts.constructor_property_returns.values().collect();
                if !method_block_context.flags.has_returned() && !method_block_context.variable_state.impossible {
                    exits.push(&method_block_context.variable_state.property_initializations);
                }
                // Serialization can rebuild objects without executing their constructor.
                let class = class_like_metadata.name.as_bytes();
                let custom_serialization = [b"__sleep".as_slice(), b"__serialize", b"__unserialize"]
                    .iter()
                    .any(|method| context.codebase.method_exists(class, method))
                    || (context.codebase.is_instance_of(class, b"Serializable")
                        && context.codebase.method_exists(class, b"unserialize"));
                if !custom_serialization {
                    block_context.variable_state.property_initializations = crate::property_initialization::join(exits);
                }
            }

            if constructor {
                remember_constructor_scope(context, artifacts, &method_artifacts, &method_block_context, class_like_metadata);
            }

            let method_key = (class_like_metadata.name, lowercase_method_name);

            if method_block_context.flags.has_returned() && lowercase_method_name.as_bytes() == b"__construct" {
                artifacts.constructors_leaving_before_end.insert(class_like_metadata.name);
            }

            artifacts
                .method_initialized_properties
                .insert(method_key, std::mem::take(&mut method_block_context.definitely_initialized_properties));

            artifacts
                .method_calls_this_methods
                .insert(method_key, std::mem::take(&mut method_block_context.definitely_called_methods));

            if method_block_context.flags.calls_parent_constructor() {
                artifacts.method_calls_parent_constructor.insert(method_key, true);
            }

            if let Some(parent_initializer_name) = method_block_context.calls_parent_initializer {
                artifacts.method_calls_parent_initializer.insert(method_key, parent_initializer_name);
            }

            if context.settings.find_unused_parameters
                && !context.codebase.method_is_overriding(class_like_metadata.name.as_bytes(), self.name.value)
            {
                unused_parameter::check_unused_params(
                    method_metadata,
                    self.parameter_list.parameters.as_slice(),
                    FunctionLikeBody::Statements(concrete_body.statements.as_slice(), concrete_body.span()),
                    context,
                );
            }
        } else {
            check_function_like_types(context, method_metadata, Some(class_like_metadata.name));
        }

        check_unused_function_template_parameters(context, method_metadata, self.name.span(), "method", || {
            concat_word!(&class_like_metadata.original_name, "::", self.name.value)
        });

        // Check for missing type hints
        for (i, parameter) in self.parameter_list.parameters.iter().enumerate() {
            missing_type_hints::check_parameter_type_hint(
                context,
                Some(class_like_metadata),
                method_metadata,
                parameter,
            );

            missing_type_hints::check_imprecise_parameter_type_hint(context, method_metadata, parameter, i);
        }

        missing_type_hints::check_return_type_hint(
            context,
            Some(class_like_metadata),
            method_metadata,
            self.name.value,
            self.return_type_hint.as_ref(),
            self.span(),
        );

        missing_type_hints::check_imprecise_return_type_hint(
            context,
            method_metadata,
            self.name.value,
            self.return_type_hint.as_ref(),
        );

        Ok(())
    }
}
