use std::rc::Rc;
use std::sync::LazyLock;

use foldhash::HashMap;

use mago_allocator::Arena;

use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::function_like::ReflectedSideEffects;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::union::TUnion;
use mago_names::ResolvedNames;
use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::ArrayAccess;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Call;
use mago_syntax::cst::ClassConstantAccess;
use mago_syntax::cst::ClassLikeConstantSelector;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Construct;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::IndirectVariable;
use mago_syntax::cst::Literal;
use mago_syntax::cst::LiteralString;
use mago_syntax::cst::MethodCall;
use mago_syntax::cst::NullSafeMethodCall;
use mago_syntax::cst::NullSafePropertyAccess;
use mago_syntax::cst::PropertyAccess;
use mago_syntax::cst::StaticMethodCall;
use mago_syntax::cst::UnaryPostfixOperator;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::concat_word;
use mago_word::empty_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::utils::misc::unwrap_expression;

pub mod array;
pub mod variable;

pub(crate) fn get_literal_array_key(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> Option<ArrayKey> {
    get_array_key_from_type(artifacts.get_expression_type(expression)?)
}

fn get_array_key_from_type(key_type: &TUnion) -> Option<ArrayKey> {
    Some(if key_type.is_null() {
        ArrayKey::String(empty_word())
    } else if key_type.is_true() {
        ArrayKey::Integer(1)
    } else if key_type.is_false() {
        ArrayKey::Integer(0)
    } else if let Some(value) = key_type.get_single_literal_float_value() {
        ArrayKey::Integer(value.trunc() as i64)
    } else if let Some(value) = key_type.get_single_literal_int_value() {
        ArrayKey::Integer(value)
    } else if let Some(value) = key_type.get_single_literal_string_value() {
        ArrayKey::from_string(word(value))
    } else {
        return key_type.get_single_class_string_value().map(ArrayKey::String);
    })
}

/// Checks if an expression has observable side effects.
///
/// An expression is considered to have observable side effects if it performs operations that can modify state
/// or have effects beyond just computing a value.
pub(crate) const fn expression_has_observable_side_effect(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Parenthesized(p) => expression_has_observable_side_effect(p.expression),
        Expression::Assignment(_)
        | Expression::Throw(_)
        | Expression::Yield(_)
        | Expression::Clone(_)
        | Expression::Instantiation(_)
        | Expression::Construct(
            Construct::Exit(_)
            | Construct::Die(_)
            | Construct::Print(_)
            | Construct::Eval(_)
            | Construct::Include(_)
            | Construct::IncludeOnce(_)
            | Construct::Require(_)
            | Construct::RequireOnce(_),
        ) => true,
        Expression::UnaryPrefix(u) => {
            matches!(
                u.operator,
                UnaryPrefixOperator::PreIncrement(_)
                    | UnaryPrefixOperator::PreDecrement(_)
                    | UnaryPrefixOperator::Reference(_)
            ) || expression_has_observable_side_effect(u.operand)
        }
        Expression::UnaryPostfix(u) => {
            matches!(u.operator, UnaryPostfixOperator::PostIncrement(_) | UnaryPostfixOperator::PostDecrement(_))
        }
        Expression::Binary(b) => {
            expression_has_observable_side_effect(b.lhs) || expression_has_observable_side_effect(b.rhs)
        }
        Expression::ArrayAccess(a) => {
            expression_has_observable_side_effect(a.array) || expression_has_observable_side_effect(a.index)
        }
        Expression::Conditional(c) => {
            matches!(c.then, Some(then_expr) if expression_has_observable_side_effect(then_expr))
                || expression_has_observable_side_effect(c.r#else)
                || expression_has_observable_side_effect(c.condition)
        }
        _ => false,
    }
}

/// Checks if an expression is using nullsafe access anywhere in its chain.
///
/// Given an expression, this function recursively checks if any part of the expression
/// involves nullsafe access (i.e., `?->`). It handles various expression types including
/// array accesses, method calls, property accesses, and parenthesized expressions.
#[inline]
pub(crate) const fn expression_is_nullsafe(expr: &'_ Expression<'_>) -> bool {
    match expr {
        Expression::ArrayAccess(array_access) => expression_is_nullsafe(array_access.array),
        Expression::Call(Call::NullSafeMethod(_)) => true,
        Expression::Call(Call::Method(method_call)) => expression_is_nullsafe(method_call.object),
        Expression::Call(Call::StaticMethod(static_method_call)) => expression_is_nullsafe(static_method_call.class),
        Expression::Access(Access::NullSafeProperty(_)) => true,
        Expression::Access(Access::Property(property_access)) => expression_is_nullsafe(property_access.object),
        Expression::Access(Access::StaticProperty(static_property_access)) => {
            expression_is_nullsafe(static_property_access.class)
        }
        // PHP is weird..
        // - https://github.com/php/php-src/issues/20684
        // - https://github.com/php/php-src/pull/20685
        Expression::Parenthesized(parenthesized) => expression_is_nullsafe(parenthesized.expression),
        _ => false,
    }
}

/// The objects a condition on `expression` proves not null: those reached through `?->`, and with `isset` (isset(),
/// !empty() and `??`) those of a plain `->` chain too. PHPStan leaves `$a` nullable after `if ($a->b)`.
pub(crate) fn get_access_base_expressions<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    artifacts: &AnalysisArtifacts,
    isset: bool,
) -> Vec<&'ast Expression<'arena>> {
    let mut bases = vec![];
    let mut current = Some(unwrap_expression(expression));
    let mut can_narrow_ordinary_bases = true;

    while let Some(expression) = current {
        match expression {
            Expression::Access(Access::NullSafeProperty(NullSafePropertyAccess { object, property, .. }))
            | Expression::Access(Access::Property(PropertyAccess { object, property, .. })) => {
                can_narrow_ordinary_bases &= matches!(property, ClassLikeMemberSelector::Identifier(_));

                if matches!(expression, Expression::Access(Access::NullSafeProperty(_)))
                    || (can_narrow_ordinary_bases
                        && (isset || expression_is_nullsafe(object))
                        && artifacts.get_expression_type(object).is_some_and(TUnion::can_be_null))
                {
                    bases.push(*object);
                }

                current = Some(unwrap_expression(object));
            }
            Expression::Call(Call::NullSafeMethod(NullSafeMethodCall { object, method, argument_list, .. }))
            | Expression::Call(Call::Method(MethodCall { object, method, argument_list, .. })) => {
                can_narrow_ordinary_bases &= matches!(method, ClassLikeMemberSelector::Identifier(_))
                    && argument_list
                        .arguments
                        .iter()
                        .all(|argument| matches!(unwrap_expression(argument.value()), Expression::Literal(_)));

                if matches!(expression, Expression::Call(Call::NullSafeMethod(_)))
                    || (can_narrow_ordinary_bases
                        && (isset || expression_is_nullsafe(object))
                        && artifacts.get_expression_type(object).is_some_and(TUnion::can_be_null))
                {
                    bases.push(*object);
                }

                current = Some(unwrap_expression(object));
            }
            Expression::ArrayAccess(access) => {
                current = Some(unwrap_expression(access.array));
            }
            _ => {
                current = None;
            }
        }
    }

    bases
}

