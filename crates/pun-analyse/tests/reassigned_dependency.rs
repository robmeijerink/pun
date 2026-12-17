use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// `$isFallback = $allowed && $stored === null` ties `$isFallback` to `$stored`; a branch that assigns `$stored` again
/// breaks that tie even when the merged type is unchanged, as PHPStan drops a conditional type on assignment (#262).
/// A branch that leaves `$stored` alone keeps it.
#[test]
fn a_branch_assignment_drops_what_the_statement_entry_tied_to_the_variable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reassigned-dependency");
    let mut project = Project::new(vec![root.join("minutes.php")], Vec::new());
    project.level = 7;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["files"]["minutes.php"]["messages"]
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
