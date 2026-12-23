//! `update`, `require`, `remove` and `install` on version control repositories, as Composer recorded them
//! (`scripts/export-vcs-cases.py`): local git repositories built by the fixture's steps, git over http with a login,
//! GitHub's repositories with the API off, and a GitLab project's API.

mod common;

use common::{PUN, scratch};
use serde_json::{Map, Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const CASES: &str = include_str!("fixtures/vcs.json");

/// The cases whose last command Composer takes for done and Pun doesn't: a locked package whose local repository is
/// gone, which Composer lists as installed without a word and without its files.
const PUN_FAILS: [&str; 1] = ["install-gone-repository"];

/// Every secret a case holds, as it is and as a URL spells it.
const SECRETS: [&str; 5] = [
    "s3cr3t/p@ss",
    "s3cr3t%2Fp%40ss",
    "gl-s3cr3t",
    "YWxpY2U6",
    "cHJpdmF0ZS10b2tlbjpnbC",
];

const GIT_ENV: [(&str, &str); 7] = [
    ("GIT_AUTHOR_NAME", "A"),
    ("GIT_AUTHOR_EMAIL", "a@example.com"),
    ("GIT_COMMITTER_NAME", "A"),
    ("GIT_COMMITTER_EMAIL", "a@example.com"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_SSH_COMMAND", "false"),
];

fn git(dir: &Path, args: &[&str], date: &str) -> String {
    let out = common::clean_env(&mut Command::new("git"), &["PATH"])
        .args(args)
        .current_dir(dir)
        .envs(GIT_ENV)
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// The fixture's steps: files written or deleted, and git commands.
fn run(steps: &Value, dir: &Path) {
    for step in steps.as_array().unwrap() {
        if let Some(path) = step["write"].as_str() {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, step["content"].as_str().unwrap()).unwrap();
        } else if let Some(path) = step["delete"].as_str() {
            std::fs::remove_file(dir.join(path)).unwrap();
        } else {
            let args: Vec<&str> = strings(&step["git"]);
            git(
                dir,
                &args,
                step["date"].as_str().unwrap_or("2024-02-01T00:00:00+0000"),
            );
        }
    }
}

fn strings(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect()
}

/// Serves the GitLab pages, and the repositories below `dir`/git to the login the cases have; the port, and each
/// request's first line with the credential it had.
fn serve(pages: Map<String, Value>, dir: PathBuf) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let log = Arc::new(Mutex::new(vec![]));
    let requests = Arc::clone(&log);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut head = Vec::new();
            let mut byte = [0];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let path = head.split(' ').nth(1).unwrap_or_default().to_string();
            let sent = |name: &str| {
                head.lines().find_map(|l| {
                    let (k, v) = l.split_once(": ")?;
                    k.eq_ignore_ascii_case(name).then(|| v.to_string())
                })
            };
            let credentials: Vec<String> = ["authorization", "private-token"]
                .iter()
                .filter_map(|n| sent(n))
                .collect();
            requests
                .lock()
                .unwrap()
                .push(format!("{path} {}", credentials.join(" ")));
            let (status, extra, body) = if path.starts_with("/git/") {
                let file = dir.join(path[1..].split('?').next().unwrap());
                match std::fs::read(file) {
                    // base64 of `alice:s3cr3t/p@ss`
                    // and of `private-token:gl-s3cr3t`
                    _ if ![
                        Some("Basic YWxpY2U6czNjcjN0L3BAc3M="),
                        Some("Basic cHJpdmF0ZS10b2tlbjpnbC1zM2NyM3Q="),
                    ]
                    .contains(&sent("authorization").as_deref()) =>
                    {
                        (401, "WWW-Authenticate: Basic realm=\"git\"\r\n", vec![])
                    }
                    Ok(bytes) => (200, "", bytes),
                    Err(_) => (404, "", vec![]),
                }
            } else {
                let page = pages.get(&path).filter(|p| {
                    p["auth"].as_str().is_none_or(|a| {
                        let (name, value) = a.split_once(": ").unwrap();
                        sent(name).as_deref() == Some(value)
                    })
                });
                page.map_or((404, "", b"{}".to_vec()), |p| {
                    let body = p["body"].to_string().replace("{port}", &port.to_string());
                    (200, "", body.into_bytes())
                })
            };
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n",
                body.len()
            );
            let _ = stream
                .write_all(head.as_bytes())
                .and_then(|()| stream.write_all(&body));
        }
    });
    (port, log)
}

