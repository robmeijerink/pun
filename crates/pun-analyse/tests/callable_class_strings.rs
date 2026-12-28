use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A callable array whose first element is a `class-string<X>` names `X` by a string, as PHPStan's
/// `ConstantArrayType::findTypeAndMethodNames()` reads it through `getObjectTypeOrClassStringObjectType()`: a static
/// method of `X` (`static::class` included) is callable, while an instance method, a missing method, a bare
/// `class-string`, a `__callStatic` class and a union of class-strings are still reported.
#[test]
fn class_string_callable_arrays_name_static_methods() {
    check("ClassStrings.php", "expected-level9.json", 9);
}

/// A template in a callable array is read through its bound, as `TemplateType::getObjectTypeOrClassStringObjectType()`:
/// `class-string<X of T>` names `T`'s static methods and `X of T` any of `T`'s methods, and a union bound counts
/// when each member has the method. A template without a bound or bound to `object` is still reported.
#[test]
fn templated_callable_arrays_read_the_bound() {
    check("Templates.php", "expected-templates-level9.json", 7);
}

fn check(file: &str, expected: &str, count: usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/callable-class-strings");
    let mut project = Project::new(vec![root.join(file)], Vec::new());
    project.level = 9;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message, e.identifier))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join(expected)).unwrap()).unwrap();
    let want: Vec<_> = oracle["files"][file]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
                e["identifier"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(want.len(), count);
    assert_eq!(got, want);
}
