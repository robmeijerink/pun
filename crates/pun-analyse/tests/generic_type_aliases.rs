//! PHPStan 2.4's generic type aliases, `@phpstan-type Name<T of Bound> ...` (phpstan-src#7287, shipfastlabs/pun#308).
//! expected-phpstan.json is PHPStan 2.4.1's output at level 6: PHPStan 2.3.5, which the other tests pin, rejects the
//! syntax.

use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

#[test]
fn a_type_alias_takes_the_arguments_its_parameters_declare() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/generic-type-aliases");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    for file in ["issue.php", "aliases.php"] {
        let mut project = Project::new(vec![root.join(file)], Vec::new());
        project.level = 6;
        let mut got: Vec<_> = run(&project)
            .unwrap()
            .into_iter()
            .map(|e| (e.line, e.identifier, e.message, e.tip))
            .collect();
        got.sort();
        let text = |e: &Value, key: &str| e[key].as_str().map(str::to_string);
        let mut want: Vec<_> = oracle["files"][file]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["line"].as_i64().unwrap(),
                    text(e, "identifier").unwrap(),
                    text(e, "message").unwrap(),
                    text(e, "tip"),
                )
            })
            .collect();
        want.sort();
        assert_eq!(got, want, "{file}");
    }
}
