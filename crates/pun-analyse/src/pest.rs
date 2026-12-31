//! pestphp/pest-plugin-phpstan's `TestClosureThisTypeExtension`, on with `[extensions] pest = "on"`
//! (`pun_config::extensions::PEST`).
//!
//! Pest declares `@param-closure-this TestCall` on `test()`, `it()`, `describe()` and the hooks, so without the
//! extension `$this` in a test is `Pest\PendingCalls\TestCall`, which knows none of the test case's methods. At run
//! time `$this` is the test case the file is bound to, so the extension types it as that class, as
//! `PestTestCaseType::resolve()` does: the class `uses(X::class)` or `pest()->extend(X::class)` binds in the test file
//! itself, else the one `tests/Pest.php` binds to the file's directory with `->in(...)` or, without it, to every file,
//! else `PHPUnit\Framework\TestCase`. The methods of the traits bound next to it are its own
//! (`PestTestCaseWithTraitsType`).
//!
//! `test()` without arguments is that test case too, in a file bound to a class (`TestFunctionReturnTypeExtension`).
//!
//! It also ports `TestCaseDynamicPropertyTypeExtension` with `PestHookPropertyReader`: `$this->name` read in a test is
//! the union of the types assigned to it in the file's `beforeEach()` closures, when the class doesn't declare it.
//! `beforeEach()` is analysed before the tests that follow it, so a test reads what its hooks assigned.
//!
//! `Expect` ports the type of `expect()`, `Expectations` the class of an assertion on it, of `->not` and of a
//! higher-order expectation (`expect($user)->name->toBe('Nuno')`), and `has_expectation_property()` the properties an
//! expectation has.
//!
//! Not ported: a `beforeEach()` that comes after the tests that read its properties, or in `tests/Pest.php`, and the
//! plugin's rules and the narrowing of the expectation's value.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use mago_allocator::LocalArena;
use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_analyzer::plugin::{
    ExpressionHook, ExpressionHookResult, HookContext, HookResult, PluginRegistry,
};
use mago_analyzer::settings::Settings;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::expander::{StaticClassType, TypeExpansionOptions, expand_union};
use mago_codex::ttype::template::{TemplateResult, inferred_type_replacer};
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{
    combine_union_types, get_bool, get_explicit_mixed, get_float, get_int, get_mixed, get_null,
    get_specialized_template_type, get_string, wrap_atomic,
};
use mago_database::file::{File, FileType};
use mago_names::ResolvedNames;
use mago_names::resolver::NameResolver;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{
    Access, Argument, ArgumentList, BinaryOperator, Call, ClassLikeConstantSelector,
    ClassLikeMemberSelector, Expression, Literal, MagicConstant, Program, Statement, Variable,
};
use mago_syntax::parser::parse_file;
use mago_word::word;
use pun_phpstan::types::Type;
use pun_phpstan::{Array, Value};

use crate::Project;
use crate::laravel::{ModelAttributes, Models, enum_property};
use crate::rules::method_type;

/// The class `$this` is when no binding covers a file.
const DEFAULT_TEST_CASE: &str = "PHPUnit\\Framework\\TestCase";

/// The functions whose closure `TestClosureThisTypeExtension` types: `PEST_TEST_FUNCTIONS` and `PEST_HOOK_FUNCTIONS`.
const FUNCTIONS: &[&[u8]] = &[
    b"it",
    b"test",
    b"describe",
    b"beforeEach",
    b"afterEach",
    b"beforeAll",
    b"afterAll",
];

/// One `->in()` target of a binding: the path's components, where `*` matches any one directory name.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Target(Vec<String>);

impl Target {
    fn of(path: &Path) -> Target {
        let mut parts: Vec<String> = Vec::new();
        for component in path.components() {
            match component {
                Component::ParentDir => {
                    parts.pop();
                }
                Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
                Component::RootDir | Component::Prefix(_) | Component::CurDir => {}
            }
        }
        Target(parts)
    }

    /// Whether `file` is this target or lies under it.
    fn covers(&self, file: &Target) -> bool {
        file.0.len() >= self.0.len()
            && (self.0.iter().zip(&file.0)).all(|(pattern, part)| pattern == "*" || pattern == part)
    }
}

/// The classes and traits one `uses(...)` or `pest()` chain binds, to its `->in()` targets or, without `->in()`, to
/// the whole file (every file, in `tests/Pest.php`).
#[derive(Clone, Debug)]
struct Chain {
    names: Vec<String>,
    targets: Option<Vec<Target>>,
}

/// What `tests/Pest.php` binds.
type Bindings = Vec<Chain>;

