use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// An invariant generic argument compares object shapes by property name, as PHPStan's `ObjectShapeType::equals()`,
/// so `Box<object{id: int, name: string}>` is accepted for `Box<object{name: string, id: int}>`; an extra, retyped or
/// optional property is still reported. A static call without by-reference parameters keeps a local's declared
/// property order (#282).
#[test]
fn object_shape_generic_arguments_ignore_property_order() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/object-shape-generic-order");
    let mut project = Project::new(vec![root.join("parts.php")], Vec::new());
    project.level = 5;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["files"]["parts.php"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(want.len(), 7);
    assert_eq!(got, want);
}
