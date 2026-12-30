//! PHPStan 2.3.5's `NumberFormatFunctionDynamicReturnTypeExtension`, `TrimFunctionDynamicReturnTypeExtension` and
//! `LtrimFunctionReturnTypeExtension`.

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::{
    TClassLikeString, TClassLikeStringKind,
};
use mago_codex::ttype::atomic::scalar::string::{TString, TStringCasing};
use mago_codex::ttype::union::TUnion;
use mago_word::word;

static NUMBER_FORMAT: ProviderMeta = ProviderMeta::new(
    "pun-number-format",
    "pun",
    "PHPStan's number_format() return type",
);

static TRIM: ProviderMeta = ProviderMeta::new(
    "pun-trim",
    "pun",
    "PHPStan's trim(), rtrim() and ltrim() return types",
);

pub(super) struct NumberFormat;

impl Provider for NumberFormat {
    fn meta() -> &'static ProviderMeta {
        &NUMBER_FORMAT
    }
}

impl FunctionReturnTypeProvider for NumberFormat {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"number_format")
    }

    /// A `''` thousands separator and a `'.'`, `''` or `null` decimal separator give a `numeric-string`.
    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let string = || TUnion::from_atomic(TAtomic::Scalar(TScalar::String(TString::general())));
        let Some(thousands) = invocation.get_argument(3, &[b"thousands_separator"]) else {
            return Some(string());
        };
        let thousands = context.get_expression_type(thousands)?;
        if thousands.get_single_literal_string_value() != Some(b"".as_slice()) {
            return Some(string());
        }
        let decimal =
            context.get_expression_type(invocation.get_argument(2, &[b"decimal_separator"])?)?;
        let separator = match decimal.types.as_ref() {
            [TAtomic::Null] => true,
            [atomic] => atomic
                .get_literal_string_value()
                .is_some_and(|v| v == b"." || v.is_empty()),
            _ => false,
        };
        Some(if separator {
            TUnion::from_atomic(TAtomic::Scalar(TScalar::String(TString::numeric())))
        } else {
            string()
        })
    }
}

pub(super) struct Trim;

impl Provider for Trim {
    fn meta() -> &'static ProviderMeta {
        &TRIM
    }
}

impl FunctionReturnTypeProvider for Trim {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"trim", b"rtrim", b"chop", b"ltrim"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let string = context.get_expression_type(invocation.get_argument(0, &[b"string"])?)?;
        let atomics = || string.types.iter().filter_map(string_of);
        let lowercase = !string.types.is_empty()
            && atomics().count() == string.types.len()
            && atomics().all(|s| s.is_lowercase());
        let uppercase = !string.types.is_empty()
            && atomics().count() == string.types.len()
            && atomics().all(|s| s.is_uppercase());
        let default = TUnion::from_atomic(TAtomic::Scalar(TScalar::String(
            TString::general_with_props(
                false,
                false,
                false,
                false,
                TStringCasing::from_guarantees(lowercase, uppercase),
            ),
        )));
        if invocation.argument_count() != 2 {
            return Some(default);
        }
        let characters =
            context.get_expression_type(invocation.get_argument(1, &[b"characters"])?)?;
        let Some(masks) = literal_strings(characters) else {
            return Some(default);
        };
        let name = invocation.function_name().to_ascii_lowercase();
        let side = match name.as_str() {
            "ltrim" => Side::Left,
            "rtrim" => Side::Right,
            // PHPStan evaluates `chop()` on constant strings as `trim()`
            _ => Side::Both,
        };
        let values = literal_strings(string);
        let numeric = !string.types.is_empty()
            && string
                .types
                .iter()
                .all(|a| string_of(a).is_some_and(TString::is_known_numeric));
        let class_string = !string.types.is_empty()
            && string
                .types
                .iter()
                .all(|a| matches!(a, TAtomic::Scalar(TScalar::ClassLikeString(_))));
        let mut result = Vec::new();
        for mask in masks {
            if let Some(values) = &values {
                result.extend(values.iter().map(|value| {
                    TAtomic::Scalar(TScalar::literal_string(word(php_trim(value, &mask, side))))
                }));
            } else if side == Side::Left && mask == b"\\" && class_string {
                result.push(TAtomic::Scalar(TScalar::ClassLikeString(
                    TClassLikeString::any(TClassLikeStringKind::Class),
                )));
            } else if !mask.iter().any(u8::is_ascii_digit) && numeric {
                result.push(TAtomic::Scalar(TScalar::String(TString::numeric())));
            } else {
                return Some(default);
            }
        }
        Some(TUnion::from_vec(result))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Both,
}

fn string_of(atomic: &TAtomic) -> Option<&TString> {
    match atomic {
        TAtomic::Scalar(TScalar::String(s)) => Some(s),
        _ => None,
    }
}

/// `getConstantStrings()`: the literal strings `t` is made of, or `None`.
fn literal_strings(t: &TUnion) -> Option<Vec<Vec<u8>>> {
    t.types
        .iter()
        .map(|a| {
            // `Foo::class` is a ConstantStringType too
            let class = || a.get_class_string_value().map(|c| c.as_bytes().to_vec());
            a.get_literal_string_value()
                .map(<[u8]>::to_vec)
                .or_else(class)
        })
        .collect::<Option<Vec<_>>>()
        .filter(|v| !v.is_empty())
}

/// PHP's `trim()`, `ltrim()` and `rtrim()` with `php_charmask()`'s `a..z` ranges.
fn php_trim(value: &[u8], characters: &[u8], side: Side) -> Vec<u8> {
    let mut mask = [false; 256];
    let mut i = 0;
    while i < characters.len() {
        let c = characters[i];
        if i + 3 < characters.len()
            && characters[i + 1] == b'.'
            && characters[i + 2] == b'.'
            && characters[i + 3] >= c
        {
            for m in c..=characters[i + 3] {
                mask[usize::from(m)] = true;
            }
            i += 4;
        } else if i + 1 < characters.len() && c == b'.' && characters[i + 1] == b'.' {
            // an invalid range: PHP warns and skips this dot
            i += 1;
        } else {
            mask[usize::from(c)] = true;
            i += 1;
        }
    }
    let mut start = 0;
    let mut end = value.len();
    if side != Side::Right {
        while start < end && mask[usize::from(value[start])] {
            start += 1;
        }
    }
    if side != Side::Left {
        while end > start && mask[usize::from(value[end - 1])] {
            end -= 1;
        }
    }
    value[start..end].to_vec()
}
