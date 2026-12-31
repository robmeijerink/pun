use mago_allocator::Arena;
use std::rc::Rc;

use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringCasing;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::combiner::combine;
use mago_codex::ttype::get_error;
use mago_codex::ttype::get_mixed_maybe_from_loop;
use mago_codex::ttype::get_string;
use mago_codex::ttype::union::TUnion;
use mago_codex::utils::str_is_numeric;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Expression;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::access::property_access::is_isset_from_loop_mixed;
use crate::settings::Settings;

/// Iteratively collects all operands in a string concatenation chain.
///
/// For `"a" . "b" . "c"`, this returns `["a", "b", "c"]` instead of recursing through the nested binary nodes.
/// This avoids stack overflow on deeply nested concatenations.
fn collect_concat_operands<'ast, 'arena>(binary: &'ast Binary<'arena>) -> Vec<&'ast Expression<'arena>> {
    let mut operands = Vec::new();
    let mut stack: Vec<&Expression<'arena>> = vec![&binary.rhs, &binary.lhs];

    while let Some(expr) = stack.pop() {
        if let Expression::Binary(inner_binary) = expr
            && matches!(&inner_binary.operator, BinaryOperator::StringConcat(_))
        {
            stack.push(inner_binary.rhs);
            stack.push(inner_binary.lhs);
            continue;
        }

        operands.push(expr);
    }

    operands
}

/// Analyzes a string concatenation operation using an iterative approach to avoid stack overflow.
///
/// Instead of recursively calling analyze on each operand (which would recurse back into this
/// function for nested concatenations), we:
/// 1. Flatten the concatenation chain into a list of leaf operands
/// 2. Analyze each leaf operand (non-concat expressions don't cause deep recursion)
/// 3. Validate them and compute the type of each concat node, children before parents
#[inline(never)]
pub fn analyze_string_concat_operation<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let operands = collect_concat_operands(binary);

    for operand in &operands {
        operand.analyze(context, block_context, artifacts)?;
    }

    if operands.iter().any(|operand| is_isset_from_loop_mixed(artifacts.get_expression_type(operand))) {
        artifacts.set_expression_type(binary, get_mixed_maybe_from_loop(true));

        return Ok(());
    }

    let len = operands.len();
    for (i, operand) in operands.iter().enumerate() {
        let side = if i == 0 {
            "left"
        } else if i == len - 1 {
            "right"
        } else {
            "middle"
        };

        analyze_string_concat_operand(context, artifacts, operand, side);
    }

    // PHPStan types every concat node of the chain (`$a . '@'` in `$a . '@' . $b` is the left operand that
    // InvalidBinaryOperationRule reads): record the inner nodes' types too, children before parents
    let mut stack = vec![(binary.rhs, false), (binary.lhs, false)];
    let mut inner_nodes = Vec::new();
    while let Some((expression, visited)) = stack.pop() {
        if let Expression::Binary(inner) = expression
            && matches!(&inner.operator, BinaryOperator::StringConcat(_))
        {
            if visited {
                inner_nodes.push(inner);
            } else {
                stack.push((expression, true));
                stack.push((inner.rhs, false));
                stack.push((inner.lhs, false));
            }
        }
    }
    for inner in inner_nodes {
        let inner_type = concat_type(inner, context, artifacts);
        artifacts.set_rc_expression_type(inner, Rc::new(inner_type));
    }

    let result_type = concat_type(binary, context, artifacts);
    artifacts.set_rc_expression_type(binary, Rc::new(result_type));

    Ok(())
}

