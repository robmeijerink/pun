//! `strval()` return type provider.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::get_error;
use mago_codex::ttype::union::TUnion;

use crate::expression::binary::concat::has_no_string;
use crate::expression::binary::concat::to_string_type;
use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::string::strval", "strval", "Returns the string a `(string)` cast of the value gives");

#[derive(Default)]
pub struct StrvalProvider;

impl Provider for StrvalProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for StrvalProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"strval")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let value_type = context.get_expression_type(invocation.get_argument(0, &[b"value"])?)?;

        if has_no_string(value_type, context.codebase()) {
            return Some(get_error());
        }

        is_scalar(value_type).then(|| to_string_type(value_type, context.codebase(), context.settings()))
    }
}

fn is_scalar(value_type: &TUnion) -> bool {
    value_type.types.iter().all(|atomic| match atomic {
        TAtomic::Scalar(_) | TAtomic::Null => true,
        TAtomic::GenericParameter(parameter) => is_scalar(&parameter.constraint),
        _ => false,
    })
}
