use std::path::Path;

// `$best = []` filled in a foreach: the first pass's `! isset($best[$kind])` is always true, so the right operand of
// `||` never runs there, and what it observes must not outweigh the later passes where `isset()` holds `$best[$kind]`.
// array_map() maps each array of a union such as `array{}|array{home?: ...}` (#322). A shape parameter, a separate
// `isset()` and the array_map() of one shape and of a list are the controls: PHPStan 2.3.5's errors on cheapest.php
// at level 7.
#[test]
fn an_isset_offset_filled_in_a_loop_stays_known_on_the_right_of_or() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/isset-union-offset-loop");
    let mut project = pun_analyse::Project::new(vec![root.join("cheapest.php")], vec![]);
    project.level = 7;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/isset-union-offset-loop/expected-phpstan.json"
    ))
    .unwrap();
    assert!(oracle["errors"].as_array().unwrap().is_empty());
    let want: Vec<_> = oracle["files"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|file| file["messages"].as_array().unwrap())
        .map(|e| {
            serde_json::json!([
                e["line"],
                e["identifier"],
                e["message"],
                e.get("tip").unwrap_or(&serde_json::Value::Null),
                e["ignorable"]
            ])
        })
        .collect();
    assert_eq!(got, want);
}