/// The test case a file's test and hook closures are bound to.
#[derive(Clone, Debug)]
pub(crate) struct TestCase {
    pub(crate) class: String,
    /// Whether a binding names the class: `PestTestCaseType::resolveIfClassBound()`.
    pub(crate) class_bound: bool,
    /// The traits bound to it, whose methods Pest gives the generated class.
    pub(crate) traits: Vec<String>,
}

/// On with the switch.
#[derive(Clone, Debug)]
pub struct Pest {
    bindings: Arc<Bindings>,
    /// The attributes of the models, with the Laravel extension on: what a higher-order expectation reads of one.
    pub(crate) models: Arc<Models>,
}

impl Pest {
    /// On when the parameters hold the `pest` structure `pun_config` writes with the switch.
    pub fn from_params(root: &Path, params: &Array) -> Option<Pest> {
        params.get_str("pest").and_then(Value::as_array)?;
        let path = root.join("tests/Pest.php");
        let contents = std::fs::read(&path).unwrap_or_default();
        Some(Pest {
            bindings: Arc::new(read_bindings(&path, &contents)),
            models: Arc::default(),
        })
    }

    /// The classes and traits `tests/Pest.php` binds.
    pub(crate) fn bound_classes(&self) -> impl Iterator<Item = &str> {
        (self.bindings.iter()).flat_map(|chain| chain.names.iter().map(String::as_str))
    }
}

/// The class names `uses(...)`, `->extend(...)` or `->use(...)` names as `X::class` or a string.
fn class_arguments(names: &ResolvedNames<'_>, arguments: &ArgumentList<'_>) -> Vec<String> {
    (arguments.arguments.iter())
        .filter_map(|argument| match argument {
            Argument::Positional(p) if p.ellipsis.is_none() => Some(p.value),
            _ => None,
        })
        .filter_map(|value| match value {
            Expression::Access(Access::ClassConstant(access))
                if matches!(&access.constant, ClassLikeConstantSelector::Identifier(id) if id.value.eq_ignore_ascii_case(b"class")) =>
            {
                let Expression::Identifier(class) = access.class else {
                    return None;
                };
                Some(String::from_utf8_lossy(names.get(&class.span())).into_owned())
            }
            Expression::Literal(Literal::String(s)) => {
                Some(String::from_utf8_lossy(s.value?).trim_start_matches('\\').to_string())
            }
            _ => None,
        })
        .collect()
}

/// A path argument of `->in()`: a string, or `__DIR__` joined to one. Relative paths are relative to `dir`.
fn path_argument(dir: &Path, value: &Expression<'_>) -> Option<PathBuf> {
    match value {
        Expression::Literal(Literal::String(s)) => {
            let path = Path::new(std::str::from_utf8(s.value?).ok()?);
            Some(if path.is_absolute() {
                path.to_path_buf()
            } else {
                dir.join(path)
            })
        }
        Expression::MagicConstant(MagicConstant::Directory(_)) => Some(dir.to_path_buf()),
        Expression::Binary(binary)
            if matches!(binary.operator, BinaryOperator::StringConcat(_)) =>
        {
            let left = path_argument(dir, binary.lhs)?;
            let Expression::Literal(Literal::String(s)) = binary.rhs else {
                return None;
            };
            let right = std::str::from_utf8(s.value?).ok()?;
            Some(PathBuf::from(format!("{}{right}", left.display())))
        }
        _ => None,
    }
}

/// Reads one link of a chain into `chain`, its object first; false when the chain starts with neither `uses()` nor
/// `pest()`.
fn read_chain(
    names: &ResolvedNames<'_>,
    dir: &Path,
    expression: &Expression<'_>,
    chain: &mut Chain,
) -> bool {
    match expression {
        Expression::Call(Call::Function(call)) => {
            let Expression::Identifier(function) = call.function else {
                return false;
            };
            let name = function.value().rsplit(|b| *b == b'\\').next();
            if name.is_some_and(|name| name.eq_ignore_ascii_case(b"uses")) {
                chain.names = class_arguments(names, &call.argument_list);
                return true;
            }
            name.is_some_and(|name| name.eq_ignore_ascii_case(b"pest"))
        }
        Expression::Call(Call::Method(call)) => {
            if !read_chain(names, dir, call.object, chain) {
                return false;
            }
            let ClassLikeMemberSelector::Identifier(method) = &call.method else {
                return true;
            };
            let is = |name: &[u8]| method.value.eq_ignore_ascii_case(name);
            if is(b"in") {
                let targets = (call.argument_list.arguments.iter())
                    .filter_map(|argument| path_argument(dir, argument.value()))
                    .map(|target| Target::of(&target));
                chain.targets.get_or_insert_default().extend(targets);
            } else if is(b"extend") || is(b"extends") || is(b"use") || is(b"uses") {
                (chain.names).extend(class_arguments(names, &call.argument_list));
            }
            true
        }
        _ => false,
    }
}

