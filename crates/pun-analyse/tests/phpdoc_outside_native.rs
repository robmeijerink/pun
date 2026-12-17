use std::path::Path;

use pun_analyse::{analyse, reports};
use pun_phpstan::config::{Options, resolve};
use serde_json::Value;

// A property's PHPDoc type that is not a subtype of its native type is ignored for the native one, as
// TypehintHelper::decideType() does, and IncompatiblePropertyPhpDocTypeRule reports it (#198): `@var null|Bag<int,
// TaxBreakdown>` on `?TaxBreakdown` reads and writes as TaxBreakdown. A PHPDoc type that fits (a generic of the same
// class, a subclass, a list on `?array`) still refines it. PHPStan 2.3.5's errors on cart.php at level 6.
fn check(neon: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/phpdoc-outside-native");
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
fn a_phpdoc_type_outside_the_native_property_type_is_ignored() {
    check("phpstan");
}
