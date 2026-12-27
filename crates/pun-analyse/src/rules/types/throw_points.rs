use std::collections::{BTreeMap, HashMap, HashSet};

use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::visibility::Visibility;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::*;
use mago_syntax::walker::MutWalker;
use pun_phpstan::resolve::resolve_str;
use pun_phpstan::types::{
    NeverKind, Template, TemplateMap, Type, accepts, infer_template_types, is_super_type_of,
    remove_object, resolve_template_types, union,
};
use serde_json::Value;

use super::super::members::{self, Method as Member};
use super::super::{Checker, declared, invalid_throws, var_tags};
use super::flow::unparen;
use super::literal_throws::{Thrown, thrown};

#[derive(Clone, Debug)]
pub(in super::super) struct Point {
    pub at: Span,
    pub ty: Type,
    pub explicit: bool,
    pub any: bool,
    pub throw: bool,
    pub unknown: bool,
}

pub(in super::super) fn throwable() -> Type {
    Type::Object("Throwable".into(), vec![], false)
}

impl Point {
    fn explicit(at: Span, ty: Type, any: bool) -> Point {
        Point {
            at,
            ty,
            explicit: true,
            any,
            throw: false,
            unknown: false,
        }
    }
    fn implicit(at: Span) -> Point {
        Point {
            at,
            ty: throwable(),
            explicit: false,
            any: true,
            throw: false,
            unknown: false,
        }
    }
    fn unknown(at: Span) -> Point {
        Point {
            unknown: true,
            ..Point::implicit(at)
        }
    }
}

/// Built-in throw types, from `scripts/export-throw-types.php`.
pub(crate) struct ThrowData {
    functions: HashMap<String, String>,
    methods: HashMap<String, HashMap<String, String>>,
    dynamic: HashSet<String>,
    later: HashMap<String, Vec<String>>,
    immediate: HashMap<String, Vec<String>>,
}

impl ThrowData {
    pub(crate) fn load() -> ThrowData {
        let v: Value = serde_json::from_str(include_str!("../../../data/throw-types.json"))
            .expect("throw-types.json");
        let strings = |v: &Value| -> HashMap<String, String> {
            v.as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, t)| Some((k.clone(), t.as_str()?.to_string())))
                .collect()
        };
        let lists = |v: &Value| -> HashMap<String, Vec<String>> {
            v.as_object()
                .into_iter()
                .flatten()
                .map(|(k, l)| {
                    (
                        k.clone(),
                        l.as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|s| Some(s.as_str()?.to_string()))
                            .collect(),
                    )
                })
                .collect()
        };
        ThrowData {
            functions: strings(&v["functions"]),
            methods: v["methods"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, m)| (k.clone(), strings(m)))
                .collect(),
            dynamic: v["dynamic"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| Some(s.as_str()?.to_string()))
                .collect(),
            later: lists(&v["later"]),
            immediate: lists(&v["immediate"]),
        }
    }
}

pub(in super::super) fn builtin_method_throws(
    c: &Checker,
    class: &str,
    method: &str,
) -> Option<Type> {
    c.natives
        .throws
        .methods
        .get(class)?
        .get(method)
        .map(|t| resolve_str(t, None))
}

enum Callee<'a> {
    User {
        f: &'a FunctionLikeMetadata,
        declaring: Option<&'a ClassLikeMetadata>,
        name: String,
    },
    Builtin {
        key: String,
        f: &'static pun_phpstan::symbols::Function,
        class: Option<String>,
    },
}

pub(in super::super) fn date_explicit(
    c: &Checker,
    at: Span,
    key: &str,
    args: &ArgumentList,
) -> bool {
    Points::new(c)
        .date_extension(at, key, Some(args))
        .flatten()
        .is_some_and(|p| p.explicit)
}

pub(in super::super) struct Points<'c, 'a, 'arena> {
    c: &'c Checker<'a, 'arena>,
    pub points: Vec<Point>,
    in_throw: usize,
    hooked: Option<Vec<u8>>,
    pub dead: Vec<(Span, Type)>,
    writing: HashSet<Span>,
    /// The throw points of each closure assigned so far, by Mago's name for it: a call to the variable has them, as
    /// PHPStan's ClosureType carries the throw points of its body.
    closures: HashMap<mago_word::Word, Vec<Point>>,
}

impl<'c, 'a, 'arena> Points<'c, 'a, 'arena> {
    pub(in super::super) fn new(c: &'c Checker<'a, 'arena>) -> Self {
        Points {
            c,
            points: Vec::new(),
            in_throw: 0,
            hooked: None,
            dead: Vec::new(),
            writing: HashSet::new(),
            closures: HashMap::new(),
        }
    }

    pub(in super::super) fn in_hook(mut self, property: &[u8]) -> Self {
        self.hooked = Some(property.to_vec());
        self
    }

    fn implicit_throws(&self) -> bool {
        self.c
            .exceptions
            .checks
            .contains(crate::ExceptionChecks::IMPLICIT_THROWS)
    }

    fn implicit(&mut self, at: Span) {
        if self.implicit_throws() {
            self.points.push(Point::implicit(at));
        }
    }

    fn with_classes<R>(&self, f: impl FnOnce() -> R) -> R {
        declared::with_classes(self.c, f)
    }

