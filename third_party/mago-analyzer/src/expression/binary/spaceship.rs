use mago_allocator::Arena;
use std::rc::Rc;

use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::get_int_range;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::union::TUnion;
use mago_codex::utils::str_is_numeric;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Binary;
use mago_syntax::cst::Expression;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::binary::comparison::report_operands_rejected_by_comparison_handler;
use crate::expression::binary::concat::php_float_string;
use crate::expression::binary::utils::compares_unordered_enum_and_bool;
use crate::expression::binary::utils::is_always_greater_than;
use crate::expression::binary::utils::is_always_identical_to;
use crate::expression::binary::utils::is_always_less_than;

/// Analyzes the spaceship operator (`LHS <=> RHS`).
///
/// The spaceship operator always returns an integer (`-1`, `0`, or `1`).
/// This function analyzes both operands, sets the result type to `int`,
/// reports warnings for potentially problematic comparisons (e.g., array with int),
/// and errors for invalid comparisons (e.g., involving `mixed`).
/// Data flow is established from both operands.
pub fn analyze_spaceship_operation<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    binary.lhs.analyze(context, block_context, artifacts)?;
    binary.rhs.analyze(context, block_context, artifacts)?;

    let fallback_type = Rc::new(get_mixed());
    let lhs_type = artifacts.get_rc_expression_type(&binary.lhs).unwrap_or(&fallback_type);
    let rhs_type = artifacts.get_rc_expression_type(&binary.rhs).unwrap_or(&fallback_type);

    check_spaceship_operand(context, binary.lhs, lhs_type, "Left");
    check_spaceship_operand(context, binary.rhs, rhs_type, "Right");

    let lhs_has_array = lhs_type.has_array() || lhs_type.has_iterable();
    let rhs_has_array = rhs_type.has_array() || rhs_type.has_iterable();
    let lhs_is_only_array = lhs_type.is_array();
    let rhs_is_only_array = rhs_type.is_array();

    if lhs_is_only_array && !rhs_has_array && !rhs_type.is_null() {
        context.collector.report_with_code(
            IssueCode::InvalidOperand,
            Issue::error(format!(
                "Comparing an `array` with a non-array type `{}` using `<=>`.",
                rhs_type.get_id()
            ))
            .with_annotation(Annotation::primary(binary.lhs.span()).with_message("This is an array"))
            .with_annotation(Annotation::secondary(binary.rhs.span()).with_message(format!("This has type `{}`", rhs_type.get_id())))
            .with_note("PHP compares arrays as greater than other types (except other arrays and null). This might not be the intended comparison.")
            .with_help("Ensure both operands are of comparable types or explicitly cast/convert them before comparison."),
        );
    } else if !lhs_has_array && rhs_is_only_array && !lhs_type.is_null() {
        context.collector.report_with_code(
            IssueCode::InvalidOperand,
            Issue::error(format!(
                "Comparing a non-array type `{}` with an `array` using `<=>`.",
                lhs_type.get_id()
            ))
            .with_annotation(Annotation::primary(binary.lhs.span()).with_message(format!("This has type `{}`", lhs_type.get_id())))
            .with_annotation(Annotation::secondary(binary.rhs.span()).with_message("This is an array"))
            .with_note("PHP compares arrays as greater than other types (except other arrays and null). This might not be the intended comparison.")
            .with_help("Ensure both operands are of comparable types or explicitly cast/convert them before comparison."),
        );
    } else if lhs_has_array && !rhs_has_array && !rhs_type.is_null() {
        context.collector.report_with_code(
            IssueCode::PossiblyInvalidOperand,
            Issue::warning(format!(
                "Left operand may be an `array` when compared with non-array type `{}` using `<=>`.",
                rhs_type.get_id()
            ))
            .with_annotation(Annotation::primary(binary.lhs.span()).with_message(format!("This may be an array (type `{}`)", lhs_type.get_id())))
            .with_annotation(Annotation::secondary(binary.rhs.span()).with_message(format!("This has type `{}`", rhs_type.get_id())))
            .with_note("PHP compares arrays as greater than other types (except other arrays and null), so the spaceship result depends on which variant of the union the array side resolves to at runtime.")
            .with_help("Narrow the array side to a non-array type before comparing, or handle the array case separately."),
        );
    } else if !lhs_has_array && rhs_has_array && !lhs_type.is_null() {
        context.collector.report_with_code(
            IssueCode::PossiblyInvalidOperand,
            Issue::warning(format!(
                "Right operand may be an `array` when compared with non-array type `{}` using `<=>`.",
                lhs_type.get_id()
            ))
            .with_annotation(Annotation::primary(binary.lhs.span()).with_message(format!("This has type `{}`", lhs_type.get_id())))
            .with_annotation(Annotation::secondary(binary.rhs.span()).with_message(format!("This may be an array (type `{}`)", rhs_type.get_id())))
            .with_note("PHP compares arrays as greater than other types (except other arrays and null), so the spaceship result depends on which variant of the union the array side resolves to at runtime.")
            .with_help("Narrow the array side to a non-array type before comparing, or handle the array case separately."),
        );
    } else {
        report_operands_rejected_by_comparison_handler(context, binary, lhs_type, rhs_type);
    }

    if compares_unordered_enum_and_bool(context.settings.version, lhs_type, rhs_type).is_some() {
        // An enum case and a bool have no order before PHP 8.5.
    } else if !block_context.flags.inside_loop_expressions() && is_always_greater_than(lhs_type, rhs_type) {
        context.collector.report_with_code(
            IssueCode::RedundantTypeComparison,
            Issue::help("Redundant spaceship comparison: left-hand side is always greater than right-hand side.")
                .with_annotation(Annotation::primary(binary.lhs.span()).with_message("This is always greater"))
                .with_annotation(Annotation::secondary(binary.rhs.span()).with_message("This is always less"))
                .with_note("The spaceship operator `<=>` will always return `1` in this case.")
                .with_help("Consider removing this comparison. It will always evaluate to `1`."),
        );
    } else if !block_context.flags.inside_loop_expressions() && is_always_identical_to(lhs_type, rhs_type) {
        context.collector.report_with_code(
            IssueCode::RedundantTypeComparison,
            Issue::help("Redundant spaceship comparison: left-hand side is always equal to right-hand side.")
                .with_annotation(Annotation::primary(binary.lhs.span()).with_message("This is always equal"))
                .with_annotation(Annotation::secondary(binary.rhs.span()).with_message("This is always equal"))
                .with_note("The spaceship operator `<=>` will always return `0` in this case.")
                .with_help("Consider removing this comparison. It will always evaluate to `0`."),
        );
    } else if !block_context.flags.inside_loop_expressions() && is_always_less_than(lhs_type, rhs_type) {
        context.collector.report_with_code(
            IssueCode::RedundantTypeComparison,
            Issue::help("Redundant spaceship comparison: left-hand side is always less than right-hand side.")
                .with_annotation(Annotation::primary(binary.lhs.span()).with_message("This is always less"))
                .with_annotation(Annotation::secondary(binary.rhs.span()).with_message("This is always greater"))
                .with_note("The spaceship operator `<=>` will always return `-1` in this case.")
                .with_help("Consider removing this comparison. It will always evaluate to `-1`."),
        );
    }

    // Pun: the result is PHPStan's `InitializerExprTypeResolver::getSpaceshipType()`, not the range checks above.
    let result_type = get_spaceship_type(lhs_type, rhs_type);

    artifacts.set_rc_expression_type(binary, Rc::new(result_type));

    Ok(())
}

