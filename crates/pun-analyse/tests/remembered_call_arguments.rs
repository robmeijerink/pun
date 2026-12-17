use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// A check on a function, method or closure call whose arguments are variables narrows the same call later (#106), as
// MutatingScope remembers a FuncCall or MethodCall expression's type, until a write to an argument or the callee
// variable (also through a reference), a by-reference argument write or a `void` method on the receiver invalidates
// it: PHPStan 2.3.5's errors on calls.php at level 10
#[test]
fn a_call_with_variable_arguments_keeps_its_narrowed_type_until_an_argument_changes() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/remembered-call-arguments");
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
    let mut project = Project::new(vec![root.join("calls.php")], Vec::new());
    project.level = 10;
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    assert_eq!(got, want);
}
