use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// A template of the calling scope that a parameter type holds through the receiver (`callable($this)` called on a
// `Query<TRow>` or on a `TQuery of Query<TRow>`) is an argument template, which a call never binds: a closure with a
// native `Query $rows` parameter no longer turns `when()`'s `$this` into `Query<Model>` (#125). The callee's own
// templates still infer from a closure, also in a recursive call. PHPStan 2.3.5's dumped types on when.php at level 10.
#[test]
fn a_call_binds_no_template_of_the_calling_scope() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/argument-templates");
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
    let mut project = Project::new(vec![root.join("when.php")], Vec::new());
    project.level = 10;
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    assert_eq!(got, want);
}
