//! GitHub's driver on the pages Composer was recorded with (`scripts/export-vcs-cases.py`), served by a local server
//! in api.github.com's place, and what no recording shows: where credentials go, and what git is never given.

use super::git::{self, Remote};
use super::*;
use crate::fetch::Auth;
use crate::resolver::{self, Options, locker, repos};
use serde_json::json;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const GITHUB: &str = include_str!("../../tests/fixtures/vcs-github.json");

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pun-vcs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

/// Held by the tests that change git's environment, which is the whole process's.
static GIT_CONFIG: Mutex<()> = Mutex::new(());

/// Gives every git the test runs these settings.
fn git_config(settings: &[(String, String)]) {
    const NAMES: [(&str, &str); 6] = [
        ("GIT_CONFIG_KEY_0", "GIT_CONFIG_VALUE_0"),
        ("GIT_CONFIG_KEY_1", "GIT_CONFIG_VALUE_1"),
        ("GIT_CONFIG_KEY_2", "GIT_CONFIG_VALUE_2"),
        ("GIT_CONFIG_KEY_3", "GIT_CONFIG_VALUE_3"),
        ("GIT_CONFIG_KEY_4", "GIT_CONFIG_VALUE_4"),
        ("GIT_CONFIG_KEY_5", "GIT_CONFIG_VALUE_5"),
    ];
    crate::env::set("GIT_SSH_COMMAND", Some("false".into()));
    crate::env::set("GIT_CONFIG_GLOBAL", Some("/dev/null".into()));
    crate::env::set("GIT_CONFIG_NOSYSTEM", Some("1".into()));
    crate::env::set("GIT_CONFIG_COUNT", Some(settings.len().to_string()));
    for ((key, value), (k, v)) in NAMES.iter().zip(settings) {
        crate::env::set(key, Some(k.clone()));
        crate::env::set(value, Some(v.clone()));
    }
}

/// Git's https and git protocols turned off, and the addresses that lead to the repositories below `dir`/git instead.
fn offline(dir: &Path, addresses: &[&str]) -> Vec<(String, String)> {
    let own = format!("url.{}/git/.insteadOf", dir.display());
    let mut settings: Vec<(String, String)> = ["https", "git"]
        .map(|p| (format!("protocol.{p}.allow"), "never".into()))
        .into();
    settings.extend(addresses.iter().map(|a| (own.clone(), (*a).to_string())));
    settings
}

type Log = Arc<Mutex<Vec<(String, String)>>>;

/// Serves `pages` by path; the server's address, and each request's path with its credential.
fn serve(pages: Map<String, Value>, aliases: Map<String, Value>) -> (String, Log) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let log = Log::default();
    let requests = Arc::clone(&log);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut head = Vec::new();
            let mut byte = [0];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let mut path = head.split(' ').nth(1).unwrap_or_default()[1..].to_string();
            for (from, to) in &aliases {
                if let Some(rest) = path.strip_prefix(from.as_str()) {
                    path = format!("{}{rest}", to.as_str().unwrap());
                }
            }
            let credential = head.lines().find(|l| {
                let name = l.split(':').next().unwrap().to_ascii_lowercase();
                ["authorization", "private-token", "job-token"].contains(&name.as_str())
            });
            let credential = credential.unwrap_or_default().to_string();
            requests
                .lock()
                .unwrap()
                .push((path.clone(), credential.clone()));
            let page = pages.get(&path).unwrap_or(&Value::Null);
            let allowed =
                (page["auth"].as_str()).is_none_or(|a| a.eq_ignore_ascii_case(&credential));
            let refusal = json!({"status": page["refused"].as_u64().unwrap_or(404), "body": {}});
            let page = if allowed && !page.is_null() {
                page
            } else {
                &refusal
            };
            let body =
                (page["raw"].as_str()).map_or_else(|| page["body"].to_string(), String::from);
            let headers = (page["headers"].as_object().into_iter().flatten())
                .fold(String::new(), |all, (k, v)| {
                    all + k + ": " + v.as_str().unwrap() + "\r\n"
                });
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
                    page["status"].as_u64().unwrap_or(200),
                    body.len()
                )
                .as_bytes(),
            );
        }
    });
    (base, log)
}

