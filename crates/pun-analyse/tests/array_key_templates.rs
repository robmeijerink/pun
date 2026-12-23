//! PHPStan 2.4's templates declared by array keys, `array<K of string, Closure(Box<K>): mixed>` (phpstan-src 90b17f01,
//! shipfastlabs/pun#298). expected-phpstan.json is PHPStan 2.4.1's output at level 6: PHPStan 2.3.5, which the other
//! tests pin, rejects the syntax. Type/PunKeyTemplateRelationsTest.json has the `relation-of` keys of Larastan 3.16.

use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

#[test]
fn the_value_type_of_an_array_is_resolved_at_each_key() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/array-key-templates");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    for file in ["keys.php", "reads.php"] {
        let mut project = Project::new(vec![root.join(file)], Vec::new());
        project.level = 6;
        let mut got: Vec<_> = run(&project)
            .unwrap()
            .into_iter()
            .map(|e| (e.line, e.identifier, e.message))
            .collect();
        got.sort();
        let mut want: Vec<_> = oracle["files"][file]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["line"].as_i64().unwrap(),
                    e["identifier"].as_str().unwrap().to_string(),
                    e["message"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        want.sort();
        assert_eq!(got, want, "{file}");
    }
}