pub(crate) fn get_non_nullsafe_expression_id(id: Word) -> Option<Word> {
    let bytes = id.as_bytes();
    if !bytes.windows(3).any(|window| window == b"?->") {
        return None;
    }

    let mut result = Vec::with_capacity(bytes.len());
    let mut offset = 0;
    while offset < bytes.len() {
        if bytes.get(offset..offset + 3) == Some(b"?->") {
            result.extend_from_slice(b"->");
            offset += 3;
        } else {
            result.push(bytes[offset]);
            offset += 1;
        }
    }

    Some(word(result))
}

pub const fn expression_has_logic(expression: &Expression<'_>) -> bool {
    match unwrap_expression(expression) {
        Expression::Binary(binary) => {
            binary.operator.is_instanceof()
                || binary.operator.is_equality()
                || binary.operator.is_logical()
                || binary.operator.is_null_coalesce()
        }
        _ => false,
    }
}

pub fn get_variable_id<'arena>(variable: &Variable<'arena>) -> Option<&'arena [u8]> {
    match variable {
        Variable::Direct(direct_variable) => Some(direct_variable.name),
        _ => None,
    }
}

pub fn get_member_selector_id<'ast, 'arena>(
    selector: &'ast ClassLikeMemberSelector<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    match selector {
        ClassLikeMemberSelector::Identifier(local_identifier) => Some(word(local_identifier.value)),
        ClassLikeMemberSelector::Variable(variable) => get_variable_id(variable).map(word),
        ClassLikeMemberSelector::Expression(class_like_member_expression_selector) => {
            if let Expression::Literal(Literal::String(literal_string)) =
                unwrap_expression(class_like_member_expression_selector.expression)
                && let Some(value) = literal_string.value
                && is_bareword_member_name(value)
            {
                return Some(word(value));
            }

            let expr_id = get_expression_id(
                class_like_member_expression_selector.expression,
                this_class_name,
                resolved_names,
                codebase,
            )?;
            Some(concat_word!(b"{", expr_id.as_bytes(), b"}"))
        }
        ClassLikeMemberSelector::Missing(_) => None,
    }
}

/// PHPStan's `Printer::pObjectProperty()` writes `->{'name'}` as `->name` when the string matches this pattern.
static BAREWORD_MEMBER_NAME: LazyLock<pcre2::bytes::Regex> = LazyLock::new(|| {
    pcre2::bytes::Regex::new(r"^[a-zA-Z_\x80-\xff][a-zA-Z0-9_\x80-\xff]*$").expect("member name regexp")
});

