use std::path::Path;

use pun_analyse::{analyse, reports};
use pun_phpstan::config::{Options, resolve};
use serde_json::Value;

// `isset()` on a property of a property (`$meta->range->start`) makes that fetch known, as on a property of a variable,
// and `is_string($o->name ?? null)` makes `$o->name` known where the check rejects the `null` (TypeSpecifier::create()
// specifies the left side), but not where it accepts it (`is_null()`, a non-null default) (#268): PHPStan 2.3.5's
// errors on records.php at level 7
#[test]
fn isset_on_a_property_chain_and_coalesce_with_null_make_an_object_property_known() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/object-property-guards");
    let root = dir.to_string_lossy().into_owned();
    let config = resolve(&Options {
        config: Some(format!("{root}/phpstan.neon")),
        ..Options::for_project(&root)
    })
    .unwrap();
    let expected: Value =
        serde_json::from_slice(&std::fs::read(dir.join("expected-phpstan.json")).unwrap()).unwrap();
    let mut want: Vec<_> = (expected["errors"].as_array().unwrap().iter())
        .filter(|e| reports(e["identifier"].as_str().unwrap()))
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut got: Vec<_> = (analyse(&dir, &config).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want);
}