fn check_spaceship_operand<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    operand: &Expression<'arena>,
    operand_type: &TUnion,
    side: &'static str,
) where
    A: Arena,
{
    if operand_type.is_null() {
        context.collector.report_with_code(
             IssueCode::NullOperand,
             Issue::error(format!(
                 "{side} operand in spaceship comparison (`<=>`) is `null`."
             ))
             .with_annotation(Annotation::primary(operand.span()).with_message("This is `null`"))
             .with_note("PHP compares `null` with other types according to specific rules (e.g., `null == 0` is true, `null < 1` is true).")
             .with_help("Ensure this comparison with `null` is intended, or provide a non-null operand."),
         );
    } else if operand_type.can_be_null() && !operand_type.is_mixed() && !operand_type.ignore_nullable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyNullOperand,
            Issue::warning(format!(
                "{side} operand in spaceship comparison (`<=>`) might be `null` (type `{}`).",
                operand_type.get_id()
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("This might be `null`"))
            .with_note("If this operand is `null` at runtime, PHP's specific comparison rules for `null` will apply.")
            .with_help("Ensure this operand is non-null or that comparison with `null` is intended."),
        );
    } else if operand_type.is_mixed() {
        context.collector.report_with_code(
            IssueCode::MixedOperand,
            Issue::error(format!("{side} operand in spaceship comparison (`<=>`) has `mixed` type."))
                .with_annotation(Annotation::primary(operand.span()).with_message("This has type `mixed`"))
                .with_note("The result of comparing `mixed` types with `<=>` is unpredictable.")
                .with_help("Ensure this operand has a known, comparable type before using the spaceship operator."),
        );
    } else if operand_type.is_false() {
        context.collector.report_with_code(
            IssueCode::FalseOperand,
            Issue::error(format!(
                "{side} operand in spaceship comparison (`<=>`) is `false`."
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("This is `false`"))
            .with_note("PHP compares `false` with other types according to specific rules (e.g., `false == 0` is true, `false < 1` is true).")
            .with_help("Ensure this comparison with `false` is intended, or provide a non-false operand."),
        );
    } else if operand_type.is_falsable() && !operand_type.ignore_falsable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyFalseOperand,
            Issue::warning(format!(
                "{side} operand in spaceship comparison (`<=>`) might be `false` (type `{}`).",
                operand_type.get_id()
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("This might be `false`"))
            .with_note("If this operand is `false` at runtime, PHP's specific comparison rules for `false` will apply.")
            .with_help("Ensure this operand is non-false or that comparison with `false` is intended."),
        );
    }
}

