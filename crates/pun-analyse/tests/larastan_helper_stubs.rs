use std::path::Path;

use pun_analyse::{Project, run};
use pun_phpstan::{Array, Key, Value as Parameter};

/// PHPStan reads a stub's PHPDoc instead of the declaration's: Larastan's `filled()` and `blank()` say only `!=null`,
/// so Laravel's `!=numeric|bool` is gone. The messages are PHPStan 2.3.5's with Larastan 3.14.0 on the same calls in a
/// Laravel app.
#[test]
fn a_stub_replaces_every_assertion_of_a_helper() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/larastan-helper-stubs");
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Str("max".into()));
    // a Larastan parameter turns its extension on
    parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
    let mut project = Project::from_config(&root, &parameters);
    project.analysed = vec![root.join("calls.php")];
    project.scanned = vec![root.join("helpers.php")];
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .filter(|e| e.identifier == "phpstan.dumpType")
        .map(|e| (e.line, e.message))
        .collect();
    let want = [
        (6, "Dumped type: bool|int|string"),
        (8, "Dumped type: bool|int|string|null"),
        (11, "Dumped type: bool|int|string|null"),
        (13, "Dumped type: bool|int|string"),
    ];
    assert_eq!(got, want.map(|(line, message)| (line, message.to_string())));
}
