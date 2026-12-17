use std::path::Path;

use pun_analyse::{analyse, reports};
use pun_phpstan::config::{Options, resolve};
use serde_json::Value;

// Two files declaring the same function, plainly or behind `function_exists()`: each body is analysed against its own
// signature, so its errors are reported and its parameters are read (#194). PHPStan 2.3.5's errors at level max, with
// and without bleedingEdge.neon (which reports unused parameters).
fn check(neon: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/duplicate-functions");
    let root = dir.to_string_lossy().into_owned();
    let config = resolve(&Options {
        config: Some(format!("{root}/{neon}.neon")),
        ..Options::for_project(&root)
    })
    .unwrap();
    let expected: Value =
        serde_json::from_slice(&std::fs::read(dir.join(format!("expected-{neon}.json"))).unwrap())
            .unwrap();
    let mut want: Vec<_> = (expected["errors"].as_array().unwrap().iter())
        .filter(|e| reports(e["identifier"].as_str().unwrap()))
        .map(|e| {
            (
                e["file"].as_str().unwrap().to_owned(),
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut got: Vec<_> = (analyse(&dir, &config).unwrap().into_iter())
        .map(|e| {
            let file = Path::new(&e.file)
                .strip_prefix(&dir)
                .map_or_else(|_| e.file.clone(), |f| f.to_string_lossy().into_owned());
            (file, e.line, e.identifier, e.message)
        })
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want, "{neon}");
}

#[test]
fn each_declaration_of_a_duplicated_function_is_analysed_against_its_own_signature() {
    check("phpstan");
}

#[test]
fn a_duplicated_function_reads_its_own_parameters() {
    check("bleeding-edge");
}
