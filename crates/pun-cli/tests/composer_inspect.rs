//! Composer's read-only commands (`licenses`, ...) against Composer 2.11.2. Each case in
//! `fixtures/composer_inspect.json` (written by `scripts/export-composer-inspect-cases.py`) is a small project with
//! Composer's exit code and output for one command line. Pun's output is its own, so a case compares the data: the
//! values of `--format=json`, or the rows of the text, and the exit code, where Composer's exception (exit 1) is Pun's
//! run error (exit 2).

mod common;

use common::{PUN, scratch};
use pcre2::bytes::Regex;
use serde_json::Value;
use std::process::Command;

const CASES: &str = include_str!("fixtures/composer_inspect.json");

struct Outcome {
    exit: i32,
    stdout: String,
    stderr: String,
}

fn run(case: &Value) -> Outcome {
    let name = case["name"].as_str().unwrap();
    let dir = scratch("inspect", name);
    for (path, content) in case["files"].as_object().unwrap() {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, content.as_str().unwrap()).unwrap();
    }
    let args: Vec<&str> = (case["args"].as_array().unwrap().iter())
        .map(|a| a.as_str().unwrap())
        .collect();
    let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
        .arg("composer")
        .args(&args)
        .current_dir(&dir)
        .env("PUN_AGENT", "0")
        .env("HOME", &dir)
        .env("COMPOSER_HOME", dir.join(".composer"))
        .env("COMPOSER_CACHE_DIR", dir.join(".cache"))
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    // The fixture writes the project's directory as `{dir}`.
    let here = dir.to_string_lossy().into_owned();
    Outcome {
        exit: out.status.code().unwrap(),
        stdout: String::from_utf8(out.stdout)
            .unwrap()
            .replace(&here, "{dir}"),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

/// Composer stopped with an exception, or without a composer.json: Pun's run error.
fn composer_failed(case: &Value) -> bool {
    let stderr = case["stderr"].as_str().unwrap();
    case["exit"] == 1
        && (Regex::new(r"(?m)^In \S+ line \d+:$")
            .unwrap()
            .is_match(stderr.as_bytes())
            .unwrap()
            || stderr.starts_with("Composer could not find a composer.json file"))
}

/// The rows of a table Composer prints: each line's cells, split where two spaces or more separate them.
fn rows(text: &str) -> Vec<Vec<String>> {
    let gap = Regex::new(r"\s{2,}").unwrap();
    (text.lines())
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('-'))
        .map(|l| {
            let mut cells = vec![];
            let mut at = 0;
            let l = l.trim();
            for m in gap.find_iter(l.as_bytes()).flatten() {
                cells.push(l[at..m.start()].to_string());
                at = m.end();
            }
            cells.push(l[at..].to_string());
            cells
        })
        .collect()
}

/// The rows of Composer's compact table, whose columns may be one space apart: each cell is cut where its header
/// starts, from the header line that starts with `header` to the end.
fn columns(text: &str, header: &str) -> Vec<Vec<String>> {
    let mut lines = text.lines().skip_while(|l| !l.starts_with(header));
    let head = lines.next().unwrap();
    let mut starts = vec![0];
    for (i, w) in head.as_bytes().windows(2).enumerate() {
        if w[0] == b' ' && w[1] != b' ' {
            starts.push(i + 1);
        }
    }
    (lines.filter(|l| !l.trim().is_empty()))
        .map(|l| {
            (0..starts.len())
                .map(|c| {
                    let end = starts.get(c + 1).copied().unwrap_or(l.len()).min(l.len());
                    l[starts[c].min(l.len())..end].trim().to_string()
                })
                .collect()
        })
        .collect()
}

