//! PHPStan 2.4's templates declared by array keys (ArrayKeyTemplateHelper): in `array<K of 'a'|'b', list<K>>` the value
//! at each key is the value type with `K` standing for that key. A [`Type::Array`] whose key is a template of
//! [`ARRAY_KEY_SCOPE`] is one; foreach and the array functions see it with `K` standing for its bound.

use super::*;

/// The scope of a template that an array key declares.
pub const ARRAY_KEY_SCOPE: &str = "array key";

/// A key with more constant values than this is not told apart value by value.
const FINITE_KEYS_LIMIT: usize = 16;

impl Type {
    /// `findTemplate()`: the template this array key type declares for itself.
    pub fn declared_key_template(&self) -> Option<&Template> {
        match self {
            Type::Template(t) if t.scope == ARRAY_KEY_SCOPE => Some(t),
            _ => None,
        }
    }

    /// The type with the array-key template `name` standing for `standin`, but in an array that declares it again.
    fn with_key_template(&self, name: &str, standin: &Type) -> Type {
        match self {
            Type::Template(t) if t.scope == ARRAY_KEY_SCOPE && t.name == name => standin.clone(),
            Type::Array(key, _) if key.declared_key_template().is_some_and(|t| t.name == name) => {
                self.clone()
            }
            _ => self.traverse(&|inner| inner.with_key_template(name, standin)),
        }
    }
}

/// The value type `item` of an array whose key declares `template`, at any key.
pub(super) fn at_any_key(template: &Template, item: &Type) -> Type {
    crate::resolve::resolve_late(&item.with_key_template(&template.name, &template.bound))
}

/// `splitByKnownTemplate()`: what the template is at a key of type `offset`, one type for each of its constant values,
/// and whether that is what it is exactly.
fn standins(template: &Template, offset: &Type) -> Vec<(Type, bool)> {
    let offset = crate::resolve::to_array_key(offset);
    let known = is_super_type_of(&template.bound, &offset).yes();
    let standin = if known { &offset } else { &template.bound };
    if matches!(standin, Type::Template(_)) {
        return vec![(standin.clone(), true)];
    }
    let constants = match standin {
        Type::Union(types) | Type::Benevolent(types) => types.as_slice(),
        t => std::slice::from_ref(t),
    };
    let finite = constants.len() <= FINITE_KEYS_LIMIT
        && constants
            .iter()
            .all(|t| matches!(t, Type::ConstInt(_) | Type::ConstString(_)));
    if finite {
        return constants.iter().map(|t| (t.clone(), true)).collect();
    }
    vec![(standin.clone(), false)]
}

/// `getValueType()`: the value type at a key of type `offset`.
pub(crate) fn value_at(template: &Template, item: &Type, offset: &Type) -> Type {
    let values = standins(template, offset)
        .into_iter()
        .map(|(standin, _)| item.with_key_template(&template.name, &standin))
        .collect();
    crate::resolve::resolve_late(&union(values))
}

/// The value types that a value written at a key of type `offset` must all be: at a key that doesn't tell what the
/// template is, one that holds whatever it is.
fn written_at(template: &Template, item: &Type, offset: &Type) -> Vec<Type> {
    let opaque = Type::Template(Box::new(Template {
        argument: true,
        scope: "array key argument".to_string(),
        ..template.clone()
    }));
    standins(template, offset)
        .into_iter()
        .map(|(standin, exact)| {
            let standin = if exact { &standin } else { &opaque };
            crate::resolve::resolve_late(&item.with_key_template(&template.name, standin))
        })
        .collect()
}

/// Each entry of the array `b` against an array whose key declares `template`: the key against its bound, and the value
/// against the value type at that key. `None` when `b` is no array.
pub(super) fn entries(template: &Template, item: &Type, b: &Type) -> Option<Vec<(Type, Type)>> {
    let entries: Vec<(Type, Type)> = match b {
        Type::ConstArray(c) => (c.keys.iter().cloned())
            .zip(c.values.iter().cloned())
            .chain(c.unsealed.clone())
            .collect(),
        Type::Array(key, value) => match key.declared_key_template() {
            Some(own) => {
                let argument = Type::Template(Box::new(Template {
                    argument: true,
                    scope: "array key argument".to_string(),
                    ..own.clone()
                }));
                let value = value.with_key_template(&own.name, &argument);
                vec![(argument, value)]
            }
            None => vec![((**key).clone(), (**value).clone())],
        },
        _ => return None,
    };
    Some(
        entries
            .into_iter()
            .flat_map(|(key, value)| {
                let values = written_at(template, item, &key)
                    .into_iter()
                    .map(move |expected| (expected, value.clone()));
                std::iter::once((template.bound.clone(), key)).chain(values)
            })
            .collect(),
    )
}