#[inline]
fn analyze_string_concat_operand<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    artifacts: &AnalysisArtifacts,
    operand: &Expression<'arena>,
    side: &'static str,
) where
    A: Arena,
{
    let Some(operand_type) = artifacts.get_expression_type(operand) else {
        return;
    };

    if operand_type.is_null() {
        context.collector.report_with_code(
            IssueCode::NullOperand,
            Issue::error(format!(
                "Implicit conversion of `null` to empty string for {side} operand in string concatenation."
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("Operand is `null` here"))
            .with_note("Using `null` in string concatenation results in an empty string `''`.")
            .with_help(
                "Explicitly cast to string `(string) $var` or handle the `null` case if concatenation is not intended.",
            ),
        );

        return;
    }

    if operand_type.is_false() {
        context.collector.report_with_code(
            IssueCode::FalseOperand,
            Issue::error(format!(
                "Implicit conversion of `false` to empty string for {side} operand in string concatenation."
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("Operand is `false` here"))
            .with_note("Using `false` in string concatenation results in an empty string `''`.")
            .with_help("Explicitly cast to string `(string) $var` or handle the `false` case if concatenation is not intended."),
        );

        return;
    }

    if operand_type.is_nullable() && !operand_type.ignore_nullable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyNullOperand,
            Issue::warning(format!(
                "Possibly null {} operand used in string concatenation (type `{}`).",
                side,
                operand_type.get_id()
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("This might be `null`"))
            .with_note("If this operand is `null` at runtime, it will be implicitly converted to an empty string `''`.")
            .with_help("Ensure the operand is non-null before concatenation using checks or assertions, or explicitly cast to string."),
        );
    }

    if operand_type.is_falsable() && !operand_type.ignore_falsable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyFalseOperand,
            Issue::warning(format!(
                "Possibly false {} operand used in string concatenation (type `{}`).",
                side,
                operand_type.get_id()
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("This might be `false`"))
            .with_note(
                "If this operand is `false` at runtime, it will be implicitly converted to an empty string `''`.",
            )
            .with_help("Ensure the operand is non-falsy before concatenation, or explicitly cast to string."),
        );
    }

    let has_array = operand_type.types.iter().any(|t| matches!(t, TAtomic::Array(_)));
    let has_non_array = operand_type.types.iter().any(|t| !matches!(t, TAtomic::Array(_)));
    let is_mixed_union = has_array && has_non_array;

    let mut overall_type_match = true;
    let mut has_at_least_one_valid_operand_type = false;
    let mut reported_invalid_issue = false;

    for operand_atomic_type in operand_type.types.as_ref() {
        if operand_atomic_type.is_any_string()
            || operand_atomic_type.is_int()
            || operand_atomic_type.is_float()
            || operand_atomic_type.is_array_key()
            || operand_atomic_type.is_null()
            || operand_atomic_type.is_numeric()
            || operand_atomic_type.is_false()
        {
            has_at_least_one_valid_operand_type = true;
            continue;
        }

        let mut current_atomic_is_valid = false;

        match operand_atomic_type {
            TAtomic::GenericParameter(parameter) => {
                let is_stringable_object = |atom: &TAtomic| matches!(atom, TAtomic::Object(object) if object.get_name().is_some_and(|name| context.codebase.method_exists(name.as_bytes(), b"__toString")));
                let constraint = parameter.constraint.as_ref();
                let stringable_through_intersection =
                    parameter.intersection_types.as_ref().is_some_and(|types| types.iter().any(is_stringable_object));
                let constraint_is_concatenable = stringable_through_intersection
                    || !constraint.types.is_empty()
                        && constraint.types.iter().all(|atom| match atom {
                            TAtomic::Scalar(scalar) => {
                                scalar.is_any_string()
                                    || scalar.is_int()
                                    || scalar.is_float()
                                    || scalar.is_array_key()
                                    || scalar.is_numeric()
                            }
                            _ => is_stringable_object(atom),
                        });

                if constraint_is_concatenable {
                    current_atomic_is_valid = true;

                    if stringable_through_intersection || constraint.types.iter().any(is_stringable_object) {
                        context.collector.report_with_code(
                            IssueCode::ImplicitToStringCast,
                            Issue::warning(format!(
                                "Implicit conversion to `string` for {side} operand via `{}::__toString()`.",
                                parameter.parameter_name
                            ))
                            .with_annotation(Annotation::primary(operand.span()).with_message(format!(
                                "Template `{}` implicitly converted using `__toString()`",
                                parameter.parameter_name
                            )))
                            .with_help("Cast the value explicitly with `(string)` to make the conversion visible."),
                        );
                    }
                } else if parameter.constraint.is_mixed() {
                    if !reported_invalid_issue {
                        context.collector.report_with_code(
                            IssueCode::MixedOperand,
                            Issue::error(format!(
                                "Invalid {} operand: template parameter `{}` is unconstrained (effectively `mixed`) and cannot be reliably used in string concatenation.",
                                side,
                                parameter.parameter_name,
                            ))
                            .with_annotation(Annotation::primary(operand.span()).with_message("Template type is unconstrained"))
                            .with_note("An unconstrained template parameter could be substituted with any type, including arrays or objects without `__toString`.")
                            .with_help(format!("Constrain the template parameter, e.g. `@template {} of string` or `@template {} of string|int`, or cast the value explicitly.", parameter.parameter_name, parameter.parameter_name)),
                        );

                        reported_invalid_issue = true;
                    }

                    overall_type_match = false;
                } else {
                    if !reported_invalid_issue {
                        context.collector.report_with_code(
                            IssueCode::InvalidOperand,
                            Issue::error(format!(
                                "Invalid {} operand: template parameter `{}` constraint `{}` is not compatible with string concatenation.",
                                side,
                                parameter.parameter_name,
                                parameter.constraint.get_id()
                            ))
                            .with_annotation(Annotation::primary(operand.span()).with_message("Template type not guaranteed to be string/numeric"))
                            .with_help("Ensure the template parameter constraint allows string conversion or cast the value explicitly."),
                        );

                        reported_invalid_issue = true;
                    }

                    overall_type_match = false;
                }
            }
            TAtomic::Object(object) => {
                let Some(class_like_name) = object.get_name() else {
                    if !reported_invalid_issue {
                        context.collector.report_with_code(
                            IssueCode::InvalidOperand,
                            Issue::error(format!(
                                "Invalid {side} operand: cannot determine if generic `object` is stringable."
                            ))
                            .with_annotation(
                                Annotation::primary(operand.span())
                                    .with_message("Cannot verify `__toString` for generic `object`"),
                            )
                            .with_note("Only objects with a `__toString` method can be used in string concatenation.")
                            .with_help("Use a more specific object type or ensure the object implements `Stringable`."),
                        );

                        reported_invalid_issue = true;
                    }

                    overall_type_match = false;
                    continue;
                };

                if context.codebase.method_exists(class_like_name.as_bytes(), b"__toString") {
                    current_atomic_is_valid = true;

                    context.collector.report_with_code(
                        IssueCode::ImplicitToStringCast,
                        Issue::warning(format!(
                            "Implicit conversion to `string` for {side} operand via `{class_like_name}::__toString()`."
                        ))
                        .with_annotation(Annotation::primary(operand.span())
                            .with_message(format!("Object implicitly converted using `{class_like_name}::__toString()`"))
                        )
                        .with_note("Objects implementing `__toString` are automatically converted when used in string context.")
                        .with_help("For clarity, consider explicit casting `(string) $object` or calling the `__toString` method directly."),
                    );
                } else {
                    if !reported_invalid_issue {
                        context.collector.report_with_code(
                            IssueCode::InvalidOperand,
                            Issue::error(format!(
                                "Invalid {} operand: object of type `{}` cannot be converted to `string`.",
                                side,
                                operand_atomic_type.get_id()
                            ))
                            .with_annotation(Annotation::primary(operand.span())
                                .with_message(format!("Type `{}` does not have a `__toString` method", operand_atomic_type.get_id()))
                            )
                            .with_note("Only objects implementing the `Stringable` interface (or having a `__toString` method) can be used in string concatenation.")
                            .with_help("Implement `__toString` on the class or avoid using this object in string context."),
                        );

                        reported_invalid_issue = true;
                    }

                    overall_type_match = false;
                }
            }
            TAtomic::Array(_) => {
                if !reported_invalid_issue {
                    if is_mixed_union {
                        context.collector.report_with_code(
                            IssueCode::ArrayToStringConversion,
                            Issue::warning(format!(
                                "Potential array in {side} operand of string concatenation."
                            ))
                            .with_annotation(
                                Annotation::primary(operand.span())
                                    .with_message("This expression may be an array."),
                            )
                            .with_note(
                                "Using an array in string concatenation produces the literal 'Array' and triggers a PHP warning.",
                            )
                            .with_help(
                                "Add a type check (e.g., `is_string()`) before concatenation to ensure the value is not an array.",
                            ),
                        );
                    } else {
                        context.collector.report_with_code(
                            IssueCode::ArrayToStringConversion,
                            Issue::error(format!(
                                "Invalid {side} operand: cannot use type `array` in string concatenation."
                            ))
                            .with_annotation(
                                Annotation::primary(operand.span())
                                    .with_message("Cannot concatenate with an `array`"),
                            )
                            .with_note(
                                "PHP raises an `E_WARNING` or `E_NOTICE` and uses the literal string 'Array' when an array is used in string context.",
                            )
                            .with_help(
                                "Do not use arrays directly in string concatenation. Use `implode()`, `json_encode()`, or loop to format its contents.",
                            ),
                        );
                    }

                    reported_invalid_issue = true;
                }

                overall_type_match = false;
            }
            TAtomic::Resource(_) => {
                context.collector.report_with_code(
                    IssueCode::ImplicitResourceToStringCast,
                    Issue::warning(format!(
                        "Implicit conversion of `resource` to string for {side} operand."
                    ))
                    .with_annotation(Annotation::primary(operand.span()).with_message("Resource implicitly converted to string"))
                    .with_note("PHP converts resources to the string format 'Resource id #[id]' when used in string context.")
                    .with_help("Avoid relying on implicit resource-to-string conversion; extract necessary information from the resource first if possible."),
                );

                current_atomic_is_valid = true;
            }
            TAtomic::Mixed(_) => {
                if !reported_invalid_issue {
                    context.collector.report_with_code(
                        IssueCode::MixedOperand,
                        Issue::error(format!(
                            "Invalid {} operand: type `{}` cannot be reliably used in string concatenation.",
                            side,
                            operand_atomic_type.get_id()
                        ))
                        .with_annotation(Annotation::primary(operand.span()).with_message("Operand has `mixed` type"))
                        .with_note("Using `mixed` in string concatenation is unsafe as the actual runtime type and its string representation are unknown.")
                        .with_help("Ensure the operand has a known type (`string`, `int`, `null`, `false`, or stringable object) using type hints, assertions, or checks."),
                    );

                    reported_invalid_issue = true;
                }

                overall_type_match = false;
            }
            _ => {
                if !reported_invalid_issue {
                    context.collector.report_with_code(
                        IssueCode::InvalidOperand,
                        Issue::error(format!(
                            "Invalid type `{}` for {} operand in string concatenation.",
                             operand_atomic_type.get_id(),
                             side
                        ))
                        .with_annotation(Annotation::primary(operand.span()).with_message("Invalid type for concatenation"))
                        .with_help("Ensure the operand is a string, number, null, false, resource, or an object with `__toString`."),
                    );

                    reported_invalid_issue = true;
                }

                overall_type_match = false;
            }
        }

        has_at_least_one_valid_operand_type = has_at_least_one_valid_operand_type || current_atomic_is_valid;
    }

    if !overall_type_match && !has_at_least_one_valid_operand_type && !reported_invalid_issue {
        context.collector.report_with_code(
            IssueCode::InvalidOperand,
            Issue::error(format!(
                "Invalid type `{}` for {} operand in string concatenation.",
                operand_type.get_id(), side
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("Invalid type for concatenation"))
            .with_note("Operands in string concatenation must be strings, numbers, null, false, resources, or objects implementing `__toString`.")
            .with_help("Ensure the operand has a compatible type or cast it explicitly to `string`."),
        );
    } else if !overall_type_match && has_at_least_one_valid_operand_type && !reported_invalid_issue {
        context.collector.report_with_code(
            IssueCode::PossiblyInvalidOperand,
            Issue::warning(format!(
                "Possibly invalid type `{}` for {} operand in string concatenation.",
                operand_type.get_id(),
                side
            ))
            .with_annotation(
                Annotation::primary(operand.span()).with_message("Operand type might be invalid for concatenation"),
            )
            .with_note("Some possible types for this operand are not compatible with string concatenation.")
            .with_help(
                "Ensure the operand always has a compatible type using checks or assertions before concatenation.",
            ),
        );
    }
}

/// `InitializerExprTypeResolver::getConcatType()`: the type of one concat node, from the types of its two sides.
fn concat_type<A>(binary: &Binary<'_>, context: &Context<'_, '_, A>, artifacts: &AnalysisArtifacts) -> TUnion
where
    A: Arena,
{
    let general = get_string();
    let left = artifacts.get_expression_type(binary.lhs).unwrap_or(&general);
    let right = artifacts.get_expression_type(binary.rhs).unwrap_or(&general);

    if has_no_string(left, context.codebase) || has_no_string(right, context.codebase) {
        return get_error();
    }

    resolve_concat_type(left, right, context)
}

/// Whether `Type::toString()` is an ErrorType, as it is when any member has no string: an array, an enum, or an object
/// whose class has no `__toString()`. BenevolentUnionType::toString() leaves such members out, so a benevolent union
/// has none only when all of them have none.
pub(crate) fn has_no_string(operand_type: &TUnion, codebase: &CodebaseMetadata) -> bool {
    let lacks = |atomic: &TAtomic| match atomic {
        TAtomic::Array(_) | TAtomic::Object(TObject::Enum(_)) => true,
        TAtomic::Object(TObject::Named(object)) => {
            let name = object.name.as_bytes();
            object.intersection_types.is_none()
                && codebase.get_class_like(name).is_some()
                && !codebase.method_exists(name, b"__toString")
        }
        _ => false,
    };

    if operand_type.ignore_nullable_issues() && operand_type.ignore_falsable_issues() {
        operand_type.types.iter().all(lacks)
    } else {
        operand_type.types.iter().any(lacks)
    }
}

/// `InitializerExprTypeResolver::resolveConcatType()`.
pub(crate) fn resolve_concat_type<A>(left: &TUnion, right: &TUnion, context: &Context<'_, '_, A>) -> TUnion
where
    A: Arena,
{
    let left_strings = get_operand_strings(left);
    let right_strings = get_operand_strings(right);
    if left_strings.iter().all(TString::is_empty) {
        return to_string_type(right, context.codebase, context.settings);
    }

    if right_strings.iter().all(TString::is_empty) {
        return to_string_type(left, context.codebase, context.settings);
    }

    let left_constants = constant_strings(&left_strings);
    let right_constants = constant_strings(&right_strings);
    let combinations = left_constants.len().saturating_mul(right_constants.len());
    if combinations > 0 && combinations <= context.settings.string_combination_threshold as usize {
        let mut strings = Vec::with_capacity(combinations);
        for left_constant in &left_constants {
            for right_constant in &right_constants {
                strings.push(TString::known_literal(concat_word!(left_constant, right_constant)));
            }
        }

        return union_of_strings(strings.into_iter().map(string_atomic).collect(), context.codebase, context.settings);
    }

    let both = |is: fn(&TString) -> bool| left_strings.iter().all(is) && right_strings.iter().all(is);
    let either = |is: fn(&TString) -> bool| left_strings.iter().all(is) || right_strings.iter().all(is);
    let is_truthy = both(TString::is_non_empty) || either(TString::is_truthy);
    let casing = TStringCasing::from_guarantees(both(TString::is_lowercase), both(TString::is_uppercase));

    // The result is numeric when the right side only appends digits to a numeric left side.
    let is_numeric = left_strings.iter().all(|string| string.is_empty() || string.is_known_numeric())
        && (appends_only_digits(&right_constants, is_integer(left)) || is_non_negative_integer(right));

    let mut string =
        TString::general_with_props(is_numeric, is_truthy, either(TString::is_non_empty), false, casing);
    if both(TString::is_literal_origin) {
        string.literal = Some(TStringLiteral::Unspecified);
    }

    TUnion::from_atomic(TAtomic::Scalar(TScalar::String(string)))
}

/// `Type::getConstantStrings()`: the values of a type made of constant strings only, else none.
fn constant_strings(strings: &[TString]) -> Vec<Word> {
    strings.iter().map(TString::get_known_literal_atom).collect::<Option<_>>().unwrap_or_default()
}

/// `$allRightConstantsZeroOrMore` of `resolveConcatType()`: after an int, any numeric string without a `-` counts.
fn appends_only_digits(right_constants: &[Word], left_is_integer: bool) -> bool {
    let mut non_empty = right_constants.iter().map(|constant| constant.as_bytes()).filter(|v| !v.is_empty()).peekable();

    non_empty.peek().is_some()
        && non_empty.all(|value| {
            if left_is_integer {
                return str_is_numeric(value) && !value.starts_with(b"-");
            }

            // `#^\d+$#`: `$` also matches before a final newline.
            let digits = value.strip_suffix(b"\n").unwrap_or(value);
            !digits.is_empty() && digits.iter().all(u8::is_ascii_digit)
        })
}

fn is_integer(operand_type: &TUnion) -> bool {
    operand_type.types.iter().all(|atomic| match atomic {
        TAtomic::Scalar(TScalar::Integer(_)) => true,
        TAtomic::GenericParameter(parameter) => is_integer(&parameter.constraint),
        _ => false,
    })
}

fn is_non_negative_integer(operand_type: &TUnion) -> bool {
    operand_type.types.iter().all(|atomic| match atomic {
        TAtomic::Scalar(TScalar::Integer(integer)) => integer.is_non_negative(),
        // PHPStan has no template type of an integer range: its bound is `int`.
        TAtomic::GenericParameter(parameter) => parameter.constraint.types.iter().all(|atomic| {
            matches!(atomic, TAtomic::Scalar(TScalar::Integer(TInteger::Literal(value))) if *value >= 0)
        }),
        _ => false,
    })
}

/// `Type::toString()` of a scalar type or `null`. Any other type gives what [`get_operand_strings`] does.
pub(crate) fn to_string_type(operand_type: &TUnion, codebase: &CodebaseMetadata, settings: &Settings) -> TUnion {
    let mut types = Vec::new();
    for atomic in operand_type.types.as_ref() {
        match atomic {
            TAtomic::Scalar(TScalar::ClassLikeString(class)) if class.literal_value().is_none() => {
                types.push(atomic.clone());
            }
            TAtomic::GenericParameter(parameter) => {
                types.extend(to_string_type(&parameter.constraint, codebase, settings).types.into_owned());
            }
            _ => types.extend(get_atomic_strings(atomic).into_iter().map(string_atomic)),
        }
    }

    union_of_strings(types, codebase, settings)
}

const fn string_atomic(string: TString) -> TAtomic {
    TAtomic::Scalar(TScalar::String(string))
}

/// `TypeCombinator::union()` of strings, which keeps every constant string.
fn union_of_strings(types: Vec<TAtomic>, codebase: &CodebaseMetadata, settings: &Settings) -> TUnion {
    let mut options = settings.combiner_options();
    options.string_combination_threshold = u16::MAX;

    TUnion::from_vec(if types.len() == 1 { types } else { combine(types, codebase, options) })
}

/// `StringType::toString()`. A `callable-string` gives a `string` with its other accessories:
/// `CallableType::toString()` is an error, which the intersection drops.
pub(crate) fn string_to_string(string: TString) -> TString {
    if !string.is_callable {
        return string;
    }

    TString {
        decimal_integer: string.decimal_integer,
        ..TString::new(
            string.literal,
            string.is_numeric,
            string.has_non_falsy_accessory(),
            string.has_non_empty_accessory(),
            false,
            string.casing,
        )
    }
}

/// `FloatType::toString()` and `ConstantFloatType::toString()`.
pub(crate) fn float_strings(float: TFloat) -> Vec<TString> {
    match float.get_literal_value() {
        Some(0.0) => vec![TString::known_literal(word("0")), TString::known_literal(word("-0"))],
        Some(value) => vec![TString::known_literal(php_float_string(value))],
        None => vec![TString::general_with_props(true, false, false, false, TStringCasing::Uppercase)],
    }
}

/// The text PHP gives a float converted to a string (`precision` = 14): `100`, `0.3`, `1.0E+15`, `-INF`, `NAN`.
pub(crate) fn php_float_string(value: f64) -> Word {
    if value.is_nan() {
        return word("NAN");
    }

    if value.is_infinite() {
        return word(if value > 0.0 { "INF" } else { "-INF" });
    }

    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value == 0.0 {
        return word(if sign.is_empty() { "0" } else { "-0" });
    }

    let scientific = format!("{:.13e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits = mantissa.replace('.', "");
    let digits = digits.trim_end_matches('0');
    let point = exponent + 1;

    let text = if !(-3..=14).contains(&point) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };

        format!("{sign}{first}.{rest}E{exponent_sign}{}", exponent.unsigned_abs())
    } else if point <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
    } else if digits.len() <= point as usize {
        format!("{sign}{digits}{}", "0".repeat(point as usize - digits.len()))
    } else {
        let (whole, fraction) = digits.split_at(point as usize);

        format!("{sign}{whole}.{fraction}")
    };

    word(&text)
}

