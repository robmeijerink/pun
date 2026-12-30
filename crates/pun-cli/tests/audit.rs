//! `pun composer audit` against `composer audit` 2.11.2. Each case in `fixtures/audit.json` (written by
//! `scripts/export-audit-cases.py`) is a small project that reads one local Composer repository, which this test
//! serves from the fixture: its packages.json (with a security-advisories API and a malware filter list), the
//! per-package files, and the advisories its API answers for the names it is asked about. Pun's `--format=json` must
//! hold the same data as Composer's (the advisory IDs by package, the ignored ones with their reasons, the abandoned
//! packages with their replacements, the filter matches, the count of unreachable repositories, the packages in the
//! cooldown, and which top-level values are lists) and exit the same way, except where Composer stops with an
//! exception: that is a run error, exit 2, with Composer's message.

mod common;

use common::{PUN, scratch};
use serde_json::{Map, Value, json};
use std::io::{Read, Write};
use std::process::Command;

const CASES: &str = include_str!("fixtures/audit.json");

/// The messages Composer prints when the audit stops early without an exception.
const NOT_ERRORS: [&str; 3] = [
    "No installed packages found.",
    "No packages - skipping audit.",
    "No direct dependencies - skipping audit.",
];

/// Serves the fixture's repository: GET of its files, and POST to its advisory API.
fn serve(files: Map<String, Value>, advisories: Map<String, Value>) -> u16 {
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
            let mut words = head.split(' ');
            let (method, path) = (
                words.next().unwrap_or_default(),
                words.next().unwrap_or_default(),
            );
            let length: usize = (head.lines())
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.eq_ignore_ascii_case("content-length")
                        .then(|| v.trim().parse().ok())?
                })
                .unwrap_or(0);
            let mut body = vec![0; length];
            stream.read_exact(&mut body).unwrap_or_default();
            let reply = match (method, files.get(path)) {
                ("GET", Some(file)) => Some(file.to_string()),
                ("POST", _) if path == "/api/security-advisories/" => {
                    let body = String::from_utf8_lossy(&body);
                    let mut found = Map::new();
                    for pair in body.split('&') {
                        let name = pair.split_once('=').map_or("", |p| p.1).replace("%2F", "/");
                        if let Some(list) = advisories.get(&name) {
                            found.insert(name, list.clone());
                        }
                    }
                    Some(json!({"advisories": found}).to_string())
                }
                _ => None,
            };
            let (status, body) = reply.map_or(("404 Not Found", String::new()), |b| ("200 OK", b));
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
        }
    });
    port
}

/// The data of a JSON report, as the export script reduces Composer's.
fn summarize(report: &Value) -> Value {
    let by_package = |key: &str, item: &dyn Fn(&Value) -> Value| -> Value {
        let mut out = Map::new();
        for (name, list) in report
            .get(key)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let mut items: Vec<Value> = list.as_array().unwrap().iter().map(item).collect();
            items.sort_by_key(ToString::to_string);
            out.insert(name.clone(), Value::Array(items));
        }
        Value::Object(out)
    };
    json!({
        "advisories": by_package("advisories", &|a| a["advisoryId"].clone()),
        "ignored": by_package("ignored-advisories", &|a| json!([a["advisoryId"], a.get("ignoreReason").cloned().unwrap_or(Value::Null)])),
        // Python's `report.get("abandoned") or {}`: an empty list (PHP's empty array) as an empty map.
        "abandoned": match report.get("abandoned") {
            Some(Value::Object(m)) => Value::Object(m.clone()),
            _ => json!({}),
        },
        "filter": by_package("filter", &|e| json!([e["listName"], e.get("id").cloned().unwrap_or(Value::Null)])),
        "unreachable": report.get("unreachable-repositories").and_then(Value::as_array).map_or(0, Vec::len),
        "cooldown": (report.get("cooldown").and_then(Value::as_object).into_iter().flatten())
            .map(|(name, p)| (name.clone(), json!([p["prettyVersion"], p["releaseDate"], p["source"]])))
            .collect::<Map<String, Value>>(),
        "shape": (report.as_object().into_iter().flatten())
            .map(|(k, v)| (k.clone(), Value::from(if v.is_array() { "list" } else { "map" })))
            .collect::<Map<String, Value>>(),
    })
}

/// The case's project, its repository at `port`: its files, and a directory for each installed package but the
/// case's `missing` ones.
fn project(case: &Value, port: u16) -> (std::path::PathBuf, Value) {
    let dir = scratch("audit", case["name"].as_str().unwrap());
    let case: Value =
        serde_json::from_str(&case.to_string().replace("{port}", &port.to_string())).unwrap();
    for (path, content) in case["files"].as_object().unwrap() {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, serde_json::to_string_pretty(content).unwrap()).unwrap();
    }
    let missing: Vec<&str> = (case["missing"].as_array().unwrap().iter())
        .map(|m| m.as_str().unwrap())
        .collect();
    let installed = &case["files"]["vendor/composer/installed.json"]["packages"];
    for p in installed.as_array().into_iter().flatten() {
        let package = p["name"].as_str().unwrap();
        if !missing.contains(&package) {
            std::fs::create_dir_all(dir.join("vendor").join(package)).unwrap();
        }
    }
    (dir, case)
}