/// The bindings of the file at `path`: each top-level `uses(...)` or `pest()` chain that names a class.
fn read_bindings(path: &Path, contents: &[u8]) -> Bindings {
    let calls = |name: &[u8]| memchr::memmem::find(contents, name).is_some();
    if !calls(b"uses") && !calls(b"pest") {
        return Vec::new();
    }
    let dir = path.parent().unwrap_or(Path::new("/"));
    let file = File::new(
        std::borrow::Cow::Owned(path.to_string_lossy().into_owned().into_bytes()),
        FileType::Host,
        Some(path.to_path_buf()),
        std::borrow::Cow::Owned(contents.to_vec()),
    );
    let arena = LocalArena::new();
    let program: &Program<'_> = parse_file(&arena, &file);
    let names = NameResolver::new(&arena).resolve(program);
    let namespaced = (program.statements.iter()).flat_map(|statement| match statement {
        Statement::Namespace(namespace) => namespace.statements().as_slice(),
        statement => std::slice::from_ref(statement),
    });
    namespaced
        .filter_map(|statement| {
            let Statement::Expression(statement) = statement else {
                return None;
            };
            let mut chain = Chain {
                names: Vec::new(),
                targets: None,
            };
            let bound = read_chain(&names, dir, statement.expression, &mut chain);
            (bound && !chain.names.is_empty()).then_some(chain)
        })
        .collect()
}

/// `PestTestCaseType::partition()`: the classes among `names`, and the traits; an unknown name is neither.
fn partition<'n>(
    codebase: &CodebaseMetadata,
    names: impl Iterator<Item = &'n String>,
) -> (Vec<&'n String>, Vec<&'n String>) {
    names
        .filter(|name| codebase.get_class_like(name.as_bytes()).is_some())
        .partition(|name| !codebase.trait_exists(name.as_bytes()))
}

/// The test case the file at `path` is bound to: `PestTestCaseType::resolve()`.
fn test_case(
    bindings: &Bindings,
    path: &Path,
    contents: &[u8],
    codebase: &CodebaseMetadata,
) -> TestCase {
    let own = read_bindings(path, contents);
    let own = own.iter().filter(|chain| chain.targets.is_none());
    let (mut classes, own_traits) = partition(codebase, own.flat_map(|chain| &chain.names));
    let mut traits = Vec::new();
    if classes.is_empty() {
        let file = Target::of(path);
        let everywhere = bindings.iter().filter(|chain| chain.targets.is_none());
        let here = (bindings.iter())
            .filter(|chain| (chain.targets.iter().flatten()).any(|target| target.covers(&file)));
        let names = everywhere.chain(here).flat_map(|chain| &chain.names);
        (classes, traits) = partition(codebase, names);
    }
    traits.extend(own_traits);
    // Without traits, `TypeCombinator::intersect()` keeps the narrowest class.
    let narrowest = (classes.iter()).find(|class| {
        traits.is_empty()
            && (classes.iter())
                .all(|other| codebase.is_instance_of(class.as_bytes(), other.as_bytes()))
    });
    let class = narrowest.or(classes.first());
    TestCase {
        class: class
            .map_or(DEFAULT_TEST_CASE, |class| class.as_str())
            .to_string(),
        class_bound: class.is_some(),
        traits: traits.into_iter().cloned().collect(),
    }
}

impl TestCase {
    /// The bound trait that declares `method`, when the class has no such method itself.
    pub(crate) fn trait_with_method(
        &self,
        codebase: &CodebaseMetadata,
        class: &[u8],
        method: &[u8],
    ) -> Option<&str> {
        if !class.eq_ignore_ascii_case(self.class.as_bytes())
            || codebase.method_exists(class, method)
        {
            return None;
        }
        (self.traits.iter())
            .find(|name| codebase.method_exists(name.as_bytes(), method))
            .map(String::as_str)
    }
}

impl Pest {
    /// The test case `$this` is in the file's test and hook closures.
    pub(crate) fn test_case(
        &self,
        path: &Path,
        contents: &[u8],
        codebase: &CodebaseMetadata,
    ) -> TestCase {
        test_case(&self.bindings, path, contents, codebase)
    }

    /// Whether `function` is one whose closure Pest binds to the test case.
    pub(crate) fn binds_closure(function: &str) -> bool {
        let name = function.rsplit('\\').next().unwrap_or(function);
        FUNCTIONS
            .iter()
            .any(|f| name.as_bytes().eq_ignore_ascii_case(f))
    }
}

