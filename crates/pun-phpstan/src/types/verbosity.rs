use std::cell::Cell;

use super::{Accessory, Level, Tri, Type, symbols};

#[derive(Default)]
struct Flags {
    more: Cell<bool>,
    very: Cell<bool>,
}

impl Flags {
    fn visit(&self, t: &Type) {
        if self.very.get() {
            return;
        }
        let children = || {
            t.traverse(&|i| {
                self.visit(i);
                i.clone()
            });
        };
        if t.is_callable().yes() {
            self.more.set(true);
            // a closure expression is described precisely, `static-` and all
            if let Type::Closure(signature) = t
                && !signature.is_static.maybe()
            {
                self.very.set(true);
                return;
            }
            children();
            return;
        }
        if t.is_constant_array().yes() {
            self.more.set(true);
            children();
            return;
        }
        if t.is_constant_value().yes() && t.is_null().no() {
            self.more.set(true);
            if !t.is_array().no() {
                children();
            }
            return;
        }
        match t {
            Type::Accessory(Accessory::LowercaseString | Accessory::UppercaseString) => {
                self.more.set(true);
                self.very.set(true);
            }
            Type::Accessory(Accessory::ModelProperty(_) | Accessory::ViewString) => children(),
            Type::Accessory(_) | Type::IntRange(..) => self.more.set(true),
            _ => children(),
        }
    }
}

fn invariant_template(t: &Type) -> bool {
    fn go(t: &Type, found: &Cell<bool>) {
        if found.get() {
            return;
        }
        if let Type::Object(class, args, _) | Type::Static(class, args) = t
            && !args.is_empty()
            && symbols::lookup(class).is_some_and(|c| !c.templates.is_empty())
        {
            found.set(true);
            return;
        }
        t.traverse(&|i| {
            go(i, found);
            i.clone()
        });
    }
    let found = Cell::new(false);
    go(t, &found);
    found.get()
}

/// StrictComparisonOfDifferentTypesRule's verbosity: `value`, or `precise` when a constant scalar that may be a string
/// meets a non-constant that may be one and their lowercase or uppercase answers differ, as the value level leaves out
/// the casing accessories that tell them apart (`lowercase-string` against `'AB'`).
pub fn strict_comparison_level(left: &Type, right: &Type) -> Level {
    let constant_against_string = |constant: &Type, other: &Type| {
        constant.is_constant_scalar()
            && !constant.is_string().no()
            && !other.is_constant_scalar()
            && !other.is_string().no()
    };
    let casing_differs =
        Tri::extreme_identity([left.is_lowercase_string(), right.is_lowercase_string()]).maybe()
            || Tri::extreme_identity([left.is_uppercase_string(), right.is_uppercase_string()])
                .maybe();
    if (constant_against_string(left, right) || constant_against_string(right, left))
        && casing_differs
    {
        Level::Precise
    } else {
        Level::Value
    }
}

pub fn recommended_level(accepting: &Type, accepted: Option<&Type>) -> Level {
    let f = Flags::default();
    f.visit(accepting);
    if f.very.get() {
        return Level::Precise;
    }
    let verbosity = f.more.get().then_some(Level::Value);
    let Some(accepted) = accepted else {
        return verbosity.unwrap_or(Level::TypeOnly);
    };
    if !invariant_template(accepting) {
        return verbosity.unwrap_or(Level::TypeOnly);
    }
    let f = Flags::default();
    f.visit(accepted);
    if f.very.get() {
        return Level::Precise;
    }
    if f.more.get() {
        Level::Value
    } else {
        verbosity.unwrap_or(Level::TypeOnly)
    }
}
