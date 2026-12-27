//! Larastan 3.14's RelationExistenceRule and RelationExistenceHelper: the relation names a query, loading or
//! aggregate method gets must be relations of its model, dotted paths followed through each related model.

use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::expander::{TypeExpansionOptions, expand_union};
use mago_codex::ttype::union::TUnion;
use mago_span::HasSpan;
use mago_syntax::cst::*;

use super::super::{Checker, members};
use super::{MODEL, is_a, is_object_of};

const QUERY_BUILDER: &[u8] = b"illuminate\\database\\query\\builder";
const ELOQUENT_BUILDER: &[u8] = b"illuminate\\database\\eloquent\\builder";
const ELOQUENT_COLLECTION: &[u8] = b"illuminate\\database\\eloquent\\collection";
const RELATION: &[u8] = b"illuminate\\database\\eloquent\\relations\\relation";

const METHODS: &[&str] = &[
    "has",
    "orhas",
    "doesnthave",
    "ordoesnthave",
    "wherehas",
    "withwherehas",
    "orwherehas",
    "wheredoesnthave",
    "orwheredoesnthave",
    "whererelation",
    "orwhererelation",
    "withwhererelation",
    "wheredoesnthaverelation",
    "orwheredoesnthaverelation",
    "hasmorph",
    "orhasmorph",
    "doesnthavemorph",
    "ordoesnthavemorph",
    "wherehasmorph",
    "orwherehasmorph",
    "wheredoesnthavemorph",
    "orwheredoesnthavemorph",
    "wheremorphrelation",
    "orwheremorphrelation",
    "wheremorphdoesnthaverelation",
    "orwheremorphdoesnthaverelation",
    "with",
    "withonly",
    "load",
    "loadmissing",
];

/// The checked method's lowercase name and whether it is an aggregate (`withCount()`, `loadSum()`, …), which names
/// a relation of the model itself rather than a dotted path.
fn checked(method: &ClassLikeMemberSelector) -> Option<(String, bool)> {
    let ClassLikeMemberSelector::Identifier(m) = method else {
        return None;
    };
    let name = String::from_utf8_lossy(m.value).to_ascii_lowercase();
    let aggregate = ["with", "load"].iter().any(|prefix| {
        name.strip_prefix(prefix).is_some_and(|rest| {
            ["aggregate", "count", "max", "min", "sum", "avg", "exists"].contains(&rest)
        })
    });
    (aggregate || METHODS.contains(&name.as_str())).then_some((name, aggregate))
}

/// Whether the rule checks a call to `method`, whose arguments' types it then reads.
pub(super) fn checks(method: &ClassLikeMemberSelector) -> bool {
    checked(method).is_some()
}

enum CalledOn {
    Class(String),
    Type(TUnion),
}

pub(super) fn method_call<'arena>(c: &mut Checker<'_, 'arena>, call: &MethodCall<'arena>) {
    if let (Some(method), Some(on)) = (checked(&call.method), c.type_of(call.object).cloned()) {
        check(c, call, method, &call.argument_list, CalledOn::Type(on));
    }
}

pub(super) fn null_safe_method_call<'arena>(
    c: &mut Checker<'_, 'arena>,
    call: &NullSafeMethodCall<'arena>,
) {
    let Some(method) = checked(&call.method) else {
        return;
    };
    let Some(on) = c.type_of(call.object) else {
        return;
    };
    let on: Vec<TAtomic> = (on.types.iter())
        .filter(|a| !matches!(a, TAtomic::Null))
        .cloned()
        .collect();
    if !on.is_empty() {
        check(
            c,
            call,
            method,
            &call.argument_list,
            CalledOn::Type(TUnion::from_vec(on)),
        );
    }
}

pub(super) fn static_method_call<'arena>(
    c: &mut Checker<'_, 'arena>,
    call: &StaticMethodCall<'arena>,
) {
    let Some(method) = checked(&call.method) else {
        return;
    };
    let on = match call.class {
        Expression::Identifier(id) => Some(CalledOn::Class(c.resolved_span(id.span()))),
        e => c.type_of(e).cloned().map(CalledOn::Type),
    };
    if let Some(on) = on {
        check(c, call, method, &call.argument_list, on);
    }
}

