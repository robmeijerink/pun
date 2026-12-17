use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

type Error = (i64, String, String, Option<String>);

// PHPStan 2.3.5's errors on `file` at level 6 (`expected`), and Pun's.
fn errors(file: &str, expected: &str) -> (Vec<Error>, Vec<Error>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/property-phpdoc-native");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join(expected)).unwrap()).unwrap();
    let want = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
                e["tip"].as_str().map(str::to_owned),
            )
        })
        .collect();
    let mut project = Project::new(vec![root.join(file)], Vec::new());
    project.level = 6;
    let got = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message, e.tip))
        .collect();
    (got, want)
}

// A property's PHPDoc type that is not a subtype of its native type is ignored for the native type, after null is
// removed from the PHPDoc type of a property whose native type cannot hold it, as PHPStan's
// `TypehintHelper::decideType()` decides (#198): `/** @var null|Coll<TaxBreakdown> */ public ?TaxBreakdown $x`
// reads as `TaxBreakdown|null`, and as `TaxBreakdown` after a `TaxBreakdown` is assigned. It covers instance and
// static properties, properties without a PHPDoc type or without a native type, and the special cases of
// `decideType()`: a template bound, an integer over a native float, a callable PHPDoc over a native `Closure`, a native
// `parent` (also in a trait) and a PHPDoc that is only `null`.
#[test]
fn a_phpdoc_type_that_does_not_fit_the_native_type_is_ignored() {
    let (got, want) = errors("properties.php", "expected-phpstan.json");
    assert_eq!(got, want);
}
