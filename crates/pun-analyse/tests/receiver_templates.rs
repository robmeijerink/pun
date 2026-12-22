use serde_json::{Value, json};
use std::path::Path;

fn errors(files: &[&str]) -> Vec<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/receiver-templates");
    let mut project =
        pun_analyse::Project::new(files.iter().map(|file| root.join(file)).collect(), vec![]);
    project.level = 9;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| json!([e.line, e.identifier, e.message]))
        .collect()
}

fn oracle(expected: &str) -> Vec<Value> {
    let oracle: Value = serde_json::from_str(expected).unwrap();
    assert!(oracle["errors"].as_array().unwrap().is_empty());
    oracle["files"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|file| file["messages"].as_array().unwrap())
        .map(|e| json!([e["line"], e["identifier"], e["message"]]))
        .collect()
}

// `static` in the argument of a trait's `@use` is the receiver (a template stays one), while in the receiver's own
// type argument it is the caller's. A static property keeps its class templates inside the class and has their bounds
// outside it. `array_search()` keeps `false` after `in_array()`, and merging an array of unknown keys keeps its items.
// `count()` of a value that may be no array can be zero.
#[test]
fn receiver_templates_match_phpstan() {
    assert_eq!(
        errors(&["types.php"]),
        oracle(include_str!(
            "fixtures/receiver-templates/expected-phpstan.json"
        ))
    );
}

// PHPStan looks up the docblock of an anonymous class in a trait in the file of the class that uses the trait, so a
// too wide `@throws` is only reported when the trait is declared in that file.
#[test]
fn too_wide_throws_of_an_anonymous_class_in_a_trait() {
    assert_eq!(
        errors(&[
            "other-file/Reports.php",
            "other-file/Reporter.php",
            "other-file/SameFile.php",
        ]),
        oracle(include_str!(
            "fixtures/receiver-templates/expected-phpstan-throws.json"
        ))
    );
}