/// One file's test case, found when the file first needs it.
struct FileTestCase {
    bindings: Arc<Bindings>,
    found: OnceLock<Option<TestCase>>,
}

impl FileTestCase {
    fn get(&self, context: &ProviderContext<'_, '_, '_>) -> Option<&TestCase> {
        let find = || {
            let file = context.source_file();
            let path = file.path.as_deref()?;
            Some(test_case(
                &self.bindings,
                path,
                &file.contents,
                context.codebase(),
            ))
        };
        self.found.get_or_init(find).as_ref()
    }
}

fn object_type(class: &str) -> TUnion {
    let object = TNamedObject::new(word(class.as_bytes()));
    wrap_atomic(TAtomic::Object(TObject::Named(object)))
}

/// `$this` in the test and hook closures of a file (`TestClosureThisTypeExtension`), and what `test()` returns.
struct ClosureThis(Arc<FileTestCase>);

impl Provider for ClosureThis {
    fn meta() -> &'static ProviderMeta
    where
        Self: Sized,
    {
        static META: ProviderMeta = ProviderMeta::new(
            "pest-closure-this",
            "Pest test closure $this",
            "Types $this in Pest test and hook closures as the bound test case",
        );
        &META
    }
}

impl FunctionReturnTypeProvider for ClosureThis {
    fn targets() -> FunctionTarget
    where
        Self: Sized,
    {
        FunctionTarget::exact_multiple(FUNCTIONS)
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let name = invocation.function_name();
        if !invocation.has_no_arguments() || !name.eq_ignore_ascii_case("test") {
            return None;
        }
        let test_case = self.0.get(context).filter(|case| case.class_bound)?;
        let this = context.get_variable_type(b"$this");
        let this = this.filter(|this| test_case_object(this, context.codebase()).is_some());
        Some(this.map_or_else(|| object_type(&test_case.class), |this| (**this).clone()))
    }

    fn get_parameter_closure_this_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        _: &InvocationInfo<'_, '_, '_>,
        parameter: &[u8],
    ) -> Option<TUnion> {
        if parameter.strip_prefix(b"$").unwrap_or(parameter) != b"closure" {
            return None;
        }
        Some(object_type(&self.0.get(context)?.class))
    }
}

/// `PestFunctionReturnTypeExtension`: `expect($value)` is on the type of `$value`, without the `null` of its PHPDoc.
struct Expect;

impl Provider for Expect {
    fn meta() -> &'static ProviderMeta
    where
        Self: Sized,
    {
        static META: ProviderMeta = ProviderMeta::new(
            "pest-expect",
            "Pest expect()",
            "Types Pest's expect() as the expectation on its argument",
        );
        &META
    }
}

impl FunctionReturnTypeProvider for Expect {
    fn targets() -> FunctionTarget
    where
        Self: Sized,
    {
        FunctionTarget::Exact(b"expect")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let value = match invocation.get_argument(0, &[b"value"]) {
            Some(value) => context.get_expression_type(value)?.clone(),
            None => get_null(),
        };
        Some(object(EXPECTATION, vec![value]))
    }
}

/// The property `$this->name` names, when the expression is one.
fn this_property<'a>(expression: &'a Expression<'_>) -> Option<&'a [u8]> {
    let Expression::Access(Access::Property(access)) = expression else {
        return None;
    };
    let Expression::Variable(Variable::Direct(variable)) = access.object else {
        return None;
    };
    let ClassLikeMemberSelector::Identifier(name) = &access.property else {
        return None;
    };
    (variable.name == b"$this").then_some(name.value)
}

/// The object `ty` is, when its class is a PHPUnit test case.
fn test_case_object<'t>(ty: &'t TUnion, codebase: &CodebaseMetadata) -> Option<&'t TNamedObject> {
    let [TAtomic::Object(TObject::Named(object))] = ty.types.as_ref() else {
        return None;
    };
    codebase
        .is_instance_of(object.name.as_bytes(), DEFAULT_TEST_CASE.as_bytes())
        .then_some(object)
}

/// The members of a file's test case that its class does not declare. A property has the types the file's
/// `beforeEach()` closures assign to it (`TestCaseDynamicPropertyTypeExtension` reading `PestHookPropertyReader`), or
/// is mixed, as `universalObjectCratesClasses` holds the test case. A method of a trait bound to the test case returns
/// what the trait declares (`PestTestCaseWithTraitsType::getMethod()`).
struct TestCaseMembers {
    test_case: Arc<FileTestCase>,
    hooks: Mutex<Vec<Span>>,
    assigned: Mutex<HashMap<Vec<u8>, TUnion>>,
}

