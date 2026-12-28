//! PHPStan 2.4's generic type aliases, `@phpstan-type Name<T of Bound> ...` (phpstan-src#7287, shipfastlabs/pun#308).
//! expected-phpstan.json is PHPStan 2.4.1's output at level 6: PHPStan 2.3.5, which the other tests pin, rejects the
//! syntax.

use std::path::{Path, PathBuf};

use pun_analyse::{Project, run};
use pun_phpstan::{Array, Key, Value as Parameter};
use serde_json::Value;

type Found = Vec<(i64, String, String, Option<String>)>;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn got(project: &Project) -> Found {
    let mut got: Vec<_> = run(project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.identifier, e.message, e.tip))
        .collect();
    got.sort();
    got
}

fn want(root: &Path, file: &str) -> Found {
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let text = |e: &Value, key: &str| e[key].as_str().map(str::to_string);
    let mut want: Vec<_> = oracle["files"][file]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                text(e, "identifier").unwrap(),
                text(e, "message").unwrap(),
                text(e, "tip"),
            )
        })
        .collect();
    want.sort();
    want
}

#[test]
fn a_type_alias_takes_the_arguments_its_parameters_declare() {
    let root = fixture("generic-type-aliases");
    for file in ["issue.php", "aliases.php"] {
        let mut project = Project::new(vec![root.join(file)], Vec::new());
        project.level = 6;
        assert_eq!(got(&project), want(&root, file), "{file}");
    }
}

/// The aliases a stub file declares on a class (shipfastlabs/pun#501). The stub's PHPDoc replaces the class's own, its
/// aliases with it, and a stub class without one leaves them. PHPStan 2.3.5's output at level 6.
#[test]
fn a_stub_class_declares_its_type_aliases() {
    let root = fixture("stub-type-aliases");
    let mut project = Project::new(vec![root.join("uses.php")], vec![root.join("lib.php")]);
    project.stubs.push(root.join("lib.stub"));
    project.level = 6;
    assert_eq!(got(&project), want(&root, "uses.php"));
}

/// `MorphTypes<TMorphModel of Model, TType of string>`, which the stubs of Larastan 3.15 and later declare on the
/// Eloquent builder (shipfastlabs/pun#501). The stub holds Larastan 3.16.0's class PHPDoc and its methods that name
/// the alias; expected-phpstan.json is PHPStan 2.4.1's output with that release in a Laravel 13.49 app.
#[test]
fn the_installed_larastan_stubs_declare_generic_type_aliases() {
    let root = fixture("larastan-stub-aliases");
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Int(6));
    parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
    let mut project = Project::from_config(&root, &parameters);
    project.analysed = vec![root.join("app/Probe.php")];
    project.scanned = vec![
        root.join("laravel.php"),
        root.join("vendor/laravel/framework/src/Illuminate/Foundation/Application.php"),
    ];
    assert_eq!(got(&project), want(&root, "app/Probe.php"));
}
