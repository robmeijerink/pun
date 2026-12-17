use std::path::Path;

use pun_analyse::{analyse, reports};
use pun_phpstan::config::{Options, resolve};
use serde_json::Value;

// A PHPDoc union with `X[]` members gives a plain iterable member their value type, as TypeNodeResolver's
// resolveUnionTypeNode() reads it (#99): `\Generator|Order[]` is iterated as Order. A generic member and a member that
// is not iterable stay as they are, beside `array<X>`. PHPStan 2.3.5's errors on orders.php at level max.
fn check(neon: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/phpdoc-iterable-unions");
    let root = dir.to_string_lossy().into_owned();
    let config = resolve(&Options {
        config: Some(format!("{root}/{neon}.neon")),
        ..Options::for_project(&root)
    })
    .unwrap();
    let expected: Value =
        serde_json::from_slice(&std::fs::read(dir.join(format!("expected-{neon}.json"))).unwrap())
            .unwrap();
    let mut want: Vec<_> = (expected["errors"].as_array().unwrap().iter())
        .filter(|e| reports(e["identifier"].as_str().unwrap()))
        .map(|e| {
            (
                e["file"].as_str().unwrap().to_owned(),
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut got: Vec<_> = (analyse(&dir, &config).unwrap().into_iter())
        .map(|e| {
            let file = Path::new(&e.file)
                .strip_prefix(&dir)
                .map_or_else(|_| e.file.clone(), |f| f.to_string_lossy().into_owned());
            (file, e.line, e.identifier, e.message)
        })
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want, "{neon}");
}

#[test]
fn iterable_members_of_a_phpdoc_union_take_the_value_type_of_its_array_members() {
    check("phpstan");
}
