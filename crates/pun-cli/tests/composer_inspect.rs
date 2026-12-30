//! Composer's read-only commands (`licenses`, ...) against Composer 2.11.2. Each case in
//! `fixtures/composer_inspect.json` (written by `scripts/export-composer-inspect-cases.py`) is a small project with
//! Composer's exit code and output for one command line. Pun's output is its own, so a case compares the data: the
//! values of `--format=json`, or the rows of the text, and the exit code, where Composer's exception (exit 1) is Pun's
//! run error (exit 2).
//!
//! The same holds for the cases of `fixtures/licenses.json`, `suggests.json` and `check_platform_reqs.json` (written by
//! `scripts/export-licenses-cases.py`, `export-suggests-cases.py` and `export-platform-reqs-cases.py`), which cover
//! each command's options, Composer's global options, broken files and plugins. They hold the platform Composer saw
//! (`probe`), which Pun reads through a `PHP_BINARY` that prints it, so they hold on any machine.

mod common;

use common::{PUN, scratch};
use pcre2::bytes::Regex;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const CASES: &str = include_str!("fixtures/composer_inspect.json");
const LICENSES: &str = include_str!("fixtures/licenses.json");
const SUGGESTS: &str = include_str!("fixtures/suggests.json");
const PLATFORM_REQS: &str = include_str!("fixtures/check_platform_reqs.json");

struct Outcome {
    exit: i32,
    stdout: String,
    stderr: String,
}

fn run(case: &Value) -> Outcome {
    let args: Vec<&str> = strings(&case["args"]).collect();
    run_in(case, &args, |_, _| {})
}

fn strings(v: &Value) -> impl Iterator<Item = &str> {
    (v.as_array().into_iter().flatten()).map(|a| a.as_str().unwrap())
}

/// `pun composer <args>` in a project of the case's `files`, with `setup` given the command and the project's
/// directory to add to them.
fn run_in(case: &Value, args: &[&str], setup: impl FnOnce(&mut Command, &Path)) -> Outcome {
    let name = case["name"].as_str().unwrap();
    let dir = scratch("inspect", name);
    for (path, content) in case["files"].as_object().unwrap() {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, content.as_str().unwrap()).unwrap();
    }
    let mut command = Command::new(PUN);
    common::clean_env(&mut command, &["PATH"])
        .arg("composer")
        .args(args)
        .current_dir(&dir)
        .env("PUN_AGENT", "0")
        .env("HOME", &dir)
        .env("COMPOSER_HOME", dir.join(".composer"))
        .env("COMPOSER_CACHE_DIR", dir.join(".cache"));
    // The case's environment, which turns options on as in Composer.
    for (name, value) in case
        .get("env")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        // A null leaves the variable out.
        match value.as_str() {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    setup(&mut command, &dir);
    let out = command.output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    // The fixture writes the project's directory as `{dir}`.
    let here = dir.to_string_lossy().into_owned();
    Outcome {
        exit: out.status.code().unwrap(),
        stdout: String::from_utf8(out.stdout)
            .unwrap()
            .replace(&here, "{dir}"),
        stderr: String::from_utf8(out.stderr)
            .unwrap()
            .replace(&here, "{dir}"),
    }
}

/// A case of the command fixtures run as their recorder ran Composer: its files as one git commit where it says
/// `git`, `COMPOSER_ROOT_VERSION=1.0.0` and its own `env` (a null leaves a variable out), the global options it puts
/// `before` the command, and the platform `probe` through `PHP_BINARY`.
fn replay(command: &str, case: &Value, probe: Option<&Value>) -> Outcome {
    let mut args: Vec<&str> = strings(&case["before"]).collect();
    // check-platform-reqs's cases hold the words after the command's name.
    if command == "check-platform-reqs" {
        args.push(command);
    }
    args.extend(strings(&case["args"]));
    let bin = scratch("inspect-php", case["name"].as_str().unwrap());
    let out = run_in(case, &args, |c, dir| {
        if case["git"] == true {
            git_commit(dir);
        }
        c.env("COMPOSER_ROOT_VERSION", "1.0.0");
        for (key, value) in case
            .get("env")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            match value.as_str() {
                Some(value) => c.env(key, value),
                None => c.env_remove(key),
            };
        }
        if let Some(probe) = probe {
            std::fs::write(bin.join("probe.json"), probe.to_string()).unwrap();
            let php = bin.join("php");
            let script = format!("#!/bin/sh\ncat '{}'\n", bin.join("probe.json").display());
            std::fs::write(&php, script).unwrap();
            std::fs::set_permissions(&php, std::os::unix::fs::PermissionsExt::from_mode(0o755))
                .unwrap();
            c.env("PHP_BINARY", php);
        }
    });
    std::fs::remove_dir_all(&bin).unwrap();
    out
}