impl TestCaseMembers {
    fn in_hook(&self, span: Span) -> bool {
        (self.hooks.lock().expect("not poisoned").iter()).any(|hook| {
            hook.file_id == span.file_id && hook.start <= span.start && span.end <= hook.end
        })
    }

    /// Adds the type of `$this->name = $value` in a `beforeEach()` closure to what the hooks assign.
    fn assign(&self, name: &[u8], ty: &TUnion, codebase: &CodebaseMetadata) {
        if ty.is_mixed() || ty.is_never() {
            return;
        }
        (self.assigned.lock().expect("not poisoned"))
            .entry(name.to_vec())
            .and_modify(|previous| {
                *previous = combine_union_types(previous, ty, codebase, CombinerOptions::default());
            })
            .or_insert_with(|| ty.clone());
    }

    fn property_type(
        &self,
        name: &[u8],
        object: &TNamedObject,
        codebase: &CodebaseMetadata,
    ) -> Option<TUnion> {
        let variable = [b"$", name].concat();
        if codebase.property_exists(object.name.as_bytes(), &variable) {
            return None;
        }
        let assigned = self.assigned.lock().expect("not poisoned");
        Some(assigned.get(name).cloned().unwrap_or_else(get_mixed))
    }

    fn method_type(
        &self,
        name: &[u8],
        object: &TNamedObject,
        codebase: &CodebaseMetadata,
    ) -> Option<TUnion> {
        // `ClosureThis` found the test case when it typed the object.
        let test_case = self.test_case.found.get()?.as_ref()?;
        let bound = test_case.trait_with_method(codebase, object.name.as_bytes(), name)?;
        let method = codebase.get_declaring_method(bound.as_bytes(), name)?;
        let Some(returned) = &method.return_type_metadata else {
            return Some(get_mixed());
        };
        let mut ty = returned.type_union.clone();
        let options = TypeExpansionOptions {
            self_class: Some(object.name),
            static_class_type: StaticClassType::Object(TObject::Named(object.clone())),
            ..Default::default()
        };
        expand_union(codebase, &mut ty, &options);
        Some(ty)
    }
}

impl Provider for TestCaseMembers {
    fn meta() -> &'static ProviderMeta
    where
        Self: Sized,
    {
        static META: ProviderMeta = ProviderMeta::new(
            "pest-test-case-members",
            "Pest test case members",
            "Types the properties and methods of a Pest test case that its class does not declare",
        );
        &META
    }
}

impl ExpressionHook for TestCaseMembers {
    fn before_expression(
        &self,
        expr: &Expression<'_>,
        _: &mut HookContext<'_, '_>,
    ) -> HookResult<ExpressionHookResult> {
        if let Expression::Call(Call::Function(call)) = expr
            && let Expression::Identifier(function) = call.function
            && (function.value().rsplit(|b| *b == b'\\').next())
                .is_some_and(|name| name.eq_ignore_ascii_case(b"beforeEach"))
        {
            let closures =
                (call.argument_list.arguments.iter()).map(|argument| argument.value().span());
            self.hooks.lock().expect("not poisoned").extend(closures);
        }
        Ok(ExpressionHookResult::Continue)
    }

    fn after_expression(
        &self,
        expr: &Expression<'_>,
        context: &mut HookContext<'_, '_>,
    ) -> HookResult<()> {
        if let Expression::Assignment(assignment) = expr
            && let Some(name) = this_property(assignment.lhs)
            && self.in_hook(expr.span())
        {
            if let Some(ty) = context.get_expression_type(assignment.rhs) {
                self.assign(name, ty, context.codebase());
            }
            return Ok(());
        }
        if (context.get_expression_type(expr)).is_some_and(|ty| !ty.is_mixed()) {
            return Ok(());
        }
        let (receiver, member) = match expr {
            Expression::Access(Access::Property(access)) => (access.object, &access.property),
            Expression::Call(Call::Method(call)) => (call.object, &call.method),
            _ => return Ok(()),
        };
        let codebase = context.codebase();
        let object = (context.get_expression_type(receiver))
            .and_then(|receiver| test_case_object(receiver, codebase));
        let (Some(object), ClassLikeMemberSelector::Identifier(name)) = (object, member) else {
            return Ok(());
        };
        let ty = if matches!(expr, Expression::Call(_)) {
            self.method_type(name.value, object, codebase)
        } else {
            self.property_type(name.value, object, codebase)
        };
        if let Some(ty) = ty {
            context.set_expression_type(expr, ty);
        }
        Ok(())
    }
}

