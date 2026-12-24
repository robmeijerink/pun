//! What Pun does with a composer.json that Composer 2.11.2 refuses to load, command by command, against
//! `fixtures/composer_load.json` (written by `scripts/export-composer-load-cases.py`). Composer checks the root as it
//! loads it: JSON (jsonlint describes an error), the schema as shipped, then `RootPackageLoader`. A command that needs
//! the project stops; one that only tries it (`show --platform`, `config`) goes on without, and a script command
//! exists only when composer.json's JSON has the script. Each root breaks one of those (beside two Composer takes),
//! and every command Pun has that loads composer.json runs on each.
//!
//! Where Composer stopped with an exception (exit 1), Pun stops with a run error (exit 2) and Composer's lines, in
//! order; where Composer failed with an error of Symfony's own (`Command "…" is not defined.`), Pun's run error has
//! that line. Otherwise Pun exits as Composer did. The human output is Pun's own, so it isn't compared further.

mod common;

use common::{PUN, scratch};
use serde_json::Value;
use std::process::Command;

const FIXTURE: &str = include_str!("fixtures/composer_load.json");

/// Composer crashes here before it loads the project: `RemoveCommand` reads composer.json itself and PHP's `foreach`
/// fails on the string `require`. Pun stops at the schema's error, as Composer does for every other command.
const COMPOSER_CRASHES: &[(&str, &str)] = &[("schema-type", "remove")];

struct Outcome {
    exit: Option<i32>,
    stderr: String,
}

fn strings(value: &Value) -> Vec<&str> {
    (value.as_array().unwrap().iter())
        .map(|v| v.as_str().unwrap())
        .collect()
}

/// Pun's run of `words` in a project with the root's composer.json (named as its `COMPOSER` says) and an empty
/// installed.json, under the root's environment.
fn run(root: &Value, words: &[&str], name: &str) -> (Outcome, String) {
    let dir = scratch("load", name);
    let home = scratch("load-home", name);
    let env = root["env"].as_object().unwrap();
    let file = env
        .get("COMPOSER")
        .and_then(Value::as_str)
        .unwrap_or("composer.json");
    std::fs::write(dir.join(file), root["composer.json"].as_str().unwrap()).unwrap();
    std::fs::create_dir_all(dir.join("vendor/composer")).unwrap();
    std::fs::write(
        dir.join("vendor/composer/installed.json"),
        r#"{"packages": [], "dev": true, "dev-package-names": []}"#,
    )
    .unwrap();
    let mut command = Command::new(PUN);
    common::clean_env(&mut command, &["PATH"])
        .args(words)
        .current_dir(&dir)
        .env("PUN_AGENT", "0")
        .env("COLUMNS", "500")
        .env("HOME", &home)
        .env("COMPOSER_HOME", home.join(".composer"))
        .env("COMPOSER_CACHE_DIR", home.join(".cache"));
    for (key, value) in env {
        command.env(key, value.as_str().unwrap());
    }
    let out = command.output().unwrap();
    let shown = dir.to_string_lossy().into_owned();
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
    let outcome = Outcome {
        exit: out.status.code(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    };
    (outcome, shown)
}

/// How a run differs from Composer's case, if it does.
fn difference(case: &Value, got: &Outcome, dir: &str) -> Option<String> {
    let exit = i32::try_from(case["exit"].as_i64().unwrap()).unwrap();
    if let Some(message) = case.get("message") {
        let lines: Vec<String> = (strings(message).into_iter())
            .map(|l| l.replace("{dir}", dir))
            .collect();
        let in_order = (lines.iter())
            .try_fold(0, |from, line| {
                got.stderr[from..]
                    .find(line.as_str())
                    .map(|at| from + at + line.len())
            })
            .is_some();
        return (got.exit != Some(2) || !in_order).then(|| {
            format!(
                "want a run error (exit 2) with these lines:\n{}\ngot exit {:?}:\n{}",
                lines.join("\n"),
                got.exit,
                got.stderr
            )
        });
    }
    if got.exit == Some(exit) {
        return None;
    }
    // Symfony's own error, which Composer prints without an exception block: a run error for Pun, with its lines in
    // order (Composer's warning that it guessed the root version aside).
    if let Some(stderr) = case.get("stderr")
        && exit == 1
        && got.exit == Some(2)
    {
        let lines: Vec<&str> = (strings(stderr).into_iter())
            .filter(|l| !l.starts_with("Composer could not detect the root package"))
            .collect();
        let in_order = (lines.iter())
            .try_fold(0, |from, line| {
                got.stderr[from..]
                    .find(line)
                    .map(|at| from + at + line.len())
            })
            .is_some();
        return (!in_order).then(|| {
            format!(
                "want a run error with these lines:\n{}\ngot:\n{}",
                lines.join("\n"),
                got.stderr
            )
        });
    }
    Some(format!(
        "want exit {exit}, got {:?}:\n{}",
        got.exit, got.stderr
    ))
}

/// Every case, so one run reports every difference rather than the first.
#[test]
fn loads_composer_json_as_composer() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut failures = vec![];
    for case in fixture["cases"].as_array().unwrap() {
        let (root, command) = (
            case["root"].as_str().unwrap(),
            case["command"].as_str().unwrap(),
        );
        if COMPOSER_CRASHES.contains(&(root, command)) {
            continue;
        }
        let words = strings(&fixture["commands"][command]);
        let (got, dir) = run(
            &fixture["roots"][root],
            &words,
            &format!("{root}-{command}"),
        );
        if let Some(difference) = difference(case, &got, &dir) {
            failures.push(format!("=== {root} / {command}\n{difference}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