    fn nested(&self) -> Points<'c, 'a, 'arena> {
        Points {
            closures: self.closures.clone(),
            ..Points::new(self.c)
        }
    }

    /// The throw points of the closure Mago types `e` as, when it is one assigned earlier.
    fn assigned_closure(&self, e: &Expression) -> Option<&Vec<Point>> {
        self.closures.get(&closure_name(self.c.type_of(e)?)?)
    }

    fn type_of(&self, e: &Expression) -> Option<Type> {
        self.c.phpstan_type(e)
    }

    fn throw_type(&self, callee: &Callee) -> Result<Option<Type>, ()> {
        let ty = match callee {
            Callee::User { f, declaring, name } => {
                if f.flags.is_magic_method() {
                    let Some(class) = declaring else {
                        return Err(());
                    };
                    let magic = if f.flags.is_static() {
                        "__callStatic"
                    } else {
                        "__call"
                    };
                    return match members::method(self.c, class, magic.as_bytes()) {
                        Some(m) => self.throw_type(&self.callee_of(m)),
                        None => Ok(None),
                    };
                }
                self.with_classes(|| declared::reflected_throws(self.c, f, *declaring, name))
            }
            Callee::Builtin { key, class, .. } => {
                if self.c.natives.throws.dynamic.contains(key) {
                    return Err(());
                }
                match class {
                    Some(_) => {
                        let (k, m) = key.split_once("::").expect("a method key");
                        builtin_method_throws(self.c, k, m)
                    }
                    None => self
                        .c
                        .natives
                        .throws
                        .functions
                        .get(key)
                        .map(|t| resolve_str(t, None)),
                }
            }
        };
        if ty.as_ref().is_some_and(has_conditional) {
            return Err(());
        }
        Ok(ty)
    }

    fn callee_of(&self, m: Member<'a>) -> Callee<'a> {
        match m {
            Member::User {
                declaring, f, name, ..
            } => Callee::User {
                f,
                declaring: Some(declaring),
                name: String::from_utf8_lossy(name.as_bytes()).into_owned(),
            },
            Member::Builtin { declaring, f } => Callee::Builtin {
                key: format!(
                    "{}::{}",
                    declaring.name.to_ascii_lowercase(),
                    f.name.to_ascii_lowercase()
                ),
                f,
                class: Some(declaring.name.clone()),
            },
        }
    }

    fn return_type(&self, callee: &Callee) -> Type {
        self.with_classes(|| match callee {
            Callee::User { f, declaring, name } => {
                declared::codex_return_type(self.c, f, *declaring, name)
            }
            Callee::Builtin { f, class, .. } => resolve_str(
                f.variants.first().map_or("mixed", |v| v.ret.as_str()),
                class.as_deref(),
            ),
        })
    }

    /// `ConditionalTypeResolver::resolveForCall()`: a user callee's `@throws` with the templates
    /// `GenericParametersAcceptorResolver::resolve()` infers from the call's arguments (an uninferred one is its bound)
    /// and its `($parameter is ...)` conditionals resolved against them.
    fn resolve_for_call(&self, ty: Type, callee: &Callee, args: Option<&ArgumentList>) -> Type {
        let Callee::User { f, declaring, name } = callee else {
            return ty;
        };
        if !super::arguments::is_late(&ty) {
            return ty;
        }
        let declared =
            self.with_classes(|| declared::reflected_params(self.c, f, *declaring, name));
        let names: Vec<&[u8]> = (f.parameters.iter())
            .map(|p| &p.name.0.as_bytes()[1..])
            .collect();
        let variadic = f.parameters.last().is_some_and(|p| p.flags.is_variadic());
        let mut passed: Vec<Option<Type>> = vec![None; names.len()];
        for (i, arg) in args.iter().flat_map(|a| a.arguments.iter()).enumerate() {
            let p = match arg {
                Argument::Named(n) => names.iter().position(|x| *x == n.name.value),
                Argument::Positional(p) if p.ellipsis.is_some() => None,
                Argument::Positional(_) if i < names.len() => Some(i),
                Argument::Positional(_) => variadic.then(|| names.len() - 1),
            };
            if let Some(p) = p
                && let Some(t) = self.type_of(arg.value())
            {
                passed[p] = Some(match passed[p].take() {
                    Some(o) => self.with_classes(|| union(vec![o, t])),
                    None => t,
                });
            }
        }
        for (p, param) in f.parameters.iter().enumerate() {
            if passed[p].is_none() {
                passed[p] = match &param.default_type {
                    Some(d) => Some(self.c.to_phpstan(&d.type_union)),
                    None if param.flags.is_variadic() => Some(Type::Never(NeverKind::Explicit)),
                    None => None,
                };
            }
        }
        fn collect(t: &Type, out: &std::cell::RefCell<Vec<Template>>) {
            if let Type::Template(tt) = t
                && super::arguments::is_callees(tt)
                && !tt.argument
                && !out.borrow().contains(&**tt)
            {
                out.borrow_mut().push((**tt).clone());
            }
            t.traverse(&|i| {
                collect(i, out);
                i.clone()
            });
        }
        let templates = std::cell::RefCell::new(Vec::new());
        for t in declared.iter().chain([&ty]) {
            collect(t, &templates);
        }
        self.with_classes(|| {
            let map = (declared.iter().zip(&passed))
                .filter_map(|(d, a)| Some(infer_template_types(d, a.as_ref()?)))
                .fold(TemplateMap::default(), TemplateMap::union)
                .with_errors(&templates.borrow().iter().collect::<Vec<_>>());
            let argument = |name: &str| {
                let p = names.iter().position(|n| *n == &name.as_bytes()[1..])?;
                passed[p].clone()
            };
            super::arguments::late_parameter_type(&resolve_template_types(&ty, &map), &argument)
        })
    }

    fn call_point(
        &mut self,
        at: Span,
        callee: &Callee,
        function: bool,
        args: Option<&ArgumentList>,
    ) {
        let (ty, ret) = match callee {
            Callee::User { f, declaring, name } if !f.flags.is_magic_method() => {
                let (ty, ret) = self.with_classes(|| {
                    declared::reflected_throws_and_return(self.c, f, *declaring, name)
                });
                let ty = ty.map(|ty| self.resolve_for_call(ty, callee, args));
                if ty.as_ref().is_some_and(has_conditional) {
                    self.points.push(Point::unknown(at));
                    return;
                }
                (ty, ret)
            }
            _ => {
                let ty = match self.throw_type(callee) {
                    Ok(ty) => ty,
                    Err(()) => {
                        self.points.push(Point::unknown(at));
                        return;
                    }
                };
                (ty, self.return_type(callee))
            }
        };
        let ty = ty.or_else(|| {
            matches!(
                ret,
                Type::Never(NeverKind::Explicit | NeverKind::NonAccepting)
            )
            .then(throwable)
        });
        match ty {
            Some(ty) => {
                if !ty.is_void().yes() {
                    self.points.push(Point::explicit(at, ty, true));
                }
            }
            None if self.implicit_throws() => {
                if function
                    && let Callee::Builtin { f, .. } = callee
                    && args.is_none_or(|a| a.arguments.is_empty())
                    && f.variants
                        .first()
                        .is_some_and(|v| v.params.iter().all(|p| p.optional))
                {
                    return;
                }
                let throwable_return =
                    self.with_classes(|| is_super_type_of(&throwable(), &ret).yes());
                if self.in_throw == 0 || !throwable_return {
                    self.points.push(Point::implicit(at));
                }
            }
            None => {}
        }
    }

    fn function_extension(
        &self,
        at: Span,
        key: &str,
        list: &ArgumentList,
    ) -> Option<Option<Point>> {
        let args: Vec<&Expression> = list.arguments.iter().map(|a| a.value()).collect();
        match key {
            "json_decode" | "json_encode" => {
                let named = list.arguments.iter().find_map(|a| match a {
                    Argument::Named(n) if n.name.value == b"flags" => Some(n.value),
                    _ => None,
                });
                let position = if key == "json_encode" { 1 } else { 3 };
                let positional = list
                    .arguments
                    .iter()
                    .nth(position)
                    .filter(|a| matches!(a, Argument::Positional(_)));
                let Some(flags) = named.or(positional.map(|a| a.value())) else {
                    return Some(None);
                };
                fn contains(c: &Checker, e: &Expression) -> Option<bool> {
                    match unparen(e) {
                        Expression::ConstantAccess(k) => {
                            let name = String::from_utf8_lossy(k.name.value()).into_owned();
                            Some(name.trim_start_matches('\\') == "JSON_THROW_ON_ERROR")
                        }
                        Expression::Binary(b)
                            if matches!(b.operator, BinaryOperator::BitwiseOr(_)) =>
                        {
                            Some(contains(c, b.lhs)? || contains(c, b.rhs)?)
                        }
                        e => {
                            use mago_codex::ttype::atomic::scalar::TScalar;
                            let t = c.type_of(e)?;
                            Some(t.types.iter().any(|a| match a {
                                TAtomic::Scalar(TScalar::Integer(i)) => {
                                    i.get_literal_value().is_none_or(|v| v & 4_194_304 != 0)
                                }
                                TAtomic::Mixed(_) => true,
                                _ => false,
                            }))
                        }
                    }
                }
                Some(match contains(self.c, flags) {
                    Some(true) => Some(Point::explicit(
                        at,
                        Type::Object("JsonException".into(), vec![], false),
                        false,
                    )),
                    Some(false) => None,
                    None => Some(Point::unknown(at)),
                })
            }
            "min" | "max" | "round" | "array_chunk" | "str_split" | "get_class"
            | "trigger_error" | "unserialize" | "version_compare" | "sprintf" | "printf"
            | "fprintf" | "vsprintf" | "vprintf" | "vfprintf" => {
                self.value_error_extension(at, key, list)
            }
            "intdiv" | "array_combine" => self.literal_extension(at, key, Some(list)),
            "assert" => {
                let custom = args.get(1).and_then(|e| self.type_of(e));
                let thrown = custom
                    .filter(|t| self.with_classes(|| is_super_type_of(&throwable(), t).yes()));
                Some(match (args.len() < 2, thrown) {
                    (false, Some(t)) => Some(Point::explicit(at, t, false)),
                    (false, None) if self.type_of(args[1]).is_none() => Some(Point::unknown(at)),
                    _ => None,
                })
            }
            _ => None,
        }
    }

    /// PHPStan 2.3.5's MinMax, Round, ArrayChunk, StrSplit, TriggerError, VersionCompare, Unserialize, GetClass and
    /// Printf `FunctionThrowTypeExtension`s: what a call throws for its
    /// arguments, from their native types. `Some(None)` throws nothing, and the function's own throw type is for
    /// arguments they can't judge. Without an argument's native type (`native::complete()`), `None` leaves the call
    /// to the built-in's throw data.
    fn value_error_extension(
        &self,
        at: Span,
        key: &str,
        list: &ArgumentList,
    ) -> Option<Option<Point>> {
        let c = self.c;
        let declared = || {
            let ty = c
                .natives
                .throws
                .functions
                .get(key)
                .map(|t| resolve_str(t, None))?;
            Some(Point::explicit(at, ty, false))
        };
        let object = |class: &str| {
            Some(Point::explicit(
                at,
                Type::Object(class.into(), vec![], false),
                false,
            ))
        };
        let native = |e: &Expression| c.phpstan_type_in(e, &c.completed_native_types);
        let args = &list.arguments;
        let unpacked_or_named = |a: &Argument| matches!(a, Argument::Named(_)) || a.is_unpacked();
        Some(match key {
            "min" | "max" => {
                let Some(first) = args.first() else {
                    return Some(declared());
                };
                if !c.surely_at_least(80000) {
                    return Some(None);
                }
                let mut t = native(first.value())?;
                if first.is_unpacked() {
                    t = t.iterable_value_type();
                }
                if t.is_array().no() || t.is_iterable_at_least_once().yes() {
                    return Some(None);
                }
                // ParametersAcceptorSelector::selectFromTypes(): only one argument selects `min(array $value)`
                (args.iter().any(unpacked_or_named) || args.len() == 1)
                    .then(declared)
                    .flatten()
            }
            "round" => {
                if c.surely_below(80400) {
                    return Some(None);
                }
                if args.iter().any(unpacked_or_named) {
                    return Some(declared());
                }
                let Some(mode) = args.get(2) else {
                    return Some(None);
                };
                let valid = pun_phpstan::types::union(vec![
                    Type::Object("RoundingMode".into(), vec![], false),
                    Type::IntRange(Some(1), Some(8)),
                ]);
                let t = native(mode.value())?;
                if self.with_classes(|| is_super_type_of(&valid, &t).yes()) {
                    None
                } else {
                    declared()
                }
            }
            // ArrayChunk and StrSplit: a length of at least 1
            "array_chunk" | "str_split" => {
                if c.surely_below(80000) {
                    return Some(None);
                }
                if args.iter().any(unpacked_or_named) {
                    return Some(declared());
                }
                let Some(length) = args.get(1) else {
                    return Some(if key == "str_split" { None } else { declared() });
                };
                let t = native(length.value())?;
                if self.with_classes(|| is_super_type_of(&Type::IntRange(Some(1), None), &t).yes())
                {
                    None
                } else {
                    declared()
                }
            }
            "trigger_error" => {
                let Some(level) = args.get(1) else {
                    return Some(match args.first() {
                        None => declared(),
                        // the error handler may throw
                        Some(_) => self
                            .implicit_throws()
                            .then(|| object("Throwable"))
                            .flatten(),
                    });
                };
                let handler = self.implicit_throws();
                let invalid = !c.surely_below(80000);
                let levels = constant_scalars(
                    &self
                        .type_of(level.value())
                        .unwrap_or_else(pun_phpstan::types::mixed),
                );
                if levels.is_empty() {
                    return Some(match (handler, invalid) {
                        (true, _) => object("Throwable"),
                        (false, true) => object("ValueError"),
                        (false, false) => None,
                    });
                }
                let mut thrown = Vec::new();
                for level in levels {
                    match level {
                        // E_USER_ERROR
                        Type::ConstInt(256) => thrown.push("Throwable"),
                        // E_USER_WARNING, E_USER_NOTICE and E_USER_DEPRECATED
                        Type::ConstInt(512 | 1024 | 16384) => {
                            if handler {
                                thrown.push("Throwable");
                            }
                        }
                        _ if invalid => thrown.push("ValueError"),
                        _ => {}
                    }
                }
                let types: Vec<Type> = thrown
                    .into_iter()
                    .map(|k| Type::Object(k.into(), vec![], false))
                    .collect();
                (!types.is_empty())
                    .then(|| Point::explicit(at, pun_phpstan::types::union(types), false))
            }
            // VersionCompareFunctionDynamicThrowTypeExtension: an operator PHP doesn't know throws a ValueError
            "version_compare" => {
                if c.surely_below(80000) {
                    return Some(None);
                }
                let Some(operator) = args.get(2) else {
                    return Some(None);
                };
                let operators = self
                    .type_of(operator.value())
                    .map(|t| t.constant_strings())
                    .unwrap_or_default();
                let valid: [&[u8]; 14] = [
                    b"<", b"lt", b"<=", b"le", b">", b"gt", b">=", b"ge", b"==", b"=", b"eq",
                    b"!=", b"<>", b"ne",
                ];
                if operators.is_empty() || operators.iter().any(|o| !valid.contains(&o.as_slice()))
                {
                    declared()
                } else {
                    None
                }
            }
            "unserialize" => {
                if c.surely_below(80000) {
                    return Some(None);
                }
                if args.iter().any(unpacked_or_named) {
                    return Some(declared());
                }
                let Some(options) = args.get(1) else {
                    return Some(object("TypeError"));
                };
                let t = native(options.value())?;
                let shapes = t.constant_arrays();
                if !t.is_array().yes() || shapes.is_empty() {
                    return Some(declared());
                }
                let mut no_classes = true;
                for shape in &shapes {
                    match unserialize_options(shape) {
                        None => return Some(declared()),
                        Some(allows_none) => no_classes &= allows_none,
                    }
                }
                if no_classes {
                    None
                } else {
                    object("TypeError")
                }
            }
            "get_class" => {
                if c.surely_below(80000) {
                    return Some(None);
                }
                if args.iter().any(unpacked_or_named) {
                    return Some(declared());
                }
                match args.first() {
                    None if c.class_scope().is_some() => None,
                    None => object("Error"),
                    Some(a) if native(a.value())?.is_object().yes() => None,
                    Some(_) => object("TypeError"),
                }
            }
            _ => match self.printf_throws(at, key, list)? {
                Ok(point) => point,
                Err(()) => declared(),
            },
        })
    }

    /// PrintfFunctionThrowTypeExtension: `Ok(None)` throws nothing, `Ok(Some(_))` the given classes, and `Err(())`
    /// the function's own throw type. `None` without a native type.
    fn printf_throws(
        &self,
        at: Span,
        key: &str,
        list: &ArgumentList,
    ) -> Option<Result<Option<Point>, ()>> {
        let c = self.c;
        if c.surely_below(80000) {
            return Some(Ok(None));
        }
        let format_position = usize::from(matches!(key, "fprintf" | "vfprintf"));
        let args = &list.arguments;
        for (i, a) in args.iter().enumerate() {
            if matches!(a, Argument::Named(_)) || (i <= format_position && a.is_unpacked()) {
                return Some(Err(()));
            }
        }
        let native = |e: &Expression| c.phpstan_type_in(e, &c.completed_native_types);
        let Some(format) = args.get(format_position) else {
            return Some(Err(()));
        };
        let format = native(format.value())?;
        let formats = format.constant_strings();
        if !format.is_string().yes() || formats.is_empty() {
            return Some(Err(()));
        }
        let mut uses = Vec::new();
        let mut required = 0;
        for f in &formats {
            let Some(found) = super::super::printf_helper::printf_uses(f, c.surely_at_least(80000))
            else {
                return Some(Err(()));
            };
            required = required.max(found.iter().map(|u| u.index + 1).max().unwrap_or(0));
            uses.extend(found);
        }
        let values: Vec<&Argument> = args.iter().skip(format_position + 1).collect();
        let star_valid = |t: &Type, kind: &str, specifier: u8| {
            let min = if kind == "precision" && b"gGhH".contains(&specifier) {
                -1
            } else {
                0
            };
            self.with_classes(|| {
                is_super_type_of(&Type::IntRange(Some(min), Some(2_147_483_647)), t).yes()
            })
        };
        let thrown = |classes: Vec<&str>| {
            let types = classes
                .into_iter()
                .map(|k| Type::Object(k.into(), vec![], false))
                .collect();
            Point::explicit(at, pun_phpstan::types::union(types), false)
        };
        if key.starts_with('v') {
            // hasEnoughValuesInArray() and areArrayStarArgumentsValid()
            let [Argument::Positional(values)] = values.as_slice() else {
                return Some(Ok(Some(thrown(vec!["ValueError"]))));
            };
            let t = native(values.value)?;
            let shape = single_shape(&t);
            let enough = values.ellipsis.is_none()
                && (required == 0 || (t.is_array().yes() && minimum_size(&t) >= required));
            let stars = uses.iter().filter(|u| u.kind != "value").all(|u| {
                let value = match &shape {
                    Some(items) => items.get(u.index).cloned(),
                    None => Some(t.iterable_value_type()),
                };
                value.is_some_and(|v| star_valid(&v, u.kind, u.specifier))
            });
            return Some(Ok((!(enough && stars)).then(|| thrown(vec!["ValueError"]))));
        }
        // getVariadicArguments()
        let (mut count, mut known, mut positions, mut string_keys) = (0, Vec::new(), true, false);
        for a in &values {
            let t = native(a.value())?;
            if !a.is_unpacked() {
                count += 1;
                if positions {
                    known.push(t);
                }
                continue;
            }
            if !t.iterable_key_type().is_integer().yes() {
                string_keys = true;
            }
            match single_shape(&t) {
                Some(items) => {
                    count += items.len();
                    if positions {
                        known.extend(items);
                    }
                }
                None => positions = false,
            }
        }
        let mut classes = Vec::new();
        if string_keys || count < required {
            classes.push("ArgumentCountError");
        }
        if uses.iter().filter(|u| u.kind != "value").any(|u| {
            known
                .get(u.index)
                .is_none_or(|t| !star_valid(t, u.kind, u.specifier))
        }) {
            classes.push("ValueError");
        }
        Some(Ok((!classes.is_empty()).then(|| thrown(classes))))
    }

    /// The extensions `literal_throws` ports, for a function, a constructor or a method.
    fn literal_extension(
        &self,
        at: Span,
        key: &str,
        args: Option<&ArgumentList>,
    ) -> Option<Option<Point>> {
        let explicit = |ty| Some(Point::explicit(at, ty, false));
        Some(match thrown(self.c, key, args)? {
            Thrown::Nothing => None,
            Thrown::Unknown => Some(Point::unknown(at)),
            Thrown::Class(class) => explicit(Type::Object(class.into(), vec![], false)),
            Thrown::Declared => match key.split_once("::") {
                Some((class, method)) => builtin_method_throws(self.c, class, method),
                None => (self.c.natives.throws.functions.get(key)).map(|t| resolve_str(t, None)),
            }
            .and_then(explicit),
        })
    }

    /// DsMapDynamicMethodThrowTypeExtension: `Ds\Map::get()` and `remove()` throw nothing when given a default.
    fn ds_map_extension(
        &self,
        at: Span,
        key: &str,
        args: Option<&ArgumentList>,
    ) -> Option<Option<Point>> {
        let method = key
            .strip_prefix("ds\\map::")
            .filter(|m| matches!(*m, "get" | "remove"))?;
        if args.is_some_and(|a| a.arguments.len() >= 2) {
            return Some(None);
        }
        Some(
            builtin_method_throws(self.c, "ds\\map", method)
                .map(|ty| Point::explicit(at, ty, false)),
        )
    }

    fn date_extension(
        &self,
        at: Span,
        key: &str,
        args: Option<&ArgumentList>,
    ) -> Option<Option<Point>> {
        use mago_codex::ttype::atomic::scalar::TScalar;
        let exceptions = self.c.php_version >= 80300;
        let (exception, needs_exceptions) = match key {
            "datetimezone::__construct" => ("DateInvalidTimeZoneException", false),
            "dateinterval::__construct" => ("DateMalformedIntervalStringException", false),
            "datetime::__construct" | "datetimeimmutable::__construct" => {
                ("DateMalformedStringException", false)
            }
            "datetime::modify" | "datetimeimmutable::modify" => {
                ("DateMalformedStringException", true)
            }
            "dateinterval::createfromdatestring" => ("DateMalformedIntervalStringException", true),
            "datetime::sub" | "datetimeimmutable::sub" => ("DateInvalidOperationException", true),
            _ => return None,
        };
        let typed =
            |name: &str| Point::explicit(at, Type::Object(name.into(), vec![], false), false);
        let first = args.and_then(|l| l.arguments.first()).map(|a| a.value());
        let Some(first) = first else {
            return Some((key == "dateinterval::__construct").then(|| typed(exception)));
        };
        if needs_exceptions && !exceptions {
            return Some(None);
        }
        let point = typed(
            if exceptions || key == "dateinterval::createfromdatestring" {
                exception
            } else {
                "Exception"
            },
        );
        if key.ends_with("::sub") {
            return Some(Some(point));
        }
        let Some(t) = self.c.type_of(first) else {
            return Some(Some(Point::unknown(at)));
        };
        let constant = |a: &TAtomic| matches!(a, TAtomic::Scalar(TScalar::String(s)) if s.get_known_literal_value().is_some());
        Some(Some(if t.types.iter().all(constant) {
            Point::unknown(at)
        } else {
            point
        }))
    }

    fn function(&self, callee: &Expression) -> Option<Callee<'a>> {
        match super::super::dead_code::function_of(self.c, callee)? {
            super::super::dead_code::Function::User(f) => Some(Callee::User {
                f,
                declaring: None,
                name: String::from_utf8_lossy(f.name.as_bytes()).into_owned(),
            }),
            super::super::dead_code::Function::Builtin(f) => Some(Callee::Builtin {
                key: f.name.to_ascii_lowercase(),
                f,
                class: None,
            }),
        }
    }

    fn classes_of(&self, e: &Expression) -> Option<Vec<&'a ClassLikeMetadata>> {
        let c = self.c;
        match unparen(e) {
            Expression::Variable(Variable::Direct(v)) if v.name == b"$this" => {
                return Some(vec![c.class_scope()?]);
            }
            Expression::Self_(_) | Expression::Static(_) => return Some(vec![c.class_scope()?]),
            Expression::Parent(_) => {
                let parent = c.class_scope()?.direct_parent_class?;
                return Some(vec![c.codebase.get_class_like(parent.as_bytes())?]);
            }
            Expression::Identifier(id) => {
                return Some(vec![c.class_like(&c.resolved(id)).found()?]);
            }
            _ => {}
        }
        let t = c.type_of(e)?;
        let mut out = Vec::new();
        for a in t.types.iter() {
            match a {
                TAtomic::Null => {}
                TAtomic::Object(TObject::Named(n)) => {
                    out.push(c.codebase.get_class_like(n.name.as_bytes())?);
                }
                TAtomic::Object(TObject::Enum(n)) => {
                    out.push(c.codebase.get_class_like(n.name.as_bytes())?);
                }
                TAtomic::Scalar(mago_codex::ttype::atomic::scalar::TScalar::ClassLikeString(k)) => {
                    match k.get_object_type(c.codebase) {
                        TAtomic::Object(TObject::Named(n)) => {
                            out.push(c.codebase.get_class_like(n.name.as_bytes())?);
                        }
                        TAtomic::GenericParameter(g) => match g.constraint.types.as_ref() {
                            [TAtomic::Object(TObject::Named(n))] => {
                                out.push(c.codebase.get_class_like(n.name.as_bytes())?);
                            }
                            _ => return None,
                        },
                        _ => return None,
                    }
                }
                TAtomic::Scalar(_) | TAtomic::Array(_) | TAtomic::Void | TAtomic::Never => {}
                _ => return None,
            }
        }
        Some(out)
    }

    fn member_call(
        &mut self,
        at: Span,
        on: &Expression,
        method: &ClassLikeMemberSelector,
        args: &ArgumentList,
        is_static: bool,
    ) {
        let ClassLikeMemberSelector::Identifier(name) = method else {
            self.points.push(Point::unknown(at));
            return;
        };
        let Some(classes) = self.classes_of(on) else {
            self.points.push(Point::unknown(at));
            return;
        };
        self.method_on(at, &classes, name.value, is_static, Some(args));
    }

    fn method_on(
        &mut self,
        at: Span,
        classes: &[&'a ClassLikeMetadata],
        name: &[u8],
        is_static: bool,
        args: Option<&ArgumentList>,
    ) {
        if let [class] = classes
            && super::super::larastan::macro_method(self.c, class, name).is_some()
        {
            if name.eq_ignore_ascii_case(b"validate")
                || name.eq_ignore_ascii_case(b"validateWithBag")
            {
                let thrown = Type::Object(
                    "Illuminate\\Validation\\ValidationException".into(),
                    vec![],
                    false,
                );
                self.points.push(Point::explicit(at, thrown, true));
            } else {
                self.implicit(at);
            }
            return;
        }
        // The method PHPStan reflects, through Larastan's forwards and the `@mixin`s of its facade stubs, and
        // whether that reflection has the method's throw type (Larastan's EloquentBuilderMethodReflection has none)
        let found: Vec<(Member<'a>, bool)> = classes
            .iter()
            .filter_map(|k| {
                let receiver = Type::Object(declared::original_name(k), vec![], false);
                match self.c.reflected_method(&receiver, name) {
                    Ok(Some(m)) => Some((m.declaring, m.throws)),
                    _ => members::reflected_method(self.c, k, name).map(|m| (m, true)),
                }
            })
            .collect();
        if found.is_empty() {
            self.points.push(Point::implicit(at));
            return;
        }
        if found.len() > 1 {
            let mut types = Vec::new();
            for (m, throws) in found {
                if !throws {
                    continue;
                }
                match self.throw_type(&self.callee_of(m)) {
                    Ok(Some(t)) => types.push(t),
                    Ok(None) => {}
                    Err(()) => {
                        self.points.push(Point::unknown(at));
                        return;
                    }
                }
            }
            if types.is_empty() {
                self.implicit(at);
            } else {
                let t = self.with_classes(|| union(types));
                if !t.is_void().yes() {
                    self.points.push(Point::explicit(at, t, true));
                }
            }
            return;
        }
        let (m, throws) = found.into_iter().next().expect("one method");
        if let Member::Builtin { declaring, f } = &m
            && matches!(
                declaring.name.as_str(),
                "ReflectionMethod" | "ReflectionFunction"
            )
            && matches!(
                f.name.to_ascii_lowercase().as_str(),
                "invoke" | "invokeargs"
            )
            && !is_static
        {
            self.points.push(Point::implicit(at));
            return;
        }
        let callee = self.callee_of(m);
        if let Some(args) = args {
            let params = self.immediate_params(&callee);
            self.callbacks(args, &params);
        }
        if !throws {
            self.implicit(at);
            return;
        }
        if let Callee::Builtin { key, .. } = &callee
            && let Some(point) = self
                .date_extension(at, key, args)
                .or_else(|| self.ds_map_extension(at, key, args))
                .or_else(|| self.literal_extension(at, key, args))
        {
            self.points.extend(point);
            return;
        }
        self.call_point(at, &callee, false, args);
    }

    fn method_holders(&self, t: &Type, name: &str) -> Option<Vec<&'a ClassLikeMetadata>> {
        let members = self.with_classes(|| match t {
            Type::Union(ts) => ts
                .iter()
                .filter(|m| m.has_method(name).yes())
                .cloned()
                .collect(),
            t if t.has_method(name).yes() => vec![t.clone()],
            _ => Vec::new(),
        });
        let mut out = Vec::new();
        for m in members {
            let names = m.object_class_names();
            if names.len() != 1 {
                return None;
            }
            out.push(self.c.codebase.get_class_like(names[0].as_bytes())?);
        }
        Some(out)
    }

    fn array_access(&mut self, at: Span, on: &Expression, method: &str) {
        let Some(t) = self.type_of(on) else {
            self.points.push(Point::unknown(at));
            return;
        };
        let array_access = Type::Object("ArrayAccess".into(), vec![], false);
        if self.with_classes(|| t.is_array().yes() || is_super_type_of(&array_access, &t).no()) {
            return;
        }
        match self.method_holders(&t, method) {
            None => self.points.push(Point::unknown(at)),
            Some(classes) if classes.is_empty() => self.points.push(Point::implicit(at)),
            Some(classes) => self.method_on(at, &classes, method.as_bytes(), false, None),
        }
    }

    #[expect(
        clippy::wrong_self_convention,
        reason = "named after upstream's processImplicitToStringCall()"
    )]
    fn to_string(&mut self, e: &Expression) {
        let Some(t) = self.type_of(e) else {
            self.points.push(Point::unknown(e.span()));
            return;
        };
        if self.with_classes(|| t.is_object().no()) {
            return;
        }
        match self.method_holders(&t, "__toString") {
            None => self.points.push(Point::unknown(e.span())),
            Some(classes) if classes.is_empty() => {}
            Some(classes) => self.method_on(e.span(), &classes, b"__toString", false, None),
        }
    }

    fn property_hook(
        &mut self,
        at: Span,
        object: &Expression,
        property: &ClassLikeMemberSelector,
        hook: &str,
    ) {
        if self.c.php_version < 80400 {
            return;
        }
        let ClassLikeMemberSelector::Identifier(name) = property else {
            self.points.push(Point::implicit(at));
            return;
        };
        if self.hooked.as_deref() == Some(name.value)
            && matches!(unparen(object), Expression::Variable(Variable::Direct(v)) if v.name == b"$this")
        {
            return;
        }
        let Some(classes) = self.classes_of(object) else {
            self.points.push(Point::unknown(at));
            return;
        };
        let [class] = classes.as_slice() else {
            if !classes.is_empty() {
                self.points.push(Point::unknown(at));
            }
            return;
        };
        let variable = [b"$", name.value].concat();
        let (Some(declaring), Some(p)) = (
            self.c
                .codebase
                .get_declaring_property_class(class.name.as_bytes(), &variable),
            self.c
                .codebase
                .get_declaring_property(class.name.as_bytes(), &variable),
        ) else {
            return;
        };
        let Some(declaring) = self.c.codebase.get_class_like(declaring.as_bytes()) else {
            return;
        };
        match p.hooks.get(&mago_word::word(hook.as_bytes())) {
            None => {
                let private = p.read_visibility == Visibility::Private;
                if private || p.flags.is_final() || declaring.flags.is_final() {
                    return;
                }
                self.implicit(at);
            }
            Some(h) => {
                let ty = declared::doc_at(self.c, h.span).and_then(|(_, entry, _)| {
                    let scope = declared::scope_at(self.c, h.span, Some(declaring));
                    self.with_classes(|| invalid_throws::throws_type(&entry.phpdoc, &scope))
                });
                match ty {
                    Some(t) if has_conditional(&t) => self.points.push(Point::unknown(at)),
                    Some(t) => {
                        if !t.is_void().yes() {
                            self.points.push(Point::explicit(at, t, true));
                        }
                    }
                    None => self.implicit(at),
                }
            }
        }
    }

    fn property_assignment(
        &mut self,
        a: &Assignment,
        object: &Expression,
        property: &ClassLikeMemberSelector,
    ) {
        let at = a.lhs.span();
        let ClassLikeMemberSelector::Identifier(name) = property else {
            if self.c.php_version >= 80400 {
                self.points.push(Point::implicit(at));
            }
            return;
        };
        let Some(classes) = self.classes_of(object) else {
            self.points.push(Point::unknown(at));
            return;
        };
        let [class] = classes.as_slice() else {
            if !classes.is_empty() {
                self.points.push(Point::unknown(at));
            }
            return;
        };
        let variable = [b"$", name.value].concat();
        let Some(p) = self
            .c
            .codebase
            .get_declaring_property(class.name.as_bytes(), &variable)
        else {
            if members::method(self.c, class, b"__set").is_some() {
                self.method_on(at, &[class], b"__set", false, None);
            }
            return;
        };
        if let Some(native) = &p.type_declaration_metadata {
            let assigned = match a.operator {
                AssignmentOperator::Assign(_) => self.type_of(a.rhs),
                _ => None,
            };
            let compatible = assigned.map(|assigned| {
                self.with_classes(|| {
                    let native = declared::from_tunion(self.c, &native.type_union, class);
                    is_super_type_of(&native, &assigned).yes()
                        || !matches!(assigned, Type::Mixed { .. })
                            && flatten(&assigned)
                                .iter()
                                .all(|t| accepts(&native, t, true).yes())
                })
            });
            match compatible {
                Some(true) => {}
                Some(false) => self.points.push(Point::explicit(
                    a.rhs.span(),
                    Type::Object("TypeError".into(), vec![], false),
                    false,
                )),
                None => self.points.push(Point::unknown(a.rhs.span())),
            }
        }
        self.property_hook(at, object, property, "set");
    }

    fn closure_points(&self, e: &Expression) -> Option<Vec<Point>> {
        let mut inner = self.nested();
        match unparen(e) {
            Expression::Closure(f) => inner.walk_block(&f.body, &mut ()),
            Expression::ArrowFunction(f) => inner.walk_expression(f.expression, &mut ()),
            _ => return None,
        }
        Some(inner.points)
    }

    fn callbacks(&mut self, args: &ArgumentList, params: &[(String, bool)]) {
        for (i, a) in args.arguments.iter().enumerate() {
            let param = match a {
                Argument::Named(n) => params
                    .iter()
                    .find(|(name, _)| name.as_bytes() == n.name.value),
                Argument::Positional(_) => params.get(i).or_else(|| params.last()),
            };
            if !param.is_some_and(|(_, immediate)| *immediate) {
                continue;
            }
            let value = a.value();
            let at = value.span();
            match self.closure_points(value) {
                Some(points) => {
                    for p in points {
                        self.points.push(if p.explicit {
                            Point { at, ..p }
                        } else {
                            Point {
                                at,
                                ..Point::implicit(at)
                            }
                        });
                    }
                }
                None => {
                    if !matches!(unparen(value), Expression::Literal(Literal::Null(_))) {
                        self.points.push(Point::unknown(at));
                    }
                }
            }
        }
    }

    fn immediate_params(&self, callee: &Callee) -> Vec<(String, bool)> {
        match callee {
            Callee::User { f, declaring, name } => {
                let raw = declared::doc_at(self.c, f.span)
                    .map(|(raw, _, _)| raw)
                    .unwrap_or_default();
                let tagged = |tags: &[&str], p: &str| {
                    String::from_utf8_lossy(raw).lines().any(|l| {
                        let mut w = l.trim_start().trim_start_matches('*').split_whitespace();
                        w.next().is_some_and(|t| tags.contains(&t))
                            && w.next() == Some(&format!("${p}"))
                    })
                };
                let types =
                    self.with_classes(|| declared::reflected_params(self.c, f, *declaring, name));
                f.parameters
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let n = String::from_utf8_lossy(&p.name.0.as_bytes()[1..]).into_owned();
                        let immediate = if tagged(
                            &[
                                "@param-immediately-invoked-callable",
                                "@phpstan-param-immediately-invoked-callable",
                            ],
                            &n,
                        ) {
                            true
                        } else if tagged(
                            &[
                                "@param-later-invoked-callable",
                                "@phpstan-param-later-invoked-callable",
                            ],
                            &n,
                        ) {
                            false
                        } else {
                            declaring.is_none()
                                && types
                                    .get(i)
                                    .is_some_and(|t| self.with_classes(|| finds_callable(t)))
                        };
                        (n, immediate)
                    })
                    .collect()
            }
            Callee::Builtin { key, f, class } => {
                let Some(v) = f.variants.first() else {
                    return Vec::new();
                };
                v.params
                    .iter()
                    .map(|p| {
                        let immediate = if class.is_some() {
                            self.c
                                .natives
                                .throws
                                .immediate
                                .get(key)
                                .is_some_and(|l| l.contains(&p.name))
                        } else if self
                            .c
                            .natives
                            .throws
                            .later
                            .get(key)
                            .is_some_and(|l| l.contains(&p.name))
                        {
                            false
                        } else {
                            self.with_classes(|| finds_callable(&resolve_str(&p.ty, None)))
                        };
                        (p.name.clone(), immediate)
                    })
                    .collect()
            }
        }
    }

    fn overriding(&self, s: &Statement) -> Option<Vec<Point>> {
        if matches!(
            s,
            Statement::Static(_)
                | Statement::Global(_)
                | Statement::Constant(_)
                | Statement::Class(_)
                | Statement::Interface(_)
                | Statement::Trait(_)
                | Statement::Enum(_)
                | Statement::Function(_)
        ) {
            return None;
        }
        let (_, entry) = self.c.doc_before(self.c.file.id, s.span().start.offset)?;
        let scope = var_tags::scope(self.c, s.span());
        let ty = self.with_classes(|| invalid_throws::throws_type(&entry.phpdoc, &scope))?;
        if ty.is_void().yes() {
            return Some(Vec::new());
        }
        Some(vec![Point::explicit(s.span(), ty, false)])
    }

    pub(in super::super) fn try_statement(&mut self, t: &Try) {
        let mut inner = self.nested();
        inner.hooked = self.hooked.clone();
        inner.walk_block(&t.block, &mut ());
        self.dead.append(&mut inner.dead);
        let block = inner.points;
        let class = self.c.class_scope();
        let mut points = block.clone();
        let mut later = Vec::new();
        let mut past = Type::Never(NeverKind::Implicit);
        let throwable = throwable();
        for k in &t.catch_clauses {
            let (originals, catches, original) = self.with_classes(|| {
                let originals: Vec<Type> = catch_hints(&k.hint)
                    .into_iter()
                    .map(|h| declared::native(self.c, h, class))
                    .collect();
                let catches: Vec<Type> =
                    originals.iter().map(|o| remove_object(o, &past)).collect();
                let original = union(originals.clone());
                (originals, catches, original)
            });
            past = self.with_classes(|| union(vec![past.clone(), original.clone()]));
            let mut matching: BTreeMap<usize, Point> = BTreeMap::new();
            let mut matched = crate::bitset::BitSet::new(originals.len());
            let mut extra = Vec::new();
            self.with_classes(|| {
                for (i, o) in originals.iter().enumerate() {
                    if is_super_type_of(o, &throwable).yes() {
                        for (pi, p) in points.iter().enumerate() {
                            matching.insert(pi, p.clone());
                            matched.set(i, true);
                        }
                    }
                }
                let mut only_throw = true;
                if matching.is_empty() {
                    for (pi, p) in points.iter().enumerate() {
                        if p.ty.is_never() {
                            continue;
                        }
                        for (i, k) in catches.iter().enumerate() {
                            if is_super_type_of(k, &p.ty).no() {
                                continue;
                            }
                            matched.set(i, true);
                            if !p.explicit {
                                continue;
                            }
                            if !p.throw {
                                only_throw = false;
                            }
                            matching.insert(pi, p.clone());
                        }
                    }
                }
                let broad = |name: &str| {
                    is_super_type_of(&original, &Type::Object(name.into(), vec![], false)).yes()
                };
                if matching.is_empty() || only_throw || broad("Exception") || broad("Error") {
                    for (pi, p) in points.iter().enumerate() {
                        if p.explicit || p.ty.is_never() {
                            continue;
                        }
                        if catches.iter().any(|k| !is_super_type_of(k, &p.ty).no()) {
                            matching.insert(pi, p.clone());
                        }
                    }
                }
                if matching.is_empty() && is_super_type_of(&original, &throwable).yes() {
                    for p in block.iter().filter(|p| p.any) {
                        extra.push(p.clone());
                        (0..matched.len()).for_each(|m| matched.set(m, true));
                    }
                }
            });
            for (i, m) in matched.iter().enumerate() {
                if !m && !catches[i].is_never() {
                    self.dead.push((k.r#catch.span(), catches[i].clone()));
                }
            }
            if matching.is_empty() && extra.is_empty() {
                continue;
            }
            points = self.with_classes(|| {
                points
                    .iter()
                    .filter_map(|p| {
                        let ty = remove_object(&p.ty, &original);
                        if ty.is_never() {
                            if !p.any || is_super_type_of(&original, &throwable).yes() {
                                return None;
                            }
                            return Some(Point {
                                ty,
                                explicit: false,
                                any: true,
                                throw: false,
                                ..p.clone()
                            });
                        }
                        Some(Point { ty, ..p.clone() })
                    })
                    .collect()
            });
            let mut body = self.nested();
            body.hooked = self.hooked.clone();
            body.walk_block(&k.block, &mut ());
            self.dead.append(&mut body.dead);
            later.extend(body.points);
        }
        if let Some(f) = &t.finally_clause {
            let mut body = self.nested();
            body.hooked = self.hooked.clone();
            body.walk_block(&f.block, &mut ());
            self.dead.append(&mut body.dead);
            later.extend(body.points);
        }
        self.points.extend(points);
        self.points.extend(later);
    }
}

fn catch_hints<'h, 'arena>(h: &'h Hint<'arena>) -> Vec<&'h Hint<'arena>> {
    match h {
        Hint::Union(u) => {
            let mut out = catch_hints(u.left);
            out.extend(catch_hints(u.right));
            out
        }
        Hint::Parenthesized(p) => catch_hints(p.hint),
        h => vec![h],
    }
}

pub(in super::super) fn flatten(t: &Type) -> Vec<Type> {
    match t {
        Type::Union(ts) => ts.clone(),
        t => vec![t.clone()],
    }
}

/// Mago's name for the one closure a type is, whether it holds the closure or its signature.
fn closure_name(t: &mago_codex::ttype::union::TUnion) -> Option<mago_word::Word> {
    let [TAtomic::Callable(callable)] = t.types.as_ref() else {
        return None;
    };
    match callable {
        TCallable::Alias(FunctionLikeIdentifier::Closure(name)) => Some(*name),
        TCallable::Signature(s) => match s.get_source() {
            Some(FunctionLikeIdentifier::Closure(name)) => Some(name),
            _ => None,
        },
        TCallable::Alias(_) => None,
    }
}

fn has_conditional(t: &Type) -> bool {
    match t {
        Type::Conditional(_) => true,
        Type::Union(ts) => ts.iter().any(has_conditional),
        _ => false,
    }
}

fn finds_callable(t: &Type) -> bool {
    if t.is_callable().yes() {
        return true;
    }
    match t {
        Type::Union(ts) => ts.iter().any(finds_callable),
        _ => false,
    }
}

fn may_be_zero(c: &Checker, e: &Expression) -> Option<bool> {
    let t = c.type_of(e)?;
    Some(t.types.iter().any(|a| match a {
        TAtomic::Scalar(s) => {
            use mago_codex::ttype::atomic::scalar::TScalar;
            match s {
                TScalar::Integer(i) => {
                    let (min, max) = (i.get_minimum_value(), i.get_maximum_value());
                    min.is_none_or(|m| m <= 0) && max.is_none_or(|m| m >= 0)
                }
                TScalar::Float(_) => false,
                _ => true,
            }
        }
        _ => true,
    }))
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Points<'_, '_, 'arena> {
    fn walk_statement(&mut self, s: &'ast Statement<'arena>, context: &mut ()) {
        if self.c.unreachable.skipped.contains(&s.span()) {
            return;
        }
        let before = self.points.len();
        match s {
            Statement::Try(t) => self.try_statement(t),
            _ => mago_syntax::walker::walk_statement_mut(self, s, context),
        }
        if let Some(points) = self.overriding(s) {
            self.points.truncate(before);
            self.points.extend(points);
        }
    }

    fn walk_in_throw(&mut self, _: &'ast Throw<'arena>, (): &mut ()) {
        self.in_throw += 1;
    }
    fn walk_out_throw(&mut self, t: &'ast Throw<'arena>, (): &mut ()) {
        self.in_throw -= 1;
        match self.type_of(t.exception) {
            Some(ty) => self.points.push(Point {
                throw: true,
                ..Point::explicit(t.span(), ty, false)
            }),
            None => self.points.push(Point::unknown(t.span())),
        }
    }

    fn walk_out_function_call(&mut self, call: &'ast FunctionCall<'arena>, (): &mut ()) {
        let at = call.span();
        match unparen(call.function) {
            Expression::Identifier(_) => match self.function(call.function) {
                Some(callee) => {
                    let params = self.immediate_params(&callee);
                    self.callbacks(&call.argument_list, &params);
                    if let Callee::Builtin { key, .. } = &callee
                        && let Some(point) = self.function_extension(at, key, &call.argument_list)
                    {
                        self.points.extend(point);
                        return;
                    }
                    self.call_point(at, &callee, true, Some(&call.argument_list));
                }
                None => self.points.push(Point::implicit(at)),
            },
            callee @ (Expression::Closure(_) | Expression::ArrowFunction(_)) => {
                for p in self.closure_points(callee).unwrap_or_default() {
                    if p.explicit {
                        self.points.push(Point { at, ..p });
                    } else if self.implicit_throws() {
                        self.points.push(Point::implicit(at));
                    }
                }
            }
            callee => match self.assigned_closure(callee).cloned() {
                // FuncCallHandler: the closure's throw points, and an implicit one as no function is reflected
                Some(points) => {
                    for p in points {
                        if p.explicit {
                            self.points.push(Point { at, ..p });
                        } else if self.implicit_throws() {
                            self.points.push(Point::implicit(at));
                        }
                    }
                    self.points.push(Point::implicit(at));
                }
                None => self.points.push(Point::unknown(at)),
            },
        }
    }

    fn walk_out_method_call(&mut self, call: &'ast MethodCall<'arena>, (): &mut ()) {
        self.member_call(
            call.span(),
            call.object,
            &call.method,
            &call.argument_list,
            false,
        );
    }
    fn walk_out_null_safe_method_call(
        &mut self,
        call: &'ast NullSafeMethodCall<'arena>,
        (): &mut (),
    ) {
        self.member_call(
            call.span(),
            call.object,
            &call.method,
            &call.argument_list,
            false,
        );
    }
    fn walk_out_static_method_call(&mut self, call: &'ast StaticMethodCall<'arena>, (): &mut ()) {
        self.member_call(
            call.span(),
            call.class,
            &call.method,
            &call.argument_list,
            true,
        );
    }

    fn walk_out_instantiation(&mut self, n: &'ast Instantiation<'arena>, (): &mut ()) {
        let at = n.span();
        let args = n.argument_list.as_ref().map_or(0, |l| l.arguments.len());
        let mut dynamic = false;
        let class = match unparen(n.class) {
            Expression::Identifier(id) => self.c.class_like(&self.c.resolved(id)).found(),
            Expression::AnonymousClass(_) => return,
            e => {
                dynamic = !matches!(e, Expression::Self_(_) | Expression::Parent(_));
                match self.classes_of(n.class) {
                    None => {
                        self.points.push(Point::unknown(at));
                        return;
                    }
                    Some(k) if k.len() == 1 => Some(k[0]),
                    Some(_) => {
                        self.points.push(Point::implicit(at));
                        return;
                    }
                }
            }
        };
        let Some(class) = class else {
            self.points.push(Point::implicit(at));
            return;
        };
        let Some(constructor) = members::method(self.c, class, b"__construct") else {
            if dynamic && !class.flags.is_final() {
                self.points.push(Point::implicit(at));
            }
            return;
        };
        let callee = self.callee_of(constructor);
        if let Some(l) = &n.argument_list {
            let params = self.immediate_params(&callee);
            self.callbacks(l, &params);
        }
        if let Callee::Builtin { key, .. } = &callee
            && let Some(point) = self
                .date_extension(at, key, n.argument_list.as_ref())
                .or_else(|| self.literal_extension(at, key, n.argument_list.as_ref()))
        {
            self.points.extend(point);
            return;
        }
        let ty = (self.throw_type(&callee))
            .map(|t| t.map(|t| self.resolve_for_call(t, &callee, n.argument_list.as_ref())));
        match ty {
            Err(()) => self.points.push(Point::unknown(at)),
            Ok(Some(t)) => {
                if !t.is_void().yes() {
                    self.points.push(Point::explicit(at, t, true));
                }
            }
            Ok(None) => {
                let throwable_class = class.name.as_bytes().eq_ignore_ascii_case(b"Throwable")
                    || self
                        .c
                        .codebase
                        .is_instance_of(class.name.as_bytes(), b"Throwable");
                if self.in_throw == 0 || !throwable_class {
                    self.implicit(at);
                }
            }
        }
        let _ = args;
    }

    fn walk_anonymous_class(&mut self, a: &'ast AnonymousClass<'arena>, context: &mut ()) {
        if let Some(l) = &a.argument_list {
            self.walk_partial_argument_list(l, context);
        }
        for m in &a.members {
            if let ClassLikeMember::Method(m) = m
                && m.name.value.eq_ignore_ascii_case(b"__construct")
                && let MethodBody::Concrete(b) = &m.body
            {
                let mut inner = self.nested();
                inner.walk_block(b, &mut ());
                self.points.extend(inner.points);
            }
        }
    }

    fn walk_out_binary(&mut self, b: &'ast Binary<'arena>, (): &mut ()) {
        match b.operator {
            BinaryOperator::Division(_) | BinaryOperator::Modulo(_) => {
                match may_be_zero(self.c, b.rhs) {
                    Some(true) => self.points.push(Point::explicit(
                        b.span(),
                        Type::Object("DivisionByZeroError".into(), vec![], false),
                        false,
                    )),
                    Some(false) => {}
                    None => self.points.push(Point::unknown(b.span())),
                }
            }
            BinaryOperator::StringConcat(_) => {
                self.to_string(b.lhs);
                self.to_string(b.rhs);
            }
            _ => {}
        }
    }

    fn walk_in_assignment(&mut self, a: &'ast Assignment<'arena>, (): &mut ()) {
        if let AssignmentOperator::Assign(_) = a.operator
            && matches!(
                unparen(a.lhs),
                Expression::Access(Access::Property(_)) | Expression::ArrayAccess(_)
            )
        {
            self.writing.insert(unparen(a.lhs).span());
        }
    }
    fn walk_out_assignment(&mut self, a: &'ast Assignment<'arena>, (): &mut ()) {
        if let AssignmentOperator::Assign(_) = a.operator
            && let Some(points) = self.closure_points(a.rhs)
            && let Some(name) = self.c.type_of(a.rhs).and_then(closure_name)
        {
            self.closures.insert(name, points);
        }
        match a.operator {
            AssignmentOperator::Division(_) | AssignmentOperator::Modulo(_) => {
                match may_be_zero(self.c, a.rhs) {
                    Some(true) => self.points.push(Point::explicit(
                        a.span(),
                        Type::Object("DivisionByZeroError".into(), vec![], false),
                        false,
                    )),
                    Some(false) => {}
                    None => self.points.push(Point::unknown(a.span())),
                }
            }
            AssignmentOperator::Concat(_) => self.to_string(a.rhs),
            _ => {}
        }
        match unparen(a.lhs) {
            Expression::ArrayAccess(access) => {
                self.array_access(a.lhs.span(), access.array, "offsetSet");
            }
            Expression::ArrayAppend(append) => {
                self.array_access(a.lhs.span(), append.array, "offsetSet");
            }
            Expression::Access(Access::Property(p)) => {
                self.property_assignment(a, p.object, &p.property);
            }
            _ => {}
        }
    }

    fn walk_out_array_access(&mut self, a: &'ast ArrayAccess<'arena>, (): &mut ()) {
        if !self.writing.contains(&a.span()) {
            self.array_access(a.span(), a.array, "offsetGet");
        }
    }

    fn walk_in_construct(&mut self, k: &'ast Construct<'arena>, (): &mut ()) {
        if let Construct::Isset(i) = k {
            for v in &i.values {
                if let Expression::ArrayAccess(a) = unparen(v) {
                    self.writing.insert(a.span());
                }
            }
        }
    }

    fn walk_in_unset(&mut self, u: &'ast Unset<'arena>, (): &mut ()) {
        for v in &u.values {
            if let Expression::ArrayAccess(a) = unparen(v) {
                self.writing.insert(a.span());
            }
        }
    }

    fn walk_out_match(&mut self, m: &'ast Match<'arena>, (): &mut ()) {
        if !m.arms.iter().any(|a| matches!(a, MatchArm::Default(_))) && !self.c.exhaustive(m) {
            self.points.push(Point::explicit(
                m.span(),
                Type::Object("UnhandledMatchError".into(), vec![], false),
                false,
            ));
        }
    }

    fn walk_out_yield(&mut self, y: &'ast Yield<'arena>, (): &mut ()) {
        self.points.push(Point::implicit(y.span()));
    }

    fn walk_out_construct(&mut self, k: &'ast Construct<'arena>, (): &mut ()) {
        match k {
            Construct::Eval(_)
            | Construct::Include(_)
            | Construct::IncludeOnce(_)
            | Construct::Require(_)
            | Construct::RequireOnce(_) => self.points.push(Point::implicit(k.span())),
            Construct::Print(p) => self.to_string(p.value),
            Construct::Isset(i) => {
                for v in &i.values {
                    if let Expression::ArrayAccess(a) = unparen(v) {
                        self.array_access(v.span(), a.array, "offsetExists");
                    }
                }
            }
            _ => {}
        }
    }

    fn walk_out_unset(&mut self, u: &'ast Unset<'arena>, (): &mut ()) {
        for v in &u.values {
            if let Expression::ArrayAccess(a) = unparen(v) {
                self.array_access(v.span(), a.array, "offsetUnset");
            }
        }
    }

    fn walk_out_composite_string(&mut self, s: &'ast CompositeString<'arena>, (): &mut ()) {
        let parts = match s {
            CompositeString::ShellExecute(s) => &s.parts,
            CompositeString::Interpolated(s) => &s.parts,
            CompositeString::Document(s) => &s.parts,
        };
        for e in parts.iter().filter_map(super::casts::part) {
            self.to_string(e);
        }
    }

    fn walk_out_echo(&mut self, e: &'ast Echo<'arena>, (): &mut ()) {
        for v in &e.values {
            self.to_string(v);
        }
    }

    fn walk_out_unary_prefix(&mut self, u: &'ast UnaryPrefix<'arena>, (): &mut ()) {
        if let UnaryPrefixOperator::StringCast(..) = u.operator {
            self.to_string(u.operand);
        }
    }

    fn walk_out_foreach(&mut self, f: &'ast Foreach<'arena>, (): &mut ()) {
        let at = f.expression.span();
        let Some(t) = self.c.type_of(f.expression) else {
            self.points.push(Point::unknown(at));
            return;
        };
        if t.types
            .iter()
            .all(|a| matches!(a, TAtomic::Array(_) | TAtomic::Null | TAtomic::Scalar(_)))
        {
            return;
        }
        self.points.push(Point::unknown(at));
    }

    fn walk_out_property_access(&mut self, p: &'ast PropertyAccess<'arena>, (): &mut ()) {
        if !self.writing.contains(&p.span()) {
            self.property_hook(p.span(), p.object, &p.property, "get");
        }
    }
    fn walk_out_null_safe_property_access(
        &mut self,
        p: &'ast NullSafePropertyAccess<'arena>,
        (): &mut (),
    ) {
        self.property_hook(p.span(), p.object, &p.property, "get");
    }

    fn walk_closure(&mut self, _: &'ast Closure<'arena>, (): &mut ()) {}
    fn walk_arrow_function(&mut self, _: &'ast ArrowFunction<'arena>, (): &mut ()) {}
    fn walk_function(&mut self, _: &'ast Function<'arena>, (): &mut ()) {}
    fn walk_class(&mut self, _: &'ast Class<'arena>, (): &mut ()) {}
    fn walk_interface(&mut self, _: &'ast Interface<'arena>, (): &mut ()) {}
    fn walk_trait(&mut self, _: &'ast Trait<'arena>, (): &mut ()) {}
    fn walk_enum(&mut self, _: &'ast Enum<'arena>, (): &mut ()) {}
}

pub(in super::super) fn typed(program: &Program, wanted: bool) -> Vec<Span> {
    if !wanted {
        return Vec::new();
    }
    let mut t = Typed(Vec::new());
    t.walk_program(program, &mut ());
    t.0
}

struct Typed(Vec<Span>);

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Typed {
    fn walk_in_method_call(&mut self, c: &'ast MethodCall<'arena>, (): &mut ()) {
        self.0.push(c.object.span());
    }
    fn walk_in_null_safe_method_call(&mut self, c: &'ast NullSafeMethodCall<'arena>, (): &mut ()) {
        self.0.push(c.object.span());
    }
    fn walk_in_static_method_call(&mut self, c: &'ast StaticMethodCall<'arena>, (): &mut ()) {
        self.0.push(c.class.span());
    }
    fn walk_in_property_access(&mut self, p: &'ast PropertyAccess<'arena>, (): &mut ()) {
        self.0.push(p.object.span());
    }
    fn walk_in_null_safe_property_access(
        &mut self,
        p: &'ast NullSafePropertyAccess<'arena>,
        (): &mut (),
    ) {
        self.0.push(p.object.span());
    }
    fn walk_in_throw(&mut self, t: &'ast Throw<'arena>, (): &mut ()) {
        self.0.push(t.exception.span());
    }
    fn walk_in_function_call(&mut self, f: &'ast FunctionCall<'arena>, (): &mut ()) {
        if !matches!(f.function, Expression::Identifier(_)) {
            self.0.push(f.function.span());
        }
        self.0
            .extend(f.argument_list.arguments.iter().map(|a| a.value().span()));
    }
    fn walk_in_instantiation(&mut self, n: &'ast Instantiation<'arena>, (): &mut ()) {
        self.0.push(n.class.span());
    }
    fn walk_in_binary(&mut self, b: &'ast Binary<'arena>, (): &mut ()) {
        match b.operator {
            BinaryOperator::Division(_) | BinaryOperator::Modulo(_) => self.0.push(b.rhs.span()),
            BinaryOperator::StringConcat(_) => self.0.extend([b.lhs.span(), b.rhs.span()]),
            _ => {}
        }
    }
    fn walk_in_assignment(&mut self, a: &'ast Assignment<'arena>, (): &mut ()) {
        self.0.push(a.rhs.span());
    }
    fn walk_in_array_access(&mut self, a: &'ast ArrayAccess<'arena>, (): &mut ()) {
        self.0.push(a.array.span());
    }
    fn walk_in_array_append(&mut self, a: &'ast ArrayAppend<'arena>, (): &mut ()) {
        self.0.push(a.array.span());
    }
    fn walk_in_composite_string(&mut self, s: &'ast CompositeString<'arena>, (): &mut ()) {
        let parts = match s {
            CompositeString::ShellExecute(s) => &s.parts,
            CompositeString::Interpolated(s) => &s.parts,
            CompositeString::Document(s) => &s.parts,
        };
        self.0.extend(
            parts
                .iter()
                .filter_map(super::casts::part)
                .map(|e| e.span()),
        );
    }
    fn walk_in_echo(&mut self, e: &'ast Echo<'arena>, (): &mut ()) {
        self.0.extend(e.values.iter().map(|v| v.span()));
    }
    fn walk_in_print_construct(&mut self, p: &'ast PrintConstruct<'arena>, (): &mut ()) {
        self.0.push(p.value.span());
    }
    fn walk_in_unary_prefix(&mut self, u: &'ast UnaryPrefix<'arena>, (): &mut ()) {
        if let UnaryPrefixOperator::StringCast(..) = u.operator {
            self.0.push(u.operand.span());
        }
    }
    fn walk_in_foreach(&mut self, f: &'ast Foreach<'arena>, (): &mut ()) {
        self.0.push(f.expression.span());
    }
    fn walk_in_match(&mut self, m: &'ast Match<'arena>, (): &mut ()) {
        self.0.push(m.expression.span());
        for arm in &m.arms {
            if let MatchArm::Expression(a) = arm {
                self.0.extend(a.conditions.iter().map(|c| c.span()));
            }
        }
    }
}

/// The values of the one constant array `t` is, when it has no optional key: `getConstantArrays()` with
/// `getOptionalKeys() === []`.
fn single_shape(t: &Type) -> Option<Vec<Type>> {
    match t.constant_arrays().as_slice() {
        [shape] if shape.optional.is_empty() => Some(shape.values.clone()),
        _ => None,
    }
}

/// The fewest elements array `t` holds, for `IntegerRangeType::fromInterval($n, null)->isSuperTypeOf($t->getArraySize())`.
fn minimum_size(t: &Type) -> usize {
    let shapes = t.constant_arrays();
    if !shapes.is_empty() {
        return shapes
            .iter()
            .map(|s| s.values.len() - s.optional.len())
            .min()
            .unwrap_or(0);
    }
    usize::from(t.is_iterable_at_least_once().yes())
}

/// Whether `program` has a `try` statement.
pub(in super::super) fn has_try(program: &Program) -> bool {
    struct Found(bool);
    impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Found {
        fn walk_in_try(&mut self, _: &'ast Try<'arena>, (): &mut ()) {
            self.0 = true;
        }
    }
    let mut found = Found(false);
    found.walk_program(program, &mut ());
    found.0
}

/// `getConstantScalarValues()`: the constant scalars `t` is made of, or none.
fn constant_scalars(t: &Type) -> Vec<Type> {
    let scalar = |t: &Type| {
        matches!(
            t,
            Type::ConstInt(_)
                | Type::ConstFloat(_)
                | Type::ConstString(_)
                | Type::ConstBool(_)
                | Type::Null
        )
    };
    match t {
        Type::Union(members) if members.iter().all(scalar) => members.clone(),
        t if scalar(t) => vec![t.clone()],
        _ => Vec::new(),
    }
}

/// UnserializeFunctionThrowTypeExtension's `areOptionsValid()` and `allowsNoClasses()` on one options shape: `None`
/// when the options are invalid, else whether no class may be instantiated.
fn unserialize_options(shape: &pun_phpstan::types::ConstArray) -> Option<bool> {
    if shape.unsealed.is_some() {
        return None;
    }
    let entry = |name: &[u8]| {
        let i = shape
            .keys
            .iter()
            .position(|k| matches!(k, Type::ConstString(s) if s.as_slice() == name))?;
        Some((&shape.values[i], shape.optional.contains(&i)))
    };
    if let Some((classes, _)) = entry(b"allowed_classes")
        && !classes.is_boolean().yes()
        && !class_name_list(classes)
    {
        return None;
    }
    if let Some((depth, _)) = entry(b"max_depth")
        && !is_super_type_of(&Type::IntRange(Some(0), None), depth).yes()
    {
        return None;
    }
    Some(
        entry(b"allowed_classes").is_some_and(|(classes, optional)| {
            !optional
                && (*classes == Type::ConstBool(false)
                    || (classes.is_array().yes() && classes.is_iterable_at_least_once().no()))
        }),
    )
}

/// `isListOfClassNames()`: an array of constant class names, or an empty one.
fn class_name_list(t: &Type) -> bool {
    if !t.is_array().yes() {
        return false;
    }
    if t.is_iterable_at_least_once().no() {
        return true;
    }
    let value = t.iterable_value_type();
    let names = value.constant_strings();
    !names.is_empty()
        && value.is_string().yes()
        && names.iter().all(|n| {
            n.iter()
                .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'\\' || b >= 0x80)
        })
}
