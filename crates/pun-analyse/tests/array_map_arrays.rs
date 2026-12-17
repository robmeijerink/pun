use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// PHPStan's ArrayMapFunctionReturnTypeExtension: with two or more arrays the result is a list of the callback's
// returns, or with a null callback a list of tuples, while one array keeps its keys (#281): PHPStan 2.3.5's errors on
// map.php at level 5
#[test]
fn mapping_two_or_more_arrays_returns_a_list() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/array-map-arrays");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut project = Project::new(vec![root.join("map.php")], Vec::new());
    project.level = 5;
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    assert_eq!(got, want);
}