const EXPECTATION: &str = "Pest\\Expectation";
const OPPOSITE: &str = "Pest\\Expectations\\OppositeExpectation";
const HIGHER_ORDER: &str = "Pest\\Expectations\\HigherOrderExpectation";
const ARCH: &str = "Pest\\Arch\\Contracts\\ArchExpectation";
/// Declares the assertions, which `Pest\Expectation` and `OppositeExpectation` forward to.
const ASSERTIONS: &str = "Pest\\Mixins\\Expectation";

/// `ExpectationPropertiesExtension::KNOWN_EXPECTATION_PROPERTIES`.
const KNOWN_PROPERTIES: &[&[u8]] = &[
    b"$not",
    b"$each",
    b"$classes",
    b"$traits",
    b"$interfaces",
    b"$enums",
    b"$value",
];

/// Whether the extension gives the expectation class `class` a property it does not declare:
/// `ExpectationPropertiesExtension::hasProperty()`, and the `property.notFound` that
/// `ArchExpectationPropertyIgnoreExtension` ignores.
pub(crate) fn has_expectation_property(
    codebase: &CodebaseMetadata,
    class: &[u8],
    property: &[u8],
) -> bool {
    let is = |parent: &str| codebase.is_instance_of(class, parent.as_bytes());
    if KNOWN_PROPERTIES.contains(&property) {
        is(ARCH)
    } else {
        is(EXPECTATION) || is(HIGHER_ORDER)
    }
}

/// Whether `class` is the expectation on a value, or the one on a property or a method of a value.
pub(crate) fn is_expectation(codebase: &CodebaseMetadata, class: &[u8]) -> bool {
    [EXPECTATION, HIGHER_ORDER]
        .iter()
        .any(|expectation| codebase.is_instance_of(class, expectation.as_bytes()))
}

/// The types of an `expect()` chain that Pest's own PHPDoc loses. Pest declares `Pest\Mixins\Expectation` as what an
/// assertion (`toBe()`) returns, and that class has no `__get()`, so without the extension `->not` after it is
/// undefined. `ExpectationMethodReturnTypeExtension` and `OppositeExpectationMethodReturnTypeExtension` return the
/// `Pest\Expectation` it was called on, and `HigherOrderExpectationTypeExtension` types `->not` on an expectation, and
/// a property or a method of its value as a `HigherOrderExpectation` on both.
struct Expectations {
    models: ModelAttributes,
}

impl Provider for Expectations {
    fn meta() -> &'static ProviderMeta
    where
        Self: Sized,
    {
        static META: ProviderMeta = ProviderMeta::new(
            "pest-expectations",
            "Pest expectations",
            "Types an assertion as the Pest expectation it was called on, and ->not as its opposite",
        );
        &META
    }
}

fn single_object(ty: Option<&TUnion>) -> Option<&TNamedObject> {
    match ty?.types.as_ref() {
        [TAtomic::Object(TObject::Named(object))] => Some(object),
        _ => None,
    }
}

fn object(class: &str, parameters: Vec<TUnion>) -> TUnion {
    let object = TNamedObject::new_with_type_parameters(word(class.as_bytes()), Some(parameters));
    wrap_atomic(TAtomic::Object(TObject::Named(object)))
}

/// `$type->getTemplateType($class, 'TValue')` of an expectation, whose last parameter it is.
fn expectation_value(expectation: &TNamedObject) -> TUnion {
    let value = expectation.type_parameters.as_ref().and_then(|t| t.last());
    (value.filter(|value| !value.is_mixed()).cloned()).unwrap_or_else(get_explicit_mixed)
}

/// Whether one of a value's types has a member, and the member's type.
enum Member {
    No,
    Maybe,
    Yes(TUnion),
}

/// The member's type in the value's types that have it: `mixed` when it only may exist, `None` when it can't.
fn member_of(
    codebase: &CodebaseMetadata,
    value: &TUnion,
    member: impl Fn(&TAtomic) -> Member,
) -> Option<TUnion> {
    let mut found: Option<TUnion> = None;
    let mut maybe = false;
    for atomic in value.types.iter() {
        match member(atomic) {
            Member::No => {}
            Member::Maybe => maybe = true,
            Member::Yes(ty) => {
                found = Some(match found {
                    Some(found) => {
                        combine_union_types(&found, &ty, codebase, CombinerOptions::default())
                    }
                    None => ty,
                });
            }
        }
    }
    found.or_else(|| maybe.then(get_mixed))
}