/// vendor/ as the recorder lists it; null while no install has finished.
fn tree(project: &Path) -> Value {
    fn walk(vendor: &Path, rel: &str, files: &mut Vec<String>, checkouts: &mut Map<String, Value>) {
        let at = vendor.join(rel);
        for e in std::fs::read_dir(&at).unwrap().flatten() {
            let name = e.file_name().into_string().unwrap();
            let path = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if name == ".git" {
                let read = |args: &[&str]| git(&at, args, "");
                let checkout = json!([
                    read(&["rev-parse", "--abbrev-ref", "HEAD"]),
                    read(&["rev-parse", "HEAD"]),
                    read(&["remote", "-v"]),
                    read(&["status", "--porcelain"])
                ]);
                checkouts.insert(rel.into(), checkout);
            } else if e.path().is_dir() {
                walk(vendor, &path, files, checkouts);
            } else {
                files.push(path);
            }
        }
    }
    let vendor = project.join("vendor");
    if !vendor.join("composer/installed.json").exists() {
        return Value::Null;
    }
    let (mut files, mut checkouts) = (vec![], Map::new());
    walk(&vendor, "", &mut files, &mut checkouts);
    files.sort();
    let installed = std::fs::read_to_string(vendor.join("composer/installed.json")).unwrap();
    json!({"files": files, "checkouts": checkouts, "installed": installed})
}

struct Run {
    code: Option<i32>,
    output: String,
}

/// A `git` in a directory of its own that writes its arguments to `$GIT_LOG` and runs the real one; a `PATH` that has
/// it first.
fn logging_git() -> String {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var("PATH").unwrap();
    let git = (path.split(':').map(|d| Path::new(d).join("git"))).find(|g| g.is_file());
    let bin = scratch("vcs", "bin");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$GIT_LOG\"\nexec '{}' \"$@\"\n",
        git.unwrap().display()
    );
    std::fs::write(bin.join("git"), script).unwrap();
    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(bin.join("git"), mode).unwrap();
    format!("{}:{path}", bin.display())
}

/// Where a secret is that must be in none of these: git's arguments, and the config of each repository Pun made.
fn leaks(dir: &Path) -> Vec<String> {
    fn configs(at: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let path = e.path();
            if path.is_dir() && !path.is_symlink() {
                configs(&path, out);
            } else if e.file_name() == "config" {
                out.push(path);
            }
        }
    }
    let mut files = vec![dir.join("git.log")];
    configs(&dir.join("cache/vcs"), &mut files);
    configs(&dir.join("project/vendor"), &mut files);
    let has = |f: &PathBuf| {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        SECRETS.iter().any(|s| text.contains(s))
    };
    (files.iter().filter(|f| has(f)))
        .map(|f| f.display().to_string())
        .collect()
}

fn pun(dir: &Path, path: &str, args: &[&str], env: &Value) -> Run {
    let insteadof = format!("url.{}/git/.insteadOf", dir.display());
    let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
        .args(args)
        .current_dir(dir.join("project"))
        .env("PUN_AGENT", "0")
        .env("PATH", path)
        .env("GIT_LOG", dir.join("git.log"))
        .envs(GIT_ENV)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", insteadof)
        .env("GIT_CONFIG_VALUE_0", "https://github.com/acme/")
        .env("HOME", dir)
        .env("COMPOSER_HOME", dir.join("home"))
        .env("COMPOSER_CACHE_DIR", dir.join("cache"))
        .env("PUN_CACHE_DIR", dir.join("pun"))
        .envs((env.as_object().into_iter().flatten()).map(|(k, v)| (k, v.as_str().unwrap())))
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    Run {
        code: out.status.code(),
        output: text(&out.stdout) + &text(&out.stderr),
    }
}

/// The differences between a recorded result and Pun's, less the content hash of a composer.json that names the
/// case's own directory or port.
fn differences(want: &Value, got: &Value, at: &str, out: &mut Vec<String>) {
    match (want, got) {
        (Value::Object(w), Value::Object(g)) => {
            for key in w.keys().chain(g.keys().filter(|k| !w.contains_key(*k))) {
                differences(
                    &want[key.as_str()],
                    &got[key.as_str()],
                    &format!("{at}.{key}"),
                    out,
                );
            }
        }
        _ if want == got => {}
        (Value::String(w), Value::String(g)) => {
            let (w, g): (Vec<&str>, Vec<&str>) = (w.lines().collect(), g.lines().collect());
            // None when only the last line break differs.
            let lines = w.len().max(g.len());
            let line = (0..lines).find(|&i| w.get(i) != g.get(i)).unwrap_or(lines);
            out.push(format!(
                "{at}, line {}: want {:?}, got {:?}",
                line + 1,
                w.get(line),
                g.get(line)
            ));
        }
        _ => out.push(format!("{at}: want {want}, got {got}")),
    }
}

/// Makes the changes to the case's repositories that `command` comes after.
fn prepare(command: &Value, dir: &Path) {
    for change in command["before"].as_array().into_iter().flatten() {
        if let Some(gone) = change["remove"].as_str() {
            std::fs::remove_dir_all(dir.join(gone)).unwrap();
            continue;
        }
        let at = change["in"].as_str().unwrap();
        let at = if at.contains('/') {
            dir.join(at)
        } else {
            dir.join("git").join(at)
        };
        run(&change["steps"], &at);
    }
    git(&dir.join("git/lib"), &["update-server-info"], "");
}

