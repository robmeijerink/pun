use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

#[test]
fn ranges_accessories_and_columns() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/builtin-returns");
    let mut project = Project::new(vec![root.join("types.php")], Vec::new());
    project.level = 5;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["files"]["types.php"]["messages"]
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
    assert_eq!(want.len(), 23);
    assert_eq!(got, want);
}

/// `getimagesize()`'s `bits` and `channels` are optional (PHP adds each only for a format that has it), so a check of
/// one is not redundant and, from level 7, an unchecked read of one might not exist; `mime` and `0` stay always set.
#[test]
fn image_size_optional_keys() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/image-size");
    for level in [5, 7] {
        let mut project = Project::new(vec![root.join("Image.php")], Vec::new());
        project.level = level;
        let got: Vec<_> = run(&project)
            .unwrap()
            .into_iter()
            .map(|e| (e.line, e.message, e.identifier))
            .collect();
        let oracle: Value = serde_json::from_slice(
            &std::fs::read(root.join(format!("expected-level{level}.json"))).unwrap(),
        )
        .unwrap();
        let want: Vec<_> = oracle["files"]["Image.php"]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["line"].as_i64().unwrap(),
                    e["message"].as_str().unwrap().to_string(),
                    e["identifier"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(want.len(), if level == 5 { 2 } else { 3 });
        assert_eq!(got, want, "level {level}");
    }
}

/// `proc_open()`'s `$pipes` is keyed by the descriptor spec's keys, and `openssl_pkey_get_details()` returns
/// PHPStan's `array|false`, so reading a pipe or a detail is not "might not exist"; an offset the spec lacks still
/// does not exist, and the `false` still cannot be read. `openssl_csr_new()` returns a request or a `bool`, never a
/// resource.
#[test]
fn proc_open_pipes_and_key_details() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/proc-open");
    let mut project = Project::new(vec![root.join("Processes.php")], Vec::new());
    project.level = 7;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message, e.identifier))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-level7.json")).unwrap()).unwrap();
    let want: Vec<_> = oracle["files"]["Processes.php"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
                e["identifier"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(want.len(), 7);
    assert_eq!(got, want);
}

/// `array_key_exists()` narrows a mixed key to the array's key type, never to `bool|float`, so reading the array with
/// it is a valid key; an `int|bool` key keeps only its `int`.
#[test]
fn array_key_exists_narrows_the_key_to_the_array_keys() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/array-key-exists-key");
    let mut project = Project::new(vec![root.join("Keys.php")], Vec::new());
    project.level = 7;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message, e.identifier))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-level7.json")).unwrap()).unwrap();
    let want: Vec<_> = oracle["files"]["Keys.php"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
                e["identifier"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(want.len(), 3);
    assert_eq!(got, want);
}

/// `compact()` with constant names returns the shape of those variables: a possibly undefined one is optional, an
/// undefined one is left out, and a non-constant name gives `array<string, mixed>`.
#[test]
fn compact_returns_the_shape_of_its_variables() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compact");
    let mut project = Project::new(vec![root.join("Compact.php")], Vec::new());
    project.level = 7;
    // PHPStan's default, which reports the possibly undefined `$label`
    project.options.set(
        pun_analyse::ProjectOptions::CHECK_MAYBE_UNDEFINED_VARIABLES,
        true,
    );
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message, e.identifier))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-level7.json")).unwrap()).unwrap();
    let want: Vec<_> = oracle["files"]["Compact.php"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
                e["identifier"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(want.len(), 7);
    assert_eq!(got, want);
}

/// `array_replace()` of array shapes is a shape: a later offset replaces an earlier one, and an optional one adds its
/// value to the earlier one, so a replaced value that does not fit is still reported.
#[test]
fn array_replace_keeps_array_shapes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/array-replace");
    let mut project = Project::new(vec![root.join("Replace.php")], Vec::new());
    project.level = 7;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message, e.identifier))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-level7.json")).unwrap()).unwrap();
    let want: Vec<_> = oracle["files"]["Replace.php"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
                e["identifier"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(want.len(), 3);
    assert_eq!(got, want);
}