/// The case's files as the one commit of a repository on `main`, made as the recorder made it (the same author,
/// committer and dates), so it has the same hash.
fn git_commit(dir: &Path) {
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["add", "-A"],
        &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "one"],
    ] {
        let status = common::clean_env(&mut Command::new("git"), &["PATH"])
            .args(args)
            .current_dir(dir)
            .env("HOME", dir)
            .envs([
                ("GIT_AUTHOR_NAME", "a"),
                ("GIT_AUTHOR_EMAIL", "a@b"),
                ("GIT_COMMITTER_NAME", "a"),
                ("GIT_COMMITTER_EMAIL", "a@b"),
                ("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z"),
                ("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z"),
            ])
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }
}

/// A command fixture's case in this file's shape: the command's name first, its format as `--format=<format>`, and
/// Composer's colours and links taken out of its output, as they are out of Pun's.
fn shaped(command: &str, case: &Value) -> Value {
    let mut words: Vec<String> = vec![command.to_string()];
    let mut given = strings(&case["args"])
        .skip_while(|a| *a == command)
        .peekable();
    while let Some(word) = given.next() {
        match word {
            "-f" | "--format" => {
                let format = given.next().unwrap_or_default();
                words.push(format!("--format={format}"));
            }
            _ => words.push(word.to_string()),
        }
    }
    let mut out = case.clone();
    out["args"] = words.into();
    out["stdout"] = plain(case["stdout"].as_str().unwrap()).into();
    out
}

/// `text` without its ANSI colours and terminal links.
fn plain(text: &str) -> String {
    let codes = Regex::new(r"\x1b\[[0-9;]*m|\x1b\]8;;[^\x1b]*\x1b\\").unwrap();
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    for m in codes.find_iter(text.as_bytes()).flatten() {
        out.extend_from_slice(&text.as_bytes()[at..m.start()]);
        at = m.end();
    }
    out.extend_from_slice(&text.as_bytes()[at..]);
    String::from_utf8(out).unwrap()
}

/// Composer stopped with an exception (whose lines a command fixture keeps as `message`), or without a composer.json:
/// Pun's run error.
fn composer_failed(case: &Value) -> bool {
    let stderr = case["stderr"].as_str().unwrap();
    case["exit"] == 1
        && (case.get("message").is_some()
            || Regex::new(r"(?m)^In \S+ line \d+:$")
                .unwrap()
                .is_match(stderr.as_bytes())
                .unwrap()
            || stderr.starts_with("Composer could not find a composer.json file"))
}

/// `--latest`'s warnings about the versions it passes over, for the platform or the cooldown, without how long the
/// cooldown has left, which is relative to now.
fn passed_over(stderr: &str) -> Vec<String> {
    (stderr.lines())
        .map(|l| l.trim().trim_start_matches("! "))
        .filter(|l| l.starts_with("Cannot use "))
        .map(|l| match l.find("available in ") {
            Some(at) => {
                let start = at + "available in ".len();
                let end = l[start..].find([',', ')']).map_or(l.len(), |e| start + e);
                format!("{}<left>{}", &l[..start], &l[end..])
            }
            None => l.to_string(),
        })
        .collect()
}

