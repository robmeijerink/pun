//! `pun composer browse` against `composer browse` 2.11.2 (the Composer the plugin host pins). `fixtures/browse.json`
//! (written by `scripts/export-browse-cases.py`) holds per case a project and a `COMPOSER_HOME`, the words after
//! `composer`, its environment, and Composer's exit code, stdout and stderr, and what it opened: the words its `xdg-open` (first on the
//! `PATH`, writing them to `opened.txt`) got. Pun must print the same bytes, exit the same way and open the same URLs,
//! except where Composer stops with an error of its own: that is a run error, which Pun prints in its own form with
//! Composer's lines, in order, and exits 2.

mod common;

use common::{PUN, scratch};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const FIXTURE: &str = include_str!("fixtures/browse.json");

/// The `xdg-open` of the cases: it adds the words it gets to `opened.txt` in the directory it runs in.
const OPENER: &str = "#!/bin/sh\nprintf '%s\\n' \"$@\" >> opened.txt\n";

/// `COMPOSER_HOME`'s config.json unless a case has its own: packagist.org off.
const HOME_CONFIG: &str = "{\n    \"repositories\": [\n        {\n            \"packagist.org\": false\n        }\n    ]\n}\n";

struct Outcome {
    exit: Option<i32>,
    stdout: String,
    stderr: String,
    opened: Option<String>,
}

fn write(base: &Path, files: &Value) {
    for (path, content) in files.as_object().into_iter().flatten() {
        let file = base.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, content.as_str().unwrap()).unwrap();
    }
}

/// The program `which` finds for `name` on the test's own `PATH`.
fn which(name: &str) -> std::path::PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
        .unwrap()
}

fn run(case: &Value) -> Outcome {
    let name = case["name"].as_str().unwrap();
    let dir = scratch("browse", name);
    let user = scratch("browse", &format!("{name}-user"));
    let bin = scratch("browse", &format!("{name}-bin"));
    let home = user.join(".composer");
    std::fs::create_dir_all(&home).unwrap();
    write(&dir, &case["files"]);
    if case["home_files"].is_null() {
        std::fs::write(home.join("config.json"), HOME_CONFIG).unwrap();
    } else {
        write(&home, &case["home_files"]);
    }
    let path = if case["opener"] == "none" {
        std::os::unix::fs::symlink(which("which"), bin.join("which")).unwrap();
        bin.clone().into_os_string()
    } else {
        std::fs::write(bin.join("xdg-open"), OPENER).unwrap();
        std::fs::set_permissions(bin.join("xdg-open"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        let system = std::env::var_os("PATH").unwrap_or_default();
        std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(&system)))
            .unwrap()
    };
    let mut command = Command::new(PUN);
    common::clean_env(&mut command, &[])
        .arg("composer")
        .args(
            case["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap()),
        )
        .current_dir(&dir)
        .env("PATH", path)
        .env("PUN_AGENT", "0")
        .env("HOME", &user)
        .env("COMPOSER_HOME", &home)
        .env("COMPOSER_CACHE_DIR", user.join(".cache"))
        .env("COMPOSER_ROOT_VERSION", "1.0.0")
        .env("COLUMNS", "500");
    for (key, value) in case["env"].as_object().into_iter().flatten() {
        command.env(key, value.as_str().unwrap());
    }
    let out = command.output().unwrap();
    // The fixture writes the project as `{dir}` and COMPOSER_HOME as `{home}`.
    let (here, home_text) = (
        dir.to_string_lossy().into_owned(),
        home.to_string_lossy().into_owned(),
    );
    let placeholders = |bytes: &[u8]| {
        (String::from_utf8_lossy(bytes))
            .replace(&here, "{dir}")
            .replace(&home_text, "{home}")
    };
    let outcome = Outcome {
        exit: out.status.code(),
        stdout: placeholders(&out.stdout),
        stderr: placeholders(&out.stderr),
        opened: std::fs::read_to_string(dir.join("opened.txt")).ok(),
    };
    for d in [&dir, &user, &bin] {
        std::fs::remove_dir_all(d).unwrap();
    }
    outcome
}

/// How a run differs from Composer's: a run error must exit 2 with Composer's lines, in order, in stderr; any other
/// run must exit and print as Composer did. Both must open what Composer opened.
fn difference(case: &Value, got: &Outcome) -> Option<String> {
    let opened = case["opened"].as_str().map(String::from);
    let shown = || {
        format!(
            "got exit {:?}\nstdout:\n{}\nstderr:\n{}\nopened: {:?}",
            got.exit, got.stdout, got.stderr, got.opened
        )
    };
    if let Some(lines) = case.get("message").and_then(Value::as_array) {
        let lines: Vec<&str> = lines.iter().map(|l| l.as_str().unwrap()).collect();
        let in_order = (lines.iter())
            .try_fold(0, |from, line| {
                got.stderr[from..]
                    .find(line)
                    .map(|at| from + at + line.len())
            })
            .is_some();
        return (got.exit != Some(2) || !in_order || got.opened != opened).then(|| {
            format!(
                "want a run error with these lines:\n{}\n{}",
                lines.join("\n"),
                shown()
            )
        });
    }
    let want = (
        case["exit"].as_i64().and_then(|c| i32::try_from(c).ok()),
        case["stdout"].as_str().unwrap(),
        case["stderr"].as_str().unwrap(),
    );
    (want != (got.exit, got.stdout.as_str(), got.stderr.as_str()) || got.opened != opened).then(
        || {
            format!(
                "want exit {:?}\nstdout:\n{}\nstderr:\n{}\nopened: {opened:?}\n{}",
                want.0,
                want.1,
                want.2,
                shown()
            )
        },
    )
}

/// Every case, so one run reports every difference rather than the first.
#[test]
fn browse_matches_composer() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let failures: Vec<String> = (cases.iter())
        .filter_map(|case| {
            let got = run(case);
            difference(case, &got).map(|d| format!("=== {}\n{d}", case["name"].as_str().unwrap()))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} cases differ from Composer:\n\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n\n")
    );
}
