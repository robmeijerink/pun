//! PHPStan 2.3.5's `SprintfFunctionDynamicReturnTypeExtension` past `getConstantType()`: what the constant parts of
//! a format promise about the string `sprintf()` and `vsprintf()` return.

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_analyzer::to_string_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::{TString, TStringCasing};
use mago_codex::ttype::union::TUnion;

use super::printf_helper::printf_uses;

static META: ProviderMeta = ProviderMeta::new(
    "pun-sprintf-accessories",
    "pun",
    "PHPStan's sprintf() and vsprintf() return types",
);

pub(super) struct SprintfAccessories;

impl Provider for SprintfAccessories {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for SprintfAccessories {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"sprintf", b"vsprintf"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let arguments = invocation.arguments();
        if arguments.iter().any(|a| a.is_unpacked()) {
            return None;
        }
        let type_of = |index: usize| context.get_expression_type(arguments.get(index)?.value()?);
        let format = type_of(0)?;
        let vsprintf = invocation.function_name().eq_ignore_ascii_case("vsprintf");
        let values: Vec<TUnion> = if vsprintf {
            listed(type_of(1)?)?
        } else {
            (1..arguments.len())
                .map(|i| type_of(i).cloned())
                .collect::<Option<_>>()?
        };
        let as_string = |ty: &TUnion| to_string_type(ty, context.codebase(), context.settings());
        let strings: Vec<TUnion> = values.iter().map(as_string).collect();
        let all_values = |holds: fn(&TString) -> bool| {
            !strings.is_empty() && strings.iter().all(|ty| every(ty, holds))
        };
        let lowercase = every(format, TString::is_lowercase) && all_values(TString::is_lowercase);
        let casing = if lowercase {
            TStringCasing::Lowercase
        } else {
            TStringCasing::Unspecified
        };
        let string = |numeric: bool, truthy: bool, non_empty: bool| {
            TAtomic::Scalar(TScalar::String(TString::general_with_props(
                numeric, truthy, non_empty, false, casing,
            )))
        };

        let formats: Option<Vec<&[u8]>> = format
            .types
            .iter()
            .map(TAtomic::get_literal_string_value)
            .collect();
        let formats = formats.unwrap_or_default();
        let (mut non_falsy, mut non_empty) = (!formats.is_empty(), !formats.is_empty());
        // the types a format of one placeholder gives, while every format is one
        let mut single = Some(Vec::new());
        for format in &formats {
            match constant_parts(format, values.len()) {
                Some(parts) if !parts.is_empty() => non_falsy &= parts != b"0",
                _ => (non_falsy, non_empty) = (false, false),
            }
            let Some(types) = single.as_mut() else {
                continue;
            };
            let Some(placeholder) = Placeholder::only(format) else {
                single = None;
                continue;
            };
            let value = placeholder
                .argument
                .checked_sub(1)
                .and_then(|i| values.get(i))?;
            if placeholder.specifier != b's' {
                types.push(string(true, false, false));
            } else if value
                .types
                .iter()
                .all(|a| matches!(a, TAtomic::Scalar(TScalar::String(_) | TScalar::Integer(_))))
            {
                if placeholder.padded && value.types.iter().any(is_constant) {
                    return None;
                }
                types.extend(as_string(value).types.iter().cloned());
            }
        }
        if let Some(types) = single.filter(|types| !types.is_empty()) {
            return Some(TUnion::from_vec(types));
        }
        if non_falsy {
            return Some(TUnion::from_atomic(string(false, true, true)));
        }
        non_empty |= every(format, TString::is_non_empty) && all_values(TString::is_non_empty);
        (non_empty || lowercase).then(|| TUnion::from_atomic(string(false, false, non_empty)))
    }
}

/// Whether each of the type's members is a string that `holds`.
fn every(ty: &TUnion, holds: fn(&TString) -> bool) -> bool {
    ty.types
        .iter()
        .all(|a| matches!(a, TAtomic::Scalar(TScalar::String(s)) if holds(s)))
}

fn is_constant(atomic: &TAtomic) -> bool {
    atomic.get_literal_string_value().is_some() || atomic.get_literal_int_value().is_some()
}

