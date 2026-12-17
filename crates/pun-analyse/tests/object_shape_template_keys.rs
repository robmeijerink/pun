use std::path::Path;

use pun_analyse::{Project, run};
use pun_phpstan::{Array, Key, Value as Parameter};
use serde_json::Value;

fn expected(root: &Path) -> Vec<(String, i64, String, String)> {
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let mut want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["file"].as_str().unwrap().to_owned(),
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    want.sort();
    want
}

fn reported(root: &Path, project: &Project) -> Vec<(String, i64, String, String)> {
    let prefix = format!("{}/", root.display());
    let mut got: Vec<_> = (run(project).unwrap().into_iter())
        .map(|e| {
            let file = e.file.strip_prefix(&prefix).unwrap_or(&e.file).to_owned();
            (file, e.line, e.identifier, e.message)
        })
        .collect();
    got.sort();
    got
}

// A bare object shape key naming a template (`object{K: int}`) is renamed to the literal string the template
// resolves to, as PHPStan's LateResolvableObjectShapeType does; a quoted key and a key outside the template's
// scope stay as written (#148): PHPStan 2.3.7's errors on shapes.php at level max
#[test]
fn template_shape_keys_take_the_literal_name() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/object-shape-template-keys");
    let mut project = Project::new(vec![root.join("shapes.php")], Vec::new());
    project.level = 10;
    assert_eq!(reported(&root, &project), expected(&root));
}

// Larastan 3.15's BelongsToMany stub types a related model as `TRelatedModel&object{TAccessor: TPivotModel}`, so
// the pivot accessor is named by the relation's fourth template argument (#148): PHPStan 2.3.7 with Larastan 3.15.0
// at level max on app/Team.php in a Laravel 13.44 app
#[test]
fn belongs_to_many_pivot_accessor_is_named() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/object-shape-template-keys/larastan");
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Str("max".into()));
    parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
    let mut project = Project::from_config(&root, &parameters);
    project.analysed = vec![root.join("app/Team.php")];
    project.scanned = vec![root.join("laravel.php")];
    assert_eq!(reported(&root, &project), expected(&root));
}
