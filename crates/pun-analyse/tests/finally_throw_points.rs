use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A `finally` block also runs when the `try` block throws before a check, so its scope joins every throw point's
/// scope with the end of the `try` block, as PHPStan's NodeScopeResolver does (#264): a callable call is a throw point
/// before the narrowing, so `finally` cannot rely on it, nor on a clause the `try` body asserted. Without a throw point
/// the narrowing stays, and so does a call remembered before the statement.
#[test]
fn finally_joins_the_scopes_of_the_try_blocks_throw_points() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/finally-throw-points");
    let mut project = Project::new(vec![root.join("render.php")], Vec::new());
    project.level = 7;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["files"]["render.php"]["messages"]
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
