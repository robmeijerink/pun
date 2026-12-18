use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::{TString, TStringCasing};
use mago_codex::ttype::get_keyed_array;
use mago_codex::ttype::union::TUnion;

static META: ProviderMeta =
    ProviderMeta::new("pun-parse-str", "pun", "PHPStan's parse_str() $result type");

/// PHPStan's ParseStrParameterOutTypeExtension types `parse_str()`'s and `mb_parse_str()`'s `$result` as
/// `array<int|string, array|string>`: a numeric query key such as `0=a` is an int key. Mago's stubs say
/// `array<string, ...>`. The string values keep the input's lowercase and uppercase guarantees.
pub(super) struct ParseStr;

impl Provider for ParseStr {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ParseStr {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"parse_str", b"mb_parse_str"])
    }

    fn get_return_type(
        &self,
        _: &ProviderContext<'_, '_, '_>,
        _: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        None
    }

    fn get_parameter_out_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
        parameter: &[u8],
    ) -> Option<TUnion> {
        (parameter == b"$result").then_some(())?;
        let metadata = invocation.inner().target.get_function_like_metadata()?;
        metadata.flags.is_built_in().then_some(())?;
        let input = context.get_expression_type(invocation.get_argument(0, &[b"string"])?)?;
        let string = TString::general_with_props(false, false, false, false, casing(input));
        // Parsed rather than built from get_arraykey() and get_mixed(), which print as the implicit
        // `array<...>` where PHPStan prints its explicit `array<int|string, array<mixed>|...>`.
        let key = crate::larastan::config::type_from_text(b"int|string")?;
        let mut values = crate::larastan::config::type_from_text(b"array<mixed>")?
            .types
            .into_owned();
        values.push(TAtomic::Scalar(TScalar::String(string)));
        Some(get_keyed_array(key, TUnion::from_vec(values)))
    }
}

/// The casing every string of the input is known to have, as PHPStan's `isLowercaseString()->yes()` and
/// `isUppercaseString()->yes()`.
fn casing(input: &TUnion) -> TStringCasing {
    let strings: Option<Vec<&TString>> = input
        .types
        .iter()
        .map(|atomic| match atomic {
            TAtomic::Scalar(TScalar::String(string)) => Some(string),
            _ => None,
        })
        .collect();
    let Some(strings) = strings.filter(|strings| !strings.is_empty()) else {
        return TStringCasing::Unspecified;
    };
    match (
        strings.iter().all(|string| string.is_lowercase()),
        strings.iter().all(|string| string.is_uppercase()),
    ) {
        (true, true) => TStringCasing::Both,
        (true, false) => TStringCasing::Lowercase,
        (false, true) => TStringCasing::Uppercase,
        (false, false) => TStringCasing::Unspecified,
    }
}