/// The values of a constant array, in its order: `vsprintf()` ignores the keys.
fn listed(ty: &TUnion) -> Option<Vec<TUnion>> {
    match ty.types.as_ref() {
        [TAtomic::Array(TArray::Keyed(array))] if array.parameters.is_none() => Some(
            array
                .known_items
                .iter()
                .flat_map(|items| items.values())
                .map(|(optional, value)| (!optional).then(|| value.clone()))
                .collect::<Option<_>>()?,
        ),
        [TAtomic::Array(TArray::List(list))] if list.element_type.is_never() => Some(
            list.known_elements
                .iter()
                .flat_map(|elements| elements.values())
                .map(|(optional, value)| (!optional).then(|| value.clone()))
                .collect::<Option<_>>()?,
        ),
        _ => None,
    }
}

/// A format that is one placeholder: `%`, an argument number, a width, a precision and the specifier.
struct Placeholder {
    argument: usize,
    padded: bool,
    specifier: u8,
}

impl Placeholder {
    fn only(format: &[u8]) -> Option<Placeholder> {
        let (&specifier, rest) = format.strip_prefix(b"%")?.split_last()?;
        if !b"sbdeEfFgGhHouxX".contains(&specifier) {
            return None;
        }
        let (argument, rest) = match rest.iter().position(|&b| b == b'$') {
            Some(dollar) => (number(&rest[..dollar])?, &rest[dollar + 1..]),
            None => (1, rest),
        };
        let digits = |b: &u8| b.is_ascii_digit();
        let mut parts = rest.splitn(2, |&b| b == b'.');
        let width = parts.next().unwrap_or_default();
        let precision = parts.next();
        (width.iter().all(digits) && precision.is_none_or(|p| p.iter().all(digits))).then_some(
            Placeholder {
                argument,
                padded: !rest.is_empty(),
                specifier,
            },
        )
    }
}

fn number(digits: &[u8]) -> Option<usize> {
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// `vsprintf($format, array_fill(0, $count, ''))`: what the format gives whatever the values are. `None` where PHP
/// throws.
fn constant_parts(format: &[u8], count: usize) -> Option<Vec<u8>> {
    let uses = printf_uses(format, true)?;
    if count == 0 || uses.iter().any(|u| u.index >= count || u.kind != "value") {
        return None;
    }
    let mut uses = uses.iter();
    let mut out = Vec::new();
    let mut rest = format;
    while let Some(percent) = rest.iter().position(|&b| b == b'%') {
        out.extend_from_slice(&rest[..percent]);
        rest = &rest[percent..];
        if rest.get(1) == Some(&b'%') {
            out.push(b'%');
            rest = &rest[2..];
            continue;
        }
        let placeholder = &uses.next()?.placeholder;
        out.extend(formatted_nothing(placeholder)?);
        rest = &rest[placeholder.len()..];
    }
    out.extend_from_slice(rest);
    Some(out)
}

/// One placeholder applied to `''`, which the numeric specifiers read as zero. Padding and precision are cut to what
/// still tells an empty string, `"0"` and a longer one apart.
fn formatted_nothing(placeholder: &[u8]) -> Option<Vec<u8>> {
    let (&specifier, mut rest) = placeholder.get(1..)?.split_last()?;
    if let Some(dollar) = rest.iter().position(|&b| b == b'$') {
        rest = &rest[dollar + 1..];
    }
    let (mut pad, mut sign) = (b' ', false);
    loop {
        match rest {
            [b'-' | b' ', tail @ ..] => rest = tail,
            [b'+', tail @ ..] => (sign, rest) = (true, tail),
            [b'0', tail @ ..] => (pad, rest) = (b'0', tail),
            [b'\'', custom, tail @ ..] => (pad, rest) = (*custom, tail),
            _ => break,
        }
    }
    let mut parts = rest.split(|&b| b == b'.');
    let width = parts.next().and_then(number).unwrap_or(0);
    let whole = parts.next().is_some_and(|p| number(p).unwrap_or(0) == 0);
    let signed: &[u8] = if sign { b"+0" } else { b"0" };
    let value = match specifier {
        b's' => Vec::new(),
        b'd' | b'g' | b'G' | b'h' | b'H' => signed.to_vec(),
        b'u' | b'b' | b'o' | b'x' | b'X' => b"0".to_vec(),
        b'f' | b'F' if whole => signed.to_vec(),
        b'f' | b'F' | b'e' | b'E' => [signed, b".0"].concat(),
        b'c' => return Some(vec![0]),
        _ => return None,
    };
    let mut out = vec![pad; width.min(2).saturating_sub(value.len())];
    out.extend(value);
    Some(out)
}