/// PHPStan's `InitializerExprTypeResolver::CALCULATE_SCALARS_LIMIT`: the most pairs of constant values compared.
const CALCULATE_SCALARS_LIMIT: usize = 128;

/// A constant scalar value, as PHPStan's `Type::getConstantScalarValues()` gives it.
#[derive(Clone, Copy)]
enum Scalar<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(&'a [u8]),
}

/// PHPStan's `getSpaceshipType()`: the union of `$l <=> $r` over the constant scalar values of both sides, up to
/// 128 pairs, and otherwise `int<-1, 1>`, whatever ranges the operands have.
fn get_spaceship_type(lhs: &TUnion, rhs: &TUnion) -> TUnion {
    if lhs.is_never() || rhs.is_never() {
        return [lhs, rhs].into_iter().find(|side| side.is_explicit_never()).cloned().unwrap_or_else(get_never);
    }

    let (mut left, mut right) = (vec![], vec![]);
    if constant_scalar_values(lhs, &mut left)
        && constant_scalar_values(rhs, &mut right)
        && left.len() * right.len() <= CALCULATE_SCALARS_LIMIT
    {
        let mut results: Vec<i64> =
            left.iter().flat_map(|&l| right.iter().map(move |&r| php_compare(l, r))).collect();
        results.sort_unstable();
        results.dedup();

        return TUnion::from_vec(
            results.into_iter().map(|result| TAtomic::Scalar(TScalar::literal_int(result))).collect(),
        );
    }

    get_int_range(Some(-1), Some(1))
}

/// Whether every member of `union` has constant scalar values, which are added to `values`. A template has those of
/// its bound.
fn constant_scalar_values<'a>(union: &'a TUnion, values: &mut Vec<Scalar<'a>>) -> bool {
    !union.types.is_empty()
        && union.types.iter().all(|atomic| match atomic {
            TAtomic::Null => {
                values.push(Scalar::Null);
                true
            }
            TAtomic::Scalar(TScalar::Bool(boolean)) => {
                match boolean.value {
                    Some(value) => values.push(Scalar::Bool(value)),
                    None => values.extend([Scalar::Bool(true), Scalar::Bool(false)]),
                }
                true
            }
            TAtomic::Scalar(TScalar::Integer(TInteger::Literal(value))) => {
                values.push(Scalar::Int(*value));
                true
            }
            TAtomic::Scalar(TScalar::Float(float)) => {
                let value = match float {
                    TFloat::Literal(value) => **value,
                    TFloat::Nan => f64::NAN,
                    TFloat::PositiveInfinite => f64::INFINITY,
                    TFloat::NegativeInfinite => f64::NEG_INFINITY,
                    _ => return false,
                };
                values.push(Scalar::Float(value));
                true
            }
            TAtomic::Scalar(TScalar::String(string)) => {
                string.get_known_literal_value().map(|value| values.push(Scalar::String(value))).is_some()
            }
            TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Literal { value })) => {
                values.push(Scalar::String(value.as_bytes()));
                true
            }
            TAtomic::GenericParameter(parameter) => constant_scalar_values(&parameter.constraint, values),
            _ => false,
        })
}

