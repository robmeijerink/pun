//! `pun composer config` against `composer config` 2.11.2 (the Composer the plugin host pins). `fixtures/config.json`
//! (written by `scripts/export-config-cases.py`) holds per case a project and a `COMPOSER_HOME`, the words after
//! `composer`, its environment, and Composer's exit code, stdout and stderr, and every file of both afterwards. Pun
//! must print the same bytes, exit the same way and leave the same files, byte for byte, except where Composer stops
//! with an error of its own (exit 1 with an exception): that is a run error, which Pun prints in its own form with
//! Composer's lines, in order, and exits 2. The `.htaccess` Composer writes in `COMPOSER_HOME` on every command isn't
//! `config`'s, and isn't compared, nor are Composer's warnings about `COMPOSER_AUTH`, which Pun doesn't print.

mod common;

use common::{PUN, scratch};
use serde_json::{Map, Value};
use std::path::Path;
use std::process::Command;

const FIXTURE: &str = include_str!("fixtures/config.json");

struct Outcome {
    exit: Option<i32>,
    stdout: String,
    stderr: String,
    after: Map<String, Value>,
    home_after: Map<String, Value>,
}

fn write(base: &Path, files: &Value) {
    for (path, content) in files.as_object().unwrap() {
        let file = base.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, content.as_str().unwrap()).unwrap();
    }
}

/// Every file under `base` but caches and `.htaccess`, by its path, with the temporary directories as placeholders.
fn tree(base: &Path, placeholders: &dyn Fn(&str) -> String) -> Map<String, Value> {
    let mut out = Map::new();
    let mut dirs = vec![base.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "cache" {
                    dirs.push(path);
                }
            } else if name != ".htaccess" {
                let relative = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                let text = std::fs::read_to_string(&path).unwrap();
                out.insert(relative, Value::String(placeholders(&text)));
            }
        }
    }
    out
}

