use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::method::{MethodReturnTypeProvider, MethodTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::object::with_properties::TObjectWithProperties;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::{TString, TStringCasing};
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{combine_union_types, get_int, get_string};

static META: ProviderMeta = ProviderMeta::new(
    "pun-date-format",
    "pun",
    "PHPStan's date format return types",
);

pub(super) struct DateFormat;

/// DateFunctionReturnTypeExtension: `date()`'s type from its format.
pub(super) struct Date;

impl Provider for Date {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for Date {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"date")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let format = context.get_expression_type(invocation.get_argument(0, &[b"format"])?)?;
        Some(type_from_format_type(context.codebase(), format, false))
    }
}

impl Provider for DateFormat {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for DateFormat {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"date_format")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        if invocation.argument_count() < 2 {
            return Some(get_string());
        }
        let format = context.get_expression_type(invocation.get_argument(1, &[b"format"])?)?;
        Some(type_from_format_type(context.codebase(), format, true))
    }
}

impl MethodReturnTypeProvider for DateFormat {
    fn targets() -> &'static [MethodTarget] {
        static TARGETS: [MethodTarget; 1] = [MethodTarget::any_class(b"format")];
        &TARGETS
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        class: &[u8],
        _: &[u8],
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let class = invocation
            .inner()
            .target
            .get_method_context()
            .map_or(class, |t| t.class_like_metadata.name.as_bytes());
        if !class.eq_ignore_ascii_case(b"DateTimeInterface")
            && !context.is_instance_of(class, b"DateTimeInterface")
        {
            return None;
        }
        if invocation.argument_count() == 0 {
            return Some(get_string());
        }
        let format = context.get_expression_type(invocation.get_argument(0, &[b"format"])?)?;
        Some(type_from_format_type(context.codebase(), format, true))
    }
}

/// PHPStan's stubs/date.stub: `DateTimeInterface::diff()` and `date_diff()` return `DateInterval&object{days:int}`,
/// since the difference of two dates knows its days.
pub(super) struct DateDiff;

impl Provider for DateDiff {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for DateDiff {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"date_diff")
    }

    fn get_return_type(
        &self,
        _: &ProviderContext<'_, '_, '_>,
        _: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        Some(interval_with_days())
    }
}

impl MethodReturnTypeProvider for DateDiff {
    fn targets() -> &'static [MethodTarget] {
        static TARGETS: [MethodTarget; 1] = [MethodTarget::any_class(b"diff")];
        &TARGETS
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        class: &[u8],
        _: &[u8],
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let class = invocation
            .inner()
            .target
            .get_method_context()
            .map_or(class, |t| t.class_like_metadata.name.as_bytes());
        ((class.eq_ignore_ascii_case(b"DateTimeInterface")
            || context.is_instance_of(class, b"DateTimeInterface"))
            // an override keeps the type it declares, as Carbon's `CarbonInterval`
            && context
                .codebase()
                .get_declaring_method(class, b"diff")
                .is_some_and(|method| method.flags.is_built_in()))
        .then(interval_with_days)
    }
}

fn interval_with_days() -> TUnion {
    let mut shape = TObjectWithProperties::new();
    shape
        .known_properties
        .insert(mago_word::word(b"days"), (false, get_int()));
    let mut interval = TNamedObject::new(mago_word::word(b"DateInterval"));
    interval.intersection_types = Some(Box::new(vec![TAtomic::Object(TObject::WithProperties(
        shape,
    ))]));
    TUnion::from_atomic(TAtomic::Object(TObject::Named(interval)))
}

/// DateIntervalFormatDynamicReturnTypeExtension and DateIntervalFormatFunctionReturnTypeExtension:
/// `DateInterval::format()`'s and `date_interval_format()`'s type from the format.
pub(super) struct DateIntervalFormat;

impl Provider for DateIntervalFormat {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for DateIntervalFormat {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"date_interval_format")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let interval = context.get_expression_type(invocation.get_argument(0, &[b"object"])?)?;
        let format = context.get_expression_type(invocation.get_argument(1, &[b"format"])?)?;
        interval_type(context.codebase(), format, interval)
    }
}

