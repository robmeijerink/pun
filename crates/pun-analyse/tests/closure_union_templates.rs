use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// A union of closure types whose unnamed parameters take a method or function template keeps that member (#131):
// GenericParametersAcceptorResolver::resolve() keys argument types by parameter name, so `Closure(TPicked, int)` gets
// `int` for both of its unnamed parameters, infers nothing for `TPicked`, and is no subtype of `Closure(Pear, int)`.
// Named parameters (`named()`) and concrete closures (`plain()`) still collapse. PHPStan 2.3.5's argument errors on
// unions.php at level 10.
#[test]
fn a_closure_union_keeps_the_member_that_takes_a_template() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/closure-union-templates");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .filter(|e| e["identifier"] == "argument.type")
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut project = Project::new(vec![root.join("unions.php")], Vec::new());
    project.level = 10;
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .filter(|e| e.identifier == "argument.type")
        .map(|e| (e.line, e.message))
        .collect();
    assert_eq!(got, want);
}
