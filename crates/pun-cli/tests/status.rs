//! `pun composer status` against `composer status` 2.11.2. Each case in `fixtures/status.json` (written by
//! `scripts/export-status-cases.py`) is one project, built as the script builds it: two packages from zip archives
//! (which this test serves), a metapackage, a path package, and in the git cases a package installed from a git
//! source, then edited by the case's steps. Pun must exit as Composer does and list the same packages under the
//! same headings: local changes (with -v, the same files), unpushed changes and version variations (with -v, the
//! same versions).
//!
//! Each dist case runs twice: on vendor/ as Composer installs it (extracted from the archives, so Pun reads the
//! archives from Composer's cache), and on vendor/ as `pun install` hardlinks it from Pun's store, where an edit in
//! place reaches the store too, so the store can't be trusted for that package.

mod common;

use common::{PUN, scratch};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

const CASES: &str = include_str!("fixtures/status.json");

const GIT_ENV: [(&str, &str); 8] = [
    ("GIT_AUTHOR_NAME", "A"),
    ("GIT_AUTHOR_EMAIL", "a@example.com"),
    ("GIT_COMMITTER_NAME", "A"),
    ("GIT_COMMITTER_EMAIL", "a@example.com"),
    ("GIT_AUTHOR_DATE", "2025-01-01T00:00:00Z"),
    ("GIT_COMMITTER_DATE", "2025-01-01T00:00:00Z"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
];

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
            let name = path
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .trim_end_matches(".zip");
            let body = zips.get(&format!("acme/{name}"));
            let status = if body.is_some() {
                "200 OK"
            } else {
                "404 Not Found"
            };
            let body = body.map_or(&[][..], Vec::as_slice);
            let _ = stream.write_all(
                &[
                    format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .as_bytes(),
                    body,
                ]
                .concat(),
            );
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

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .envs(GIT_ENV)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// The project of a case, as `build` in the export script makes it; `pun_install` fills vendor/ with `pun install`
/// instead of from the archives' files. False when the case can't be built that way (a git case).
#[expect(
    clippy::too_many_lines,
    reason = "the export script's steps, one by one"
)]
fn build(dir: &Path, fixture: &Value, steps: &[Value], port: u16, pun_install: bool) -> bool {
    let git_case = steps.iter().any(|s| s.get("git").is_some());
    if pun_install && git_case {
        return false;
    }
    let installed: Vec<Value> = (fixture["installed"].as_array().unwrap().iter())
        .filter(|p| git_case || p["name"] != "acme/g")
        .map(|p| serde_json::from_str(&p.to_string().replace("{port}", &port.to_string())).unwrap())
        .collect();
    write(
        &dir.join("composer.json"),
        &json!({"name": "acme/app", "version": "1.0.0", "require": {"acme/a": "*", "acme/b": "*"},
            "repositories": [{"packagist.org": false}], "config": {"secure-http": false}})
        .to_string(),
    );
    write(
        &dir.join("packages/p/composer.json"),
        r#"{"name": "acme/p"}"#,
    );
    if pun_install {
        // The lock holds the two archived packages; `pun install` puts them in vendor/, then installed.json is
        // the fixture's, which also names the metapackage and the path package.
        let locked: Vec<Value> = (installed.iter())
            .filter(|p| p["dist"]["type"] == "zip")
            .map(|p| {
                let mut p = p.clone();
                let m = p.as_object_mut().unwrap();
                m.remove("installation-source");
                m.remove("install-path");
                p
            })
            .collect();
        write(
            &dir.join("composer.lock"),
            &json!({"content-hash": "", "packages": locked, "packages-dev": []}).to_string(),
        );
        let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
            .args(["install", "--no-scripts", "--no-plugins", "--no-autoloader"])
            .current_dir(dir)
            .env("PUN_AGENT", "0")
            .env("HOME", dir)
            .env("COMPOSER_HOME", dir.join(".home"))
            .env("COMPOSER_CACHE_DIR", dir.join(".cache"))
            .env("PUN_CACHE_DIR", dir.join(".pun"))
            .env("PUN_LINK_MODE", "hardlink")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    } else {
        for (name, files) in fixture["archives"].as_object().unwrap() {
            for (path, content) in files.as_object().unwrap() {
                let file = dir.join("vendor").join(name).join(path);
                write(&file, content.as_str().unwrap());
                if path.starts_with("bin/") {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))
                        .unwrap();
                }
            }
        }
    }
    write(
        &dir.join("vendor/acme/p/composer.json"),
        r#"{"name": "acme/p"}"#,
    );
    let mut head = String::new();
    for step in steps {
        let at = |k: &str| dir.join(step[k].as_str().unwrap());
        if step.get("write").is_some() {
            write(&at("write"), step["content"].as_str().unwrap());
        } else if step.get("delete").is_some() {
            std::fs::remove_file(at("delete")).unwrap();
        } else if step.get("symlink").is_some() {
            std::os::unix::fs::symlink(step["target"].as_str().unwrap(), at("symlink")).unwrap();
        } else if step.get("link-path").is_some() {
            std::fs::remove_dir_all(dir.join("vendor/acme/p")).unwrap();
            std::os::unix::fs::symlink("../../packages/p", dir.join("vendor/acme/p")).unwrap();
        } else if step.get("git").is_some() {
            let g = dir.join("vendor/acme/g");
            write(&g.join("src/G.php"), "<?php\nclass G {}\n");
            git(&g, &["init", "-q", "-b", "main"]);
            git(&g, &["add", "-A"]);
            git(&g, &["commit", "-q", "-m", "first"]);
            head = git(&g, &["rev-parse", "HEAD"]);
            if step.get("remote").is_some() {
                let remote = dir.join("remote.git");
                git(dir, &["init", "-q", "--bare", remote.to_str().unwrap()]);
                git(&g, &["remote", "add", "origin", remote.to_str().unwrap()]);
                git(&g, &["push", "-q", "origin", "main"]);
                git(&g, &["fetch", "-q", "--all"]);
            }
        } else if let Some(message) = step.get("git-commit").and_then(Value::as_str) {
            let g = dir.join("vendor/acme/g");
            write(&g.join("src/G2.php"), message);
            git(&g, &["add", "-A"]);
            git(&g, &["commit", "-q", "-m", message]);
        }
    }
    let installed = Value::Array(installed).to_string().replace("{HEAD}", &head);
    write(
        &dir.join("vendor/composer/installed.json"),
        &format!(r#"{{"packages": {installed}, "dev": true, "dev-package-names": []}}"#),
    );
    true
}

