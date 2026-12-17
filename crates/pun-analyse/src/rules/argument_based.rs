//! PHPStan's `ArgumentBasedFunctionReturnTypeExtension`: `array_diff()`, `array_intersect()`, `array_unique()` and
//! their variants return an array of their first argument's key and value types (non-empty for `array_unique()` of a
//! non-empty array). The stubs' value template is bounded by the types the functions compare as strings, so a `mixed`
//! value read as that bound, and a value only the other arguments have was inferred from them.

use std::sync::Arc;

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{combine_union_types, get_array_parameters};

static META: ProviderMeta = ProviderMeta::new(
    "pun-argument-based",
    "pun",
    "PHPStan's array_diff(), array_intersect() and array_unique() return types",
);

pub(super) struct ArgumentBased;

impl Provider for ArgumentBased {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArgumentBased {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[
            b"array_unique",
            b"array_diff_assoc",
            b"array_diff_key",
            b"array_diff_uassoc",
            b"array_diff_ukey",
            b"array_diff",
            b"array_udiff_assoc",
            b"array_udiff_uassoc",
            b"array_udiff",
            b"array_intersect_assoc",
            b"array_intersect_uassoc",
            b"array_intersect_ukey",
            b"array_intersect",
            b"array_uintersect_assoc",
            b"array_uintersect_uassoc",
            b"array_uintersect",
        ])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let codebase = context.codebase();
        // an unpacked first argument keeps the stub's type
        let arguments = invocation.arguments();
        let argument = arguments.first()?;
        if argument.is_unpacked() {
            return None;
        }
        let ty = context.get_expression_type(argument.value()?)?;
        let combine = |a: Option<TUnion>, b: &TUnion| match a {
            Some(a) => combine_union_types(&a, b, codebase, CombinerOptions::default()),
            None => b.clone(),
        };
        let (mut keys, mut values, mut non_empty) = (None, None, true);
        for atomic in ty.types.iter() {
            let TAtomic::Array(array) = atomic else {
                return None;
            };
            let (key, value) = get_array_parameters(array, codebase);
            keys = Some(combine(keys, &key));
            values = Some(combine(values, &value));
            non_empty &= array.is_non_empty();
        }
        let keys = keys.filter(|keys| !keys.is_never())?;
        let array = TKeyedArray::new_with_parameters(Arc::new(keys), Arc::new(values?))
            .with_non_empty(
                non_empty
                    && invocation
                        .function_name()
                        .eq_ignore_ascii_case("array_unique"),
            );
        Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(array))))
    }
}
