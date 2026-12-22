use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// The fixture's errors at level 6 on `file`, and PHPStan's from its expected-phpstan.json.
fn errors(fixture: &str, file: &str) -> (Vec<(i64, String, String)>, Vec<(i64, String, String)>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut params = pun_phpstan::Array::new();
    params.set("level".into(), pun_phpstan::Value::Int(6));
    let mut project = Project::from_config(&root, &params);
    project.analysed = vec![root.join(file)];
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    (got, want)
}

// A package's `files` autoload that `require`s the real function files, directly or in a loop over a literal list as
// pest-plugin-laravel's Autoload.php does, defines those functions; a commented-out or unrequired file does not
// (#62): PHPStan 2.3.5's errors on src/Greeter.php at level 6 after `composer install`
#[test]
fn files_required_by_an_autoloaded_file_define_their_functions() {
    let (got, want) = errors("autoload-required-files", "src/Greeter.php");
    assert_eq!(got, want);
}

// A package's function replaces the stub of the same name (Laravel's `defer()` over Swoole's, #343), unless the
// package's path names a polyfill (`array_key_last()`); a stub no package declares stays
// (`swoole_coroutine_defer()`): PHPStan 2.4.0's errors on src/Uses.php at level 6 after `composer install`
#[test]
fn a_package_function_replaces_the_stub_unless_its_path_names_a_polyfill() {
    let (got, want) = errors("vendor-function-stubs", "src/Uses.php");
    assert_eq!(got, want);
}

// A package's function named like one PHPStan's stub files declare keeps the stub's PHPDoc, so Mockery's
// array_is_list() polyfill narrows `mixed` to a list, `mixed~list` when false, and only the array part of
// `string|array<int>` (#361); str_starts_with(), which no stub file declares, narrows as before: PHPStan 2.3.5's
// errors on src/Items.php at level 6 after `composer require --dev mockery/mockery`. symfony/polyfill-php80's
// `?string $haystack` doesn't replace Mockery's str_contains() either
#[test]
fn a_package_function_keeps_the_phpdoc_of_a_phpstan_stub() {
    let (got, want) = errors("vendor-stub-phpdoc", "src/Items.php");
    assert_eq!(got, want);
}
