use std::path::Path;

// ForeachHandler rewrites the iterated array's value type from `$rows[$key]` after the loop, so an offset the body
// sets below the current entry (`$rows[$index]['order'] = ...`) is set on every item (#319). An append to the
// iterated array adds items the rewrite does not describe, so the loop's own type stays: PHPStan 2.3.5's errors on
// rows.php at level 7.
#[test]
fn an_offset_written_below_the_current_entry_is_set_after_the_loop() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/foreach-entry-offset-write");
    let mut project = pun_analyse::Project::new(vec![root.join("rows.php")], vec![]);
    project.level = 7;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/foreach-entry-offset-write/expected-phpstan.json"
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
