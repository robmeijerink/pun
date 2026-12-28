//! The native types that Mago's native lane does not follow, for a project whose `treat-php-doc-types-as-certain` is
//! off, and for the comparison rules' tip that a PHPDoc type decided them when it is on. The lane ends at the first
//! loop, `&&` or call it cannot transfer; a condition rule that then read the full type would trust the PHPDoc.
//!
//! An expression no PHPDoc type reaches has the same type in both, so it gets its full type. One that a PHPDoc type
//! does reach gets the native type it was declared with, or none: the rules then report nothing.

use std::collections::{HashMap, HashSet};

use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::expander::{TypeExpansionOptions, expand_union};
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{get_false, get_mixed, get_true};
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{
    Access, ArrayElement, BinaryOperator, Call, ClassLikeMemberSelector, Expression, ForeachTarget,
    FunctionLikeParameterList, Identifier, Node, Statement, UnaryPrefixOperator, Variable,
};

use super::infer::Run;

/// `native` with the missing native types, the expressions a PHPDoc type surely reaches, and the PHPDoc type of the
/// parameters and properties read.
pub(super) fn complete(
    run: &Run,
    types: &HashMap<Span, TUnion>,
    mut native: HashMap<Span, TUnion>,
) -> (HashMap<Span, TUnion>, HashSet<Span>, HashMap<Span, TUnion>) {
    let mut walk = Walk {
        run,
        types,
        native: &mut native,
        reached: HashMap::new(),
        declared: HashMap::new(),
        classes: Vec::new(),
        fill: true,
    };
    let mut scope = Scope::default();
    walk.enter(&Node::Program(run.program), &mut scope);
    let reached = walk.reached.into_keys().collect();
    let declared = walk.declared;
    (native, reached, declared)
}

/// What a function body's variables hold, whatever the statement.
#[derive(Clone, Default)]
struct Scope {
    /// Variables a PHPDoc type reaches, with the native type of a parameter that is never written.
    documented: HashMap<Vec<u8>, Option<TUnion>>,
    /// Variables a PHPDoc type surely reaches: a parameter's `@param`, or one that is only given values that have one.
    reached: HashSet<Vec<u8>>,
    /// The `@param` type of a parameter that is never written.
    parameters: HashMap<Vec<u8>, TUnion>,
    /// The variables and properties the body gives a value.
    written: HashSet<Vec<u8>>,
}

struct Walk<'r, 'a, 'arena> {
    run: &'r Run<'a, 'arena>,
    types: &'r HashMap<Span, TUnion>,
    native: &'r mut HashMap<Span, TUnion>,
    /// Expressions whose full type a PHPDoc type surely makes differ from the native one, and whether through a PHPDoc
    /// tag rather than only a builtin function's refined result. A comparison the native types leave open only gets
    /// the treatPhpDocTypesAsCertain tip with one, since the native lane also ends where it cannot follow a narrowing.
    /// A builtin's result reaches no variable: Mago's builtin signatures are not PHPStan's native ones.
    reached: HashMap<Span, bool>,
    /// The PHPDoc type of each parameter and property read: the native lane may lose such a read, and with it the
    /// narrowing before it, which only shows as a full type other than this one.
    declared: HashMap<Span, TUnion>,
    classes: Vec<Vec<u8>>,
    fill: bool,
}

type Write<'ast, 'arena> = (Vec<Vec<u8>>, Option<&'ast Expression<'arena>>);

