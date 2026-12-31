//! pestphp/pest-plugin-phpstan's `TestClosureThisTypeExtension`, `TestFunctionReturnTypeExtension`,
//! `TestCaseDynamicPropertyTypeExtension` and `TestCaseMemberVisibilityIgnoreExtension`, with `universalObjectCratesClasses: [PHPUnit\Framework\TestCase]`.
//! tests/fixtures/pest binds `Tests\TestCase` to `tests/Feature` in tests/Pest.php, and the narrower
//! `Tests\NarrowTestCase` to a directory in it; tests/Unit has a test bound in its own file, with a trait, and an
//! unbound one. tests/fixtures/pest-everywhere binds a class and a trait to every file, without `->in()`.
//! expected-phpstan.json is PHPStan 2.3.5's output at level 9 with pest-plugin-phpstan 5.4.1's extension.neon, on the
//! fixture's tests with the real pestphp/pest 5.3.4 and its PHPUnit; Pun reads their declarations from the trimmed
//! pest/vendor/pest.php. tests/fixtures/pest-expectations is the same for `ExpectationMethodReturnTypeExtension` and
//! `OppositeExpectationMethodReturnTypeExtension`, with and without the extension. tests/fixtures/pest-higher-order is
//! for `HigherOrderExpectationTypeExtension` and `HigherOrderExpectationMethodIgnoreExtension`: PHPStan 2.4.1's output
//! at level 10 with pest-plugin-phpstan 5.4.1 and, for the model's attributes, Larastan 3.16.0.
//! tests/fixtures/pest-outside-paths is PHPStan 2.4.1's output with only the test file analysed; Composer's autoloader
//! finds the test case.

use std::path::Path;

use pun_analyse::{Larastan, Project, run};
use pun_phpstan::{Array, Key, Value as Parameter};
use serde_json::Value;

type Found = Vec<(String, i64, String, String)>;

fn analyse(fixture: &str, paths: &[&str], extension: bool) -> Found {
    analyse_with(fixture, paths, extension, 9, |_, _| {})
}

fn analyse_with(
    fixture: &str,
    paths: &[&str],
    extension: bool,
    level: i64,
    configure: impl FnOnce(&Path, &mut Project),
) -> Found {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let root = fixtures.join(fixture);
    let path = |p: &str| Parameter::str(root.join(p).to_string_lossy().into_owned());
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Int(level));
    parameters.set(
        Key::from("fileExtensions"),
        Parameter::Array(Array::list([Parameter::str("php")])),
    );
    parameters.set(
        Key::from("paths"),
        Parameter::Array(Array::list(paths.iter().map(|p| path(p)))),
    );
    parameters.set(
        Key::from("scanFiles"),
        Parameter::Array(Array::list([
            path("../pest/vendor/pest.php"),
            path("../pest/tests/TestCase.php"),
            path("../pest/tests/NarrowTestCase.php"),
            path("../pest/tests/MakesBoxes.php"),
            path("../pest-expectations/vendor/pest.php"),
        ])),
    );
    if extension {
        let mut pest = Array::new();
        pest.set(Key::from("closureThis"), Parameter::Bool(true));
        parameters.set(Key::from("pest"), Parameter::Array(pest));
    }
    let mut project = Project::from_config(&root, &parameters);
    configure(&root, &mut project);
    let prefix = format!("{}/", root.display());
    let mut got: Found = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| {
            let file = e.file.strip_prefix(&prefix).unwrap_or(&e.file).to_string();
            (file, e.line, e.identifier, e.message)
        })
        .collect();
    got.sort();
    got
}

fn expected(oracle: &str) -> Found {
    let oracle: Value = serde_json::from_str(oracle).unwrap();
    let mut want: Found = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["file"].as_str().unwrap().to_string(),
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_string(),
                e["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    want.sort();
    want
}

#[test]
fn the_bound_test_case_types_this_and_what_before_each_assigns() {
    let want = expected(include_str!("fixtures/pest/expected-phpstan.json"));
    assert_eq!(
        analyse("pest", &["tests/Feature", "tests/Unit"], true),
        want
    );
}

#[test]
fn a_binding_without_a_directory_covers_every_file() {
    let want = expected(include_str!(
        "fixtures/pest-everywhere/expected-phpstan.json"
    ));
    let paths = ["tests/EveryTest.php", "tests/Nested"];
    assert_eq!(analyse("pest-everywhere", &paths, true), want);
}

/// Issue #581: only `tests/Pest.php` names the test case and the trait, and the paths leave that file out.
#[test]
fn a_test_case_outside_the_paths_is_loaded() {
    let want = expected(include_str!(
        "fixtures/pest-outside-paths/expected-phpstan.json"
    ));
    let paths = ["tests/Feature/SignInTest.php"];
    assert_eq!(analyse("pest-outside-paths", &paths, true), want);
}

#[test]
fn without_the_extension_this_is_pests_test_call() {
    let got = analyse("pest", &["tests/Feature"], false);
    assert!(
        got.iter().any(
            |(file, line, _, message)| file == "tests/Feature/BoundTest.php"
                && *line == 11
                && message == "Dumped type: Pest\\PendingCalls\\TestCall"
        ),
        "{got:#?}"
    );
}

#[test]
fn an_assertion_returns_the_expectation_it_was_called_on() {
    let want = expected(include_str!(
        "fixtures/pest-expectations/expected-phpstan.json"
    ));
    assert_eq!(analyse("pest-expectations", &["tests"], true), want);
}

#[test]
fn without_the_extension_an_assertion_returns_the_mixin_without_its_properties() {
    let want = expected(include_str!(
        "fixtures/pest-expectations/expected-phpstan-without-extension.json"
    ));
    assert_eq!(analyse("pest-expectations", &["tests"], false), want);
}

/// pestphp/pest-plugin-phpstan reports `->seo->index` of an array at level 10 too: it types properties of objects only.
#[test]
fn a_higher_order_expectation_is_on_the_property_or_method_of_the_value() {
    let want = expected(include_str!(
        "fixtures/pest-higher-order/expected-phpstan.json"
    ));
    let got = analyse_with(
        "pest-higher-order",
        &["tests"],
        true,
        10,
        |root, project| {
            let mut larastan = Larastan::new(root);
            larastan.migration_directories = vec![root.join("database/migrations")];
            project.larastan = Some(larastan);
            project
                .scanned
                .push(root.join("../laravel/stubs/laravel.php"));
        },
    );
    assert_eq!(got, want);
}