#[test]
fn reads_repositories_as_composer() {
    use rayon::prelude::*;
    let fixture: Value = serde_json::from_str(CASES).unwrap();
    let cases: Vec<(&String, &Value)> = fixture["cases"].as_object().unwrap().iter().collect();
    let path = logging_git();
    let failures: Vec<String> = (cases.into_par_iter())
        .flat_map_iter(|(name, case)| {
            let dir = scratch("vcs", name);
            for (repository, steps) in fixture["repositories"].as_object().unwrap() {
                let at = dir.join("git").join(repository);
                std::fs::create_dir_all(&at).unwrap();
                run(steps, &at);
            }
            let (port, log) = serve(fixture["pages"].as_object().unwrap().clone(), dir.clone());
            let fill = |text: &str| {
                text.replace("{dir}", &dir.to_string_lossy()).replace("{port}", &port.to_string())
            };
            let blank = |text: String| {
                text.replace(&*dir.to_string_lossy(), "{dir}")
                    .replace(&format!("127.0.0.1:{port}"), "127.0.0.1:{port}")
            };
            let project = dir.join("project");
            std::fs::create_dir_all(&project).unwrap();
            let manifest = case["composer.json"].to_string();
            let own = manifest.contains("{dir}") || manifest.contains("{port}");
            std::fs::write(project.join("composer.json"), fill(&manifest)).unwrap();
            for (file, content) in case["files"].as_object().unwrap() {
                std::fs::write(project.join(file), fill(&content.to_string())).unwrap();
            }
            let mut failures = vec![];
            for (step, command) in case["commands"].as_array().unwrap().iter().enumerate() {
                prepare(command, &dir);
                let mut args = strings(&command["args"]);
                if args == ["fund"] {
                    args.insert(0, "composer");
                }
                let got = pun(&dir, &path, &args, &command["env"]);
                let read = |file: &str| std::fs::read_to_string(project.join(file)).map(blank).ok();
                let hashless = |lock: Value| match lock.as_str() {
                    Some(text) if own => (text.lines())
                        .filter(|l| !l.contains("\"content-hash\""))
                        .fold(String::new(), |all, l| all + l + "\n")
                        .into(),
                    _ => lock,
                };
                let result = json!({
                    // A run error exits 2 in Pun, whatever Composer's code for it.
                    "exit": got.code,
                    "lock": hashless(read("composer.lock").into()),
                    "composer.json": read("composer.json"),
                    "vendor": serde_json::from_str::<Value>(&blank(tree(&project).to_string())).unwrap(),
                });
                let failed = command["exit"] != 0;
                let want = json!({
                    "exit": if failed { 2 } else { 0 },
                    "lock": hashless(command["lock"].clone()),
                    "composer.json": command["composer.json"],
                    "vendor": command["vendor"],
                });
                let mut found = vec![];
                if PUN_FAILS.contains(&name.as_str()) && step > 0 {
                    assert_eq!((got.code, failed), (Some(2), false), "{name}: {}", got.output);
                    assert!(got.output.contains("its source ../git/dep can't be opened"));
                    break;
                }
                differences(&want, &result, "", &mut found);
                for secret in SECRETS {
                    if got.output.contains(secret) {
                        found.push(format!("the output has the secret {secret}"));
                    }
                }
                found.extend(leaks(&dir).iter().map(|f| format!("{f} has a secret")));
                if !found.is_empty() {
                    failures.push(format!("{name} {step}: {}\n{}", found.join("\n  "), got.output));
                    // The next command starts from what this one should have left.
                    break;
                }
            }
            if dir.join("pwned").exists() {
                failures.push(format!("{name}: git ran the command in the URL"));
            }
            let git_log = std::fs::read_to_string(dir.join("git.log")).unwrap_or_default();
            if name == "http-login" && !git_log.contains("\n--mirror\n") {
                failures.push("http-login: the clone's arguments were not logged".into());
            }
            // A login goes only where auth.json has it for, so a case without one sends none.
            let secret = manifest.contains("alice") || !case["files"]["auth.json"].is_null();
            if !secret && log.lock().unwrap().iter().any(|l| !l.ends_with(' ')) {
                failures.push(format!("{name}: sent a credential it doesn't have"));
            }
            std::fs::remove_dir_all(&dir).unwrap();
            failures
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} failures\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// Without git the update stops with the reason, and nothing is written.
#[test]
fn needs_git() {
    let dir = scratch("vcs", "no-git");
    let project = dir.join("project");
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    let path = std::env::var("PATH").unwrap();
    let php = (path.split(':').map(|d| Path::new(d).join("php"))).find(|p| p.is_file());
    std::os::unix::fs::symlink(php.unwrap(), dir.join("bin/php")).unwrap();
    let manifest =
        json!({"require": {"acme/lib": "*"}, "repositories": [{"type": "vcs", "url": "../lib"}]});
    std::fs::write(project.join("composer.json"), manifest.to_string()).unwrap();
    let bin = dir.join("bin").display().to_string();
    let got = pun(&dir, &bin, &["update", "--no-install"], &Value::Null);
    assert_eq!(got.code, Some(2), "{}", got.output);
    let reason = "can't run git, check that it is installed and in your PATH";
    assert!(got.output.contains(reason), "{}", got.output);
    assert!(!project.join("composer.lock").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