impl Expectations {
    /// `HigherOrderExpectationTypeExtension::resolvePropertyType()`.
    fn property(&self, codebase: &CodebaseMetadata, value: &TUnion, name: &str) -> Option<TUnion> {
        member_of(codebase, value, |atomic| match atomic {
            TAtomic::Object(TObject::Enum(e)) => enum_property(codebase, e, name)
                .map_or(Member::No, |cases| Member::Yes(TUnion::from_vec(cases))),
            TAtomic::Object(TObject::Named(object)) => {
                if let Some(ty) = self.object_property(codebase, object, name) {
                    return Member::Yes(ty);
                }
                // ObjectType::hasProperty(): a subclass or `__get()` may add it
                let class = object.name.as_bytes();
                let sealed = codebase.is_enum_or_final_class(class)
                    && codebase.get_declaring_method(class, b"__get").is_none();
                if sealed { Member::No } else { Member::Maybe }
            }
            TAtomic::Object(_) | TAtomic::Mixed(_) | TAtomic::GenericParameter(_) => Member::Maybe,
            _ => Member::No,
        })
    }

    fn object_property(
        &self,
        codebase: &CodebaseMetadata,
        object: &TNamedObject,
        name: &str,
    ) -> Option<TUnion> {
        let class = object.name.as_bytes();
        let property = format!("${name}");
        let magic = codebase.get_declaring_magic_property(class, property.as_bytes());
        let ty = match magic.and_then(|magic| magic.type_metadata.as_ref()) {
            Some(ty) => ty.type_union.clone(),
            None => self.models.property(codebase, object, name)?,
        };
        let metadata = codebase.get_class_like(class)?;
        let owner = codebase
            .get_declaring_property_class(class, property.as_bytes())
            .and_then(|owner| codebase.get_class_like(owner.as_bytes()))
            .unwrap_or(metadata);
        let mut templates = TemplateResult::default();
        for template in owner.template_types.keys() {
            let parameters = object.type_parameters.as_deref();
            if let Some(ty) =
                get_specialized_template_type(codebase, *template, owner.name, metadata, parameters)
            {
                templates.add_lower_bound(*template, GenericParent::ClassLike(owner.name), ty);
            }
        }
        Some(inferred_type_replacer::replace(&ty, &templates, codebase))
    }
}

/// `HigherOrderExpectationTypeExtension::resolveMethodReturnType()`, without the arguments of the call.
fn method_return_type(codebase: &CodebaseMetadata, value: &TUnion, method: &[u8]) -> TUnion {
    let returned = member_of(codebase, value, |atomic| match atomic {
        TAtomic::Object(TObject::Named(object)) => {
            let class = object.name.as_bytes();
            method_type(codebase, class, object, method, None).map_or(Member::Maybe, Member::Yes)
        }
        _ => Member::No,
    });
    match returned {
        Some(ty) if ty.is_void() => get_null(),
        ty => ty.unwrap_or_else(get_mixed),
    }
}

/// `ExpectationJsonTypeResolver::decodedType()`.
fn decoded_json() -> TUnion {
    let [mut key, string] = [get_int(), get_string()];
    key.types.to_mut().extend(string.types.into_owned());
    let array = TKeyedArray::new_with_parameters(Arc::new(key), Arc::new(get_mixed()));
    let scalars = [get_bool(), get_float(), get_int(), get_string(), get_null()];
    TUnion::from_vec(
        std::iter::once(TAtomic::Array(TArray::Keyed(array)))
            .chain(scalars.into_iter().flat_map(|ty| ty.types.into_owned()))
            .collect(),
    )
}

