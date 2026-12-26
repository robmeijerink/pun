//! `pun composer reinstall` against `composer reinstall` 2.11.2. Each case in `fixtures/reinstall.json` (written by
//! `scripts/export-reinstall-cases.py`) installs the fixture's lock, edits vendor/ with the case's steps and
//! reinstalls with the case's arguments. Pun must exit as Composer does (a run error exits 2 where Composer exits
//! 1), install again the same packages, warn about the same patterns, write the autoloader when Composer does with
//! the same classes, and leave the same files in vendor/.
//!
//! Pun installs vendor/ itself, in each link mode: a hardlinked vendor/ shares its files with Pun's store, so an
//! edit in place changes the store's copy too, and the reinstall must not bring the edit back.

mod common;

use common::{PUN, scratch};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

const CASES: &str = include_str!("fixtures/reinstall.json");

/// Serves `/dist/<name>.zip`, every other path 404.
fn serve(zips: BTreeMap<String, Vec<u8>>) -> u16 {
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
            let path = head.split(' ').nth(1).unwrap_or_default();
            let name = (path.rsplit('/').next().unwrap_or_default()).trim_end_matches(".zip");
            let body = zips.get(&format!("acme/{name}"));
            let status = if body.is_some() {
                "200 OK"
            } else {
                "404 Not Found"
            };
            let body = body.map_or(&[][..], Vec::as_slice);
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&[head.as_bytes(), body].concat());
        }
    });
    port
}

fn decode(text: &str) -> Vec<u8> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = vec![];
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.bytes().filter(|&c| c != b'=') {
        let v = u32::try_from(TABLE.iter().position(|&t| t == c).unwrap()).unwrap();
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xff).unwrap());
        }
    }
    out
}

fn pun(dir: &Path, link: &str, args: &[&str]) -> std::process::Output {
    common::clean_env(&mut Command::new(PUN), &["PATH"])
        .args(args)
        .current_dir(dir)
        .env("PUN_AGENT", "0")
        .env("HOME", dir)
        .env("COMPOSER_HOME", dir.join(".home"))
        .env("COMPOSER_CACHE_DIR", dir.join(".cache"))
        .env("PUN_CACHE_DIR", dir.join(".pun"))
        .env("PUN_LINK_MODE", link)
        .env("COMPOSER_NO_AUDIT", "1")
        .output()
        .unwrap()
}

/// The archived packages' files in vendor/, as the export script lists them.
fn files(vendor: &Path) -> Value {
    let mut out = serde_json::Map::new();
    for name in ["acme/a", "acme/b", "acme/c"] {
        let base = vendor.join(name);
        if base.is_dir() {
            for (path, content) in common::snapshot(&base, |_| false) {
                out.insert(
                    format!("{name}/{path}"),
                    json!(String::from_utf8(content).unwrap()),
                );
            }
        }
    }
    Value::Object(out)
}

/// The classes of `vendor/composer/autoload_classmap.php`, as the export script reads them; null when there is none.
fn classes(path: &Path) -> Value {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Value::Null;
    };
    let mut out: Vec<String> = (text.lines())
        .filter_map(|l| {
            let rest = l.trim_start().strip_prefix('\'')?;
            let (class, tail) = rest.split_once('\'')?;
            tail.trim_start()
                .starts_with("=>")
                .then(|| class.to_string())
        })
        .collect();
    out.sort();
    json!(out)
}

