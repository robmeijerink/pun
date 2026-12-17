//! `pun composer bump` against `composer bump` 2.11.2. Each case in `fixtures/bump.json` (written by
//! `scripts/export-bump-cases.py`) is a project of a composer.json, a composer.lock and an installed.json as the case
//! has them. Pun must exit as Composer does (a run error, where Composer fails with an exception, exits 2), leave
//! composer.json with the same bytes, list the same requirements in a dry run, warn about a library when Composer
//! does, and leave the lock with the same content-hash, the rest of it unchanged and its modification time kept.

mod common;

use common::{PUN, scratch};
use serde_json::{Value, json};
use std::process::Command;
use std::time::{Duration, SystemTime};

const CASES: &str = include_str!("fixtures/bump.json");

/// The lock without its content-hash, as the export script compares it.
fn without_hash(lock: &str) -> String {
    (lock.lines())
        .filter(|l| !l.trim_start().starts_with("\"content-hash\""))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn bump_matches_composer() {
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let mut failures = vec![];
    let stamp = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let dir = scratch("bump", name);
        std::fs::write(
            dir.join("composer.json"),
            case["manifest"].as_str().unwrap(),
        )
        .unwrap();
        let lock = case["lock"].as_str();
        if let Some(lock) = lock {
            std::fs::write(dir.join("composer.lock"), lock).unwrap();
            let f = std::fs::File::options()
                .write(true)
                .open(dir.join("composer.lock"))
                .unwrap();
            f.set_modified(stamp).unwrap();
        }
        if case["installed"] != false {
            let installed: Vec<Value> = (fixture["packages"].as_array().unwrap().iter())
                .chain(fixture["packages-dev"].as_array().unwrap())
                .map(|p| {
                    let mut p = p.clone();
                    let path = format!("../{}", p["name"].as_str().unwrap());
                    p["install-path"] = json!(path);
                    if case["installed"] == "dirs" {
                        std::fs::create_dir_all(
                            dir.join("vendor").join(p["name"].as_str().unwrap()),
                        )
                        .unwrap();
                    }
                    p
                })
                .collect();
            common::write_files(
                &dir,
                &[(
                    "vendor/composer/installed.json",
                    &json!({"packages": installed, "dev": true, "dev-package-names": ["acme/b", "acme/d"]})
                        .to_string(),
                )],
            );
        }
        let args: Vec<&str> = (case["args"].as_array().unwrap().iter())
            .map(|a| a.as_str().unwrap())
            .collect();
        let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
            .args(["composer", "bump"])
            .args(&args)
            .current_dir(&dir)
            .env("PUN_AGENT", "0")
            .env("HOME", &dir)
            .env("COMPOSER_HOME", dir.join(".home"))
            .output()
            .unwrap();
        let err = common::strip_ansi(&String::from_utf8_lossy(&out.stderr));
        let dry = args.contains(&"--dry-run");
        let would: Vec<Value> = (err.lines())
            .filter(|_| dry)
            .filter_map(|l| {
                let (key, change) = l.strip_prefix("   ")?.split_once(": ")?;
                let (section, package) = key.split_once('.')?;
                let after = change
                    .split_once(" → ")
                    .or_else(|| change.split_once(" -> "))?
                    .1;
                Some(json!([section, package, after]))
            })
            .collect();
        let lock_after = lock.map(|_| std::fs::read_to_string(dir.join("composer.lock")).unwrap());
        let got = json!({
            "exit": out.status.code(),
            "would": would,
            "library": err.contains("not recommended for libraries"),
            "manifest_after": std::fs::read_to_string(dir.join("composer.json")).unwrap(),
            "lock_hash_after": lock_after.as_ref().map(|l| serde_json::from_str::<Value>(l).unwrap()["content-hash"].clone()),
            "lock_rest_unchanged": lock_after.as_ref().is_none_or(|l| without_hash(l) == without_hash(lock.unwrap())),
            "lock_mtime_kept": lock.map(|_| std::fs::metadata(dir.join("composer.lock")).unwrap().modified().unwrap() == stamp),
        });
        let want = json!({
            "exit": if case["crashed"] == true { json!(2) } else { case["exit"].clone() },
            "would": case["would"],
            "library": case["library"],
            "manifest_after": case["manifest_after"],
            "lock_hash_after": case["lock_hash_after"],
            "lock_rest_unchanged": case["lock_rest_unchanged"],
            "lock_mtime_kept": case["lock_mtime_kept"],
        });
        if got != want {
            failures.push(format!(
                "{name}:\n  want {want}\n  got  {got}\n  stderr: {err}"
            ));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