#[test]
fn audit_matches_composer() {
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let port = serve(
        fixture["files"].as_object().unwrap().clone(),
        fixture["advisories"].as_object().unwrap().clone(),
    );
    let mut failures = vec![];
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let (dir, case) = project(case, port);
        let args: Vec<&str> = (case["args"].as_array().unwrap().iter())
            .map(|a| a.as_str().unwrap())
            .collect();
        let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
            .args(["composer", "audit", "--format=json"])
            .args(&args)
            .current_dir(&dir)
            .env("PUN_AGENT", "0")
            .env("HOME", &dir)
            .env("COMPOSER_HOME", dir.join(".home"))
            .env("COMPOSER_CACHE_DIR", dir.join(".cache"))
            .env("PUN_CACHE_DIR", dir.join(".pun"))
            .envs((case["env"].as_object().unwrap().iter()).map(|(k, v)| (k, v.as_str().unwrap())))
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let (stdout, stderr) = (
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
        let want = &case["composer"];
        let want_exit = i32::try_from(want["exit"].as_i64().unwrap()).unwrap();
        let problem = if let Some(report) = want.get("report") {
            match serde_json::from_str::<Value>(&stdout) {
                // Composer's layout too, where the fixture holds it (`JsonFile::encode`).
                Ok(_)
                    if want
                        .get("stdout")
                        .is_some_and(|s| s.as_str() != Some(&stdout)) =>
                {
                    Some(format!(
                        "want Composer's layout:\n{}\ngot:\n{stdout}",
                        want["stdout"].as_str().unwrap_or_default()
                    ))
                }
                Ok(got) if summarize(&got) == *report && out.status.code() == Some(want_exit) => {
                    None
                }
                Ok(got) => Some(format!(
                    "want exit {want_exit} and {report}\ngot exit {:?} and {}",
                    out.status.code(),
                    summarize(&got)
                )),
                Err(_) => Some(format!(
                    "no JSON report: exit {:?}\n{stdout}\n{stderr}",
                    out.status.code()
                )),
            }
        } else {
            let message = want["stderr"].as_str().unwrap();
            let error = !NOT_ERRORS.iter().any(|m| message.starts_with(m));
            let exit = if error { 2 } else { want_exit };
            // A repository that can't be reached is Pun's own error line.
            let shown =
                !error || stderr.contains(message) || message.contains("could not be download");
            (out.status.code() != Some(exit) || !shown).then(|| {
                format!(
                    "want exit {exit} ({message})\ngot exit {:?}\n{stdout}\n{stderr}",
                    out.status.code()
                )
            })
        };
        if let Some(p) = problem {
            failures.push(format!("{name}: {p}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The audit that ends `update` and `install --audit`, against what Composer 2.11.2 does on the fixture's project
/// (recorded by hand with `composer ... --no-plugins --no-scripts --no-blocking`): `update --no-install` audits the
/// new lock and only reports (exit 0), `--no-audit` and `COMPOSER_NO_AUDIT=1` skip it; `install` audits only with
/// `--audit`, the installed packages (in a dry run too), and exits 5 when the audit fails.
#[test]
fn install_and_update_audit_as_composer() {
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let port = serve(
        fixture["files"].as_object().unwrap().clone(),
        fixture["advisories"].as_object().unwrap().clone(),
    );
    let case = &fixture["cases"].as_array().unwrap()[0];
    let manifest = case["files"]["composer.json"]
        .to_string()
        .replace("{port}", &port.to_string());
    let dir = scratch("audit", "wiring");
    std::fs::write(dir.join("composer.json"), manifest).unwrap();
    let pun = |args: &[&str], env: &[(&str, &str)]| {
        let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
            .args(args)
            .args([
                "--no-plugins",
                "--no-scripts",
                "--no-blocking",
                "--audit-format=json",
            ])
            .current_dir(&dir)
            .env("PUN_AGENT", "0")
            .env("HOME", &dir)
            .env("COMPOSER_HOME", dir.join(".home"))
            .env("COMPOSER_CACHE_DIR", dir.join(".cache"))
            .env("PUN_CACHE_DIR", dir.join(".pun"))
            .envs(env.iter().copied())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let report = stdout.find('{').map(|at| {
            summarize(&serde_json::from_str(&stdout[at..]).unwrap())["advisories"].clone()
        });
        (out.status.code(), report)
    };
    let found = json!({
        "acme/log": ["PKSA-bbbb-0001"],
        "acme/test": ["PKSA-cccc-0001"],
        "acme/web": ["PKSA-aaaa-0001", "PKSA-aaaa-0002"],
    });
    let no_audit = [("COMPOSER_NO_AUDIT", "1")];
    assert_eq!(
        pun(&["update", "--no-install"], &[]),
        (Some(0), Some(found.clone()))
    );
    assert_eq!(
        pun(&["update", "--no-install", "--no-audit"], &[]),
        (Some(0), None)
    );
    assert_eq!(pun(&["update", "--no-install"], &no_audit), (Some(0), None));
    // Nothing is installed yet: a dry run has nothing to audit.
    assert_eq!(
        pun(&["install", "--dry-run", "--audit"], &[]),
        (Some(0), None)
    );

    // vendor/ as the lock has it, so the install changes nothing and needs no download.
    let lock: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("composer.lock")).unwrap()).unwrap();
    let mut packages = vec![];
    for key in ["packages", "packages-dev"] {
        for p in lock[key].as_array().unwrap() {
            let mut p = p.clone();
            let name = p["name"].as_str().unwrap().to_string();
            std::fs::create_dir_all(dir.join("vendor").join(&name)).unwrap();
            p["install-path"] = json!(format!("../{name}"));
            packages.push(p);
        }
    }
    let dev: Vec<&Value> = (lock["packages-dev"].as_array().unwrap().iter())
        .map(|p| &p["name"])
        .collect();
    std::fs::create_dir_all(dir.join("vendor/composer")).unwrap();
    std::fs::write(
        dir.join("vendor/composer/installed.json"),
        json!({"packages": packages, "dev": true, "dev-package-names": dev}).to_string(),
    )
    .unwrap();
    let options = ["--no-autoloader"];
    assert_eq!(
        pun(&[&["install", "--audit"][..], &options].concat(), &[]),
        (Some(5), Some(found.clone()))
    );
    assert_eq!(
        pun(&[&["install"][..], &options].concat(), &[]),
        (Some(0), None)
    );
    assert_eq!(
        pun(&["install", "--dry-run", "--audit"], &[]),
        (Some(5), Some(found))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Pun's own report of the packages in the cooldown, with Composer's exit codes (0 when the policy reports them, 1
/// when it fails on them): a line for each with its version, date and the time left, a note when the date is the
/// package's own `time`, and under `--format=summary` the count alone.
#[test]
fn cooldown_report() {
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let port = serve(
        fixture["files"].as_object().unwrap().clone(),
        fixture["advisories"].as_object().unwrap().clone(),
    );
    let case = |name: &str| {
        (fixture["cases"].as_array().unwrap().iter())
            .find(|c| c["name"] == name)
            .unwrap()
            .clone()
    };
    for (name, exit) in [("cooldown-only-report", 0), ("cooldown-only-fail", 1)] {
        let (dir, _) = project(&case(name), port);
        let audit = |format: &str| {
            let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
                .args(["composer", "audit", "--format", format])
                .current_dir(&dir)
                .env("PUN_AGENT", "0")
                .env("HOME", &dir)
                .env("COMPOSER_HOME", dir.join(".home"))
                .output()
                .unwrap();
            (
                out.status.code(),
                String::from_utf8_lossy(&out.stdout).into_owned(),
            )
        };
        let (code, plain) = audit("plain");
        assert_eq!(code, Some(exit), "{name}: {plain}");
        assert!(
            plain.contains("1 package still in the cooldown period of policy.cooldown"),
            "{name}: {plain}"
        );
        assert!(
            plain.contains(
                "   acme/util  4.0.0  published 2026-12-11T14:40:00+00:00 · available in "
            ),
            "{name}: {plain}"
        );
        assert!(
            plain.contains("the repository gives no published-time"),
            "{name}: {plain}"
        );
        let (code, summary) = audit("summary");
        assert_eq!(code, Some(exit), "{name}: {summary}");
        assert!(
            summary.contains("1 package still in the cooldown period"),
            "{name}: {summary}"
        );
        assert!(!summary.contains("acme/util"), "{name}: {summary}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// An advisory's text can't drive the terminal: every field but the date reaches the report from the repository.
#[test]
fn an_advisory_cant_drive_the_terminal() {
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let codes = "\x1b[2J\x1b]0;title\x07\u{9b}";
    let text = |start: &str, end: &str| format!("{start}{codes}{end}");
    let advisory = json!({
        "advisoryId": text("PKSA-", "id"), "packageName": "acme/log", "affectedVersions": "*",
        "title": text("the ", "title"), "cve": text("CVE-", "1"), "link": text("https://", "example.com"),
        "reportedAt": "2024-01-01 00:00:00", "sources": [], "severity": text("hi", "gh"),
    });
    let port = serve(
        fixture["files"].as_object().unwrap().clone(),
        Map::from_iter([("acme/log".to_string(), json!([advisory]))]),
    );
    let (dir, _) = project(&fixture["cases"][0], port);
    let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
        .args(["composer", "audit", "--format=plain"])
        .current_dir(&dir)
        .env("PUN_AGENT", "0")
        .env("HOME", &dir)
        .env("COMPOSER_HOME", dir.join(".home"))
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let shown = String::from_utf8(out.stdout).unwrap();
    assert!(
        !shown.contains(|c: char| c.is_control() && c != '\n'),
        "{shown:?}"
    );
    assert!(
        shown.contains("acme/log  PKSA-id  high  CVE-1\n     the title\n"),
        "{shown}"
    );
    assert!(shown.contains(" · https://example.com\n"), "{shown}");
}