#[inline]
pub(crate) fn get_operand_strings(operand_type: &TUnion) -> Vec<TString> {
    operand_type.types.iter().flat_map(get_atomic_strings).collect()
}

fn get_atomic_strings(atomic: &TAtomic) -> Vec<TString> {
    let scalar = match atomic {
        TAtomic::Scalar(scalar) => scalar,
        TAtomic::GenericParameter(parameter) => return get_operand_strings(&parameter.constraint),
        TAtomic::Array(_) => return vec![TString::known_literal(word("Array"))],
        TAtomic::Never | TAtomic::Null | TAtomic::Void => return vec![TString::known_literal(word(""))],
        TAtomic::Resource(_) => return vec![TString::truthy()],
        _ => return vec![TString::general()],
    };

    match scalar {
        TScalar::Bool(boolean) if boolean.is_true() => vec![TString::known_literal(word("1"))],
        TScalar::Bool(boolean) if boolean.is_false() => vec![TString::known_literal(word(""))],
        TScalar::Bool(_) => vec![TString::known_literal(word("1")), TString::known_literal(word(""))],
        TScalar::Integer(integer) => integer
            .to_string_type()
            .types
            .iter()
            .filter_map(|atomic| match atomic {
                TAtomic::Scalar(TScalar::String(string)) => Some(*string),
                _ => None,
            })
            .collect(),
        TScalar::Float(float) => float_strings(*float),
        TScalar::Numeric => vec![TString::numeric()],
        TScalar::String(string) => vec![string_to_string(*string)],
        TScalar::ClassLikeString(class) => {
            vec![class.literal_value().map_or_else(TString::truthy, TString::known_literal)]
        }
        _ => vec![TString::general()],
    }
}
