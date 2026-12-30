use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// An unsealed shape (`array{..., ...}`) takes an array's keys and values, a mixed one included below level 9, and a
/// constant array's extra offsets, as PHPStan's `ConstantArrayType::accepts()`; a value its offset or its `...<K, V>`
/// rejects is still reported.
#[test]
fn unsealed_shape_accepts_mixed_below_level_9() {
    check("Unsealed.php", "expected-level7.json", 7, 4);
}

/// An unsealed shape checks an intersection as a whole, as `ConstantArrayType::accepts()` with `checkOurKeys()`: the
/// offset that `hasOffsetValue('bar', 'string')` holds satisfies `bar: string`, while a wrong value, a missing key and
/// the key or value types the `...<K, V>` part rejects are still reported, and so is the extra offset of a
/// `non-empty-array{...}` intersection.
#[test]
fn unsealed_shape_accepts_offset_value_intersections() {
    check(
        "Intersections.php",
        "expected-intersections-level9.json",
        9,
        8,
    );
}

fn check(file: &str, expected: &str, level: u8, count: usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unsealed-shapes");
    let mut project = Project::new(vec![root.join(file)], Vec::new());
    project.level = level;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message, e.identifier))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join(expected)).unwrap()).unwrap();
    let want: Vec<_> = oracle["files"][file]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
                e["identifier"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(want.len(), count);
    assert_eq!(got, want);
}