/// PHP 8's `zend_compare()` for two scalars: `-1`, `0` or `1`.
fn php_compare(left: Scalar<'_>, right: Scalar<'_>) -> i64 {
    match (left, right) {
        (Scalar::Int(l), Scalar::Int(r)) => ordering(l.cmp(&r)),
        (Scalar::Int(l), Scalar::Float(r)) => three_way(l as f64, r),
        (Scalar::Float(l), Scalar::Int(r)) => three_way(l, r as f64),
        (Scalar::Float(l), Scalar::Float(r)) => three_way(l, r),
        (Scalar::String(l), Scalar::String(r)) => smart_string_compare(l, r),
        (Scalar::Null, Scalar::String(r)) => -i64::from(!r.is_empty()),
        (Scalar::String(l), Scalar::Null) => i64::from(!l.is_empty()),
        (Scalar::Int(l), Scalar::String(r)) => compare_number_to_string(Number::Int(l), r),
        (Scalar::String(l), Scalar::Int(r)) => -compare_number_to_string(Number::Int(r), l),
        (Scalar::Float(l), Scalar::String(_)) if l.is_nan() => 1,
        (Scalar::String(_), Scalar::Float(r)) if r.is_nan() => 1,
        (Scalar::Float(l), Scalar::String(r)) => compare_number_to_string(Number::Float(l), r),
        (Scalar::String(l), Scalar::Float(r)) => -compare_number_to_string(Number::Float(r), l),
        // `null`, `false` and `true` against anything else compare as booleans.
        (Scalar::Null | Scalar::Bool(false), other) => -i64::from(is_true(other)),
        (Scalar::Bool(true), other) => i64::from(!is_true(other)),
        (other, Scalar::Null | Scalar::Bool(false)) => i64::from(is_true(other)),
        (other, Scalar::Bool(true)) => -i64::from(!is_true(other)),
    }
}

#[derive(Clone, Copy)]
enum Number {
    Int(i64),
    Float(f64),
}

fn ordering(ordering: std::cmp::Ordering) -> i64 {
    ordering as i64
}

/// `ZEND_THREEWAY_COMPARE()` of two doubles: `NAN` on either side gives `1`.
fn three_way(left: f64, right: f64) -> i64 {
    if left == right {
        0
    } else if left < right {
        -1
    } else {
        1
    }
}

fn is_true(value: Scalar<'_>) -> bool {
    match value {
        Scalar::Null => false,
        Scalar::Bool(value) => value,
        Scalar::Int(value) => value != 0,
        Scalar::Float(value) => value != 0.0,
        Scalar::String(value) => !value.is_empty() && value != b"0",
    }
}

/// `is_numeric_string()`: the number a numeric string holds, an integer when it is written as one and fits.
fn numeric_string(value: &[u8]) -> Option<Number> {
    if !str_is_numeric(value) {
        return None;
    }

    let number = std::str::from_utf8(value.trim_ascii()).ok()?;
    if !number.contains(['.', 'e', 'E'])
        && let Ok(integer) = number.parse::<i64>()
    {
        return Some(Number::Int(integer));
    }

    number.parse::<f64>().ok().map(Number::Float)
}

/// `zendi_smart_strcmp()`: two numeric strings compare as numbers, others byte by byte.
fn smart_string_compare(left: &[u8], right: &[u8]) -> i64 {
    match (numeric_string(left), numeric_string(right)) {
        (Some(Number::Int(l)), Some(Number::Int(r))) => ordering(l.cmp(&r)),
        (Some(l), Some(r)) => {
            let as_float = |number| match number {
                Number::Int(value) => value as f64,
                Number::Float(value) => value,
            };
            let (l, r) = (as_float(l), as_float(r));
            if l == r && !l.is_finite() { ordering(left.cmp(right)) } else { three_way(l, r) }
        }
        _ => ordering(left.cmp(right)),
    }
}

/// `compare_longs_to_string()` and `compare_doubles_to_string()`: a numeric string compares as a number, any other
/// string with the number's string form, byte by byte.
fn compare_number_to_string(number: Number, string: &[u8]) -> i64 {
    match (number, numeric_string(string)) {
        (Number::Int(l), Some(Number::Int(r))) => ordering(l.cmp(&r)),
        (Number::Int(l), Some(Number::Float(r))) => three_way(l as f64, r),
        (Number::Float(l), Some(Number::Int(r))) => three_way(l, r as f64),
        (Number::Float(l), Some(Number::Float(r))) => three_way(l, r),
        (Number::Int(l), None) => ordering(l.to_string().as_bytes().cmp(string)),
        (Number::Float(l), None) => ordering(php_float_string(l).as_bytes().cmp(string)),
    }
}