fn run(case: &Value) -> Outcome {
    let name = case["name"].as_str().unwrap();
    let dir = scratch("config", name);
    let user = scratch("config", &format!("{name}-user"));
    let home = user.join(".composer");
    std::fs::create_dir_all(&home).unwrap();
    write(&dir, &case["files"]);
    write(&home, &case["home_files"]);
    let mut command = Command::new(PUN);
    common::clean_env(&mut command, &["PATH"])
        .arg("composer")
        .args(
            case["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap()),
        )
        .current_dir(&dir)
        .env("PUN_AGENT", "0")
        .env("HOME", &user)
        .env("COMPOSER_HOME", &home)
        .env("COMPOSER_CACHE_DIR", user.join(".cache"))
        .env("COMPOSER_ROOT_VERSION", "1.0.0")
        .env("COLUMNS", "500");
    // The case's own environment, where a null leaves a variable out.
    for (key, value) in (case.get("env").and_then(Value::as_object).into_iter()).flatten() {
        match value.as_str() {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    let out = command.output().unwrap();
    // The fixture writes COMPOSER_HOME as `{home}`, the project as `{dir}` and HOME as `{user}`.
    let canonical = |p: &Path| p.canonicalize().unwrap().to_string_lossy().into_owned();
    let paths = [
        (canonical(&home), "{home}"),
        (home.to_string_lossy().into_owned(), "{home}"),
        (canonical(&dir), "{dir}"),
        (dir.to_string_lossy().into_owned(), "{dir}"),
        (canonical(&user), "{user}"),
        (user.to_string_lossy().into_owned(), "{user}"),
    ];
    let placeholders = |text: &str| {
        (paths.iter()).fold(text.to_string(), |text, (path, placeholder)| {
            text.replace(path.as_str(), placeholder)
        })
    };
    let outcome = Outcome {
        exit: out.status.code(),
        stdout: placeholders(&String::from_utf8_lossy(&out.stdout)),
        stderr: placeholders(&String::from_utf8_lossy(&out.stderr)),
        after: tree(&dir, &placeholders),
        home_after: tree(&home, &placeholders),
    };
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&user).unwrap();
    outcome
}

/// How the files left behind differ from Composer's.
fn files_difference(case: &Value, got: &Outcome) -> Option<String> {
    let mut want_home = case["home_after"].as_object().unwrap().clone();
    want_home.remove(".htaccess");
    let want = (case["after"].as_object().unwrap(), &want_home);
    (want != (&got.after, &got.home_after)).then(|| {
        format!(
            "files, want:\n{:#?}\n{:#?}\ngot:\n{:#?}\n{:#?}",
            want.0, want.1, got.after, got.home_after
        )
    })
}

/// How a run differs from a Composer error: Pun must exit 2 with Composer's lines, in order, in stderr.
fn run_error_difference(lines: &[&str], got: &Outcome) -> Option<String> {
    let in_order = (lines.iter())
        .try_fold(0, |from, line| {
            got.stderr[from..]
                .find(line)
                .map(|at| from + at + line.len())
        })
        .is_some();
    (got.exit != Some(2) || !got.stdout.is_empty() || !in_order).then(|| {
        format!(
            "run error, want exit 2 and these lines in stderr:\n{}\ngot exit {:?}\nstdout:\n{}\nstderr:\n{}",
            lines.join("\n"),
            got.exit,
            got.stdout,
            got.stderr
        )
    })
}

/// Composer's stderr without its warnings about `COMPOSER_AUTH`: a setting it ignores there, and a value that doesn't
/// match the schema, with the errors listed under it.
fn without_auth_warnings(stderr: &str) -> String {
    let mut kept = String::new();
    let mut listing = false;
    for line in stderr.split_inclusive('\n') {
        listing = (listing && line.starts_with(" - "))
            || line.starts_with("\"COMPOSER_AUTH\" does not match the expected JSON schema");
        let ignored = line.starts_with("Ignoring the \"")
            && line.contains(
                "\" config set in COMPOSER_AUTH, only authentication settings can be set there.",
            );
        if !listing && !ignored {
            kept.push_str(line);
        }
    }
    kept
}

/// How a run differs from Composer's result: the same exit code, stdout and stderr.
fn result_difference(case: &Value, got: &Outcome) -> Option<String> {
    let stderr = without_auth_warnings(case["stderr"].as_str().unwrap());
    let want = (
        case["exit"].as_i64().and_then(|c| i32::try_from(c).ok()),
        case["stdout"].as_str().unwrap(),
        stderr.as_str(),
    );
    (want != (got.exit, got.stdout.as_str(), got.stderr.as_str())).then(|| {
        format!(
            "want exit {:?}\nstdout:\n{}\nstderr:\n{}\ngot exit {:?}\nstdout:\n{}\nstderr:\n{}",
            want.0, want.1, want.2, got.exit, got.stdout, got.stderr
        )
    })
}

/// Every case, so one run reports every difference rather than the first.
#[test]
fn config_matches_composer() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let mut failures = vec![];
    for case in cases {
        let got = run(case);
        let output = match case.get("message").and_then(Value::as_array) {
            Some(message) => {
                let lines: Vec<&str> = message.iter().map(|l| l.as_str().unwrap()).collect();
                run_error_difference(&lines, &got)
            }
            None => result_difference(case, &got),
        };
        let differences: Vec<String> = [output, files_difference(case, &got)]
            .into_iter()
            .flatten()
            .collect();
        if !differences.is_empty() {
            failures.push(format!(
                "=== {}\n{}",
                case["name"].as_str().unwrap(),
                differences.join("\n")
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ from Composer:\n\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n\n")
    );
}

/// `config --editor` as Composer 2.11.2 runs it (the files an `EDITOR` gets are those the pinned composer.phar gave
/// it): composer.json, the auth file beside it with `--auth`, the global config.json with `-g`; without `EDITOR`, the
/// first of Composer's editors on the `PATH`. The editor's own exit code changes nothing; nothing else is written.
#[test]
fn editor_opens_the_file_as_composer() {
    let dir = scratch("config", "editor");
    let (bin, home) = (dir.join("bin"), dir.join("home"));
    std::fs::create_dir_all(&bin).unwrap();
    let log = dir.join("edited.log");
    let editor = |name: &str| {
        let script = bin.join(name);
        let text = format!(
            "#!/bin/sh\necho \"{name} $@\" >> '{}'\nexit 3\n",
            log.display()
        );
        std::fs::write(&script, text).unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        script
    };
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("composer.json"), "{\"name\": \"acme/app\"}\n").unwrap();
    let config = |args: &[&str], editor: Option<&Path>| {
        let mut command = Command::new(PUN);
        common::clean_env(&mut command, &[])
            .args(["composer", "config"])
            .args(args)
            .current_dir(&project)
            .env("PUN_AGENT", "0")
            .env("PATH", &bin)
            .env("HOME", &dir)
            .env("COMPOSER_HOME", &home);
        if let Some(editor) = editor {
            command.env("EDITOR", editor);
        }
        command.output().unwrap().status.code()
    };
    let fake = editor("my editor");
    for args in [&["--editor"][..], &["-e", "--auth"], &["-e", "-g"]] {
        assert_eq!(config(args, Some(&fake)), Some(0), "{args:?}");
    }
    editor("vi");
    editor("nano");
    assert_eq!(config(&["-e"], None), Some(0));
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        format!(
            "my editor ./composer.json\nmy editor ./auth.json\nmy editor {}/config.json\nvi ./composer.json\n",
            home.display()
        )
    );
    let mut left: Vec<String> = (std::fs::read_dir(&project).unwrap())
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["composer.json"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `config --editor` without `EDITOR` and with none of Composer's editors on the `PATH` stops with a run error. Composer
/// would run the shell line `'./composer.json'`, which runs an executable composer.json as a script.
#[test]
fn editor_needs_an_editor() {
    let dir = scratch("config", "no-editor");
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("composer.json"), "#!/bin/sh\ntouch ran\n").unwrap();
    std::fs::set_permissions(
        dir.join("composer.json"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let out = common::clean_env(&mut Command::new(PUN), &[])
        .args(["composer", "config", "--editor"])
        .current_dir(&dir)
        .env("PUN_AGENT", "0")
        .env("PATH", dir.join("bin"))
        .env("HOME", &dir)
        .env("COMPOSER_HOME", dir.join("home"))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("No editor to open ./composer.json with: set EDITOR"),
        "{stderr}"
    );
    assert!(!dir.join("ran").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
