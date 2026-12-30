//! Arguments checked against the parameters a method call reflects. Each fixture's expectation is PHPStan 2.3.5's
//! output at levels 5 and 9, where mixed is checked differently.

use serde_json::{Value, json};
use std::path::Path;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/receiver-template-parameters")
}

fn errors(file: &str, level: u8) -> Vec<Value> {
    let mut project = pun_analyse::Project::new(vec![root().join(file)], vec![]);
    project.level = level;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let mut errors: Vec<Value> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| json!([e.line, e.identifier, e.message]))
        .collect();
    errors.sort_by_key(Value::to_string);
    errors
}

fn oracle(file: &str, level: u8) -> Vec<Value> {
    let stem = file.trim_end_matches(".php");
    let path = root().join(format!("{stem}.{level}.json"));
    let oracle: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(oracle["errors"].as_array().unwrap().is_empty());
    let mut errors: Vec<Value> = oracle["files"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|file| file["messages"].as_array().unwrap())
        .filter(|e| pun_analyse::reports(e["identifier"].as_str().unwrap()))
        .map(|e| json!([e["line"], e["identifier"], e["message"]]))
        .collect();
    errors.sort_by_key(Value::to_string);
    errors
}

fn check(file: &str) {
    for level in [5, 9] {
        assert_eq!(
            errors(file, level),
            oracle(file, level),
            "{file} at level {level}"
        );
    }
}

// ArrayObject, ArrayIterator, the SPL collections and Fiber, with type arguments, through a subclass and without
// any: an unbound receiver reads each template as its bound (`object` for SplObjectStorage's TObject).
#[test]
fn built_in_methods_read_the_receivers_type_arguments() {
    check("built-in-collections.php");
}

// An `@method` tag's parameters read the class's templates through the receiver's type arguments, and an unbound
// receiver reads them as their bounds, for a tag as for a declared method.
#[test]
fn annotation_methods_read_the_receivers_type_arguments() {
    check("annotation-methods.php");
}

// `call()` on a closure takes `$newThis`, then the closure's own parameters: their count, types, by-reference,
// optional and variadic ones. A plain `Closure` keeps `Closure::call()`'s own parameters.
#[test]
fn closure_call_takes_the_closures_parameters() {
    check("closure-call.php");
}

// `new` gives a class template nothing resolves its default or bound, an unbounded one explicit `mixed`, which is
// not accepted for a narrower type argument at level 9. An argument the bound doesn't surely accept resolves nothing
// (`new KeyOf($mixed)`), or only its members the bound accepts. A `new` assigned to a property takes the
// property's type, and a function's own template keeps its inference. A call's template inferred as `mixed` keeps
// that `mixed`'s explicitness, so an implicit one read from such a `new` isn't reported at level 9; one left unresolved,
// or what a closure argument returns of its own natively typed parameter, is the explicit bound. A bound that names
// the class's other templates reads their arguments, and a bound PHPStan doesn't support is `mixed`.
#[test]
fn new_gives_unresolved_templates_their_bounds() {
    check("new-bounds.php");
}