#[test]
fn reinstall_matches_composer() {
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let zips = (fixture["zips"].as_object().unwrap().iter())
        .map(|(k, v)| (k.clone(), decode(v.as_str().unwrap())))
        .collect();
    let port = serve(zips);
    let lock = fixture["lock"]
        .to_string()
        .replace("{port}", &port.to_string());
    let mut failures = vec![];
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        for link in ["hardlink", "copy"] {
            let dir = scratch("reinstall", &format!("{name}-{link}"));
            common::write_files(
                &dir,
                &[
                    ("composer.json", &fixture["manifest"].to_string()),
                    ("composer.lock", &lock),
                ],
            );
            let mut install = vec!["install", "--no-progress"];
            if case["no_dev"] == true {
                install.push("--no-dev");
            }
            let out = pun(&dir, link, &install);
            assert!(
                out.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            for step in case["steps"].as_array().unwrap() {
                if let Some(path) = step["write"].as_str() {
                    std::fs::write(dir.join(path), step["content"].as_str().unwrap()).unwrap();
                } else {
                    std::fs::remove_file(dir.join(step["delete"].as_str().unwrap())).unwrap();
                }
            }
            let classmap = dir.join("vendor/composer/autoload_classmap.php");
            std::fs::remove_file(&classmap).unwrap();
            let args: Vec<&str> = (case["args"].as_array().unwrap().iter())
                .map(|a| a.as_str().unwrap())
                .collect();
            let out = pun(
                &dir,
                link,
                &[&["composer", "reinstall"][..], &args].concat(),
            );
            let err = common::strip_ansi(&String::from_utf8_lossy(&out.stderr));
            let mut reinstalled: Vec<String> = (err.lines())
                .filter_map(|l| l.split_once(" reinstalled ")?.1.split_once(": "))
                .flat_map(|(_, names)| names.split(", ").map(str::to_string))
                .collect();
            reinstalled.sort();
            let unmatched: Vec<&str> = (err.lines())
                .filter_map(|l| {
                    l.split_once("Pattern \"")?
                        .1
                        .split_once("\" does not match")
                })
                .map(|(p, _)| p)
                .collect();
            let got = json!({
                "exit": out.status.code(),
                "reinstalled": reinstalled,
                "unmatched": unmatched,
                "nothing": err.contains("Found no packages to reinstall"),
                "classes": classes(&classmap),
                "files": files(&dir.join("vendor")),
            });
            let mut want_reinstalled: Vec<String> =
                serde_json::from_value(case["reinstalled"].clone()).unwrap();
            want_reinstalled.sort();
            // A run error (an argument Composer rejects) exits 2 where Composer exits 1.
            let run_error = case["exit"] == 1 && case["nothing"] == false;
            let want = json!({
                "exit": if run_error { 2 } else { case["exit"].as_i64().unwrap() },
                "reinstalled": want_reinstalled,
                "unmatched": case["unmatched"],
                "nothing": case["nothing"],
                "classes": case["classes"],
                "files": case["files"],
            });
            if got != want {
                failures.push(format!(
                    "{name} ({link}):\n  want {want}\n  got  {got}\n  stderr: {err}"
                ));
            }
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `getPreferredInstallOptions`' checks, each with Composer 2.11.2's message (checked with it): `reinstall` makes them
/// once it has found what to reinstall, so a pattern that matches nothing aborts first; `create-project` makes them
/// before anything else. Any value of --prefer-install counts, `0` too.
#[test]
fn prefer_install_is_checked_as_composer_checks_it() {
    let dir = scratch("reinstall", "prefer-install");
    std::fs::write(
        dir.join("composer.json"),
        r#"{"name": "acme/app", "repositories": [{"packagist.org": false}]}"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("vendor/acme/lib")).unwrap();
    std::fs::create_dir_all(dir.join("vendor/composer")).unwrap();
    std::fs::write(
        dir.join("vendor/composer/installed.json"),
        r#"{"packages": [{"name": "acme/lib", "version": "1.0.0", "version_normalized": "1.0.0.0", "type": "library", "install-path": "../acme/lib"}], "dev": true, "dev-package-names": []}"#,
    )
    .unwrap();
    let run = |args: &[&str]| {
        let mut command = Command::new(PUN);
        common::clean_env(&mut command, &["PATH"])
            .arg("composer")
            .args(args)
            .current_dir(&dir)
            .env("HOME", &dir)
            .env("COMPOSER_HOME", dir.join(".composer"))
            .env("PUN_AGENT", "0");
        let out = command.output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let accepts = r#"--prefer-install accepts one of "dist", "source" or "auto", got"#;
    for (args, message) in [
        (
            &["reinstall", "acme/lib", "--prefer-install=zip"][..],
            format!("{accepts} zip"),
        ),
        (
            &["reinstall", "acme/lib", "--prefer-install=0"],
            format!("{accepts} 0"),
        ),
        (
            &[
                "reinstall",
                "acme/lib",
                "--prefer-source",
                "--prefer-install=dist",
            ],
            "--prefer-source can not be used together with --prefer-install".into(),
        ),
        (
            &[
                "reinstall",
                "acme/lib",
                "--prefer-dist",
                "--prefer-install=auto",
            ],
            "--prefer-dist can not be used together with --prefer-install".into(),
        ),
        (
            &["create-project", "acme/lib", "x", "--prefer-install=zip"],
            format!("{accepts} zip"),
        ),
        (
            &[
                "create-project",
                "acme/lib",
                "x",
                "--prefer-source",
                "--prefer-install=zip",
            ],
            "--prefer-source can not be used together with --prefer-install".into(),
        ),
    ] {
        let (code, err) = run(args);
        assert_eq!(code, Some(2), "{args:?}: {err}");
        assert!(err.contains(&message), "{args:?}: {err}");
    }
    let (code, err) = run(&["reinstall", "nope/x", "--prefer-install=zip"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(
        err.contains("Found no packages to reinstall, aborting."),
        "{err}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