fn expectation_type(
    expectations: &Expectations,
    expr: &Expression<'_>,
    context: &HookContext<'_, '_>,
) -> Option<TUnion> {
    let codebase = context.codebase();
    let is = |object: &TNamedObject, class: &str| {
        codebase.is_instance_of(object.name.as_bytes(), class.as_bytes())
    };
    match expr {
        Expression::Call(Call::Method(call)) => {
            let ClassLikeMemberSelector::Identifier(method) = &call.method else {
                return None;
            };
            let receiver = single_object(context.get_expression_type(call.object))?;
            let class = receiver.name.as_bytes();
            let asserts = codebase.method_exists(ASSERTIONS.as_bytes(), method.value);
            let value = expectation_value(receiver);
            if is(receiver, HIGHER_ORDER) {
                let original = receiver.type_parameters.as_ref()?.first()?.clone();
                let value = match method.value {
                    b"and" => {
                        let argument = call.argument_list.arguments.first()?.value();
                        let argument = context.get_expression_type(argument)?.clone();
                        return Some(object(EXPECTATION, vec![argument]));
                    }
                    b"json" => decoded_json(),
                    method if codebase.method_exists(class, method) => return None,
                    method if asserts || codebase.method_exists(EXPECTATION.as_bytes(), method) => {
                        expectation_value(single_object(Some(&original))?)
                    }
                    method => method_return_type(codebase, &value, method),
                };
                return Some(object(HIGHER_ORDER, vec![original, value]));
            }
            if codebase.method_exists(class, method.value) {
                return None;
            }
            if asserts {
                return (is(receiver, EXPECTATION) || is(receiver, OPPOSITE))
                    .then(|| object(EXPECTATION, vec![value]));
            }
            is(receiver, EXPECTATION).then(|| {
                let returned = method_return_type(codebase, &value, method.value);
                object(
                    HIGHER_ORDER,
                    vec![object(EXPECTATION, vec![value]), returned],
                )
            })
        }
        Expression::Access(Access::Property(access)) => {
            let ClassLikeMemberSelector::Identifier(property) = &access.property else {
                return None;
            };
            let receiver = single_object(context.get_expression_type(access.object))?;
            if property.value != b"not" {
                let name = std::str::from_utf8(property.value).ok()?;
                let value = expectation_value(receiver);
                let original = if is(receiver, HIGHER_ORDER) {
                    receiver.type_parameters.as_ref()?.first()?.clone()
                } else if is(receiver, EXPECTATION)
                    && !KNOWN_PROPERTIES.contains(&format!("${name}").as_bytes())
                {
                    object(EXPECTATION, vec![value.clone()])
                } else {
                    return None;
                };
                let property = expectations.property(codebase, &value, name)?;
                return Some(object(HIGHER_ORDER, vec![original, property]));
            }
            if is(receiver, EXPECTATION) {
                return Some(object(OPPOSITE, vec![expectation_value(receiver)]));
            }
            if is(receiver, HIGHER_ORDER) {
                // a final class without dynamic properties has none of its `@mixin`'s, only `__get()`
                return Some(get_mixed());
            }
            // extractTValueFromArchExpectationChain()
            is(receiver, ARCH).then(|| {
                let value = match access.object {
                    Expression::Call(Call::Method(call)) => {
                        single_object(context.get_expression_type(call.object))
                            .filter(|object| is(object, EXPECTATION))
                            .map(expectation_value)
                            .filter(|value| !value.is_mixed())
                    }
                    _ => None,
                };
                object(OPPOSITE, vec![value.unwrap_or_else(get_string)])
            })
        }
        _ => None,
    }
}

impl ExpressionHook for Expectations {
    fn after_expression(
        &self,
        expr: &Expression<'_>,
        context: &mut HookContext<'_, '_>,
    ) -> HookResult<()> {
        if let Some(ty) = expectation_type(self, expr, context) {
            context.set_expression_type(expr, ty);
        }
        Ok(())
    }
}

impl crate::AnalyseExtension for Pest {
    fn stub_files(&self, _: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    fn bundled_stub(&self, _: &Path) -> Option<&'static [u8]> {
        None
    }

    fn class_aliases(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn prepare_codebase(&self, _: &Project, _: &mut CodebaseMetadata) {}

    fn load(&mut self, _: &Project, _: &CodebaseMetadata) {}

    fn register(&self, registry: &mut PluginRegistry, _: &[u8], _: &ResolvedNames<'_>) {
        let test_case = Arc::new(FileTestCase {
            bindings: Arc::clone(&self.bindings),
            found: OnceLock::new(),
        });
        registry.register_function_provider(ClosureThis(Arc::clone(&test_case)));
        registry.register_function_provider(Expect);
        registry.register_expression_hook(Expectations {
            models: ModelAttributes {
                models: Arc::clone(&self.models),
            },
        });
        registry.register_expression_hook(TestCaseMembers {
            test_case,
            hooks: Mutex::default(),
            assigned: Mutex::default(),
        });
    }

    fn settings(&self, _: &mut Settings) {}

    fn typed_expressions<'arena>(
        &self,
        _: &ResolvedNames<'arena>,
        _: &Program<'arena>,
    ) -> Vec<Span> {
        Vec::new()
    }

    fn type_node(&self, _: &CodebaseMetadata, _: &str, _: &[Type]) -> Option<Type> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Target;
    use std::path::Path;

    #[test]
    fn a_target_covers_the_files_under_it_and_a_star_matches_one_directory() {
        let target = Target::of(Path::new("/app/tests/../app-modules/*/tests/Feature"));
        assert!(target.covers(&Target::of(Path::new(
            "/app/app-modules/Identity/tests/Feature/A/LoginTest.php"
        ))));
        assert!(!target.covers(&Target::of(Path::new(
            "/app/app-modules/Identity/tests/Unit/LoginTest.php"
        ))));
        assert!(!target.covers(&Target::of(Path::new(
            "/app/app-modules/tests/Feature/LoginTest.php"
        ))));
    }
}
