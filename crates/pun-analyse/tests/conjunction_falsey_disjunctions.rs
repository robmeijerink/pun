use std::path::Path;

use pun_analyse::{analyse, reports};
use pun_phpstan::config::{Options, resolve};
use serde_json::Value;

// The falsey context of `(A || B) && (C || D)` knows only that one of the groups is false (#202): a holder whose guard
// is left as it was by its side being true (`$count` stays mixed) would narrow the other side on every path, so
// BooleanNarrowingHelper's recipe drops it. The true branch and a plain `A && B` with its holders are the controls.
// PHPStan 2.3.5's errors on rows.php at level max.
fn check(neon: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/conjunction-falsey-disjunctions");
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
fn false_conjunction_of_disjunctions_narrows_neither_group_alone() {
    check("phpstan");
}