fn is_bareword_member_name(value: &[u8]) -> bool {
    BAREWORD_MEMBER_NAME.is_match(value).unwrap_or(false)
}

pub fn get_constant_selector_id<'ast, 'arena>(
    selector: &'ast ClassLikeConstantSelector<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    match selector {
        ClassLikeConstantSelector::Identifier(local_identifier) => Some(word(local_identifier.value)),
        ClassLikeConstantSelector::Expression(class_like_member_expression_selector) => {
            let expr_id = get_expression_id(
                class_like_member_expression_selector.expression,
                this_class_name,
                resolved_names,
                codebase,
            )?;
            Some(concat_word!(b"{", expr_id.as_bytes(), b"}"))
        }
        ClassLikeConstantSelector::Missing(_) => None,
    }
}

pub fn get_block_expression_id<'arena, A>(
    expression: &Expression<'arena>,
    context: &Context<'_, 'arena, A>,
    block_context: &BlockContext<'_>,
) -> Option<Word>
where
    A: Arena,
{
    get_expression_id(
        expression,
        block_context.scope.get_class_like_name(),
        context.resolved_names,
        Some(context.codebase),
    )
}

/** Gets the identifier for a simple variable */
pub fn get_expression_id<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    get_extended_expression_id(expression, this_class_name, resolved_names, codebase, false)
}

fn get_extended_expression_id<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
    solve_identifiers: bool,
) -> Option<Word> {
    crate::utils::with_stack(|| {
        build_extended_expression_id(expression, this_class_name, resolved_names, codebase, solve_identifiers)
    })
}

fn build_extended_expression_id<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
    solve_identifiers: bool,
) -> Option<Word> {
    let expression = unwrap_expression(expression);

    if let Expression::Assignment(assignment) = expression {
        return get_expression_id(assignment.lhs, this_class_name, resolved_names, codebase);
    }

    Some(match expression {
        Expression::UnaryPrefix(UnaryPrefix {
            operator:
                UnaryPrefixOperator::Reference(_)
                | UnaryPrefixOperator::PreIncrement(_)
                | UnaryPrefixOperator::PreDecrement(_),
            operand,
        }) => {
            return get_expression_id(operand, this_class_name, resolved_names, codebase);
        }
        Expression::Variable(variable) => word(get_variable_id(variable)?),
        Expression::Access(access) => match access {
            Access::Property(property_access) => get_property_access_expression_id(
                property_access.object,
                &property_access.property,
                false,
                this_class_name,
                resolved_names,
                codebase,
            )?,
            Access::NullSafeProperty(null_safe_property_access) => get_property_access_expression_id(
                null_safe_property_access.object,
                &null_safe_property_access.property,
                true,
                this_class_name,
                resolved_names,
                codebase,
            )?,
            Access::StaticProperty(static_property_access) => get_static_property_access_expression_id(
                static_property_access.class,
                &static_property_access.property,
                this_class_name,
                resolved_names,
                codebase,
            )?,
            Access::ClassConstant(class_constant_access) => {
                let class = get_extended_expression_id(
                    class_constant_access.class,
                    this_class_name,
                    resolved_names,
                    codebase,
                    true,
                )?;

                let constant = get_constant_selector_id(
                    &class_constant_access.constant,
                    this_class_name,
                    resolved_names,
                    codebase,
                )?;

                concat_word!(class.as_bytes(), b"::", constant.as_bytes())
            }
        },
        Expression::ArrayAccess(array_access) => {
            get_array_access_id(array_access, this_class_name, resolved_names, codebase)?
        }
        Expression::Call(Call::Method(MethodCall {
            object,
            method: ClassLikeMemberSelector::Identifier(method),
            argument_list,
            ..
        })) => {
            let method = remembered_method_name(method.value, argument_list)?;
            let object = get_expression_id(object, this_class_name, resolved_names, codebase)?;

            concat_word!(object.as_bytes(), b"->", method.as_bytes(), b"()")
        }
        Expression::Call(Call::Function(call)) => get_remembered_function_call_id(call, resolved_names, codebase?)?,
        Expression::Call(Call::StaticMethod(call)) => get_remembered_static_method_call_id(call, resolved_names)?,
        Expression::Self_(_) => {
            if let Some(class_name) = this_class_name {
                class_name
            } else {
                word(b"self")
            }
        }
        Expression::Parent(_) if solve_identifiers => word(b"parent"),
        Expression::Static(_) if solve_identifiers => word(b"static"),
        Expression::Identifier(identifier) if solve_identifiers => {
            let identifier_id = resolved_names.get(&identifier);

            word(identifier_id)
        }
        _ => return None,
    })
}

