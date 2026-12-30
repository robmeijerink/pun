//! `pun composer search` against `composer search` 2.11.2 (the Composer the plugin host pins). `fixtures/search.json`
//! (written by `scripts/export-search-cases.py`) holds the local Composer repositories this test serves (their files,
//! and the search API's answers by query and type), and per case a project and a `COMPOSER_HOME`, the words after
//! `composer`, its environment, and Composer's exit code, stdout and stderr. Pun must print the same stdout (the text
//! list or the JSON) and stderr (its warning about plain HTTP aside, which is Pun's own) and exit the same way, except
//! where Composer stops with an error of its own: that is a run error, which Pun prints in its own form with Composer's
//! lines, in order, and exits 2.

mod common;

use common::{PUN, scratch};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

const FIXTURE: &str = include_str!("fixtures/search.json");

/// A query string's value, as PHP decodes it: `+` as a space, `%XX` as its byte.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap();
                out.push(u8::from_str_radix(hex, 16).unwrap());
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// Whether `name` matches the list's `filter`, where `*` matches anything, without regard to case.
fn glob(filter: &str, name: &str) -> bool {
    let (filter, name) = (filter.to_lowercase(), name.to_lowercase());
    let parts: Vec<&str> = filter.split('*').collect();
    let mut rest = name.as_str();
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            let Some(after) = rest.strip_prefix(part) else {
                return false;
            };
            rest = after;
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            let Some(at) = rest.find(part) else {
                return false;
            };
            rest = &rest[at + part.len()..];
        }
    }
    rest.is_empty()
}

/// Serves the fixture's repositories: their files, the search API (`/search.json?q=…&type=…`), and the lists with a
/// `filter`.
fn serve(served: Value) -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut head = Vec::new();
            let mut byte = [0];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let target = head.split(' ').nth(1).unwrap_or_default();
            let (path, query) = target.split_once('?').unwrap_or((target, ""));
            let param = |key: &str| {
                (query.split('&'))
                    .filter_map(|pair| pair.split_once('='))
                    .find(|(k, _)| *k == key)
                    .map_or_else(String::new, |(_, v)| decode(v))
            };
            if let Some(error) =
                (served["errors"].as_array().unwrap().iter()).find(|e| e["path"] == path)
            {
                let (status, text) = (
                    error["status"].as_u64().unwrap(),
                    error["body"].as_str().unwrap(),
                );
                // The reason Python's server sends with the status, as the export script served it.
                let reason = match status {
                    400 => "Bad Request",
                    401 => "Unauthorized",
                    403 => "Forbidden",
                    _ => "Error",
                };
                let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                        text.len()
                    )
                    .as_bytes(),
                );
                continue;
            }
            let (q, kind) = (param("q"), param("type"));
            let answer = (served["search"].as_array().unwrap().iter())
                .find(|s| s["path"] == path && s["q"] == q.as_str() && s["type"] == kind.as_str())
                .map(|s| s["body"].clone());
            let body = if let Some(answer) = answer {
                Some(answer)
            } else if path == "/search.json" {
                Some(json!({"results": []}))
            } else if path.ends_with("/list.json") && !query.is_empty() {
                let filter = param("filter");
                let names: Vec<Value> = (served["files"][path]["packageNames"]
                    .as_array()
                    .unwrap()
                    .iter())
                .filter(|n| glob(&filter, n.as_str().unwrap()))
                .cloned()
                .collect();
                Some(json!({"packageNames": names}))
            } else if query.is_empty() {
                served["files"].get(path).cloned()
            } else {
                None
            };
            // A 404 without JSON, whose body Composer leaves out of its error, as the export script serves it.
            let (status, kind, body) = body
                .map_or(("404 Not Found", "text/plain", String::new()), |b| {
                    ("200 OK", "application/json", b.to_string())
                });
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
        }
    });
    port
}