/// What Pun must report for a case, against what Composer reported.
#[expect(clippy::too_many_lines, reason = "one arm per command")]
fn check(case: &Value, pun: &Outcome) {
    let name = case["name"].as_str().unwrap();
    let args: Vec<&str> = (case["args"].as_array().unwrap().iter())
        .map(|a| a.as_str().unwrap())
        .collect();
    let stdout = case["stdout"].as_str().unwrap();
    if composer_failed(case) {
        assert_eq!(pun.exit, 2, "{name}: a run error\n{}", pun.stderr);
        return;
    }
    assert_eq!(
        pun.exit,
        i32::try_from(case["exit"].as_i64().unwrap()).unwrap(),
        "{name}: exit code\n{}{}",
        pun.stdout,
        pun.stderr
    );
    let json = args.contains(&"--format=json");
    match (args[0], json) {
        (_, true) => {
            let expected: Value = serde_json::from_str(stdout).unwrap();
            let got: Value = serde_json::from_str(&pun.stdout)
                .unwrap_or_else(|e| panic!("{name}: {e}\n{}", pun.stdout));
            assert_eq!(
                normalize(args[0], got),
                normalize(args[0], expected),
                "{name}"
            );
        }
        ("licenses", false) if args.contains(&"--format=summary") => {
            // The header, then each license and its number of dependencies.
            let expected: Vec<Vec<String>> = rows(stdout).into_iter().skip(1).collect();
            assert_eq!(rows(&pun.stdout), expected, "{name}");
        }
        ("licenses", false) => {
            // Composer's table, after the root's lines: name, version, licenses.
            let expected = columns(stdout, "Name ");
            let got: Vec<Vec<String>> = rows(&pun.stdout).into_iter().skip(1).collect();
            assert_eq!(got, expected, "{name}");
        }
        ("check-platform-reqs", false) => {
            // Each requirement's name and status.
            let status = Regex::new(r"\b(success|failed|missing)\b").unwrap();
            let lines = |text: &str| -> Vec<(String, String)> {
                (text.lines().filter(|l| !l.trim().is_empty()))
                    .map(|l| {
                        let c = status.captures(l.as_bytes()).unwrap().unwrap();
                        let word = String::from_utf8_lossy(&c[1]).into_owned();
                        (l.split_whitespace().next().unwrap().to_string(), word)
                    })
                    .collect()
            };
            assert_eq!(lines(&pun.stdout), lines(stdout), "{name}");
        }
        ("suggests", false) => {
            // The same lines, but for the rule between the two groupings.
            let lines = |text: &str| -> Vec<String> {
                (text.lines())
                    .filter(|l| !l.trim().is_empty() && !l.starts_with("---"))
                    .map(String::from)
                    .collect()
            };
            assert_eq!(lines(&pun.stdout), lines(stdout), "{name}");
        }
        ("fund", false) => {
            // Each vendor, link and its packages.
            let mut expected = vec![];
            let (mut vendor, mut packages) = (String::new(), String::new());
            for l in stdout
                .lines()
                .skip(2)
                .take_while(|l| !l.starts_with("Please"))
            {
                if let Some(url) = l.strip_prefix("    ") {
                    expected.push(format!("{vendor} {packages} {url}"));
                } else if let Some(p) = l.strip_prefix("  ") {
                    packages = p.to_string();
                } else if !l.is_empty() {
                    vendor = l.to_string();
                }
            }
            let mut got = vec![];
            for l in pun.stdout.lines() {
                if let Some(rest) = l.strip_prefix("  ") {
                    let (packages, url) = rest.split_once("  ").unwrap();
                    got.push(format!("{vendor} {packages} {url}"));
                } else {
                    vendor = l.to_string();
                }
            }
            if case["exit"] != 0 {
                assert!(pun.stdout.is_empty(), "{name}");
            } else if expected.is_empty() {
                assert!(pun.stdout.starts_with("No funding links"), "{name}");
            } else {
                assert_eq!(got, expected, "{name}");
            }
        }
        ("depends" | "why" | "prohibits" | "why-not", false) => {
            // The rows, the spaces between cells collapsed; a tree's lines under its first, in Composer's ASCII.
            let lines = |text: &str| -> Vec<String> {
                let text = text
                    .replace("`pun composer ", "`composer ")
                    .replace('└', "`-")
                    .replace('├', "|-")
                    .replace("──", "-")
                    .replace('│', "|");
                let tree = args.contains(&"--tree");
                (text.lines().skip(usize::from(tree)))
                    .map(|l| {
                        // The PHP that ran differs from machine to machine.
                        let l = match (l.find("php ("), l.find(" is installed)")) {
                            (Some(at), Some(end)) if at < end => {
                                let but = l[at..end].rfind("but ").map_or(end, |b| at + b + 4);
                                format!("{}X{}", &l[..but], &l[end..])
                            }
                            _ => l.to_string(),
                        };
                        let l = l.trim_end();
                        if tree {
                            l.to_string()
                        } else {
                            l.split_whitespace().collect::<Vec<_>>().join(" ")
                        }
                    })
                    .filter(|l| !l.is_empty())
                    .collect()
            };
            assert_eq!(lines(&pun.stdout), lines(stdout), "{name}");
        }
        ("show" | "info" | "outdated", false) => {
            // `--self --name-only` and `--path` print what Composer prints; the other cases are errors.
            assert_eq!(pun.stdout.trim_end(), stdout.trim_end(), "{name}");
        }
        (command, false) => panic!("{name}: no check for `{command}`"),
    }
}

/// An empty list as an empty map, all the way down.
fn walk(v: &mut Value) {
    match v {
        Value::Array(a) if a.is_empty() => *v = Value::Object(serde_json::Map::new()),
        Value::Array(a) => a.iter_mut().for_each(walk),
        Value::Object(m) => m.values_mut().for_each(walk),
        _ => {}
    }
}

/// Composer encodes an empty map as `[]`; Pun as `{}`. check-platform-reqs reports the version of the PHP that ran,
/// which differs from machine to machine.
fn normalize(command: &str, mut v: Value) -> Value {
    if matches!(command, "show" | "info" | "outdated") {
        // Pun shows a license by its identifier; Composer adds the SPDX name and link. A list's `release-age` is
        // relative to today.
        if let Some(licenses) = v.get_mut("licenses").and_then(Value::as_array_mut) {
            for l in licenses {
                if let Some(id) = l.get("osi").cloned() {
                    *l = id;
                }
            }
        }
        for list in v.as_object_mut().into_iter().flat_map(|m| m.values_mut()) {
            for row in list.as_array_mut().into_iter().flatten() {
                if let Some(row) = row.as_object_mut() {
                    row.remove("release-age");
                }
            }
        }
    }
    if command == "fund" {
        // The packages behind a link come in the order the repositories answer.
        for links in v.as_object_mut().into_iter().flat_map(|m| m.values_mut()) {
            for packages in links
                .as_object_mut()
                .into_iter()
                .flat_map(|m| m.values_mut())
            {
                packages
                    .as_array_mut()
                    .unwrap()
                    .sort_by_key(|p| p.as_str().unwrap().to_string());
            }
        }
    }
    if command == "check-platform-reqs" {
        for row in v.as_array_mut().unwrap() {
            if row["provider"].is_null() && row["version"] != "n/a" {
                row["version"] = "*".into();
            }
        }
    }
    walk(&mut v);
    v
}

#[test]
fn matches_composer() {
    let cases: Vec<Value> = serde_json::from_str(CASES).unwrap();
    let failed: Vec<&str> = (cases.iter())
        .filter(|case| std::panic::catch_unwind(|| check(case, &run(case))).is_err())
        .map(|case| case["name"].as_str().unwrap())
        .collect();
    assert!(
        failed.is_empty(),
        "{} cases differ: {failed:?}",
        failed.len()
    );
}