/// FuncCallHandler::isFuncCallNarrowable() with rememberPossiblyImpureFunctionValues: a call of a known function that
/// may be pure (no `@phpstan-impure`, no `void` return, and for a built-in one no side effects in PHPStan's reflection)
/// keeps its narrowed type while its expression is unchanged. So does a call of a variable (`$box()`), which PHPStan
/// narrows unless its callable type is impure. Only calls whose arguments are literal strings or integers or plain
/// variables are tracked; see `remembered_arguments()` for how a write to such a variable forgets the call. The
/// arguments are hashed, so that the id holds none of `[`, `-` and `:`.
pub fn get_remembered_function_call_id<'arena>(
    call: &FunctionCall<'arena>,
    resolved_names: &ResolvedNames<'arena>,
    codebase: &CodebaseMetadata,
) -> Option<Word> {
    // the id of a variable's call is its arguments' part with the callee as the last variable it reads
    if let Expression::Variable(Variable::Direct(callee)) = call.function {
        let arguments = remembered_arguments(&call.argument_list)?;
        let callee = callee.name.strip_prefix(b"$").unwrap_or(callee.name);
        return Some(word(format!("{arguments}@{}()", String::from_utf8_lossy(callee)).as_bytes()));
    }
    let Expression::Identifier(identifier) = call.function else {
        return None;
    };
    let name = resolved_names.get(identifier);
    let function = codebase.get_function(name).or_else(|| codebase.get_function(identifier.value()))?;
    let void = function.return_type_metadata.as_ref().is_some_and(|t| t.type_union.is_void());
    if void
        || function.declared_purity() == Some(false)
        || function.reflected_side_effects.map_or_else(
            || function.flags.is_built_in() && !function.flags.is_pure(),
            |effects| effects == ReflectedSideEffects::Yes,
        )
    {
        return None;
    }
    let arguments = remembered_arguments(&call.argument_list)?;
    Some(word(format!("{}{arguments}()", String::from_utf8_lossy(name).to_ascii_lowercase()).as_bytes()))
}

/// TypeSpecifier::callIsNotPure() remembers `Name::method()` as it remembers `$object->method()`: the id is the class as
/// written (its resolved name, or `self`, `static` or `parent`), `::`, the method and its arguments' part. Whether the
/// call is remembered at all, by its methods' side effects, is for the static call's analysis to decide.
pub fn get_remembered_static_method_call_id<'arena>(
    call: &StaticMethodCall<'arena>,
    resolved_names: &ResolvedNames<'arena>,
) -> Option<Word> {
    let ClassLikeMemberSelector::Identifier(method) = &call.method else {
        return None;
    };
    let class = match call.class {
        Expression::Identifier(identifier) => word(resolved_names.get(identifier)),
        Expression::Self_(_) => word(b"self"),
        Expression::Static(_) => word(b"static"),
        Expression::Parent(_) => word(b"parent"),
        _ => return None,
    };
    let method = remembered_method_name(method.value, &call.argument_list)?;
    Some(concat_word!(class.as_bytes(), b"::", method.as_bytes(), b"()"))
}

/// The arguments part of a remembered call's id, when each is positional and a literal string or integer, a plain
/// variable, an offset of one, or a function or method call of such arguments: `#` and a hash of them, then `@name` for
/// each variable they read. MutatingScope::invalidateExpression() forgets a call whose arguments read an assigned
/// variable; `remembered_call_reads()` finds those ids. PHPStan remembers no call holding one that is not pure, which
/// `remembered_argument_calls()` is for.
pub fn remembered_arguments(argument_list: &ArgumentList<'_>) -> Option<String> {
    let mut id = RememberedArguments { hash: 0xcbf2_9ce4_8422_2325, variables: String::new() };
    id.arguments(argument_list)?;
    Some(format!("#{:016x}{}", id.hash, id.variables))
}

struct RememberedArguments {
    hash: u64,
    variables: String,
}

