use std::sync::Arc;

use mago_word::Word;
use mago_word::concat_word;
use mago_word::join_words;

use crate::metadata::CodebaseMetadata;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::iterable::TIterable;
use crate::ttype::atomic::object::TObject;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator::is_contained_by;
use crate::ttype::get_array_parameters;
use crate::ttype::get_arraykey;
use crate::ttype::get_iterable_parameters;
use crate::ttype::get_mixed;
use crate::ttype::union::TUnion;

/// A PHPDoc union with `X[]` members whose other members may take the iterable value type of the `X[]` members, as
/// PHPStan's `TypeNodeResolver::resolveUnionTypeNode()` reads it: `\Generator|Order[]` is `Generator&iterable<Order>`.
/// Whether a member is iterable, and of what, needs the codebase, so expansion resolves it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TIterableUnion {
    members: Vec<TUnion>,
    value_type: Arc<TUnion>,
}

impl TIterableUnion {
    #[must_use]
    pub fn new(members: Vec<TUnion>, value_type: TUnion) -> Self {
        Self { members, value_type: Arc::new(value_type) }
    }

    /// The members that are not `X[]`, in source order.
    #[inline]
    #[must_use]
    pub fn get_members(&self) -> &[TUnion] {
        &self.members
    }

    #[inline]
    pub fn get_members_mut(&mut self) -> &mut [TUnion] {
        &mut self.members
    }

    /// The union of every `X` of the `X[]` members.
    #[inline]
    #[must_use]
    pub fn get_value_type(&self) -> &TUnion {
        &self.value_type
    }

    #[inline]
    pub fn get_value_type_mut(&mut self) -> &mut TUnion {
        Arc::make_mut(&mut self.value_type)
    }

    /// `resolveUnionTypeNode()`: a member that is iterable, of a value type that contains every `X`, takes `X` as its
    /// value type (a plain object becomes `Object&iterable<X>`, an array `array<X>`, an iterable `iterable<X>`);
    /// when no member does, the union keeps `array<X>`. The members must be expanded.
    #[must_use]
    pub fn resolve(&self, codebase: &CodebaseMetadata) -> Vec<TAtomic> {
        let value_type = &self.value_type;
        let contains_value = |container: &TUnion| {
            is_contained_by(codebase, value_type, container, false, false, false, &mut ComparisonResult::new())
        };

        let mut add_array = true;
        let mut atomics = Vec::new();
        for member in &self.members {
            let replaced = match member.types.as_ref() {
                [atomic @ TAtomic::Object(TObject::Named(named))]
                    if named
                        .get_type_parameters()
                        .is_none_or(|parameters| parameters.iter().all(TUnion::from_template_default))
                        && !named.has_intersection_types()
                        && !named.is_this
                        && !named.is_static =>
                {
                    get_iterable_parameters(atomic, codebase).filter(|(_, value)| contains_value(value)).map(|_| {
                        let mut named = named.clone();
                        named.add_intersection_type(TAtomic::Iterable(TIterable::new(
                            Arc::new(get_mixed()),
                            Arc::clone(value_type),
                        )));
                        TAtomic::Object(TObject::Named(named))
                    })
                }
                [TAtomic::Array(array)]
                    if !array.is_list() && !array.is_non_empty() && !array.has_intersection_types() =>
                {
                    contains_value(&get_array_parameters(array, codebase).1).then(|| {
                        TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                            Arc::new(get_arraykey()),
                            Arc::clone(value_type),
                        )))
                    })
                }
                [TAtomic::Iterable(iterable)] if !iterable.has_intersection_types() => {
                    contains_value(iterable.get_value_type())
                        .then(|| TAtomic::Iterable(TIterable::new(Arc::new(get_mixed()), Arc::clone(value_type))))
                }
                _ => None,
            };

            match replaced {
                Some(atomic) => {
                    add_array = false;
                    atomics.push(atomic);
                }
                None => atomics.extend(member.types.iter().cloned()),
            }
        }

        if add_array {
            atomics.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                Arc::new(get_arraykey()),
                Arc::clone(value_type),
            ))));
        }

        atomics
    }
}

impl TType for TIterableUnion {
    fn append_child_nodes<'types>(&'types self, children: &mut Vec<TypeRef<'types>>) {
        children.extend(self.members.iter().map(TypeRef::Union));
        children.push(TypeRef::Union(&self.value_type));
    }

    fn needs_population(&self) -> bool {
        self.members.iter().any(TType::needs_population) || self.value_type.needs_population()
    }

    fn is_expandable(&self) -> bool {
        true
    }

    fn is_complex(&self) -> bool {
        true
    }

    fn get_id(&self) -> Word {
        let mut parts: Vec<Word> = self.members.iter().map(TType::get_id).collect();
        parts.push(concat_word!("(", self.value_type.get_id(), ")[]"));
        join_words(&parts, b"|")
    }
}
