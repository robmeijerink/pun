use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

const DUMPS: &[&str] = &[
    "phpstan.dumpType",
    "phpstan.dumpPhpDocType",
    "phpstan.dumpNativeType",
    "phpstan.type",
];

/// PHPStan's native types that Pun's completed native types (`rules/native.rs`) lack: a call's result is the callee's
/// native return type, a built-in's without its dynamic return type extension, where Pun has the full type or none.
/// `check()` fails when one of these lines matches PHPStan.
const NATIVE_GAPS: &[(&str, i64)] = &[("native.php", 33), ("native.php", 40)];

fn check(file: &str) {
    type Diagnostic = (i64, String, String, Option<String>, bool);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/debug");
    let errors = run(&Project::new(vec![root.join(file)], Vec::new())).unwrap();
    assert!(
        errors.iter().all(
            |e| !e.identifier.starts_with("phpstan.") || DUMPS.contains(&e.identifier.as_str())
        ),
        "the deferred scope rule must not report: {errors:?}"
    );
    let selected = |id: &str| {
        DUMPS.contains(&id) || matches!(id, "arguments.count" | "ignore.unmatchedIdentifier")
    };
    let mut got: Vec<Diagnostic> = errors
        .into_iter()
        .filter(|e| selected(&e.identifier))
        .map(|e| (e.line, e.identifier, e.message, e.tip, e.can_be_ignored))
        .collect();
    let expected: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let mut want: Vec<Diagnostic> = expected
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["file"] == file && selected(e["identifier"].as_str().unwrap()))
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_string(),
                e["message"].as_str().unwrap().to_string(),
                e["tip"].as_str().map(str::to_string),
                e["ignorable"].as_bool().unwrap(),
            )
        })
        .collect();
    got.sort();
    want.sort();
    let gap =
        |d: &Diagnostic| d.1 == "phpstan.dumpNativeType" && NATIVE_GAPS.contains(&(file, d.0));
    let (got_gaps, got): (Vec<_>, Vec<_>) = got.into_iter().partition(gap);
    let (want_gaps, want): (Vec<_>, Vec<_>) = want.into_iter().partition(gap);
    assert_eq!(got, want, "{file}");
    for &(_, line) in NATIVE_GAPS.iter().filter(|(f, _)| *f == file) {
        let on = |ds: &[Diagnostic]| {
            ds.iter()
                .filter(|d| d.0 == line)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_ne!(
            on(&got_gaps),
            on(&want_gaps),
            "{file}:{line} matches PHPStan now; drop it from NATIVE_GAPS"
        );
    }
}

#[test]
fn native_types_leave_phpdoc_out() {
    check("native.php");
}

#[test]
fn named_calls_and_syntactic_arguments() {
    check("calls.php");
}

#[test]
fn phpdoc_aware_types_and_distinct_serialization() {
    check("types.php");
}

#[test]
fn literal_array_order_keys_unpack_and_unknown_fallbacks() {
    check("arrays.php");
}

#[test]
fn inferred_phpdoc_templates_are_arguments() {
    check("templates.php");
}

#[test]
fn declaration_order_and_explicit_mixed_follow_only_their_own_values() {
    check("declarations.php");
}

#[test]
fn annotation_scopes_contextual_arrows_and_invalidated_origins() {
    check("origins.php");
}

#[test]
fn contextual_callback_keeps_the_iterable_declarations_shape_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rules");
    let oracle: Value = serde_json::from_slice(
        &std::fs::read(root.join("Functions/CallToFunctionParametersRuleTest.json")).unwrap(),
    )
    .unwrap();
    let case = oracle["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["method"] == "testBug11386")
        .unwrap();
    let paths = |kind: &str| {
        case[kind]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| root.join("data").join(p.as_str().unwrap()))
            .collect()
    };
    let got: Vec<_> = run(&Project::new(paths("files"), paths("scan")))
        .unwrap()
        .into_iter()
        .filter(|e| DUMPS.contains(&e.identifier.as_str()))
        .map(|e| (e.line, e.message))
        .collect();
    let want: Vec<_> = case["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| DUMPS.contains(&e["identifier"].as_str().unwrap()))
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(got, want);
}

#[test]
fn unrelated_calls_and_deferred_rules_do_not_dump() {
    check("negative.php");
}

#[test]
fn dumps_cannot_be_locally_ignored() {
    check("ignored.php");
}

#[test]
fn missing_expression_artifacts_do_not_fabricate_mixed() {
    check("unreachable.php");
}
