use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// PHPStan starts each pass of a loop from its entry scope joined with the back edge: a conditional holder the body
/// built, like "`$depth` is 0 where `$piece` is not `'('`", does not reach the next pass. A foreach's value took the
/// holder of its first pass into every later one, so `$depth` stayed 0 and `$piece === ')' && $depth > 0` was always
/// false; a guard the loop never assigns kept it too. The foreach's own key-value holders stay.
#[test]
fn body_holders_do_not_reach_the_next_pass() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/foreach-iteration-conditions");
    let mut project = Project::new(vec![root.join("loops.php")], Vec::new());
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
    assert_eq!(want.len(), 11);
    assert_eq!(got, want);
}