/// `(new ObjectType(Closure::class))->isSuperTypeOf($type)->yes()`.
fn is_closure(ty: &TUnion) -> bool {
    !ty.types.is_empty()
        && ty.types.iter().all(|a| match a {
            TAtomic::Callable(TCallable::Signature(s)) => s.is_closure(),
            TAtomic::Object(TObject::Named(n)) => {
                n.name.as_bytes().eq_ignore_ascii_case(b"Closure")
            }
            _ => false,
        })
}

fn named(arg: &Argument, names: &[&str]) -> bool {
    matches!(arg, Argument::Named(n) if names.iter().any(|name| n.name.value == name.as_bytes()))
}

fn check<'arena>(
    c: &mut Checker<'_, 'arena>,
    at: &impl HasSpan,
    (method, aggregate): (String, bool),
    arguments: &ArgumentList<'arena>,
    on: CalledOn,
) {
    let all: Vec<&Argument> = arguments.arguments.iter().collect();
    if all.first().is_none_or(|a| a.is_unpacked()) {
        return;
    }
    // Laravel does not parse a column selection such as `posts:id` when the name is paired with a callback.
    let mut constrained = false;
    if method == "with" || method == "withwherehas" {
        for (position, arg) in all.iter().enumerate() {
            let callback = match arg {
                Argument::Positional(_) => position == 1,
                Argument::Named(_) => named(arg, &["callback"]),
            };
            if callback {
                constrained = c.type_of(arg.value()).is_some_and(is_closure);
            }
        }
    }
    let args: Vec<&Argument> = match all
        .iter()
        .position(|a| named(a, &["relation", "relations"]))
    {
        Some(i) => vec![all[i]],
        None => all,
    };
    let mut on = on;
    let mut collection = false;
    if let CalledOn::Type(ty) = &on
        && is_object_of(c, ty, ELOQUENT_COLLECTION)
    {
        if !method.starts_with("load") {
            return;
        }
        collection = true;
        let [TAtomic::Object(TObject::Named(n))] = ty.types.as_ref() else {
            return;
        };
        let Some(model) = n.type_parameters.as_deref().and_then(|p| p.get(1)) else {
            return;
        };
        on = CalledOn::Type(model.clone());
    }
    let is_model = match &on {
        CalledOn::Class(name) => is_a(c, name.as_bytes(), MODEL),
        CalledOn::Type(ty) => is_object_of(c, ty, MODEL),
    };
    let variadic = ["with", "load", "loadmissing", "withcount"].contains(&method.as_str())
        || (method == "loadcount" && !collection && is_model);
    let args = if variadic && c.type_of(args[0].value()).is_some_and(TUnion::is_string) {
        args
    } else {
        vec![args[0]]
    };
    let mut messages = Vec::new();
    for arg in args {
        if arg.is_unpacked() {
            continue;
        }
        let names = c
            .type_of(arg.value())
            .map(|ty| relation_names(ty, constrained, ""))
            .unwrap_or_default();
        messages.extend(missing_relations(c, &on, names, aggregate));
    }
    for message in messages {
        c.report(at, "larastan.relationExistence", message, None);
    }
}

/// Larastan 3.14's ModelRelationDefaultsRule: a concrete model's `$with` and `$withCount` defaults name its
/// relations. An error is reported on the default when the model declares it, and on the class when the default comes
/// from a parent or a trait, as the concrete child may supply the relation.
pub(super) fn model_defaults<'arena>(c: &mut Checker<'_, 'arena>, class: &Class<'arena>) {
    let Some(k) = c.larastan.and(c.class_scope()) else {
        return;
    };
    // An abstract model is left out by `model()` below, as by findModelReflectionFromType().
    if !is_a(c, k.name.as_bytes(), MODEL) {
        return;
    }
    let model = k.name.as_str_lossy().into_owned();
    for (property, aggregate) in [(&b"$with"[..], false), (&b"$withCount"[..], true)] {
        let Some(declaring) = c
            .codebase
            .get_declaring_property_class(k.name.as_bytes(), property)
        else {
            continue;
        };
        let Some(default) = c
            .codebase
            .get_declaring_property(k.name.as_bytes(), property)
            .and_then(|p| p.default_type_metadata.as_ref())
        else {
            continue;
        };
        // InitializerExprTypeResolver reads a constant such as `self::RELATIONS` in the declaring class.
        let mut default = default.type_union.clone();
        let options = TypeExpansionOptions {
            self_class: Some(declaring),
            ..Default::default()
        };
        expand_union(c.codebase, &mut default, &options);
        let names = relation_names(&default, false, "");
        let messages = missing_relations(c, &CalledOn::Class(model.clone()), names, aggregate);
        let span = own_default(class, property).unwrap_or_else(|| class.span());
        for message in messages {
            c.report(span, "larastan.relationExistence", message, None);
        }
    }
}

