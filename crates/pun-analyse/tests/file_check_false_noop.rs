use std::path::Path;

use pun_analyse::{analyse, reports};
use pun_phpstan::config::{Options, resolve};
use serde_json::Value;

// MutatingScope::isSpecifyExpressionTypeNoop(): `is_dir()`, `is_file()` and `file_exists()` are not remembered as `false`,
// so the race-safe `! is_dir($d) && ! @mkdir($d) && ! is_dir($d)` is not always true (#261), while a `true` and a user
// function's `false` are still remembered: PHPStan 2.3.5's errors on dirs.php at level 7
#[test]
fn a_false_file_check_is_not_remembered() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/file-check-false-noop");
    let root = dir.to_string_lossy().into_owned();
    let config = resolve(&Options {
        config: Some(format!("{root}/phpstan.neon")),
        ..Options::for_project(&root)
    })
    .unwrap();
    let expected: Value =
        serde_json::from_slice(&std::fs::read(dir.join("expected-phpstan.json")).unwrap()).unwrap();
    let mut want: Vec<_> = (expected["errors"].as_array().unwrap().iter())
        .filter(|e| reports(e["identifier"].as_str().unwrap()))
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut got: Vec<_> = (analyse(&dir, &config).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want);
}
