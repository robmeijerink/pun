use std::path::Path;

// `$has = in_array('qty', $m, true)` says nothing about `$m` when it is false: the haystack's non-empty fact has no
// negation. A later strict `in_array()` with another literal needle makes `$m` non-empty too, which must not prove
// `$has` (#320). The assignment's truthy narrowing of the haystack and the call's own narrowing stay: PHPStan 2.3.5's
// errors on assigned.php at level 7.
#[test]
fn another_in_array_on_the_haystack_keeps_an_assigned_result_bool() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/in-array-assigned-result");
    let mut project = pun_analyse::Project::new(vec![root.join("assigned.php")], vec![]);
    project.level = 7;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/in-array-assigned-result/expected-phpstan.json"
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
