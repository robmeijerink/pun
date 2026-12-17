use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// The read half of `$counts[$field] += $amount` is checked against what the scope knows about `$counts[$field]`, as
/// PHPStan does: after `??=` or a plain write with the same union key the offset exists, though the shape still lists
/// one key as optional (#243). Without such a write the offset might not exist.
#[test]
fn a_compound_assignment_reads_an_offset_the_scope_knows() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compound-assign-known-offset");
    let mut project = Project::new(vec![root.join("counts.php")], Vec::new());
    project.level = 7;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["files"]["counts.php"]["messages"]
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
    assert_eq!(want.len(), 1);
    assert_eq!(got, want);
}