impl MethodReturnTypeProvider for DateIntervalFormat {
    fn targets() -> &'static [MethodTarget] {
        static TARGETS: [MethodTarget; 1] = [MethodTarget::any_class(b"format")];
        &TARGETS
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        _: &[u8],
        _: &[u8],
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let method = invocation.inner().target.get_method_context()?;
        let class = method.class_like_metadata.name.as_bytes();
        if !class.eq_ignore_ascii_case(b"DateInterval")
            && !context.is_instance_of(class, b"DateInterval")
        {
            return None;
        }
        let format = context.get_expression_type(invocation.get_argument(0, &[b"format"])?)?;
        // the receiver, with the `object{days:int}` that `DateTimeInterface::diff()` intersects it with
        let interval = match &method.class_type {
            StaticClassType::Object(object) => TUnion::from_atomic(TAtomic::Object(object.clone())),
            _ => TUnion::from_atomic(TAtomic::Object(TObject::new_named(
                method.class_like_metadata.name,
            ))),
        };
        interval_type(context.codebase(), format, &interval)
    }
}

/// DateIntervalFormatReturnTypeHelper::getType(): the format applied to a zero interval, whose `%a` is `0` when the
/// interval's `days` is an int (`DateTimeInterface::diff()`'s `object{days:int}`) and `(unknown)` otherwise.
fn interval_type(
    codebase: &CodebaseMetadata,
    format: &TUnion,
    interval: &TUnion,
) -> Option<TUnion> {
    let formats = constant_strings(format);
    if formats.is_empty() {
        let non_empty = format
            .types
            .iter()
            .all(|a| matches!(a, TAtomic::Scalar(TScalar::String(s)) if s.is_non_empty()));
        return non_empty.then(non_empty_string);
    }
    let days_is_int = days_is_int(interval);
    let mut types = Vec::new();
    for format in formats {
        let value = interval_format(format, days_is_int);
        let numeric = std::str::from_utf8(&value).is_ok_and(is_numeric);
        let non_falsy = value != b"0" && !value.is_empty() && (format != b"%a" || days_is_int);
        let non_empty = !value.is_empty();
        let lowercase = value.to_ascii_lowercase() == value;
        let uppercase = value.to_ascii_uppercase() == value;
        if !numeric && !non_empty && !lowercase && !uppercase {
            return None;
        }
        let casing = match (lowercase, uppercase) {
            (true, true) => TStringCasing::Both,
            (true, false) => TStringCasing::Lowercase,
            (false, true) => TStringCasing::Uppercase,
            (false, false) => TStringCasing::Unspecified,
        };
        types.push(string(TString::general_with_props(
            numeric, non_falsy, non_empty, false, casing,
        )));
    }
    types
        .into_iter()
        .reduce(|a, b| combine_union_types(&a, &b, codebase, CombinerOptions::default()))
}

/// Whether every interval's `days` property reads as an int: an `object{days: int}` it is intersected with.
fn days_is_int(interval: &TUnion) -> bool {
    interval.types.iter().all(|a| match a {
        TAtomic::Object(TObject::Named(named)) => named
            .intersection_types
            .iter()
            .flat_map(|types| types.iter())
            .any(|i| {
                matches!(i, TAtomic::Object(TObject::WithProperties(shape))
                if shape.known_properties.get(&mago_word::word(b"days"))
                    .is_some_and(|(optional, ty)| !optional && ty.is_int()))
            }),
        _ => false,
    })
}

/// PHP's `date_interval_format()` on a zero interval: every amount is 0, the sign `+`, and `%a` is `0` with `days` set
/// or `(unknown)` without. An unknown specifier stays as written; a trailing `%` is dropped.
fn interval_format(format: &[u8], days: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut bytes = format.iter();
    while let Some(&c) = bytes.next() {
        if c != b'%' {
            out.push(c);
            continue;
        }
        let Some(&spec) = bytes.next() else {
            break;
        };
        let part: &[u8] = match spec {
            b'Y' | b'M' | b'D' | b'H' | b'I' | b'S' => b"00",
            b'y' | b'm' | b'd' | b'h' | b'i' | b's' | b'f' => b"0",
            b'F' => b"000000",
            b'a' if days => b"0",
            b'a' => b"(unknown)",
            b'R' => b"+",
            b'r' => b"",
            b'%' => b"%",
            spec => {
                out.extend_from_slice(&[b'%', spec]);
                continue;
            }
        };
        out.extend_from_slice(part);
    }
    out
}