impl<'ast, 'arena> Walk<'_, '_, 'arena> {
    /// Walks a body with its own variables.
    fn enter(&mut self, body: &Node<'ast, 'arena>, scope: &mut Scope) {
        let mut writes = Vec::new();
        self.writes(body, true, &mut writes);
        let written: HashSet<Vec<u8>> = writes
            .iter()
            .flat_map(|(names, _)| names)
            .cloned()
            .collect();
        for (name, native) in &mut scope.documented {
            if written.contains(name) {
                *native = None;
            }
        }
        scope.reached.retain(|name| !written.contains(name));
        scope.parameters.retain(|name, _| !written.contains(name));
        scope.written = written;
        let fill = std::mem::replace(&mut self.fill, false);
        loop {
            let known = scope.documented.len();
            for (names, value) in &writes {
                if names.iter().all(|n| scope.documented.contains_key(n)) {
                    continue;
                }
                if value.is_none_or(|v| self.visit(&Node::Expression(v), scope)) {
                    for name in names {
                        scope.documented.entry(name.clone()).or_default();
                    }
                }
            }
            if scope.documented.len() == known {
                break;
            }
        }
        loop {
            let known = scope.reached.len();
            let mut values: HashMap<&Vec<u8>, bool> = HashMap::new();
            for (names, value) in &writes {
                let Some(value) = value else { continue };
                self.visit(&Node::Expression(value), scope);
                let reached = self.reached.get(&value.span()) == Some(&true);
                for name in names {
                    *values.entry(name).or_insert(true) &= reached;
                }
            }
            let reached = values.into_iter().filter(|(_, reached)| *reached);
            scope.reached.extend(reached.map(|(name, _)| name.clone()));
            if scope.reached.len() == known {
                break;
            }
        }
        self.fill = fill;
        for child in body.children() {
            self.visit(&child, scope);
        }
    }

    /// The variables and properties a body writes with the value they take their type from; none for one that takes it from `@var`.
    fn writes(&self, node: &Node<'ast, 'arena>, body: bool, out: &mut Vec<Write<'ast, 'arena>>) {
        match node {
            Node::Function(_)
            | Node::Method(_)
            | Node::PropertyHook(_)
            | Node::Closure(_)
            | Node::ArrowFunction(_)
                if !body =>
            {
                return;
            }
            Node::Statement(s) => self.var_tag(s, out),
            Node::Assignment(a) => out.push((targets(a.lhs), Some(a.rhs))),
            Node::Foreach(f) => {
                let names = match &f.target {
                    ForeachTarget::Value(v) => targets(v.value),
                    ForeachTarget::KeyValue(kv) => [targets(kv.key), targets(kv.value)].concat(),
                };
                out.push((names, Some(f.expression)));
            }
            _ => {}
        }
        for child in node.children() {
            self.writes(&child, false, out);
        }
    }

    fn var_tag(&self, s: &'ast Statement<'arena>, out: &mut Vec<Write<'ast, 'arena>>) {
        let contents = &self.run.file.contents;
        let Some(doc) = self
            .run
            .comments
            .php_doc_comment(contents, s.span().start.offset as usize)
            .filter(|doc| memchr::memmem::find(doc, b"var").is_some())
        else {
            return;
        };
        let named: Vec<Vec<u8>> = memchr::memchr_iter(b'$', doc)
            .map(|at| {
                let length = doc[at + 1..]
                    .iter()
                    .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b >= 0x80)
                    .count();
                doc[at..=at + length].to_vec()
            })
            .collect();
        if !named.is_empty() {
            out.push((named, None));
        } else if let Statement::Expression(e) = s
            && let Expression::Assignment(a) = e.expression
        {
            out.push((targets(a.lhs), None));
        }
    }

    /// Whether a PHPDoc type reaches the node's own type. Gives the expressions under it their native types.
    fn visit(&mut self, node: &Node<'ast, 'arena>, scope: &Scope) -> bool {
        let class = match node {
            Node::Class(c) => Some(self.resolved(c.name.span().start.offset, c.name.value)),
            Node::Interface(c) => Some(self.resolved(c.name.span().start.offset, c.name.value)),
            Node::Trait(c) => Some(self.resolved(c.name.span().start.offset, c.name.value)),
            Node::Enum(c) => Some(self.resolved(c.name.span().start.offset, c.name.value)),
            Node::AnonymousClass(c) => Some(
                mago_codex::get_anonymous_class_name(self.run.file, c.span())
                    .as_bytes()
                    .to_vec(),
            ),
            _ => None,
        };
        if let Some(class) = class {
            if self.fill {
                self.classes.push(class);
                self.children(node, scope);
                self.classes.pop();
            }
            return false;
        }
        match node {
            Node::Expression(e) => self.expression(e, scope),
            Node::Function(f) => {
                if self.fill {
                    let name = self.resolved(f.name.span().start.offset, f.name.value);
                    let function = self.run.codebase.get_function(&name);
                    self.function(node, &f.parameter_list, function, Scope::default());
                }
                false
            }
            Node::Method(m) => {
                if self.fill {
                    let method = self
                        .classes
                        .last()
                        .and_then(|class| self.run.codebase.get_method(class, m.name.value));
                    self.function(node, &m.parameter_list, method, Scope::default());
                }
                false
            }
            Node::Closure(f) => {
                self.closure(node, f.span(), &f.parameter_list, scope);
                false
            }
            Node::ArrowFunction(f) => {
                self.closure(node, f.span(), &f.parameter_list, scope);
                false
            }
            Node::PropertyHook(_) => {
                if self.fill {
                    self.enter(node, &mut Scope::default());
                }
                false
            }
            _ => self.children(node, scope),
        }
    }

    fn children(&mut self, node: &Node<'ast, 'arena>, scope: &Scope) -> bool {
        node.children()
            .iter()
            .fold(false, |any, child| self.visit(child, scope) | any)
    }

    fn closure(
        &mut self,
        node: &Node<'ast, 'arena>,
        span: Span,
        parameters: &FunctionLikeParameterList<'arena>,
        scope: &Scope,
    ) {
        if self.fill {
            let function = self.run.codebase.get_closure_at(self.run.file, span);
            self.function(node, parameters, function, scope.clone());
        }
    }

    fn function(
        &mut self,
        node: &Node<'ast, 'arena>,
        parameters: &FunctionLikeParameterList<'arena>,
        function: Option<&FunctionLikeMetadata>,
        mut scope: Scope,
    ) {
        // a closure's parameter takes its full type from the callable it is passed for, and its native one from the hint
        let closure = matches!(node, Node::Closure(_) | Node::ArrowFunction(_));
        for (i, parameter) in parameters.parameters.iter().enumerate() {
            let name = parameter.variable.name;
            let known = function.and_then(|f| f.parameters.get(i));
            scope.documented.remove(name);
            scope.reached.remove(name);
            scope.parameters.remove(name);
            let native = known.and_then(|p| p.type_declaration_metadata.as_ref());
            let documented = known.is_none_or(|p| from_doc(p.type_metadata.as_ref(), native));
            if closure || documented {
                // PHPStan gives an unhinted closure parameter the inferred type natively too
                let native = if parameter.is_variadic() || (closure && native.is_none()) {
                    None
                } else {
                    self.declared_or_mixed(native)
                };
                scope.documented.insert(name.to_vec(), native);
            }
            if !closure
                && documented
                && let Some(ty) = known.and_then(|p| p.type_metadata.as_ref())
            {
                scope.reached.insert(name.to_vec());
                scope
                    .parameters
                    .insert(name.to_vec(), ty.type_union.clone());
            }
        }
        self.enter(node, &mut scope);
    }

    fn resolved(&self, offset: u32, name: &[u8]) -> Vec<u8> {
        self.run
            .names
            .resolve(&offset)
            .map_or_else(|| name.to_vec(), <[u8]>::to_vec)
    }

    fn expression(&mut self, e: &'ast Expression<'arena>, scope: &Scope) -> bool {
        let node = Node::Expression(e);
        let (documented, native, reached) = match e {
            Expression::Variable(Variable::Direct(v)) => match scope.documented.get(v.name) {
                Some(native) => {
                    if let Some(declared) = scope.parameters.get(v.name) {
                        self.declared.insert(e.span(), declared.clone());
                    }
                    (
                        true,
                        native.clone(),
                        scope.reached.contains(v.name).then_some(true),
                    )
                }
                None => (false, None, None),
            },
            Expression::Assignment(a) if a.operator.is_assign() => {
                self.visit(&Node::Expression(a.lhs), scope);
                let documented = self.visit(&Node::Expression(a.rhs), scope);
                (
                    documented,
                    self.of(a.rhs).cloned(),
                    self.reached.get(&a.rhs.span()).copied(),
                )
            }
            Expression::Parenthesized(p) => {
                let documented = self.visit(&Node::Expression(p.expression), scope);
                let reached = self.reached.get(&p.expression.span()).copied();
                (documented, self.of(p.expression).cloned(), reached)
            }
            Expression::Instantiation(_) => {
                self.children(&node, scope);
                (false, None, None)
            }
            Expression::Call(call) => {
                self.children(&node, scope);
                self.call(call, e.span())
            }
            Expression::Access(access) => {
                let inside = self.children(&node, scope);
                self.access(access, e.span(), inside, scope)
            }
            _ => {
                let documented = self.children(&node, scope);
                // the expression's node, then its operands
                let reached = node
                    .children()
                    .iter()
                    .flat_map(Node::children)
                    .filter_map(|child| match child {
                        Node::Expression(c) => self.reached.get(&c.span()).copied(),
                        _ => None,
                    })
                    .reduce(|a, b| a || b);
                (documented, self.condition(e), reached)
            }
        };
        if let Some(doc) = reached {
            self.reached.insert(e.span(), doc);
        }
        if self.fill && !self.native.contains_key(&e.span()) {
            let ty = if documented {
                native
            } else {
                self.types.get(&e.span()).cloned()
            };
            if let Some(ty) = ty {
                self.native.insert(e.span(), ty);
            }
        }
        documented
    }

    fn of(&self, e: &Expression) -> Option<&TUnion> {
        self.native.get(&e.span())
    }

    fn truth(&self, e: &Expression) -> Option<bool> {
        let t = self.of(e).filter(|t| !t.is_never())?;
        if t.is_always_truthy() {
            Some(true)
        } else {
            t.is_always_falsy().then_some(false)
        }
    }

    fn condition(&self, e: &Expression) -> Option<TUnion> {
        let value = match e {
            Expression::UnaryPrefix(u) if matches!(u.operator, UnaryPrefixOperator::Not(_)) => {
                !self.truth(u.operand)?
            }
            Expression::Binary(b) => {
                let decides = match b.operator {
                    BinaryOperator::And(_) | BinaryOperator::LowAnd(_) => false,
                    BinaryOperator::Or(_) | BinaryOperator::LowOr(_) => true,
                    _ => return None,
                };
                match (self.truth(b.lhs), self.truth(b.rhs)) {
                    (Some(l), _) if l == decides => decides,
                    (_, Some(r)) if r == decides => decides,
                    (Some(_), Some(_)) => !decides,
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(if value { get_true() } else { get_false() })
    }

    fn call(&self, call: &Call<'arena>, span: Span) -> (bool, Option<TUnion>, Option<bool>) {
        let function = match call {
            Call::Function(f) => {
                let Expression::Identifier(name) = f.function else {
                    return (true, None, None);
                };
                // PHPStan reads a builtin's native return type without its dynamic return type extensions
                // (FuncCallHandler::resolveReturnType()), so `count($array)` is a native `int`
                self.called(name)
            }
            Call::Method(m) => self.method(m.object, &m.method),
            Call::NullSafeMethod(_) => return (true, None, None),
            Call::StaticMethod(m) => self.method(m.class, &m.method),
        };
        let Some(function) = function else {
            return (true, None, None);
        };
        let native = function.return_type_declaration_metadata.as_ref();
        let user = function.flags.is_user_defined();
        if !from_doc(function.return_type_metadata.as_ref(), native) && user {
            return (false, None, None);
        }
        let declared = self.declared_or_mixed(native);
        // a builtin function's extension-typed result; a builtin method's full type may only be narrowed
        let reached = user
            || (matches!(call, Call::Function(_))
                && self
                    .types
                    .get(&span)
                    .zip(declared.as_ref())
                    .is_some_and(|(full, native)| full.get_id() != native.get_id()));
        (true, declared, reached.then_some(user))
    }

    fn called(&self, name: &Identifier<'arena>) -> Option<&FunctionLikeMetadata> {
        let resolved = self.resolved(name.span().start.offset, name.value());
        self.run.codebase.get_function(&resolved).or_else(|| {
            let short = resolved.rsplit(|b| *b == b'\\').next()?;
            self.run.codebase.get_function(short)
        })
    }

    /// The class of a receiver whose class the native types know too.
    fn receiver(&self, e: &Expression) -> Option<Vec<u8>> {
        match e {
            Expression::Variable(Variable::Direct(v)) if v.name == b"$this" => {
                self.classes.last().cloned()
            }
            Expression::Self_(_) | Expression::Static(_) => self.classes.last().cloned(),
            Expression::Parent(_) => {
                let class = self.run.codebase.get_class_like(self.classes.last()?)?;
                Some(class.direct_parent_class?.as_bytes().to_vec())
            }
            Expression::Identifier(id) => Some(self.resolved(id.span().start.offset, id.value())),
            _ => {
                let [TAtomic::Object(TObject::Named(object))] = self.of(e)?.types.as_ref() else {
                    return None;
                };
                Some(object.name.as_bytes().to_vec())
            }
        }
    }

    fn method(
        &self,
        on: &Expression,
        name: &ClassLikeMemberSelector,
    ) -> Option<&FunctionLikeMetadata> {
        let ClassLikeMemberSelector::Identifier(name) = name else {
            return None;
        };
        let class = self.receiver(on)?;
        self.run
            .codebase
            .get_declaring_method(&class, name.value)
            .filter(|f| !f.flags.is_magic_method())
    }

    fn access(
        &mut self,
        access: &Access<'arena>,
        span: Span,
        inside: bool,
        scope: &Scope,
    ) -> (bool, Option<TUnion>, Option<bool>) {
        let (on, name) = match access {
            Access::Property(p) => match &p.property {
                ClassLikeMemberSelector::Identifier(name) => {
                    (p.object, [b"$".as_slice(), name.value].concat())
                }
                _ => return (true, None, None),
            },
            Access::StaticProperty(p) => match &p.property {
                Variable::Direct(name) => (p.class, name.name.to_vec()),
                _ => return (true, None, None),
            },
            Access::NullSafeProperty(_) => return (true, None, None),
            Access::ClassConstant(_) => return (inside, None, None),
        };
        let codebase = self.run.codebase;
        let property = self.receiver(on).and_then(|class| {
            let declaring = codebase.get_declaring_property_class(&class, &name)?;
            codebase
                .get_class_like(declaring.as_bytes())?
                .properties
                .get(&mago_word::word(&name))
        });
        let Some(property) = property else {
            return (true, None, None);
        };
        let native = property.type_declaration_metadata.as_ref();
        if !from_doc(property.type_metadata.as_ref(), native) {
            return (false, None, None);
        }
        let mut reached = true;
        if let Some(documented) = &property.type_metadata {
            let mut documented = documented.type_union.clone();
            expand_union(codebase, &mut documented, &TypeExpansionOptions::default());
            // the body gave it a value no PHPDoc type reaches, and it does not have its own type again
            let written = property_key(&name);
            reached = !scope.written.contains(&written)
                || scope.reached.contains(&written)
                || self
                    .types
                    .get(&span)
                    .is_some_and(|t| t.get_id() == documented.get_id());
            self.declared.insert(span, documented);
        }
        (
            true,
            self.declared_or_mixed(native),
            reached.then_some(true),
        )
    }

    /// The native type of a declaration: `mixed` without a hint.
    fn declared_or_mixed(&self, declared: Option<&TypeMetadata>) -> Option<TUnion> {
        declared.map_or_else(|| Some(get_mixed()), |t| self.declared(t))
    }

    /// A declared type as the native types hold it: without the template parameters the expansion fills. None for
    /// `static`, whose class only the call knows.
    fn declared(&self, declared: &TypeMetadata) -> Option<TUnion> {
        let mut ty = declared.type_union.clone();
        expand_union(self.run.codebase, &mut ty, &TypeExpansionOptions::default());
        for atomic in ty.types.to_mut() {
            if let TAtomic::Object(TObject::Named(object)) = atomic {
                if object.is_static {
                    return None;
                }
                object.type_parameters = None;
            }
        }
        Some(ty)
    }
}

/// Whether the type is another one than the declared: a PHPDoc that repeats the declaration changes nothing.
fn from_doc(ty: Option<&TypeMetadata>, native: Option<&TypeMetadata>) -> bool {
    let Some(ty) = ty else {
        return false;
    };
    if !ty.from_docblock {
        return false;
    }
    let native = native.map_or_else(get_mixed, |t| t.type_union.clone());
    ty.type_union.get_id() != native.get_id()
}

/// What [`Scope`] calls the property `name`, whatever the object: a variable can have the same name.
fn property_key(name: &[u8]) -> Vec<u8> {
    [b"->".as_slice(), name].concat()
}

/// The variables and properties an assignment to `e` writes, through offsets and lists.
fn targets(e: &Expression) -> Vec<Vec<u8>> {
    let list = |elements: &[ArrayElement]| {
        elements
            .iter()
            .flat_map(|element| match element {
                ArrayElement::KeyValue(e) => targets(e.value),
                ArrayElement::Value(e) => targets(e.value),
                ArrayElement::Variadic(e) => targets(e.value),
                ArrayElement::Missing(_) => Vec::new(),
            })
            .collect()
    };
    match e {
        Expression::Variable(Variable::Direct(v)) => vec![v.name.to_vec()],
        Expression::Access(Access::Property(p)) => match &p.property {
            ClassLikeMemberSelector::Identifier(name) => {
                vec![property_key(&[b"$".as_slice(), name.value].concat())]
            }
            _ => Vec::new(),
        },
        Expression::Access(Access::StaticProperty(p)) => match &p.property {
            Variable::Direct(name) => vec![property_key(name.name)],
            _ => Vec::new(),
        },
        Expression::ArrayAccess(a) => targets(a.array),
        Expression::ArrayAppend(a) => targets(a.array),
        Expression::UnaryPrefix(u) => targets(u.operand),
        Expression::Array(a) => list(a.elements.nodes),
        Expression::LegacyArray(a) => list(a.elements.nodes),
        Expression::List(a) => list(a.elements.nodes),
        _ => Vec::new(),
    }
}