impl RememberedArguments {
    fn add(&mut self, raw: &[u8], kind: u64) {
        for byte in raw.iter().chain(b"\0,") {
            self.hash = (self.hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
        self.hash = (self.hash ^ kind).wrapping_mul(0x0100_0000_01b3);
    }

    fn arguments(&mut self, argument_list: &ArgumentList<'_>) -> Option<()> {
        for argument in argument_list.arguments.iter() {
            let mago_syntax::cst::Argument::Positional(argument) = argument else {
                return None;
            };
            if argument.ellipsis.is_some() {
                return None;
            }
            self.value(argument.value)?;
        }
        Some(())
    }

    /// A method's object, which may also be a property of a variable, as in `$this->folders->of()`. A property is not
    /// taken as an argument: a write to it would have to forget the call.
    fn object(&mut self, expression: &Expression<'_>) -> Option<()> {
        let Expression::Access(Access::Property(access)) = expression else {
            return self.value(expression);
        };
        let ClassLikeMemberSelector::Identifier(property) = &access.property else {
            return None;
        };
        let Expression::Variable(Variable::Direct(_)) = access.object else {
            return None;
        };
        self.value(access.object)?;
        self.add(property.value, 4);
        Some(())
    }

    fn value(&mut self, expression: &Expression<'_>) -> Option<()> {
        match expression {
            Expression::Literal(Literal::String(string)) => self.add(string.value?, 0),
            Expression::Literal(Literal::Integer(integer)) => self.add(integer.raw, 1),
            Expression::Literal(Literal::Float(float)) => self.add(float.raw, 7),
            Expression::Literal(Literal::True(_)) => self.add(b"true", 8),
            Expression::Literal(Literal::False(_)) => self.add(b"false", 8),
            Expression::Literal(Literal::Null(_)) => self.add(b"null", 8),
            // a constant never changes
            Expression::ConstantAccess(constant) => self.add(constant.name.value(), 9),
            Expression::Access(Access::ClassConstant(access)) => {
                let ClassLikeConstantSelector::Identifier(constant) = &access.constant else {
                    return None;
                };
                match access.class {
                    Expression::Identifier(class) => self.add(class.value(), 10),
                    Expression::Self_(_) => self.add(b"self", 11),
                    Expression::Static(_) => self.add(b"static", 11),
                    Expression::Parent(_) => self.add(b"parent", 11),
                    class => self.value(class)?,
                }
                self.add(constant.value, 12);
            }
            Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Negation(_), operand }) => {
                self.value(operand)?;
                self.add(b"-", 13);
            }
            Expression::Variable(Variable::Direct(variable)) => {
                let name = variable.name.strip_prefix(b"$").unwrap_or(variable.name);
                self.variables.push('@');
                self.variables.push_str(&String::from_utf8_lossy(name));
                self.add(variable.name, 2);
            }
            Expression::ArrayAccess(access) => {
                self.value(access.array)?;
                self.value(access.index)?;
                self.add(b"", 3);
            }
            Expression::Call(Call::Function(call)) => {
                let Expression::Identifier(name) = call.function else {
                    return None;
                };
                self.arguments(&call.argument_list)?;
                self.add(&name.value().to_ascii_lowercase(), 5);
            }
            Expression::Call(Call::Method(call)) => {
                let ClassLikeMemberSelector::Identifier(method) = &call.method else {
                    return None;
                };
                self.object(call.object)?;
                self.arguments(&call.argument_list)?;
                self.add(&method.value.to_ascii_lowercase(), 6);
            }
            _ => return None,
        }
        Some(())
    }
}

/// TypeSpecifier::expressionContainsNonPureCall(): whether every call among the arguments is one Pun remembers.
pub(crate) fn remembered_arguments_are_pure(
    argument_list: &ArgumentList<'_>,
    resolved_names: &ResolvedNames<'_>,
    codebase: &CodebaseMetadata,
    stable_method_calls: &WordSet,
) -> bool {
    argument_list.arguments.iter().all(|argument| {
        remembered_value_is_pure(argument.value(), resolved_names, codebase, stable_method_calls)
    })
}

fn remembered_value_is_pure(
    expression: &Expression<'_>,
    resolved_names: &ResolvedNames<'_>,
    codebase: &CodebaseMetadata,
    stable_method_calls: &WordSet,
) -> bool {
    let pure = |value: &Expression<'_>| {
        remembered_value_is_pure(value, resolved_names, codebase, stable_method_calls)
    };
    match expression {
        Expression::ArrayAccess(access) => pure(access.array) && pure(access.index),
        Expression::Call(Call::Function(call)) => {
            get_remembered_function_call_id(call, resolved_names, codebase).is_some()
                && remembered_arguments_are_pure(&call.argument_list, resolved_names, codebase, stable_method_calls)
        }
        // a method call was analysed before the call that reads it, and is stable when it has no side effects
        Expression::Call(Call::Method(call)) => {
            pure(call.object)
                && get_expression_id(expression, None, resolved_names, Some(codebase))
                    .is_some_and(|id| stable_method_calls.contains(&id))
        }
        _ => true,
    }
}

/// Whether a remembered call's id reads the plain variable `variable` (with its `$`) as an argument or as its callee.
pub fn remembered_call_reads(id: &[u8], variable: &[u8]) -> bool {
    let Some(name) = variable.strip_prefix(b"$") else {
        return false;
    };
    let Some(end) = memchr::memmem::rfind(id, b"()") else {
        return false;
    };
    let arguments = &id[..end];
    let Some(hash) = memchr::memrchr(b'#', arguments) else {
        return false;
    };
    arguments[hash..].split(|byte| *byte == b'@').skip(1).any(|read| read == name)
}

/// Whether a remembered call's id reads a variable as an argument or as its callee.
pub fn remembered_call_reads_variables(id: &[u8]) -> bool {
    id.strip_suffix(b"()")
        .and_then(|arguments| Some(&arguments[memchr::memrchr(b'#', arguments)?..]))
        .is_some_and(|arguments| arguments.contains(&b'@'))
}

/// The calls whose results `id` reads through: `$a->b()` for `$a->b()->c`.
pub fn call_results_read(id: &[u8]) -> impl Iterator<Item = Word> {
    memchr::memmem::find_iter(id, b"()")
        .filter(|at| matches!(id.get(at + 2), Some(b'-' | b'?')))
        .map(|at| word(&id[..at + 2]))
}