/// The rows of `--latest`'s table, the spaces between cells collapsed (Composer's widest cell is one space from the
/// next): without Pun's group headings and the mark of its warnings, and with what is relative to now, a release's
/// age and the time a cooldown has left, as a placeholder.
fn latest_rows(text: &str) -> Vec<String> {
    let relative = [
        (
            r"\d+ (?:year|month|week|day)s? old|from (?:this|last) week",
            "<age>",
        ),
        (
            r"\((\S+ in )?(?:\d+[dhm](?: \d+[dhm])*|<1m)( left)?\)",
            "(<left>)",
        ),
    ]
    .map(|(pattern, with)| (Regex::new(pattern).unwrap(), with));
    (text.lines())
        .map(|l| {
            l.trim_start()
                .trim_start_matches("⚠ ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|l| !l.is_empty() && !l.ends_with(':') && l != "Everything up to date")
        .map(|mut l| {
            for (re, with) in &relative {
                let mut out = String::new();
                let mut at = 0;
                for m in re.find_iter(l.as_bytes()).flatten() {
                    out.push_str(&l[at..m.start()]);
                    out.push_str(with);
                    at = m.end();
                }
                l = out + &l[at..];
            }
            l
        })
        .collect()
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
        // The exception's message: the line after `In <file> line <n>:` (and its class, with -v).
        let class = Regex::new(r"^\[[\w\\]+\]$").unwrap();
        let lines: Vec<&str> = (case["stderr"].as_str().unwrap().lines())
            .map(str::trim)
            .filter(|l| !l.is_empty() && !class.is_match(l.as_bytes()).unwrap())
            .collect();
        if let Some(at) = lines
            .iter()
            .position(|l| l.starts_with("In ") && l.ends_with(':'))
        {
            assert!(
                pun.stderr.contains(lines[at + 1]),
                "{name}: the message {:?}\n{}",
                lines[at + 1],
                pun.stderr
            );
        }
        return;
    }
    assert_eq!(
        pun.exit,
        i32::try_from(case["exit"].as_i64().unwrap()).unwrap(),
        "{name}: exit code\n{}{}",
        pun.stdout,
        pun.stderr
    );
    if matches!(args[0], "show" | "info" | "outdated") {
        assert_eq!(
            passed_over(&pun.stderr),
            passed_over(case["stderr"].as_str().unwrap()),
            "{name}: warnings"
        );
        // What Composer says it does without a composer.json: which repositories it reads, or that it drops --latest.
        let notes = |text: &str| -> Vec<String> {
            (text.lines())
                .filter(|l| l.starts_with("No composer.json found"))
                .map(String::from)
                .collect()
        };
        assert_eq!(
            notes(&pun.stderr),
            notes(case["stderr"].as_str().unwrap()),
            "{name}: notes"
        );
    }
    let json = args.contains(&"--format=json");
    let quiet = args.iter().any(|a| matches!(*a, "-q" | "--quiet"));
    match (args[0], json) {
        // -q: Composer prints only errors, and nothing here.
        _ if quiet => assert_eq!((stdout, pun.stdout.as_str()), ("", ""), "{name}"),
        (_, true) => {
            let expected: Value = serde_json::from_str(stdout).unwrap();
            let got: Value = serde_json::from_str(&pun.stdout)
                .unwrap_or_else(|e| panic!("{name}: {e}\n{}", pun.stdout));
            let shown = normalize(args[0], expected.clone());
            assert_eq!(normalize(args[0], got), shown, "{name}");
            // Composer's layout too (`JsonFile::encode`), where nothing in it differs by machine or by time.
            if shown == expected {
                assert_eq!(pun.stdout, stdout, "{name}: the layout");
            }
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
        ("show" | "info" | "outdated", false)
            if !args.contains(&"--tree")
                && (args[0] == "outdated"
                    || args.contains(&"--latest")
                    || args.contains(&"--outdated")) =>
        {
            assert_eq!(latest_rows(&pun.stdout), latest_rows(stdout), "{name}");
        }
        ("show" | "info" | "outdated", false) => {
            // `--self --name-only` and `--path` print what Composer prints; the other cases are errors.
            assert_eq!(pun.stdout.trim_end(), stdout.trim_end(), "{name}");
        }
        (command, false) => panic!("{name}: no check for `{command}`"),
    }
}

/// check-platform-reqs reports the version of the PHP that ran, which differs from machine to machine.
fn normalize(command: &str, mut v: Value) -> Value {
    if matches!(command, "show" | "info" | "outdated") {
        // A list's `release-age`, and the time a cooldown has left, are relative to now, so only whether they are
        // there counts.
        if let Some(left) = v.get_mut("cooldown-available-in") {
            *left = "<left>".into();
        }
        for list in v.as_object_mut().into_iter().flat_map(|m| m.values_mut()) {
            for row in list.as_array_mut().into_iter().flatten() {
                if let Some(age) = row.get_mut("release-age").filter(|a| *a != "") {
                    *age = "<age>".into();
                }
                if let Some(left) = row.get_mut("cooldown-available-in") {
                    *left = "<left>".into();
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
    v
}

/// Every case of the command fixtures, so one run reports every difference rather than the first.
#[test]
fn matches_composer_in_the_command_fixtures() {
    let mut failed = vec![];
    for (command, text) in [
        ("licenses", LICENSES),
        ("suggests", SUGGESTS),
        ("check-platform-reqs", PLATFORM_REQS),
    ] {
        let fixture: Value = serde_json::from_str(text).unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let pun = replay(command, case, fixture.get("probe"));
            let shaped = shaped(command, case);
            if std::panic::catch_unwind(|| check(&shaped, &pun)).is_err() {
                failed.push(format!("{command} {}", case["name"].as_str().unwrap()));
            }
        }
    }
    assert!(
        failed.is_empty(),
        "{} cases differ: {failed:?}",
        failed.len()
    );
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

/// A package without a description or a homepage, and a metapackage, which has no path: Composer 2.11.2 leaves the
/// first two empty and prints `null` for the path.
#[test]
fn show_leaves_what_a_package_lacks_empty() {
    let case = serde_json::json!({"name": "show-empty", "files": {
        "composer.json": r#"{"name": "x/y", "version": "1.0.0", "require": {"acme/meta": "*"}}"#,
        "vendor/composer/installed.json": r#"{"packages": [{"name": "acme/meta", "version": "1.0.0", "version_normalized": "1.0.0.0", "type": "metapackage", "install-path": null}], "dev": true, "dev-package-names": []}"#,
    }});
    let show = |args: &[&str]| run_in(&case, args, |_, _| {}).stdout;
    assert_eq!(rows(&show(&["show"])), [["acme/meta", "1.0.0"]]);
    assert_eq!(show(&["show", "--path"]), "acme/meta null\n");
    let details = show(&["show", "acme/meta"]);
    let value = |key: &str| {
        details
            .lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
            .map(str::trim)
    };
    assert_eq!(value("description"), Some(""), "{details}");
    assert_eq!(value("homepage"), Some(""), "{details}");
    assert_eq!(value("path"), Some("null"), "{details}");
}

/// `show --platform` as Composer 2.11.2 shows a package config.platform turns off (checked against the pinned
/// composer.phar; json is in every PHP): in the list, at the version PHP has, said to be disabled; asked for by name
/// it is not found. The packages Composer describes itself keep its words.
#[test]
fn show_platform_lists_disabled_packages() {
    let dir = scratch("inspect", "platform-disabled");
    std::fs::write(
        dir.join("composer.json"),
        r#"{"name": "acme/app", "version": "1.0.0", "config": {"platform": {"ext-json": false}}}"#,
    )
    .unwrap();
    let show = |args: &[&str]| {
        common::clean_env(&mut Command::new(PUN), &["PATH"])
            .args(["composer", "show"])
            .args(args)
            .current_dir(&dir)
            .env("PUN_AGENT", "0")
            .env("HOME", &dir)
            .env("COMPOSER_HOME", dir.join(".composer"))
            .output()
            .unwrap()
    };
    let out = show(&["-p", "--format=json"]);
    let list: Value = serde_json::from_slice(&out.stdout).unwrap();
    let platform = list["platform"].as_array().unwrap();
    let json = platform.iter().find(|p| p["name"] == "ext-json").unwrap();
    assert_eq!(
        json["description"],
        "The json PHP extension. Package disabled via config.platform"
    );
    let php = platform.iter().find(|p| p["name"] == "php").unwrap();
    assert_eq!(php["description"], "The PHP interpreter");
    let out = show(&["-p", "ext-json"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains(
        "Package \"ext-json\" not found, try using --available (-a) to show all available packages."
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `--latest` with the cooldown over a Composer repository (here a `file://` one, which Composer reads from the
/// disk) whose versions lack the `published-time` it needs: Composer's error; with `require-published-time` false the
/// cooldown goes by `time` and holds the newer version back (Composer 2.11.2's own output).
#[test]
fn show_latest_needs_a_published_time() {
    let dir = scratch("inspect", "published-time");
    let repo = dir.join("repo");
    std::fs::create_dir_all(repo.join("p2/acme")).unwrap();
    std::fs::create_dir_all(dir.join("vendor/composer")).unwrap();
    std::fs::create_dir_all(dir.join("vendor/acme/z")).unwrap();
    let url = format!("file://{}", repo.display());
    std::fs::write(
        repo.join("packages.json"),
        format!(r#"{{"packages": [], "metadata-url": "{url}/p2/%package%.json"}}"#),
    )
    .unwrap();
    let version = |v: &str, time: &str| {
        format!(
            r#"{{"name": "acme/z", "version": "{v}", "type": "library", "time": "{time}", "dist": {{"type": "zip", "url": "https://example.com/z.zip"}}}}"#
        )
    };
    let installed = version("1.0.0", "1920-01-01T00:00:00+00:00");
    std::fs::write(
        repo.join("p2/acme/z.json"),
        format!(
            r#"{{"packages": {{"acme/z": [{}, {installed}]}}}}"#,
            version("1.1.0", "2024-01-01T00:00:00+00:00")
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("vendor/composer/installed.json"),
        format!(
            r#"{{"packages": [{}], "dev": true, "dev-package-names": []}}"#,
            installed.replacen(
                '{',
                r#"{"installation-source": "dist", "install-path": "../acme/z", "#,
                1
            )
        ),
    )
    .unwrap();
    let show = |repository: &str| {
        std::fs::write(
            dir.join("composer.json"),
            format!(
                r#"{{"name": "acme/app", "version": "1.0.0", "require": {{"acme/z": "*"}}, "repositories": [{{"packagist.org": false}}, {repository}], "config": {{"policy": {{"cooldown": {{"period": "36500 days"}}}}}}}}"#
            ),
        )
        .unwrap();
        let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
            .args(["composer", "show", "--latest", "--format=json"])
            .current_dir(&dir)
            .env("PUN_AGENT", "0")
            .env("HOME", &dir)
            .env("COMPOSER_HOME", dir.join(".composer"))
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        (
            out.status.code(),
            String::from_utf8(out.stdout).unwrap(),
            stderr,
        )
    };
    let (code, _, err) = show(&format!(r#"{{"type": "composer", "url": "{url}"}}"#));
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains(&format!(
            "acme/z 1.1.0 from composer repo ({url}) has no published-time, so the cooldown policy configured in \"policy.cooldown\" cannot tell whether it is new or old."
        )),
        "{err}"
    );
    let (code, out, err) = show(&format!(
        r#"{{"type": "composer", "url": "{url}", "require-published-time": false}}"#
    ));
    assert_eq!(code, Some(0), "{err}");
    let list: Value = serde_json::from_str(&out).unwrap();
    let row = &list["installed"][0];
    assert_eq!(
        (
            &row["latest"],
            &row["latest-status"],
            &row["latest-release-date"]
        ),
        (
            &json!("1.1.0"),
            &json!("cooldown"),
            &json!("2024-01-01T00:00:00+00:00")
        ),
        "{out}"
    );
    // The hours after the days depend on the time of day: none, `1 hour` or more.
    assert!(
        row["cooldown-available-in"]
            .as_str()
            .is_some_and(|t| t.contains(" days")),
        "{out}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A word with what a terminal acts on inside it: a clear screen, a window title, a carriage return, a backspace, a
/// bell and the C1 control U+009B.
fn hostile(word: &str) -> String {
    let (start, end) = word.split_at(1);
    format!("{start}\x1b[2J\x1b]0;title\x07\r\x08\x07\u{9b}{end}")
}

/// A package's metadata can't drive the terminal of whoever reads it, from vendor/, the lock or a repository. Composer
/// 2.11.2 prints the same words for these files (`ConsoleIO::sanitize`), and keeps only the C1 control.
#[test]
fn metadata_cant_drive_the_terminal() {
    let package = json!({
        "name": "evil/pkg", "version": "1.0.0", "version_normalized": "1.0.0.0", "type": "library",
        "description": hostile("described"), "keywords": [hostile("keyword")], "license": [hostile("licensed")],
        "homepage": hostile("homepage"), "abandoned": hostile("replacement"), "suggest": {hostile("suggested"): "why"},
        "funding": [{"type": "other", "url": format!("https://example.com/{}", hostile("funded"))}],
        "bin": [hostile("binary")], "install-path": "../evil/pkg",
    });
    let mut broken = package.clone();
    broken["version"] = hostile("version").into();
    broken["version_normalized"] = Value::Null;
    let project = |locked: &Value| {
        json!({"name": "terminal", "files": {
            "composer.json": json!({
                "name": "acme/app", "version": "1.0.0", "require": {"evil/pkg": "*"},
                "repositories": [{"packagist.org": false}, {"type": "composer", "url": "repo"}],
            }).to_string(),
            "repo/p2/evil/pkg~dev.json": r#"{"packages": {"evil/pkg": []}}"#,
            "repo/p2/evil/pkg.json": json!({"packages": {"evil/pkg": [package]}}).to_string(),
            "composer.lock": json!({"content-hash": "x", "packages": [locked], "packages-dev": []}).to_string(),
            "vendor/composer/installed.json":
                json!({"packages": [package], "dev": true, "dev-package-names": []}).to_string(),
            "vendor/evil/pkg/composer.json": "{}",
            format!("vendor/bin/{}", hostile("binary")): "",
        }})
    };
    let good = project(&package);
    let bad = project(&broken);
    for (case, args, words) in [
        (&good, "show", &["described"][..]),
        (&good, "show --tree", &["described"]),
        (&good, "show --locked", &["described"]),
        (&good, "show --latest", &["described", "replacement"]),
        (
            &good,
            "show evil/pkg",
            &["described", "keyword", "licensed", "homepage"],
        ),
        (
            &good,
            "show --all evil/pkg",
            &["described", "keyword", "licensed", "homepage"],
        ),
        (&good, "search --only-name evil", &["evil/pkg"]),
        (&good, "fund", &["https://example.com/funded"]),
        (&good, "licenses", &["licensed"]),
        (&good, "licenses --format=summary", &["licensed"]),
        (&good, "suggests --list", &["suggested"]),
        (&good, "suggests --by-suggestion", &["suggested"]),
        (&good, "audit --locked", &["replacement"]),
        (&good, "exec --list", &["binary"]),
        // An error that quotes the metadata.
        (&bad, "show --locked", &["\"version\""]),
        // JSON keeps the text, escaped.
        (
            &good,
            "show --format=json",
            &["d\\u001b[2J", "\\u009bescribed"],
        ),
        (
            &good,
            "fund --format=json",
            &["f\\u001b[2J", "\\u009bunded"],
        ),
    ] {
        let args: Vec<&str> = args.split(' ').collect();
        let out = run_in(case, &args, |_, dir| {
            let url = format!("file://{}/repo/p2/%package%.json", dir.display());
            let repository =
                json!({"packages": [], "metadata-url": url, "available-packages": ["evil/pkg"]});
            std::fs::write(dir.join("repo/packages.json"), repository.to_string()).unwrap();
        });
        let text = out.stdout + &out.stderr;
        assert!(
            !text.contains(|c: char| c.is_control() && c != '\n'),
            "{args:?}: {text:?}"
        );
        for word in words {
            assert!(text.contains(word), "{args:?} lacks {word}: {text}");
        }
    }
}