/// The default value of `property` when the class itself declares it.
fn own_default(class: &Class, property: &[u8]) -> Option<mago_span::Span> {
    class.members.iter().find_map(|member| {
        let ClassLikeMember::Property(p) = member else {
            return None;
        };
        let items: Vec<&PropertyItem> = match p {
            Property::Plain(p) => p.items.iter().collect(),
            Property::Hooked(h) => vec![&h.item],
        };
        items.into_iter().find_map(|item| match item {
            PropertyItem::Concrete(item) if item.variable.name == property => {
                Some(item.value.span())
            }
            _ => None,
        })
    })
}

/// RelationExistenceHelper::check(): one error per model and relation, each path followed until a relation is
/// missing or the type has no model.
fn missing_relations(
    c: &Checker,
    on: &CalledOn,
    names: Vec<String>,
    aggregate: bool,
) -> Vec<String> {
    let mut seen = Vec::new();
    let mut errors: Vec<(String, String)> = Vec::new();
    for name in names {
        if seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        let mut name = name.as_str();
        if aggregate {
            let alias: Vec<&str> = name.split(' ').collect();
            if let [relation, as_, _] = alias.as_slice()
                && as_.eq_ignore_ascii_case("as")
            {
                name = *relation;
            }
        }
        // Aggregates call the relation method directly; they do not traverse dotted paths.
        let path: Vec<&str> = if aggregate {
            vec![name]
        } else {
            name.split('.').collect()
        };
        let mut called_on = None;
        for relation in path {
            let Some(k) = model(c, called_on.as_ref().unwrap_or(on)) else {
                break;
            };
            let Some(next) = relation_type(c, k, relation) else {
                let key = format!("{}::{relation}", k.name.as_str_lossy());
                if !errors.iter().any(|(seen_key, _)| *seen_key == key) {
                    let message = format!(
                        "Relation '{relation}' is not found in {} model.",
                        k.original_name.as_str_lossy()
                    );
                    errors.push((key, message));
                }
                break;
            };
            called_on = Some(CalledOn::Type(next));
        }
    }
    errors.into_iter().map(|(_, message)| message).collect()
}