/// A fetcher that asks `base` for GitHub's API, with the credentials and settings of a project in `dir`.
fn fetcher(dir: &Path, base: &str, manifest: &Map<String, Value>) -> Fetcher {
    let env = std::rc::Rc::new(|_: &str| None);
    let cache = dir.join("cache");
    let mut config = Config::of_project(dir, Some(manifest), Some(dir), Some(&cache), None, env);
    let settings = Settings::from_config(dir, &mut config, true).unwrap();
    let mut fetcher =
        Fetcher::new(Some(cache), Auth::from_config(&config), true).with_vcs(settings);
    // The recorder's pages leave the port out.
    fetcher.routes = [
        ("ghe.example.com:8443", "ghe.example.com"),
        ("api.github.com", "api.github.com"),
        ("ghe.example.com", "ghe.example.com"),
        ("gitlab.test", "gitlab.test"),
    ]
    .map(|(host, at)| (format!("https://{host}"), format!("{base}/{at}")))
    .to_vec();
    fetcher
}

/// Builds the git repositories of a case below `dir`, by the recorder's steps.
fn build(repositories: &Value, dir: &Path) {
    for (name, steps) in repositories.as_object().into_iter().flatten() {
        let at = dir.join(name);
        std::fs::create_dir_all(&at).unwrap();
        for step in steps.as_array().unwrap() {
            if let Some(file) = step["write"].as_str() {
                std::fs::write(at.join(file), step["content"].as_str().unwrap()).unwrap();
                continue;
            }
            let mut git = std::process::Command::new("git");
            git.current_dir(&at).envs([
                ("GIT_CONFIG_GLOBAL", "/dev/null"),
                ("GIT_CONFIG_NOSYSTEM", "1"),
            ]);
            for who in ["AUTHOR", "COMMITTER"] {
                git.env(format!("GIT_{who}_NAME"), "A")
                    .env(format!("GIT_{who}_EMAIL"), "a@example.com")
                    .env(
                        format!("GIT_{who}_DATE"),
                        step["date"].as_str().unwrap_or("2024-02-01T00:00:00Z"),
                    );
            }
            let args = step["git"].as_array().unwrap().iter();
            let done = git.args(args.map(|a| a.as_str().unwrap())).status();
            assert!(done.unwrap().success(), "{step}");
        }
    }
}

/// The lock Pun writes for `manifest`, or the error.
fn update(fetcher: &Fetcher, manifest: &Map<String, Value>) -> Result<String> {
    let repositories = repos::open(&fetcher.vcs.root, manifest, None, fetcher, &|_| None)?;
    let options = Options::default();
    let found = resolver::resolve(manifest, vec![], repositories, None, &options, &|_| None)?;
    let found = found.map_err(|_| Error::msg("no solution"))?;
    Ok(locker::lock(&found, manifest, &options).to_composer_lock())
}

