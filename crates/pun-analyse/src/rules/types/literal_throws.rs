//! PHPStan 2.3.5's throw-type extensions that decide from an argument's constant value: `intdiv()`,
//! `array_combine()`, the Reflection constructors, `new SimpleXMLElement()` and `DOMDocument::createElement()`.

use mago_syntax::cst::*;
use pun_phpstan::types::{Cast, StrictMixed, Type, cast_is_error, is_super_type_of, union};
use pun_tokens::php_compat::intval;

use super::super::assign::normalized_arg;
use super::super::property_access::has_instance_property;
use super::super::{Checker, declared, reflection};
use super::flow::unparen;
use super::throw_points::flatten;

/// What a call throws for its arguments.
pub(super) enum Thrown {
    Nothing,
    /// The function's own throw type.
    Declared,
    Class(&'static str),
    /// An argument has no known type.
    Unknown,
}

pub(super) fn thrown(c: &Checker, key: &str, args: Option<&ArgumentList>) -> Option<Thrown> {
    let names: [&[u8]; 2] = match key {
        "intdiv" => [b"num1", b"num2"],
        "array_combine" => [b"keys", b"values"],
        "reflectionclass::__construct" => [b"objectOrClass", b""],
        "reflectionclassconstant::__construct" => [b"class", b"constant"],
        "reflectionfunction::__construct" => [b"function", b""],
        "reflectionmethod::__construct" => [b"objectOrMethod", b"method"],
        "reflectionproperty::__construct" => [b"class", b"property"],
        "simplexmlelement::__construct" => [b"data", b""],
        "domdocument::createelement" => [b"localName", b""],
        _ => return None,
    };
    let arg = |i: usize| normalized_arg(args?, i, names[i]);
    let Some(first) = arg(0) else {
        return Some(Thrown::Declared);
    };
    let second = arg(1);
    if second.is_none() && !names[1].is_empty() {
        return Some(Thrown::Declared);
    }
    let Some(first_type) = c.phpstan_type(first) else {
        return Some(Thrown::Unknown);
    };
    let second_type = match second.filter(|_| !names[1].is_empty()) {
        Some(e) => match c.phpstan_type(e) {
            Some(t) => t,
            None => return Some(Thrown::Unknown),
        },
        None => Type::Null,
    };
    Some(declared::with_classes(c, || {
        let safe = match key {
            "intdiv" => return intdiv(&first_type, &second_type),
            "array_combine" => {
                same_variable(first, second) || !may_differ_in_size(&first_type, &second_type)
            }
            "reflectionclass::__construct" => is_super_type_of(
                &Type::Union(vec![Type::ClassString(None), Type::ObjectWithoutClass]),
                &first_type,
            )
            .yes(),
            "reflectionclassconstant::__construct" => {
                members_exist(&first_type, &second_type, |class, name| {
                    reflection::known(c, class).is_some_and(|k| k.constant(c, name).is_some())
                })
            }
            "reflectionproperty::__construct" => {
                members_exist(&first_type, &second_type, |class, name| {
                    (c.class_like(class).found())
                        .is_some_and(|k| has_instance_property(c, k, format!("${name}").as_bytes()))
                })
            }
            "reflectionfunction::__construct" => functions_exist(c, &first_type),
            "reflectionmethod::__construct" => methods_exist(c, &first_type, &second_type),
            "simplexmlelement::__construct" => {
                only_strings(&first_type).is_some_and(|all| all.iter().all(|s| well_formed(s)))
            }
            _ => only_strings(&first_type).is_some_and(|all| all.iter().all(|s| is_name(s))),
        };
        if safe {
            Thrown::Nothing
        } else {
            Thrown::Declared
        }
    }))
}

/// The constant strings `t` is made of, or `None` when it can be anything else.
fn only_strings(t: &Type) -> Option<Vec<String>> {
    flatten(t)
        .iter()
        .map(|t| match t.constant_strings().as_slice() {
            [s] => String::from_utf8(s.clone()).ok(),
            _ => None,
        })
        .collect()
}

fn members_exist(class: &Type, member: &Type, exists: impl Fn(&str, &str) -> bool) -> bool {
    let (Some(classes), Some(members)) = (only_strings(class), only_strings(member)) else {
        return false;
    };
    (classes.iter()).all(|k| members.iter().all(|m| exists(k, m)))
}

fn functions_exist(c: &Checker, t: &Type) -> bool {
    only_strings(t).is_some_and(|names| {
        names.iter().all(|name| {
            // `new Name($string)` isn't fully qualified, so the namespace the call is in comes first. PHPStan stops at
            // an empty name and takes the call as one that doesn't throw.
            let namespaced = (c.namespaces.last().cloned().flatten())
                .and_then(|ns| c.function(format!("{ns}\\{name}").as_bytes()));
            name.is_empty()
                || namespaced.is_some()
                || c.function(name.trim_start_matches('\\').as_bytes())
                    .is_some()
        })
    })
}

fn methods_exist(c: &Checker, class: &Type, method: &Type) -> bool {
    let Some(methods) = only_strings(method) else {
        return false;
    };
    flatten(class).iter().all(|t| {
        let classes = match t {
            Type::ClassString(Some(object)) => object.object_class_names(),
            Type::ConstString(s) => vec![String::from_utf8_lossy(s).into_owned()],
            _ => return false,
        };
        classes.iter().all(|k| {
            let object = Type::Object(k.clone(), vec![], false);
            reflection::known(c, k).is_some()
                && (methods.iter()).all(|m| c.has_method(&object, m.as_bytes()).yes())
        })
    })
}

fn intdiv(value: &Type, divisor: &Type) -> Thrown {
    let divisor = to_integer(divisor);
    let may_be = |t: &Type, n: i64| !is_super_type_of(t, &Type::ConstInt(n)).no();
    if may_be(&divisor, -1) && may_be(&to_integer(value), i64::MIN) {
        Thrown::Class("ArithmeticError")
    } else if may_be(&divisor, 0) {
        Thrown::Class("DivisionByZeroError")
    } else {
        Thrown::Nothing
    }
}

/// `Type::toInteger()`.
fn to_integer(t: &Type) -> Type {
    match t {
        Type::Union(ts) | Type::Benevolent(ts) => union(ts.iter().map(to_integer).collect()),
        Type::ConstBool(b) => Type::ConstInt(i64::from(*b)),
        Type::Bool => Type::Union(vec![Type::ConstInt(0), Type::ConstInt(1)]),
        Type::Null => Type::ConstInt(0),
        #[expect(clippy::cast_possible_truncation, reason = "PHP's (int) truncates")]
        Type::ConstFloat(f) => Type::ConstInt(*f as i64),
        Type::ConstString(s) => Type::ConstInt(intval(&String::from_utf8_lossy(s))),
        t if t.is_integer().yes() => t.clone(),
        _ => Type::Int,
    }
}

fn same_variable(first: &Expression, second: Option<&Expression>) -> bool {
    match (unparen(first), second.map(unparen)) {
        (
            Expression::Variable(Variable::Direct(a)),
            Some(Expression::Variable(Variable::Direct(b))),
        ) => a.name == b.name,
        _ => false,
    }
}

/// `ArrayCombineHelper::getReturnAndThrowType()`: whether the arrays may hold different numbers of elements.
fn may_differ_in_size(keys: &Type, values: &Type) -> bool {
    let (key_shapes, value_shapes) = (keys.constant_arrays(), values.constant_arrays());
    if !key_shapes.is_empty() && key_shapes.len() == value_shapes.len() {
        let mut combined = false;
        for (k, v) in key_shapes.iter().zip(&value_shapes) {
            if k.values.len() != v.values.len() {
                return true;
            }
            match constant_keys(&k.values) {
                None => {}
                Some(n) if n > v.values.len() => {
                    combined = false;
                    break;
                }
                Some(_) => combined = true,
            }
        }
        if combined {
            return false;
        }
    }
    if keys.is_array().yes() {
        let item = keys.iterable_value_type();
        return !(item.is_integer().no() && not_castable(&item));
    }
    true
}

fn not_castable(t: &Type) -> bool {
    cast_is_error(t, Cast::String, StrictMixed::default())
}

/// `sanitizeConstantArrayKeyTypes()`: how many constant keys the types make, or `None` when one isn't constant.
fn constant_keys(types: &[Type]) -> Option<usize> {
    let mut count = 0;
    for t in types {
        let mut keys: Vec<Type> = Vec::new();
        for t in flatten(t) {
            let key = match t {
                Type::ConstInt(_) | Type::ConstString(_) | Type::ConstFloat(_) => vec![t],
                Type::ConstBool(true) => vec![Type::ConstString(b"1".to_vec())],
                Type::ConstBool(false) | Type::Null => vec![Type::ConstString(Vec::new())],
                Type::Bool => vec![
                    Type::ConstString(b"1".to_vec()),
                    Type::ConstString(Vec::new()),
                ],
                _ => return None,
            };
            for k in key {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
        }
        count += keys.len();
    }
    Some(count)
}

fn name_start(c: char) -> bool {
    matches!(c, ':' | '_' | 'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}'
        | '\u{F8}'..='\u{2FF}' | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

fn name_char(c: char) -> bool {
    name_start(c)
        || matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

/// XML 1.0's `Name`, which `DOMDocument::createElement()` requires.
fn is_name(s: &str) -> bool {
    s.starts_with(name_start) && s.chars().all(name_char)
}

/// Whether `s` is an XML document libxml surely parses: elements, attributes, text, comments and CDATA. A document
/// with anything else (a doctype, a processing instruction) counts as one that may not parse.
fn well_formed(s: &str) -> bool {
    Xml(s).document().is_some()
}

struct Xml<'s>(&'s str);

impl<'s> Xml<'s> {
    fn document(&mut self) -> Option<()> {
        let xml = |c: char| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{FFFD}' | '\u{10000}'..);
        if !self.0.chars().all(xml) {
            return None;
        }
        if self.eat("<?xml version=\"1.0\"") {
            if self.eat(" encoding=\"") && !self.eat("UTF-8\"") && !self.eat("utf-8\"") {
                return None;
            }
            if !self.eat("?>") {
                return None;
            }
        }
        self.misc()?;
        // the root is an element: text and CDATA can't stand outside it
        if !(self.0.strip_prefix('<')).is_some_and(|r| r.starts_with(name_start)) {
            return None;
        }
        let mut open: Vec<&'s str> = Vec::new();
        loop {
            if self.eat("</") {
                let name = self.name()?;
                self.space();
                if open.pop()? != name || !self.eat(">") {
                    return None;
                }
            } else if self.eat("<!--") {
                self.comment()?;
            } else if self.eat("<![CDATA[") {
                self.0 = self.0.split_once("]]>")?.1;
            } else if self.eat("<") {
                let name = self.name()?;
                if self.attributes()? {
                    // libxml's xmlParserMaxDepth
                    if open.len() == 200 {
                        return None;
                    }
                    open.push(name);
                }
            } else {
                let end = self.0.find('<')?;
                let (text, rest) = self.0.split_at(end);
                if text.contains("]]>") || !references(text) {
                    return None;
                }
                self.0 = rest;
            }
            if open.is_empty() {
                break;
            }
        }
        self.misc()?;
        self.0.is_empty().then_some(())
    }

    fn eat(&mut self, prefix: &str) -> bool {
        self.0.strip_prefix(prefix).map(|r| self.0 = r).is_some()
    }

    fn space(&mut self) -> bool {
        let rest = self.0.trim_start_matches([' ', '\t', '\r', '\n']);
        let any = rest.len() < self.0.len();
        self.0 = rest;
        any
    }

    fn misc(&mut self) -> Option<()> {
        loop {
            self.space();
            if !self.eat("<!--") {
                return Some(());
            }
            self.comment()?;
        }
    }

    fn comment(&mut self) -> Option<()> {
        self.0 = self.0.split_once("--")?.1;
        self.eat(">").then_some(())
    }

    fn name(&mut self) -> Option<&'s str> {
        let end = self.0.find(|c| !name_char(c)).unwrap_or(self.0.len());
        let (name, rest) = self.0.split_at(end);
        self.0 = rest;
        is_name(name).then_some(name)
    }

    /// The rest of a start tag: whether the element has content.
    fn attributes(&mut self) -> Option<bool> {
        let mut seen: Vec<&str> = Vec::new();
        loop {
            let space = self.space();
            if self.eat("/>") {
                return Some(false);
            }
            if self.eat(">") {
                return Some(true);
            }
            let name = self.name()?;
            // a namespace prefix's declaration has rules of its own
            if !space || seen.contains(&name) || name.starts_with("xmlns:") {
                return None;
            }
            seen.push(name);
            self.space();
            if !self.eat("=") {
                return None;
            }
            self.space();
            let quote = self.0.chars().next().filter(|q| matches!(q, '"' | '\''))?;
            let (value, rest) = self.0[1..].split_once(quote)?;
            if value.contains('<') || !references(value) {
                return None;
            }
            self.0 = rest;
        }
    }
}

/// Whether each `&` in `text` starts one of XML's own entities.
fn references(text: &str) -> bool {
    text.split('&').skip(1).all(|r| {
        ["amp;", "lt;", "gt;", "quot;", "apos;"]
            .iter()
            .any(|e| r.starts_with(e))
    })
}