/// Whether every call whose result `id` reads through is remembered.
pub fn reads_remembered_calls(id: &[u8], remembered: &WordSet) -> bool {
    call_results_read(id).all(|call| remembered.contains(&call))
}

/// The method name part of a remembered method call's id: the name, with its arguments' part after it.
pub fn remembered_method_name(method: &[u8], argument_list: &ArgumentList<'_>) -> Option<Word> {
    if argument_list.arguments.is_empty() {
        return Some(word(method));
    }
    let arguments = remembered_arguments(argument_list)?;
    Some(word(format!("{}{arguments}", String::from_utf8_lossy(method)).as_bytes()))
}

pub fn get_property_access_expression_id<'ast, 'arena>(
    object_expression: &'ast Expression<'arena>,
    selector: &ClassLikeMemberSelector,
    is_null_safe: bool,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    let object = get_expression_id(object_expression, this_class_name, resolved_names, codebase)?;
    // a property of a call's result is narrowed while the call is remembered
    let property = get_member_selector_id(selector, this_class_name, resolved_names, codebase)?;

    Some(if is_null_safe {
        concat_word!(object.as_bytes(), b"?->", property.as_bytes())
    } else {
        concat_word!(object.as_bytes(), b"->", property.as_bytes())
    })
}

pub fn get_static_property_access_expression_id<'ast, 'arena>(
    class_expr: &'ast Expression<'arena>,
    property: &'ast Variable<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    let literal_name;
    let property = match property {
        Variable::Indirect(IndirectVariable {
            expression: Expression::Literal(Literal::String(LiteralString { value: Some(name), .. })),
            ..
        }) => {
            literal_name = concat_word!(b"$", name);
            literal_name.as_bytes()
        }
        _ => get_variable_id(property)?,
    };
    let parent_class = match (class_expr, this_class_name, codebase) {
        (Expression::Parent(_), Some(this_class_name), Some(codebase)) => codebase
            .get_class_like(this_class_name.as_bytes())
            .and_then(|metadata| metadata.direct_parent_class)
            .and_then(|parent| codebase.get_class_like(parent.as_bytes()))
            .map(|parent| parent.original_name),
        _ => None,
    };
    let written_class = match parent_class {
        Some(parent_class) => parent_class,
        None => get_extended_expression_id(class_expr, this_class_name, resolved_names, codebase, true)?,
    };
    let class = codebase
        .and_then(|codebase| {
            let declaring_class =
                codebase.get_class_like(written_class.as_bytes())?.declaring_property_ids.get(&word(property))?;
            if declaring_class.as_bytes().eq_ignore_ascii_case(written_class.as_bytes()) {
                return None;
            }

            Some(codebase.get_class_like(declaring_class.as_bytes())?.original_name)
        })
        .unwrap_or(written_class);

    Some(concat_word!(class.as_bytes(), b"::", property))
}

#[inline]
pub fn get_array_access_id<'ast, 'arena>(
    array_access: &'ast ArrayAccess<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    let array = get_expression_id(array_access.array, this_class_name, resolved_names, codebase)?;
    let index = get_index_id(array_access.index, this_class_name, resolved_names, codebase)?;

    Some(concat_word!(array.as_bytes(), b"[", index.as_bytes(), b"]"))
}

pub fn get_root_expression_id(expression: &Expression<'_>) -> Option<Word> {
    let expression = unwrap_expression(expression);

    match expression {
        Expression::Variable(Variable::Direct(variable)) => Some(word(variable.name)),
        Expression::ArrayAccess(array_access) => get_root_expression_id(array_access.array),
        Expression::Access(access) => match access {
            Access::Property(access) => get_root_expression_id(access.object),
            Access::NullSafeProperty(access) => get_root_expression_id(access.object),
            Access::ClassConstant(access) => get_root_expression_id(access.class),
            Access::StaticProperty(access) => get_root_expression_id(access.class),
        },
        _ => None,
    }
}

/// The id of a string key, written single-quoted from its value so `"a"`, `'a'` and `"\x61"` name the same key.
fn get_string_key_id(literal_string: &LiteralString<'_>) -> Word {
    let Some(value) = literal_string.value else {
        return word(literal_string.raw);
    };

    if literal_string.raw.first() == Some(&b'\'') && !literal_string.raw.contains(&b'\\') {
        return word(literal_string.raw);
    }

    quote_key(value)
}

/// The id of a literal array key, spelled as `get_index_id` spells the same key written in code.
pub(crate) fn get_array_key_id(key: ArrayKey) -> Word {
    match key {
        ArrayKey::String(value) => quote_key(value.as_bytes()),
        key => key.id_word(),
    }
}

