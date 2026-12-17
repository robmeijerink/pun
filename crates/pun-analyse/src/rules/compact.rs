use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::{KnownItems, TKeyedArray};
use mago_codex::ttype::union::TUnion;

static META: ProviderMeta =
    ProviderMeta::new("pun-compact", "pun", "PHPStan's compact() return type");

/// `CompactFunctionReturnTypeExtension`: with only constant names, `compact()` returns the shape of those variables,
/// a possibly undefined one as an optional offset and an undefined one left out.
pub(super) struct Compact;

impl Provider for Compact {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for Compact {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"compact")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        if invocation.has_no_arguments() {
            return None;
        }
        let mut items = KnownItems::default();
        for argument in invocation.arguments() {
            let mut names = Vec::new();
            constant_strings(context.get_expression_type(argument.value()?)?, &mut names)?;
            for name in names {
                let Some(ty) = context.get_variable_type(&[b"$", name.as_slice()].concat()) else {
                    continue;
                };
                let optional = ty.possibly_undefined() || ty.possibly_undefined_from_try();
                let mut value = (**ty).clone();
                value.set_possibly_undefined(false, Some(false));
                let key = ArrayKey::String(mago_word::word(&name));
                match items.get_mut(&key) {
                    Some(existing) if !optional => *existing = (false, value),
                    Some(_) => {}
                    None => {
                        items.insert(key, (optional, value));
                    }
                }
            }
        }
        let mut array = TKeyedArray::new();
        array.non_empty = items.values().any(|(optional, _)| !optional);
        array.known_items = (!items.is_empty()).then(|| items.into());
        Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(array))))
    }
}

/// `findConstantStrings()`: a constant string, or a sealed constant array of them, nested at any depth.
fn constant_strings(ty: &TUnion, names: &mut Vec<Vec<u8>>) -> Option<()> {
    if let Some(name) = ty.get_single_literal_string_value() {
        names.push(name.to_vec());
        return Some(());
    }
    match ty.types.as_ref() {
        [TAtomic::Array(TArray::Keyed(array))] if array.parameters.is_none() => {
            for (_, value) in array.known_items.iter().flat_map(|items| items.values()) {
                constant_strings(value, names)?;
            }
        }
        [TAtomic::Array(TArray::List(list))] if list.element_type.is_never() => {
            for (_, value) in list.known_elements.iter().flat_map(|items| items.values()) {
                constant_strings(value, names)?;
            }
        }
        _ => return None,
    }
    Some(())
}
