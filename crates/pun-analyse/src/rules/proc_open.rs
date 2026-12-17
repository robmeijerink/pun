use std::sync::Arc;

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{combine_union_types, get_array_parameters, get_never, get_resource};

static META: ProviderMeta =
    ProviderMeta::new("pun-proc-open", "pun", "PHPStan's proc_open() $pipes type");

/// PHPStan's function map gives `proc_open()` `array<P, list<string>|resource> $descriptor_spec` and
/// `array<P, resource> &$pipes`: the pipes are keyed by the descriptor spec's keys, where Mago's stub says
/// `array{0?: resource, 1?: resource, 2?: resource}`.
pub(super) struct ProcOpen;

impl Provider for ProcOpen {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ProcOpen {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"proc_open")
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
        (parameter == b"$pipes").then_some(())?;
        let spec =
            context.get_expression_type(invocation.get_argument(1, &[b"descriptor_spec"])?)?;
        let mut keys = get_never();
        for atomic in spec.types.iter() {
            let TAtomic::Array(array) = atomic else {
                return None;
            };
            let key = if array.is_empty() {
                get_never()
            } else {
                get_array_parameters(array, context.codebase()).0
            };
            keys = combine_union_types(&keys, &key, context.codebase(), CombinerOptions::default());
        }
        Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(
            TKeyedArray::new_with_parameters(Arc::new(keys), Arc::new(get_resource())),
        ))))
    }
}