fn quote_key(value: &[u8]) -> Word {
    let mut id = Vec::with_capacity(value.len() + 2);
    id.push(b'\'');
    for &byte in value {
        if matches!(byte, b'\'' | b'\\') {
            id.push(b'\\');
        }

        id.push(byte);
    }
    id.push(b'\'');

    word(&id)
}

/// The members (properties, elements, static members) of `before` that `after` lost while their root variable kept
/// the same type: something that ran in between, such as a call, cleared their narrowing.
pub fn get_cleared_members<V>(before: &WordMap<V>, after: &WordMap<V>) -> Vec<Word>
where
    V: PartialEq,
{
    before
        .keys()
        .filter(|id| {
            if !id.may_be_access_path() {
                return false;
            }

            let bytes = id.as_bytes();
            let Some(root_end) =
                [memchr::memmem::find(bytes, b"->"), memchr::memmem::find(bytes, b"::"), memchr::memchr(b'[', bytes)]
                    .into_iter()
                    .flatten()
                    .min()
            else {
                return false;
            };

            let root = word(&bytes[..root_end]);

            !after.contains_key(*id) && before.get(&root) == after.get(&root)
        })
        .copied()
        .collect()
}

/// Whether an id such as `$a[$i]` or `$a[1 + $i]` reads `variable` (`$i`) inside an offset, so it names another
/// element once `variable` changes.
pub fn uses_variable_as_offset(id: &[u8], variable: &[u8]) -> bool {
    variable.first() == Some(&b'$')
        && memchr::memchr3_iter(b'[', b' ', b'(', id).any(|bracket| {
            id[bracket + 1..]
                .strip_prefix(variable)
                .is_some_and(|rest| rest.first().is_none_or(|next| !(next.is_ascii_alphanumeric() || *next == b'_')))
        })
}

/// Whether an id such as `$a[$h->pos]` reads a property of `variable` (`$h`) inside an offset, so it names another
/// element once that property changes.
pub fn uses_property_as_offset(id: &[u8], variable: &[u8]) -> bool {
    memchr::memchr_iter(b'[', id).any(|bracket| {
        id[bracket + 1..].strip_prefix(variable).is_some_and(|rest| rest.starts_with(b"->") || rest.starts_with(b"?->"))
    })
}

pub fn get_index_id<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    Some(match expression {
        Expression::Literal(Literal::String(literal_string)) => get_string_key_id(literal_string),
        Expression::Literal(Literal::Integer(literal_integer)) => word(literal_integer.raw),
        Expression::UnaryPostfix(unary_postfix) => {
            return get_index_id(unary_postfix.operand, this_class_name, resolved_names, codebase);
        }
        Expression::Access(Access::ClassConstant(access)) => {
            match get_class_constant_type(access, this_class_name, resolved_names, codebase)
                .as_ref()
                .and_then(get_array_key_from_type)
            {
                Some(key) => get_array_key_id(key),
                None => return get_expression_id(expression, this_class_name, resolved_names, codebase),
            }
        }
        Expression::Parenthesized(parenthesized) if is_arithmetic_offset(parenthesized.expression) => {
            return get_index_id(parenthesized.expression, this_class_name, resolved_names, codebase);
        }
        Expression::UnaryPrefix(UnaryPrefix {
            operator: UnaryPrefixOperator::IntCast(..) | UnaryPrefixOperator::IntegerCast(..),
            operand,
        }) if is_arithmetic_offset(operand) => {
            let operand = operand.unparenthesized();
            let operand_id = get_index_id(operand, this_class_name, resolved_names, codebase)?;

            if matches!(operand, Expression::Binary(_)) {
                concat_word!(b"(int) (", operand_id.as_bytes(), b")")
            } else {
                concat_word!(b"(int) ", operand_id.as_bytes())
            }
        }
        Expression::Binary(binary) if is_arithmetic_offset(expression) => {
            let operand_id = |operand: &'ast Expression<'arena>| {
                let operand = operand.unparenthesized();
                let id = get_index_id(operand, this_class_name, resolved_names, codebase)?;

                Some(if matches!(operand, Expression::Binary(_)) {
                    concat_word!(b"(", id.as_bytes(), b")")
                } else {
                    id
                })
            };

            let lhs = operand_id(binary.lhs)?;
            let rhs = operand_id(binary.rhs)?;
            let operator: &[u8] = match binary.operator {
                BinaryOperator::Addition(_) => b" + ",
                BinaryOperator::Subtraction(_) => b" - ",
                BinaryOperator::Multiplication(_) => b" * ",
                BinaryOperator::Division(_) => b" / ",
                BinaryOperator::Modulo(_) => b" % ",
                _ => b" ** ",
            };

            concat_word!(lhs.as_bytes(), operator, rhs.as_bytes())
        }
        _ => return get_expression_id(expression, this_class_name, resolved_names, codebase),
    })
}