fn constant_strings(t: &TUnion) -> Vec<&[u8]> {
    t.types
        .iter()
        .map(|a| match a {
            TAtomic::Scalar(TScalar::String(s)) => s.get_known_literal_value(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn string(t: TString) -> TUnion {
    TUnion::from_atomic(TAtomic::Scalar(TScalar::String(t)))
}

fn literal(s: &[u8]) -> TUnion {
    string(TString::known_literal(mago_word::word(s)))
}

fn non_empty_string() -> TUnion {
    string(TString::non_empty())
}

fn type_from_format_type(codebase: &CodebaseMetadata, format: &TUnion, microsec: bool) -> TUnion {
    let union =
        |a: &TUnion, b: &TUnion| combine_union_types(a, b, codebase, CombinerOptions::default());
    let types: Vec<TUnion> = constant_strings(format)
        .into_iter()
        .map(|format| from_format(format, microsec))
        .collect();
    let non_empty_format = format
        .types
        .iter()
        .all(|a| matches!(a, TAtomic::Scalar(TScalar::String(s)) if s.is_non_empty()));
    match types.split_first() {
        None if non_empty_format => non_empty_string(),
        None => get_string(),
        Some((first, rest)) => rest.iter().fold(first.clone(), |t, next| union(&t, next)),
    }
}

/// DateFunctionReturnTypeHelper::buildReturnTypeFromFormat(): `microsec` is false for `date()`, whose microseconds are
/// always zero.
fn from_format(format: &[u8], microsec: bool) -> TUnion {
    let range = |min: u32, max: u32, pad: bool| {
        TUnion::from_vec(
            (min..=max)
                .map(|i| {
                    let s = if pad {
                        format!("{i:02}")
                    } else {
                        i.to_string()
                    };
                    TAtomic::Scalar(TScalar::String(TString::known_literal(mago_word::word(
                        s.as_bytes(),
                    ))))
                })
                .collect(),
        )
    };
    match format {
        b"d" => return range(1, 31, true),
        b"j" => return range(1, 31, false),
        b"N" => return range(1, 7, false),
        b"w" => return range(0, 6, false),
        b"m" => return range(1, 12, true),
        b"n" | b"g" => return range(1, 12, false),
        b"t" => return range(28, 31, false),
        b"L" | b"I" => return range(0, 1, false),
        b"G" => return range(0, 23, false),
        b"h" => return range(1, 12, true),
        b"H" => return range(0, 23, true),
        b"u" if !microsec => return literal(b"000000"),
        b"v" if !microsec => return literal(b"000"),
        b"u" | b"v" => {
            return string(TString::general_with_props(
                true,
                true,
                true,
                false,
                TStringCasing::Unspecified,
            ));
        }
        b"a" => return strings(&["am", "pm"]),
        b"A" => return strings(&["AM", "PM"]),
        b"S" => return strings(&["st", "nd", "rd", "th"]),
        b"D" => return strings(&["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]),
        b"l" => {
            return strings(&[
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ]);
        }
        b"M" => {
            return strings(&[
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ]);
        }
        b"F" => {
            return strings(&[
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ]);
        }
        _ => {}
    }
    let date = date(format);
    if date == format {
        return literal(&date);
    }
    if std::str::from_utf8(&date).is_ok_and(is_numeric) {
        return string(TString::numeric());
    }
    string(TString::truthy())
}

fn strings(values: &[&str]) -> TUnion {
    TUnion::from_vec(
        values
            .iter()
            .map(|v| {
                TAtomic::Scalar(TScalar::String(TString::known_literal(mago_word::word(
                    v.as_bytes(),
                ))))
            })
            .collect(),
    )
}

fn is_numeric(s: &str) -> bool {
    pun_phpstan::value::numeric(s).is_some()
}

fn date(format: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut bytes = format.iter();
    while let Some(&c) = bytes.next() {
        let part: &[u8] = match c {
            b'd' | b'm' | b'W' => b"01",
            b'D' => b"Thu",
            b'j' | b'n' => b"1",
            b'l' => b"Thursday",
            b'N' | b'w' => b"4",
            b'S' => b"st",
            b'z' | b'L' | b'G' | b'I' | b'Z' | b'U' => b"0",
            b'F' => b"January",
            b'M' => b"Jan",
            b't' => b"31",
            b'o' | b'x' | b'Y' => b"1970",
            b'X' => b"+1970",
            b'y' => b"70",
            b'a' => b"am",
            b'A' => b"AM",
            b'B' => b"041",
            b'g' | b'h' => b"12",
            b'H' | b'i' | b's' => b"00",
            b'u' => b"000000",
            b'v' => b"000",
            b'e' | b'T' => b"UTC",
            b'O' => b"+0000",
            b'P' => b"+00:00",
            b'p' => b"Z",
            b'c' => b"1970-01-01T00:00:00+00:00",
            b'r' => b"Thu, 01 Jan 1970 00:00:00 +0000",
            b'\\' => {
                out.extend(bytes.next());
                continue;
            }
            c => {
                out.push(c);
                continue;
            }
        };
        out.extend_from_slice(part);
    }
    out
}