/// What Pun's report lists, as the export script reduces Composer's: each heading's packages, with -v their lines
/// in Composer's words (a changed file as `./path`, a version as `From <before> to <now>`).
fn parse(stdout: &str) -> Value {
    let mut sections: BTreeMap<&str, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    for key in ["changes", "unpushed", "versions"] {
        sections.insert(key, BTreeMap::new());
    }
    let (mut current, mut path) = ("", String::new());
    for line in common::strip_ansi(stdout).lines() {
        if line.contains("Local changes in") {
            current = "changes";
        } else if line.contains("Unpushed changes") {
            current = "unpushed";
        } else if line.contains("Version variations") {
            current = "versions";
        } else if let Some(detail) = line.strip_prefix("     ") {
            let detail = ["changed ", "removed ", "added "]
                .iter()
                .find_map(|k| detail.strip_prefix(k))
                .unwrap_or(detail);
            sections
                .get_mut(current)
                .unwrap()
                .get_mut(&path)
                .unwrap()
                // Composer's console drops git's tab.
                .push(detail.replace('\t', ""));
        } else if let Some(entry) = line.strip_prefix("   ") {
            let (name, version) = entry.split_once("  ").unwrap_or((entry, ""));
            path = name.to_string();
            let lines = sections
                .get_mut(current)
                .unwrap()
                .entry(path.clone())
                .or_default();
            // `1.0.0 (ref) → dev-main (commit)`, as Composer's `From 1.0.0 to dev-main`.
            if let Some((before, now)) =
                (version.split_once(" → ")).or_else(|| version.split_once(" -> "))
            {
                let v = |s: &str| s.split(" (").next().unwrap().to_string();
                lines.push(format!("From {} to {}", v(before), v(now)));
            }
        }
    }
    let mut out = Map::new();
    for (k, v) in sections {
        let v: Map<String, Value> = (v.into_iter())
            .map(|(k, mut lines)| {
                lines.sort();
                (k, json!(lines))
            })
            .collect();
        out.insert(k.to_string(), Value::Object(v));
    }
    Value::Object(out)
}

