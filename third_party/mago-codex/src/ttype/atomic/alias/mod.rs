use std::borrow::Cow;
use std::sync::Arc;

use mago_word::Word;
use mago_word::concat_word;

use crate::metadata::CodebaseMetadata;
use crate::metadata::class_like::ClassLikeMetadata;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator;
use crate::ttype::get_mixed;
use crate::ttype::template::GenericTemplate;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

/// Represents a reference to a type alias that needs to be expanded during analysis.
///
/// Unlike regular type expansion during building, `TAlias` preserves the alias
/// reference through population and expands it during analysis. This enables:
/// - Proper reference tracking for go-to-definition
/// - Type ID preservation showing the alias name
/// - Analysis-time expansion with full codebase context
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TAlias {
    /// The FQCN of the class where the alias is defined or imported
    class_name: Word,
    /// The name of the type alias
    alias_name: Word,
    /// The arguments of a generic alias (`Name<int>`)
    #[cfg_attr(feature = "serde", serde(default))]
    arguments: Option<Arc<Vec<TUnion>>>,
}

impl TAlias {
    #[must_use]
    pub fn new(class_name: Word, alias_name: Word) -> Self {
        Self { class_name, alias_name, arguments: None }
    }

    #[must_use]
    pub fn with_arguments(mut self, arguments: Vec<TUnion>) -> Self {
        self.arguments = (!arguments.is_empty()).then(|| Arc::new(arguments));
        self
    }

    #[inline]
    #[must_use]
    pub const fn has_arguments(&self) -> bool {
        self.arguments.is_some()
    }

    pub fn get_arguments(&self) -> &[TUnion] {
        self.arguments.as_deref().map_or(&[], Vec::as_slice)
    }

    pub fn get_arguments_mut(&mut self) -> &mut [TUnion] {
        self.arguments.as_mut().map_or(&mut [], |arguments| Arc::make_mut(arguments).as_mut_slice())
    }

    #[inline]
    #[must_use]
    pub const fn get_class_name(&self) -> Word {
        self.class_name
    }

    #[inline]
    #[must_use]
    pub const fn get_alias_name(&self) -> Word {
        self.alias_name
    }

    /// Expands this type alias to its actual type.
    ///
    /// Returns None if the alias cannot be resolved.
    #[must_use]
    pub fn resolve<'codebase>(&self, codebase: &'codebase CodebaseMetadata) -> Option<Cow<'codebase, TUnion>> {
        let class_like = codebase.get_class_like(self.class_name.as_bytes())?;
        if let Some(type_alias) = class_like.type_aliases.get(&self.alias_name) {
            return Some(self.apply(class_like, self.alias_name, &type_alias.type_union, codebase));
        }

        // Pun: a trait method analysed in the using class names the trait's alias (PHPStan resolves the trait's
        // docblocks in the trait's own name scope); the using class's own docblocks never name it
        if !class_like.imported_type_aliases.contains_key(&self.alias_name) {
            let mut traits: Vec<_> = class_like.used_traits.iter().copied().collect();
            let mut seen = Vec::new();
            while let Some(name) = traits.pop() {
                if seen.contains(&name) {
                    continue;
                }
                seen.push(name);
                let Some(t) = codebase.get_class_like(name.as_bytes()) else { continue };
                if let Some(type_alias) = t.type_aliases.get(&self.alias_name) {
                    return Some(self.apply(t, self.alias_name, &type_alias.type_union, codebase));
                }
                traits.extend(t.used_traits.iter().copied());
            }
        }

        let (source_class, type_alias, _) = class_like.imported_type_aliases.get(&self.alias_name)?;

        let source = if source_class == &self.class_name {
            class_like
        } else {
            codebase.get_class_like(source_class.as_bytes())?
        };

        Some(self.apply(source, *type_alias, &source.type_aliases.get(type_alias)?.type_union, codebase))
    }

    /// Pun: PHPStan 2.4's `TypeAlias::resolveWithArguments()`. `body` with the alias's parameters replaced by the
    /// arguments, or by their defaults; arguments that do not fit make an `ErrorType`, which accepts what `mixed` does.
    fn apply<'codebase>(
        &self,
        source: &'codebase ClassLikeMetadata,
        alias_name: Word,
        body: &'codebase TUnion,
        codebase: &'codebase CodebaseMetadata,
    ) -> Cow<'codebase, TUnion> {
        let Some(templates) = source.type_alias_templates.get(&alias_name) else {
            // an alias imported from another class names it without arguments
            if self.has_arguments()
                && let [TAtomic::Alias(imported)] = body.types.as_ref()
                && !imported.has_arguments()
                && (imported.class_name, imported.alias_name) != (self.class_name, self.alias_name)
            {
                let imported = Self { arguments: self.arguments.clone(), ..imported.clone() };
                return Cow::Owned(TUnion::from_atomic(TAtomic::Alias(imported)));
            }

            return Cow::Borrowed(body);
        };

        Cow::Owned(replace_parameters(templates, self.get_arguments(), body, codebase).unwrap_or_else(get_mixed))
    }
}

fn replace_parameters(
    templates: &[(Word, GenericTemplate)],
    arguments: &[TUnion],
    body: &TUnion,
    codebase: &CodebaseMetadata,
) -> Option<TUnion> {
    if arguments.len() > templates.len() {
        return None;
    }

    let mut result = TemplateResult::default();
    for (index, (name, template)) in templates.iter().enumerate() {
        let argument = if let Some(argument) = arguments.get(index) {
            let bound = inferred_type_replacer::replace(&template.constraint, &result, codebase);
            if !bound.is_mixed()
                && !union_comparator::is_contained_by(
                    codebase,
                    argument,
                    &bound,
                    false,
                    false,
                    false,
                    &mut ComparisonResult::new(),
                )
            {
                return None;
            }

            argument.clone()
        } else {
            inferred_type_replacer::replace(template.default.as_ref()?, &result, codebase)
        };

        result.add_lower_bound(*name, template.defining_entity, argument);
    }

    Some(inferred_type_replacer::replace(body, &result, codebase))
}

impl TType for TAlias {
    fn append_child_nodes<'types>(&'types self, children: &mut Vec<TypeRef<'types>>) {
        children.extend(self.get_arguments().iter().map(TypeRef::Union));
    }

    fn needs_population(&self) -> bool {
        self.get_arguments().iter().any(TType::needs_population)
    }

    fn is_expandable(&self) -> bool {
        true
    }

    fn get_id(&self) -> Word {
        let mut id = concat_word!(b"!", self.class_name.as_bytes(), b"::", self.alias_name.as_bytes());
        for (index, argument) in self.get_arguments().iter().enumerate() {
            id = concat_word!(id.as_bytes(), if index == 0 { b"<" } else { b"," }, argument.get_id().as_bytes());
        }
        if self.has_arguments() {
            id = concat_word!(id.as_bytes(), b">");
        }

        id
    }
}
