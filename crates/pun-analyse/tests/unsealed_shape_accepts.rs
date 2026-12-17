use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// An unsealed shape (`array{..., ...}`) takes an array's keys and values, a mixed one included below level 9, and a
/// constant array's extra offsets, as PHPStan's `ConstantArrayType::accepts()`; a value its offset or its `...<K, V>`
/// rejects is still reported.
#[test]
fn unsealed_shape_accepts_mixed_below_level_9() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unsealed-shapes");
    let mut project = Project::new(vec![root.join("Unsealed.php")], Vec::new());
    project.level = 7;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message, e.identifier))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-level7.json")).unwrap()).unwrap();
    let want: Vec<_> = oracle["files"]["Unsealed.php"]["messages"]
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
    assert_eq!(want.len(), 4);
    assert_eq!(got, want);
}