/// Composer's lists, with git's output reduced as Pun's is (Composer's console drops a tab).
fn composer_lists(lists: &Value) -> Value {
    let mut lists = lists.clone();
    for (_, lines) in lists["unpushed"].as_object_mut().unwrap() {
        for line in lines.as_array_mut().unwrap() {
            *line = json!(line.as_str().unwrap().replace('\t', ""));
        }
    }
    lists
}

#[test]
fn status_matches_composer() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let zips = (fixture["zips"].as_object().unwrap().iter())
        .map(|(k, v)| (k.clone(), decode(v.as_str().unwrap())))
        .collect();
    let port = serve(zips);
    let mut failures = vec![];
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let steps = case["steps"].as_array().unwrap();
        for pun_install in [false, true] {
            for (key, args) in [("plain", &[][..]), ("verbose", &["-v"][..])] {
                let dir = scratch("status", &format!("{name}-{key}-{pun_install}"));
                if !build(&dir, &fixture, steps, port, pun_install) {
                    std::fs::remove_dir_all(&dir).unwrap();
                    continue;
                }
                let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
                    .args(["composer", "status", "--no-plugins"])
                    .args(args)
                    .current_dir(&dir)
                    .env("PUN_AGENT", "0")
                    .env("HOME", &dir)
                    .env("COMPOSER_HOME", dir.join(".home"))
                    .env("COMPOSER_CACHE_DIR", dir.join(".cache"))
                    .env("PUN_CACHE_DIR", dir.join(".pun"))
                    .envs(GIT_ENV)
                    .output()
                    .unwrap();
                std::fs::remove_dir_all(&dir).unwrap();
                let stdout = String::from_utf8_lossy(&out.stdout);
                let mut got = parse(&stdout);
                // Without -v, Pun lists the packages alone, as Composer does.
                if key == "plain" {
                    for (_, section) in got.as_object_mut().unwrap() {
                        for (_, lines) in section.as_object_mut().unwrap() {
                            *lines = json!([]);
                        }
                    }
                }
                let want = &case["composer"][key];
                let want_lists = composer_lists(&want["lists"]);
                let exit = i32::try_from(want["exit"].as_i64().unwrap()).unwrap();
                if out.status.code() != Some(exit) || got != want_lists {
                    failures.push(format!(
                        "{name} {key} (pun install: {pun_install}): want exit {exit} and {want_lists}\ngot exit {:?} and {got}\n{stdout}{}",
                        out.status.code(),
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Where Composer 2.11.2's `status` stops on an installed package it can't ask about (expected messages from the
/// pinned composer.phar, which exits 1 where Pun exits 2): a `dist` without a `type` stops it as it opens the local
/// repository, before `pre-status-cmd`; a package without an installation source, or whose source names no
/// downloader of its kind, after `pre-status-cmd`, and `post-status-cmd` doesn't run.
#[test]
fn stops_where_composer_finds_no_downloader() {
    let package = |extra: Value| {
        let mut p = json!({"name": "acme/a", "version": "1.0.0", "version_normalized": "1.0.0.0",
            "type": "library", "install-path": "../acme/a"});
        p.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        p
    };
    let no_source = "Package acme/a-1.0.0.0 does not have an installation source set";
    let cases: [(&str, Value, &str, bool); 7] = [
        (
            "no-installation-source",
            package(json!({})),
            no_source,
            true,
        ),
        (
            "uppercase-installation-source",
            package(
                json!({"installation-source": "DIST", "dist": {"type": "zip", "url": "https://x/a.zip"}}),
            ),
            no_source,
            true,
        ),
        (
            "dist-missing",
            package(json!({"installation-source": "dist"})),
            "Composer\\Downloader\\DownloadManager::getDownloader(): Argument #1 ($type) must be of type string, null given",
            true,
        ),
        (
            "unknown-dist-type",
            package(
                json!({"installation-source": "dist", "dist": {"type": "foo", "url": "https://x/a"}}),
            ),
            "Unknown downloader type: foo. Available types: git, svn, fossil, hg, perforce, zip, rar, tar, gzip, xz, phar, file, path.",
            true,
        ),
        (
            "dist-of-a-source-type",
            package(
                json!({"installation-source": "dist", "dist": {"type": "git", "url": "https://x/a.git"}}),
            ),
            "Downloader \"Composer\\Downloader\\GitDownloader\" is a source type downloader and can not be used to download dist for package acme/a-1.0.0.0",
            true,
        ),
        (
            "source-of-a-dist-type",
            package(
                json!({"installation-source": "source", "source": {"type": "zip", "url": "https://x/a.zip", "reference": "r"}}),
            ),
            "Downloader \"Composer\\Downloader\\ZipDownloader\" is a dist type downloader and can not be used to download source for package acme/a-1.0.0.0",
            true,
        ),
        (
            "dist-without-type",
            package(
                json!({"installation-source": "dist", "dist": {"url": "https://x/a.zip", "reference": "r"}}),
            ),
            "Package acme/a's dist key should be specified as {\"type\": ..., \"url\": ..., \"reference\": ..., \"shasum\": ...},\n{\"url\":\"https:\\/\\/x\\/a.zip\",\"reference\":\"r\"} given.",
            false,
        ),
    ];
    for (name, installed, message, pre) in cases {
        let (code, stderr, scripts) = status_of(name, &installed);
        assert_eq!(code, Some(2), "{name}: {stderr}");
        assert!(stderr.contains(message), "{name}: {stderr}");
        assert_eq!(scripts, (pre, false), "{name}");
    }
}

/// What Composer 2.11.2's `status` passes over (checked against the pinned composer.phar): a metapackage, aliased or
/// not, has no installation source to ask about, and a package whose directory is gone was dropped from the local
/// repository first. Both scripts run, and nothing changed.
#[test]
fn passes_over_what_composer_has_nothing_to_ask() {
    let base = json!({"name": "acme/a", "version": "1.0.0", "version_normalized": "1.0.0.0",
        "type": "metapackage", "install-path": "../acme/a"});
    let aliased = json!({"name": "acme/a", "version": "dev-main", "version_normalized": "dev-main",
        "type": "metapackage", "extra": {"branch-alias": {"dev-main": "1.x-dev"}}, "install-path": "../acme/a"});
    let gone = json!({"name": "acme/gone", "version": "1.0.0", "version_normalized": "1.0.0.0",
        "type": "library", "install-path": "../acme/gone"});
    for (name, installed) in [
        ("metapackage", base),
        ("aliased-metapackage", aliased),
        ("directory-gone", gone),
    ] {
        let (code, stderr, scripts) = status_of(name, &installed);
        assert_eq!((code, scripts), (Some(0), (true, true)), "{name}: {stderr}");
    }
}

/// `pun composer status` in a project whose installed.json holds `installed`, with vendor/acme/a in place and
/// `pre-status-cmd` and `post-status-cmd` scripts that each write a file: the exit code, stderr, and which scripts ran.
fn status_of(name: &str, installed: &Value) -> (Option<i32>, String, (bool, bool)) {
    let dir = scratch("status-downloader", name);
    std::fs::create_dir_all(dir.join("vendor/composer")).unwrap();
    std::fs::create_dir_all(dir.join("vendor/acme/a")).unwrap();
    std::fs::write(
        dir.join("composer.json"),
        json!({"name": "x/y", "version": "1.0.0", "scripts": {
            "pre-status-cmd": "echo PRE > pre.txt", "post-status-cmd": "echo POST > post.txt"}})
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.join("vendor/composer/installed.json"),
        json!({"packages": [installed], "dev": true, "dev-package-names": []}).to_string(),
    )
    .unwrap();
    let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
        .args(["composer", "status"])
        .current_dir(&dir)
        .env("PUN_AGENT", "0")
        .env("HOME", &dir)
        .env("COMPOSER_HOME", dir.join(".home"))
        .output()
        .unwrap();
    let ran = (dir.join("pre.txt").exists(), dir.join("post.txt").exists());
    std::fs::remove_dir_all(&dir).unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        ran,
    )
}