#[test]
fn reads_github_as_composer() {
    // A clone in place of the API reaches the case's own repositories, never the network.
    let _held = GIT_CONFIG.lock().unwrap();
    let fixture: Value = serde_json::from_str(GITHUB).unwrap();
    let map = |key: &str| fixture[key].as_object().unwrap().clone();
    let mut failures = vec![];
    for (name, case) in &map("cases") {
        let dir = scratch(&format!("github-{name}"));
        build(&case["git"], &dir.join("git"));
        let mut settings = offline(&dir, &["git@github.com:acme/", "git@gitlab.test:acme/"]);
        let own = case["git-config"].as_object().into_iter().flatten();
        settings.extend(own.map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())));
        git_config(&settings);
        std::fs::write(dir.join("auth.json"), case["auth"].to_string()).unwrap();
        let manifest = case["composer.json"].as_object().unwrap();
        // Twice: the second run reads each commit's composer.json from the cache.
        for run in ["first", "second"] {
            let (base, log) = serve(map("pages"), map("aliases"));
            let fetcher = fetcher(&dir, &base, manifest);
            let got = update(&fetcher, manifest);
            match (case["lock"].as_str(), &got) {
                (Some(want), Ok(lock)) if want == lock => {}
                (None, Err(e)) if !format!("{e:#}").contains("s3cr3t") => {}
                (want, got) => failures.push(format!("{name}, {run}: want {want:?}\ngot {got:?}")),
            }
            for (path, credential) in log.lock().unwrap().iter() {
                let own = path.starts_with("api.github.com/") && case["auth"] != json!({});
                let want = if own {
                    "authorization: token gh-s3cr3t"
                } else {
                    ""
                };
                // Git's own token is only asked for after a refusal.
                let asked = !case["git-config"].is_null() && !credential.is_empty();
                if !asked && !credential.eq_ignore_ascii_case(want) {
                    failures.push(format!("{name}: {path} got the credential {credential:?}"));
                }
            }
            // The second run finds one cached file spoilt, and reads it from the host again.
            let cached = dir
                .join("cache/repo/github.com/Acme/Gh")
                .join("1".repeat(40));
            if cached.is_file() {
                std::fs::write(cached, "{").unwrap();
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// A redirect to another host doesn't get the credential of the first, whichever header it is in.
#[test]
fn credentials_stay_with_their_host() {
    let dir = scratch("redirect");
    let auth = json!({"gitlab-token": {"127.0.0.1:1": "s3cr3t"}, "github-oauth": {"github.com": "s3cr3t"}});
    std::fs::write(dir.join("auth.json"), auth.to_string()).unwrap();
    let page = |to: &str| json!({"status": 302, "headers": {"Location": to}, "body": {}});
    let pages = json!({
        "lab/a": page("https://other.test/b"),
        "api.github.com/a": page("https://other.test/b"),
        "other/b": {"body": "found"},
        "api.github.com/ftp": page("ftp://other.test/b"),
        "api.github.com/loop": page("/loop"),
        "api.github.com/x/near?a": page("b"),
        "api.github.com/x/b": {"body": "near"},
        "api.github.com/slashes": page("//other.test/b"),
        "api.github.com/nowhere": page(""),
    });
    let (base, log) = serve(pages.as_object().unwrap().clone(), Map::new());
    let mut fetcher = fetcher(&dir, &base, &Map::new());
    fetcher
        .routes
        .push(("https://127.0.0.1:1".into(), format!("{base}/lab")));
    fetcher
        .routes
        .push(("https://other.test".into(), format!("{base}/other")));
    for url in ["https://127.0.0.1:1/a", "https://api.github.com/a"] {
        assert_eq!(fetcher.api(url).unwrap().body, b"\"found\"");
    }
    let seen = log.lock().unwrap().clone();
    let credentials: Vec<String> = seen.iter().map(|(_, c)| c.to_ascii_lowercase()).collect();
    assert_eq!(
        credentials,
        [
            "private-token: s3cr3t",
            "",
            "authorization: token s3cr3t",
            ""
        ]
    );
    for (url, want) in [
        ("https://api.github.com/x/near?a", "\"near\""),
        ("https://api.github.com/slashes", "\"found\""),
    ] {
        assert_eq!(fetcher.api(url).unwrap().body, want.as_bytes(), "{url}");
    }
    // A POST is redirected as a GET is: ureq alone would keep every header but `Authorization`.
    log.lock().unwrap().clear();
    let posted = fetcher.post("https://127.0.0.1:1/a", "application/json", b"");
    assert_eq!(posted.unwrap(), b"\"found\"");
    let seen = log.lock().unwrap().clone();
    let credentials: Vec<String> = seen.iter().map(|(_, c)| c.to_ascii_lowercase()).collect();
    assert_eq!(credentials, ["private-token: s3cr3t", ""]);
    let error = |url: &str| fetcher.api(url).unwrap_err().to_string();
    assert_eq!(
        error("https://api.github.com/ftp"),
        "https://api.github.com/ftp redirects nowhere Pun can follow"
    );
    assert!(error("https://api.github.com/loop").ends_with("redirects too many times"));
    let nowhere = "https://api.github.com/nowhere";
    let reason = format!("{nowhere} redirects nowhere Pun can follow");
    assert_eq!(error(nowhere), reason);
    assert_eq!(fetcher.get(nowhere).unwrap_err().to_string(), reason);
    let metadata = fetcher.metadata(nowhere, None).unwrap_err();
    assert_eq!(metadata.to_string(), reason);
    let posted = fetcher.post(nowhere, "text/plain", b"").unwrap_err();
    assert_eq!(posted.to_string(), reason);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Neither an address nor a ref can be an option or a command to git.
#[test]
fn git_never_gets_an_option_or_a_command() {
    let dir = scratch("refuse");
    let fetcher = fetcher(&dir, "", &Map::new());
    let remote = Remote { fetcher: &fetcher };
    for (url, reason) in [
        (
            "--upload-pack=touch x",
            "starts with a -, which git would read as an option",
        ),
        (
            "ext::sh -c touch% x",
            "uses a git transport that runs a command",
        ),
        ("EXT::sh", "uses a git transport that runs a command"),
        ("a::fd::3", "uses a git transport that runs a command"),
        ("https://a.test/x\ny", "has a control character"),
        (
            "http://a.test/x.git",
            "See https://getcomposer.org/doc/06-config.md#secure-http for details.",
        ),
        (
            "git://a.test/x.git",
            "See https://getcomposer.org/doc/06-config.md#secure-http for details.",
        ),
        (
            "ssh://git@a.test:x/y",
            "if you do not want to provide a password or custom port.",
        ),
    ] {
        let list: &[&[&str]] = &[&["ls-remote", "--", git::URL]];
        let error = remote.run(list, url, &dir, false).unwrap_err().to_string();
        assert!(error.ends_with(reason), "{url}: {error}");
    }
    assert!(remote.mirror("..").is_err(), "the cache directory itself");
    let uncached = Fetcher::new(None, Auth::default(), true);
    let error = Remote { fetcher: &uncached }.mirror("https://a.test/x");
    assert!(error.unwrap_err().to_string().contains("needs a cache"));
    let config = |url: &str| {
        json!({"type": "git", "url": url})
            .as_object()
            .unwrap()
            .clone()
    };
    let repository = VcsRepository::new(&fetcher, &config("-x/"), "-x/".into());
    assert!(
        repository
            .read()
            .unwrap_err()
            .to_string()
            .starts_with("-x/ starts with a -")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A repository `dir`/git/lib.git with one commit on `main`.
fn library(dir: &Path) {
    let steps = json!({"lib.git": [
        {"git": ["init", "-q", "-b", "main"]},
        {"write": "composer.json", "content": "{}"},
        {"git": ["add", "-A"]},
        {"git": ["commit", "-q", "-m", "x"]},
    ]});
    build(&steps, &dir.join("git"));
}

/// The same repository over another address when the first doesn't answer: with the host's login, and for Bitbucket
/// over ssh. No login shows when none does.
#[test]
fn tries_each_way_to_a_repository() {
    let _held = GIT_CONFIG.lock().unwrap();
    let dir = scratch("ways");
    let asks =
        json!({"status": 401, "headers": {"WWW-Authenticate": "Basic realm=\"git\""}, "body": {}});
    let pages = json!({"x/info/refs?service=git-upload-pack": asks});
    let (base, _) = serve(pages.as_object().unwrap().clone(), Map::new());
    let server = base.strip_prefix("http://").unwrap();
    let auth = json!({
        "github-oauth": {"github.com": "s3cr3t-hub"},
        "http-basic": {
            "bitbucket.org": {"username": "me", "password": "ATATs3cr3t"},
            server: {"username": "me", "password": "s3cr3t\nx"},
        },
    });
    library(&dir);
    let auth = Auth::load(&dir, None, Some(auth.to_string()));
    let fetcher = Fetcher::new(Some(dir.join("cache")), auth, false);
    let remote = Remote { fetcher: &fetcher };
    let list: &[&[&str]] = &[&["ls-remote", "--heads", "--", git::URL]];
    let read = |url: &str| remote.run(list, url, &dir, false).map(|out| out.text());
    // Each address, and the only one of the tried that works: the full one when it is not the first.
    for (url, works) in [
        (
            "https://bitbucket.org/acme/lib",
            "git@ssh.bitbucket.org:acme/lib.git",
        ),
        (
            "https://bitbucket.org/acme/lib",
            "https://bitbucket.org/acme/lib.git",
        ),
        (
            "git@github.com:acme/lib.git",
            "https://github.com/acme/lib.git",
        ),
        ("https://github.com/acme/lib", "git@github.com:acme/lib"),
        (
            "https://github.com/acme/lib",
            "https://github.com/acme/lib.git",
        ),
    ] {
        let mut settings = offline(&dir, &[]);
        let own = format!("url.{}/git/lib.git.insteadOf", dir.display());
        settings.push((own, works.into()));
        git_config(&settings);
        let heads = read(url).unwrap_or_else(|e| panic!("{url} over {works}: {e}"));
        assert!(heads.trim_end().ends_with("refs/heads/main"), "{heads}");
    }
    git_config(&offline(&dir, &[]));
    for (url, want) in [
        (
            "https://bitbucket.org/acme/lib",
            "Failed to execute git ls-remote --heads -- git@ssh.bitbucket.org:acme/lib.git: ",
        ),
        (
            "https://github.com/acme/lib",
            "Failed to execute git ls-remote --heads -- https://github.com/acme/lib.git: ",
        ),
        (
            "https://me:s3cr3t-own@b.test/x",
            "Failed to execute git ls-remote --heads -- https://b.test/x: ",
        ),
        (
            "https://me:s3cr3t-own@a$b.test/x",
            "https://a$b.test/x has no host to log in to",
        ),
        (
            &format!("{base}/x"),
            &format!("the login for {base}/x has a line break"),
        ),
    ] {
        let error = read(url).unwrap_err().to_string();
        assert!(
            error.starts_with(want) && !error.contains("s3cr3t"),
            "{error}"
        );
    }
    // A mirror whose HEAD may be old: the remote is asked for its own.
    let at = dir.join("git/lib.git");
    git::run(&at, &["remote", "add", "origin", "."]).unwrap();
    let branch = git_driver::default_branch(&remote, &at.to_string_lossy(), &at);
    assert_eq!(branch.as_deref(), Some("main"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A GitLab repository's ssh address falls back to https, where git's own token goes with its kind as the user.
#[test]
fn a_gitlab_token_names_its_kind_to_git() {
    let _held = GIT_CONFIG.lock().unwrap();
    let dir = scratch("lab");
    library(&dir);
    let asks =
        json!({"status": 401, "headers": {"WWW-Authenticate": "Basic realm=\"git\""}, "body": {}});
    let pages = json!({"x/info/refs?service=git-upload-pack": asks});
    let (base, log) = serve(pages.as_object().unwrap().clone(), Map::new());
    let server = base.strip_prefix("http://").unwrap();
    let list: &[&[&str]] = &[&["ls-remote", "--heads", "--", git::URL]];
    let mut lab = Auth::default();
    lab.gitlab_domains = vec!["lab.test".into(), server.into()];
    let fetcher = Fetcher::new(Some(dir.join("cache")), lab, false);
    let labs = Remote { fetcher: &fetcher };
    let mut settings = offline(&dir, &[]);
    settings.push(("gitlab.accesstoken".into(), "s3cr3t-lab".into()));
    let own = format!("url.{}/git/lib.git.insteadOf", dir.display());
    settings.push((own, "https://lab.test/acme/lib.git".into()));
    git_config(&settings);
    let heads = labs.run(list, "git@lab.test:acme/lib.git", &dir, false);
    assert!(
        heads
            .unwrap()
            .text()
            .trim_end()
            .ends_with("refs/heads/main")
    );
    let error = labs.run(list, &format!("{base}/x"), &dir, false);
    assert!(!error.unwrap_err().to_string().contains("s3cr3t"));
    // base64 of `oauth2:s3cr3t-lab`
    let sent = "Basic b2F1dGgyOnMzY3IzdC1sYWI=";
    assert!((log.lock().unwrap().iter()).any(|(_, credential)| credential.ends_with(sent)));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a host's trouble does: a host that can't answer stops the run, as nothing is known without it, and an answer
/// that makes no sense is an error.
#[test]
fn a_host_that_fails_stops_the_run() {
    let dir = scratch("trouble");
    // No waiting between the tries.
    let page = |status: u16| json!({"status": status, "headers": {"Retry-After": "0"}, "body": {}});
    let project =
        json!({"body": {"name": "x", "owner": {"login": "acme"}, "default_branch": "main"}});
    let pages = json!({
        "api.github.com/repos/acme/busy": page(503),
        "api.github.com/repos/acme/limited": page(429),
        "api.github.com/repos/acme/gone": page(451),
        "api.github.com/repos/acme/html": {"raw": "<html>"},
        "api.github.com/repos/acme/root": project,
        "api.github.com/repos/acme/x/tags?per_page=100": {"body": []},
        "api.github.com/repos/acme/x/git/refs/heads?per_page=100": {"body": []},
        "api.github.com/repos/acme/x/contents/composer.json?ref=main": page(502),
        "gitlab.test/api/v4/projects/acme%2Fbusy": page(500),
    });
    let (base, log) = serve(pages.as_object().unwrap().clone(), Map::new());
    let manifest = json!({"config": {"gitlab-domains": ["gitlab.test"]}});
    let read = |fetcher: &Fetcher, url: &str| {
        let config = json!({"type": "vcs", "url": url});
        let repository = VcsRepository::new(fetcher, config.as_object().unwrap(), url.into());
        repository.read().unwrap_err().to_string()
    };
    let found = fetcher(&dir, &base, manifest.as_object().unwrap());
    let github = "https://api.github.com/repos/acme";
    for (url, tries, want) in [
        (
            "https://github.com/acme/busy",
            3,
            format!("HTTP 503 from {github}/busy"),
        ),
        (
            "https://github.com/acme/limited",
            3,
            format!("HTTP 429 from {github}/limited (check the token for the host in auth.json)"),
        ),
        (
            "https://github.com/acme/gone",
            1,
            format!("HTTP 451 from {github}/gone"),
        ),
        (
            "https://github.com/acme/html",
            1,
            format!("{github}/html does not contain valid JSON: expected value at line 1 column 1"),
        ),
        (
            "https://github.com/acme/root",
            6,
            format!("HTTP 502 from {github}/x/contents/composer.json?***"),
        ),
        (
            "https://gitlab.test/acme/busy",
            3,
            "HTTP 500 from https://gitlab.test/api/v4/projects/acme%2Fbusy".into(),
        ),
    ] {
        log.lock().unwrap().clear();
        assert_eq!(read(&found, url), want);
        assert_eq!(log.lock().unwrap().len(), tries, "{url}");
    }
    let unreachable = fetcher(&dir, "http://127.0.0.1:1", &Map::new());
    let error = read(&unreachable, "https://github.com/acme/x");
    assert!(
        error.starts_with(&format!("reading {github}/x: ")),
        "{error}"
    );
    let error = unreachable.post("https://api.github.com/x", "text/plain", b"");
    let error = error.unwrap_err().to_string();
    assert!(
        error.starts_with("posting to https://api.github.com/x: "),
        "{error}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `Url::sanitize` in the name of a mirror's directory, which Composer finds again (its own output).
#[test]
fn names_mirrors_as_composer() {
    for (url, want) in [
        (
            "https://ghp_0123456789@github.com/a",
            "https---ghp----github.com-a",
        ),
        ("https://u:p@a.test/x", "https---u-----a.test-x"),
    ] {
        assert_eq!(cache_name(url), want);
    }
}

#[test]
fn hides_logins() {
    for (text, want) in [
        (
            "fatal: 'https://u:s3cr3t@a.test/x' failed",
            "fatal: 'https://***@a.test/x' failed",
        ),
        (
            "https://ghp_0123456789@github.com/a",
            "https://***@github.com/a",
        ),
        (
            "ssh://git@a.test/x git@github.com:a/b.git",
            "ssh://git@a.test/x git@github.com:a/b.git",
        ),
        (
            "https://a.test/x?private_token=s3cr3t&b=1",
            "https://a.test/x?private_token=***&b=1",
        ),
    ] {
        assert_eq!(sanitize(text), want);
    }
}

/// The kinds Pun has no driver for are named, where Composer has one.
#[test]
fn names_the_repositories_it_does_not_read() {
    let dir = scratch("kinds");
    let fetcher = fetcher(&dir, "", &Map::new());
    let read = |url: &str| {
        let config = json!({"type": "vcs", "url": url});
        let repository = VcsRepository::new(&fetcher, config.as_object().unwrap(), url.into());
        repository.driver().err().expect("no driver").to_string()
    };
    for (url, want) in [
        (
            "https://bitbucket.org/acme/lib.git",
            "Pun does not read Bitbucket repositories yet (https://bitbucket.org/acme/lib.git); a repository of type \"git\" reads it with git alone",
        ),
        (
            "https://codeberg.org/acme/lib",
            "Pun does not read Forgejo repositories yet (https://codeberg.org/acme/lib); a repository of type \"git\" reads it with git alone",
        ),
        (
            "https://svn.example.com/lib",
            "Pun does not read svn repositories (https://svn.example.com/lib)",
        ),
        (
            "https://foo.kilnhg.com/lib",
            "Pun does not read hg repositories (https://foo.kilnhg.com/lib)",
        ),
        (
            "https://chiselapp.com/lib",
            "Pun does not read fossil repositories (https://chiselapp.com/lib)",
        ),
    ] {
        assert_eq!(read(url), want);
    }
    assert!(
        read("nothing/here").starts_with("No driver found to handle VCS repository nothing/here")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
