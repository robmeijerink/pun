//! PHPStan 2.3.5's `StrCaseFunctionsReturnTypeExtension` and `StrrevFunctionReturnTypeExtension` for constant strings:
//! each of the argument's constant strings, changed as PHP changes it.

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::union::TUnion;
use mago_syntax::cst::Expression;
use mago_word::word;

static META: ProviderMeta = ProviderMeta::new(
    "pun-constant-case",
    "pun",
    "PHPStan's case changes of constant strings",
);

pub(super) struct ConstantCase;

impl Provider for ConstantCase {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ConstantCase {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[
            b"strtoupper",
            b"strtolower",
            b"mb_strtoupper",
            b"mb_strtolower",
            b"ucfirst",
            b"lcfirst",
            b"mb_ucfirst",
            b"mb_lcfirst",
            b"ucwords",
            b"strrev",
        ])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        // an encoding or a list of delimiters changes what the function does
        let [argument] = &*invocation.arguments() else {
            return None;
        };
        let argument = argument.value()?;
        // `__DIR__` and `__FILE__` hold the path at analysis time
        if matches!(argument.unparenthesized(), Expression::MagicConstant(_)) {
            return None;
        }
        let name = invocation.function_name().to_ascii_lowercase();
        let ty = context.get_expression_type(argument)?;
        let strings = ty
            .types
            .iter()
            .map(|atomic| {
                let value = changed(&name, atomic.get_literal_string_value()?)?;
                Some(TAtomic::Scalar(TScalar::literal_string(word(&value))))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(TUnion::from_vec(strings))
    }
}

/// The function applied to one constant string. PHP's own case functions change ASCII letters only; mbstring maps all
/// of Unicode, and only ASCII is sure to match it.
fn changed(name: &str, value: &[u8]) -> Option<Vec<u8>> {
    if std::str::from_utf8(value).is_err() || (name.starts_with("mb_") && !value.is_ascii()) {
        return None;
    }
    let mut out = value.to_vec();
    match name {
        "strtoupper" | "mb_strtoupper" => out.make_ascii_uppercase(),
        "strtolower" | "mb_strtolower" => out.make_ascii_lowercase(),
        "ucfirst" | "mb_ucfirst" => {
            if let Some(first) = out.first_mut() {
                first.make_ascii_uppercase();
            }
        }
        "lcfirst" | "mb_lcfirst" => {
            if let Some(first) = out.first_mut() {
                first.make_ascii_lowercase();
            }
        }
        "ucwords" => {
            let mut starts = true;
            for byte in &mut out {
                if starts {
                    byte.make_ascii_uppercase();
                }
                starts = matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c);
            }
        }
        "strrev" => {
            out.reverse();
            std::str::from_utf8(&out).ok()?;
        }
        _ => return None,
    }
    Some(out)
}
