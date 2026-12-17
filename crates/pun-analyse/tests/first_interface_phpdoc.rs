use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A method without PHPDoc inherits the PHPDoc of the first interface in its class's `implements` list that declares
/// it, as PHPStan's `PhpDocInheritanceResolver` walks them in declaration order (#257). Each class lists the same two
/// interfaces in the other order, so it takes the other `@return` shape and is checked against the other interface.
#[test]
fn a_method_inherits_the_phpdoc_of_the_first_listed_interface() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/first-interface-phpdoc");
    let mut project = Project::new(vec![root.join("totals.php")], Vec::new());
    project.level = 7;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["files"]["totals.php"]["messages"]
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
    assert_eq!(want.len(), 3);
    assert_eq!(got, want);
}
