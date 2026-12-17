use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// PHPStan's RangeFunctionReturnTypeExtension: `range()` returns one item at least, so `min()`, `max()` and a variable
/// a `foreach` over it assigns take no empty list, `=== []` is always false and `count() > 0` always true. Constant
/// arguments give the list itself, up to 50 items, and a longer range the integer range between its ends.
#[test]
fn non_empty_and_constant_lists() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/range");
    let mut project = Project::new(vec![root.join("types.php")], Vec::new());
    project.level = 5;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["errors"]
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
    assert_eq!(want.len(), 45);
    assert_eq!(got, want);
}