/// Whether an offset is arithmetic over plain variables and int literals (`$i + 1`, `($i + 1) * 2`).
fn is_arithmetic_offset(expression: &Expression<'_>) -> bool {
    match expression.unparenthesized() {
        Expression::Variable(Variable::Direct(_)) | Expression::Literal(Literal::Integer(_)) => true,
        Expression::Binary(binary) => {
            matches!(
                binary.operator,
                BinaryOperator::Addition(_)
                    | BinaryOperator::Subtraction(_)
                    | BinaryOperator::Multiplication(_)
                    | BinaryOperator::Division(_)
                    | BinaryOperator::Modulo(_)
                    | BinaryOperator::Exponentiation(_)
            ) && is_arithmetic_offset(binary.lhs)
                && is_arithmetic_offset(binary.rhs)
        }
        _ => false,
    }
}

fn get_class_constant_type(
    access: &ClassConstantAccess<'_>,
    this_class_name: Option<Word>,
    resolved_names: &ResolvedNames<'_>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<TUnion> {
    let ClassLikeConstantSelector::Identifier(constant) = &access.constant else {
        return None;
    };

    let class = match unwrap_expression(access.class) {
        Expression::Self_(_) => this_class_name?,
        Expression::Identifier(identifier) => word(resolved_names.get(&identifier)),
        _ => return None,
    };

    codebase?.get_class_constant_type(class.as_bytes(), constant.value).map(std::borrow::Cow::into_owned)
}

pub fn get_function_like_id_from_call<'ast, 'arena>(
    call: &'ast Call<'arena>,
    resolved_names: &'ast ResolvedNames<'arena>,
    expression_types: &HashMap<(u32, u32), Rc<TUnion>>,
) -> Option<FunctionLikeIdentifier> {
    get_static_functionlike_id_from_call(call, resolved_names)
        .or_else(|| get_method_id_from_call(call, expression_types))
}

pub fn get_static_functionlike_id_from_call<'ast, 'arena>(
    call: &'ast Call<'arena>,
    resolved_names: &'ast ResolvedNames<'arena>,
) -> Option<FunctionLikeIdentifier> {
    match call {
        Call::Function(FunctionCall { function: Expression::Identifier(identifier), .. }) => {
            let function_name = resolved_names.get(&identifier);

            Some(FunctionLikeIdentifier::Function(word(function_name)))
        }
        Call::StaticMethod(StaticMethodCall {
            class: Expression::Identifier(class_identifier),
            method: ClassLikeMemberSelector::Identifier(method),
            ..
        }) => {
            let class_name = resolved_names.get(&class_identifier);

            let class_id = word(class_name);
            let method_id = word(method.value);

            Some(FunctionLikeIdentifier::Method(class_id, method_id))
        }
        _ => None,
    }
}

pub fn get_method_id_from_call(
    call: &Call<'_>,
    expression_types: &HashMap<(u32, u32), Rc<TUnion>>,
) -> Option<FunctionLikeIdentifier> {
    match call {
        Call::Method(MethodCall { object, method: ClassLikeMemberSelector::Identifier(method), .. })
        | Call::NullSafeMethod(NullSafeMethodCall {
            object,
            method: ClassLikeMemberSelector::Identifier(method),
            ..
        }) => {
            let TAtomic::Object(TObject::Named(named_object)) =
                expression_types.get(&(object.span().start.offset, object.span().end.offset))?.types.first()?
            else {
                return None;
            };

            let method_id = word(method.value);

            Some(FunctionLikeIdentifier::Method(named_object.get_name(), method_id))
        }
        _ => None,
    }
}

/// Whether `derived_path` reaches below `base_path` only through array offsets (`$m['a'][1]`), which
/// MutatingScope::specifyExpressionType() narrows even when the holder is mixed.
#[inline]
pub fn is_offset_access_path(derived_path: Word, base_path: Word) -> bool {
    let derived = derived_path.as_bytes();
    let rest = &derived[base_path.as_bytes().len().min(derived.len())..];
    is_derived_access_path(derived_path, base_path)
        && rest.first() == Some(&b'[')
        && memchr::memmem::find(rest, b"->").is_none()
        && memchr::memmem::find(rest, b"::").is_none()
}

/// Checks if a given string (`derived_path`) represents a property access (`->`, `::`)
/// or array element access (`[]`) that originates from a `base_path` string.
///
/// Note: This function only checks the *first character* of the access operator.
/// For `::`, it checks for the first colon. For `->`, it checks for the hyphen.
///
///
/// * `true` if `derived_path` is an access path derived from `base_path`.
/// * `false` otherwise (e.g., if `derived_path` doesn't start with `base_path`,
///   or if it does but is not followed by a recognized access operator character,
///   or if `derived_path` is identical to `base_path`).
#[inline]
pub fn is_derived_access_path(derived_path: Word, base_path: Word) -> bool {
    if !derived_path.may_be_access_path() {
        return false;
    }

    let derived = derived_path.as_bytes();
    let base = base_path.as_bytes();
    derived.starts_with(base) && derived.get(base.len()).is_some_and(|&b| b == b':' || b == b'-' || b == b'[')
}