/// `$type->getConstantStrings()`: every member a literal string, or none.
fn constant_strings(ty: &TUnion) -> Vec<String> {
    ty.types
        .iter()
        .map(|a| {
            a.get_literal_string_value()
                .map(|v| String::from_utf8_lossy(v).into_owned())
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// `$type->getConstantArrays()`: every member a constant array, or none.
fn constant_arrays(ty: &TUnion) -> Vec<&TArray> {
    ty.types
        .iter()
        .map(|t| match t {
            TAtomic::Array(a @ TArray::Keyed(k)) if k.parameters.is_none() => Some(a),
            TAtomic::Array(a @ TArray::List(l)) if l.element_type.is_never() => Some(a),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// `$type->isArray()`: `Some(true)` for yes, `Some(false)` for no, `None` for maybe.
fn is_array(ty: &TUnion) -> Option<bool> {
    let arrays = ty
        .types
        .iter()
        .filter(|a| matches!(a, TAtomic::Array(_)))
        .count();
    let not = ty
        .types
        .iter()
        .filter(|a| {
            matches!(
                a,
                TAtomic::Scalar(_)
                    | TAtomic::Callable(_)
                    | TAtomic::Object(_)
                    | TAtomic::Resource(_)
                    | TAtomic::Null
                    | TAtomic::Void
                    | TAtomic::Never
            )
        })
        .count();
    match (arrays, not) {
        (a, 0) if a == ty.types.len() && a > 0 => Some(true),
        (0, n) if n == ty.types.len() => Some(false),
        _ => None,
    }
}

fn before_columns(name: &str) -> &str {
    name.split(':').next().unwrap_or_default()
}

/// RelationExistenceHelper::relationNames(): Laravel parses column selections such as `posts:id` only for names
/// without a callback, so a name paired with a callback (or `$constrained`, a name sent with one) stays whole.
fn relation_names(ty: &TUnion, constrained: bool, prefix: &str) -> Vec<String> {
    let mut names: Vec<String> = constant_strings(ty)
        .into_iter()
        .map(|name| {
            let name = if constrained {
                name.as_str()
            } else {
                before_columns(&name)
            };
            format!("{prefix}{name}")
        })
        .collect();
    for array in constant_arrays(ty) {
        let entries: Vec<(Option<String>, &TUnion)> = match array {
            TArray::Keyed(k) => (k.known_items.iter().flat_map(|m| m.iter()))
                .map(|(key, (_, value))| {
                    let key = match key {
                        ArrayKey::String(s) => Some(s.as_str_lossy().into_owned()),
                        _ => None,
                    };
                    (key, value)
                })
                .collect(),
            TArray::List(l) => (l.known_elements.iter().flat_map(|m| m.values()))
                .map(|(_, value)| (None, value))
                .collect(),
        };
        for (key, value) in entries {
            match key {
                Some(key) => {
                    let name = format!("{prefix}{key}");
                    let array = is_array(value);
                    names.push(if array == Some(false) {
                        name.clone()
                    } else {
                        before_columns(&name).to_string()
                    });
                    if array == Some(true) {
                        let nested = format!("{}.", before_columns(&name));
                        names.extend(relation_names(value, false, &nested));
                    }
                }
                None => names.extend(
                    constant_strings(value)
                        .iter()
                        .map(|name| format!("{prefix}{}", before_columns(name))),
                ),
            }
        }
    }
    names
}

fn relation_type(c: &Checker, k: &ClassLikeMetadata, name: &str) -> Option<TUnion> {
    let f = match members::method(c, k, name.as_bytes())? {
        members::Method::User { f, .. } => Some(f),
        members::Method::Builtin { .. } => None,
    };
    let ty = &f?.return_type_metadata.as_ref()?.type_union;
    is_object_of(c, ty, RELATION).then(|| ty.clone())
}

/// ModelRuleHelper::findModelReflectionFromType().
fn model<'a>(c: &Checker<'a, '_>, on: &CalledOn) -> Option<&'a ClassLikeMetadata> {
    let model = match on {
        CalledOn::Class(name) => {
            if !is_a(c, name.as_bytes(), MODEL) {
                return None;
            }
            name.clone()
        }
        CalledOn::Type(ty) => {
            if ![QUERY_BUILDER, ELOQUENT_BUILDER, RELATION, MODEL]
                .iter()
                .any(|class| is_object_of(c, ty, class))
            {
                return None;
            }
            let [TAtomic::Object(TObject::Named(n))] = ty.types.as_ref() else {
                return None;
            };
            match n.type_parameters.as_deref() {
                Some([first, ..]) => {
                    let names: Vec<_> = first
                        .types
                        .iter()
                        .flat_map(TAtomic::get_all_object_names)
                        .map(|n| n.as_str_lossy().into_owned())
                        .collect();
                    match names.as_slice() {
                        [one] => one.clone(),
                        _ => return None,
                    }
                }
                // Larastan skips a model type with more than one object class, such as `Model&Interface`.
                _ if n.intersection_types.is_none() && is_a(c, n.name.as_bytes(), MODEL) => {
                    n.name.as_str_lossy().into_owned()
                }
                _ => return None,
            }
        }
    };
    if model.eq_ignore_ascii_case("Illuminate\\Database\\Eloquent\\Model") {
        return None;
    }
    c.codebase
        .get_class_like(model.as_bytes())
        .filter(|k| !k.flags.is_abstract())
}