struct Outcome {
    exit: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Writes `files` under `base`, `{url}` as the server's URL and `{dir}` as the project's directory.
fn write(base: &Path, files: &Value, url: &str, dir: &Path) {
    for (path, content) in files.as_object().into_iter().flatten() {
        let file = base.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = (content.as_str().unwrap())
            .replace("{url}", url)
            .replace("{dir}", &dir.to_string_lossy());
        std::fs::write(&file, text).unwrap();
    }
}

/// Makes `directory` a git repository of its files, committed and tagged 1.0.0, as the export script does.
fn make_git(directory: &Path) {
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["add", "-A"],
        &["commit", "-q", "-m", "first"],
        &["tag", "1.0.0"],
    ] {
        let status = Command::new("git")
            .args(args)
            .current_dir(directory)
            .env("GIT_AUTHOR_NAME", "a")
            .env("GIT_AUTHOR_EMAIL", "a@example.com")
            .env("GIT_COMMITTER_NAME", "a")
            .env("GIT_COMMITTER_EMAIL", "a@example.com")
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }
}

fn run(case: &Value, url: &str) -> Outcome {
    let name = case["name"].as_str().unwrap();
    let dir = scratch("search", name);
    let user = scratch("search", &format!("{name}-user"));
    let home = user.join(".composer");
    std::fs::create_dir_all(&home).unwrap();
    write(&dir, &case["files"], url, &dir);
    for directory in case["git"].as_array().unwrap() {
        make_git(&dir.join(directory.as_str().unwrap()));
    }
    if case["home_files"].is_null() {
        let config = "{\n    \"repositories\": [\n        {\n            \"packagist.org\": false\n        }\n    ]\n}\n";
        std::fs::write(home.join("config.json"), config).unwrap();
    } else {
        write(&home, &case["home_files"], url, &dir);
    }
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
    for (key, value) in case["env"].as_object().into_iter().flatten() {
        command.env(key, value.as_str().unwrap());
    }
    let out = command.output().unwrap();
    let here = dir.to_string_lossy().into_owned();
    let placeholders = |bytes: &[u8]| {
        (String::from_utf8_lossy(bytes))
            .replace(url, "{url}")
            .replace(&here, "{dir}")
    };
    let outcome = Outcome {
        exit: out.status.code(),
        stdout: placeholders(&out.stdout),
        stderr: placeholders(&out.stderr),
    };
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&user).unwrap();
    outcome
}

/// Whether `lines` are in `text`, in order.
fn in_order(lines: &[&str], text: &str) -> bool {
    (lines.iter())
        .try_fold(0, |from, line| {
            text[from..].find(line).map(|at| from + at + line.len())
        })
        .is_some()
}

/// How a run differs from Composer's.
fn difference(case: &Value, got: &Outcome) -> Option<String> {
    let shown = || {
        format!(
            "got exit {:?}\nstdout:\n{}\nstderr:\n{}",
            got.exit, got.stdout, got.stderr
        )
    };
    if let Some(lines) = case.get("message").and_then(Value::as_array) {
        let lines: Vec<&str> = lines.iter().map(|l| l.as_str().unwrap()).collect();
        return (got.exit != Some(2) || !got.stdout.is_empty() || !in_order(&lines, &got.stderr))
            .then(|| {
                format!(
                    "want a run error with these lines:\n{}\n{}",
                    lines.join("\n"),
                    shown()
                )
            });
    }
    let want_exit = case["exit"].as_i64().and_then(|c| i32::try_from(c).ok());
    let want_stdout = case["stdout"].as_str().unwrap();
    // Both warn about plain HTTP, each in its own form; every other line must be the same, each as often.
    let lines = |text: &str| -> Vec<String> {
        (text.lines())
            .filter(|l| !l.is_empty() && !l.contains("over http which is an insecure protocol"))
            .map(String::from)
            .collect()
    };
    let want_stderr = lines(case["stderr"].as_str().unwrap());
    (got.exit != want_exit || got.stdout != want_stdout || lines(&got.stderr) != want_stderr).then(
        || {
            format!(
                "want exit {want_exit:?}\nstdout:\n{want_stdout}\nstderr lines:\n{}\n{}",
                want_stderr.join("\n"),
                shown()
            )
        },
    )
}

/// Every case, so one run reports every difference rather than the first.
#[test]
fn search_matches_composer() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let url = format!("http://127.0.0.1:{}", serve(fixture["served"].clone()));
    let cases = fixture["cases"].as_array().unwrap();
    let failures: Vec<String> = (cases.iter())
        .filter_map(|case| {
            let got = run(case, &url);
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
