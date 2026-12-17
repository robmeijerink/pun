use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A `@phpstan-type` alias is resolved however deep it sits in nested arguments of the same generic class
/// (`Box<Box<Row>>`), as PHPStan does, so a value passes to a parameter declared with the same alias and is still
/// reported against another one (#279). A template default naming its own class (`SelfBox`) still stops expanding.
#[test]
fn aliases_resolve_inside_nested_arguments_of_one_generic_class() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nested-generic-aliases");
    let mut project = Project::new(vec![root.join("rows.php")], Vec::new());
    project.level = 5;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["files"]["rows.php"]["messages"]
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
    assert_eq!(want.len(), 4);
    assert_eq!(got, want);
}
