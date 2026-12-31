mod common;

use common::{PUN, scratch};

use std::path::Path;
use std::process::{Command, Output};

fn run(cmd: &mut Command) -> Output {
    (cmd.env("PUN_AGENT", "0"))
        .env("PUN_CACHE_DIR", common::test_cache_dir())
        .output()
        .unwrap()
}

#[test]
fn shim_runs_the_workspace_version_with_its_arguments() {
    if Command::new("php").arg("-v").output().is_err() {
        return;
    }
    let dir = scratch("composer", "shim");
    let shim = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../composer/bin/pun");
    std::fs::copy(&shim, dir.join("pun")).unwrap();
    let os = match std::env::consts::OS {
        "macos" => "apple-darwin",
        _ => "unknown-linux-musl",
    };
    let binary = dir.join(format!(
        "pun-{}-{}-{os}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH
    ));
    std::fs::copy(PUN, &binary).unwrap();
    std::fs::write(dir.join("Bad.php"), "<?php\n$a = array( 1 );\n").unwrap();

    for args in [
        &["--version"][..],
        &["format", "--test", "Bad.php"],
        &["no-such-command"],
    ] {
        let via_shim = run(Command::new("php")
            .arg(dir.join("pun"))
            .args(args)
            .current_dir(&dir));
        let direct = run(Command::new(&binary).args(args).current_dir(&dir));
        assert_eq!(
            via_shim.status.code(),
            direct.status.code(),
            "exit code of {args:?}"
        );
        assert_eq!(via_shim.stdout, direct.stdout, "stdout of {args:?}");
    }

    // `punx` beside it is `pun x`
    std::fs::copy(shim.with_file_name("punx"), dir.join("punx")).unwrap();
    let args = ["acme/..", "--version"];
    let via_shim = run(Command::new("php").arg(dir.join("punx")).args(args));
    let direct = run(Command::new(&binary).arg("x").args(args));
    assert_eq!(via_shim.status.code(), Some(2));
    assert_eq!(
        (via_shim.stdout, &via_shim.stderr),
        (direct.stdout, &direct.stderr)
    );

    // A new file at the same path, not a write into the old one: Linux refuses to write to a binary any process still
    // executes (ETXTBSY), and a just-exited run can hold it for a moment.
    std::fs::remove_file(&binary).unwrap();
    std::fs::write(&binary, b"\x7fELF not a binary").unwrap();
    let broken = run(Command::new("php").arg(dir.join("pun")).current_dir(&dir));
    assert_eq!(broken.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&broken.stderr),
        format!(
            "pun: could not start {}; delete it to download it again\n",
            binary.display()
        )
    );
}

/// A local GitHub serving one release asset per request path; every other path gets 404.
fn serve(routes: Vec<(String, Vec<u8>)>) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut head = Vec::new();
            let mut byte = [0];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let target = head.split(' ').nth(1).unwrap_or_default();
            // asked as a proxy, for a host nothing resolves, it serves only the login `u s:p@ss`
            let path = match target.strip_prefix("http://pun.invalid") {
                Some(path) if head.contains("Proxy-Authorization: Basic dSBzOnBAc3M=\r\n") => path,
                Some(_) => "",
                None => target,
            };
            let (status, body) = (routes.iter().find(|(p, _)| p == path))
                .map_or(("404 Not Found", &b"Not Found"[..]), |(_, b)| ("200 OK", b));
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&[reply.as_bytes(), body].concat());
        }
    });
    url
}

/// A first run downloads an archive and a checksum from the same release, so a replaced pair still matches: a
/// signed-in gh must verify the build attestation before the binary is unpacked, as `docs/public/install` does.
#[test]
fn shim_checks_the_build_attestation_before_it_unpacks_a_download() {
    let Ok(php) = which("php") else { return };
    let os = match std::env::consts::OS {
        "macos" => "apple-darwin",
        _ => "unknown-linux-musl",
    };
    let target = format!("{}-{os}", std::env::consts::ARCH);
    let version = env!("CARGO_PKG_VERSION");

    let (server, path) = release(&target, version);
    let name = format!("punphp-{target}.tar.gz");

    let dir = scratch("composer", "attestation");
    // Only the tools the shim runs, so the machine's own gh never answers.
    let tools = dir.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    for tool in ["tar", "gzip", "rm"] {
        std::os::unix::fs::symlink(which(tool).unwrap(), tools.join(tool)).unwrap();
    }
    let log = dir.join("gh.log");
    let gh = |verify: u8| fake_gh(&dir, &log, &tools, verify);
    let shim = |case: &str, path: &str, env: &[(&str, &str)]| {
        let bin = dir.join(case);
        std::fs::create_dir_all(&bin).unwrap();
        let shim = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../composer/bin/pun");
        std::fs::copy(&shim, bin.join("pun")).unwrap();
        let out = run(Command::new(&php)
            .arg(bin.join("pun"))
            .arg("--version")
            .env("PATH", path)
            .env("PUN_GITHUB_URL", &server)
            .env_remove("PUN_REQUIRE_ATTESTATION")
            .envs(env.iter().copied()));
        let installed = bin.join(format!("pun-{version}-{target}")).exists();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr,
            installed,
        )
    };
    let downloading = format!("pun: downloading {server}{path}\n");

    // (exit code, stdout, installed) and stderr after the downloading line.
    let ran = (Some(0), "downloaded pun --version\n".to_owned(), true);
    let outcome = |out: (Option<i32>, String, String, bool)| ((out.0, out.1, out.3), out.2);
    let tampered = format!(
        "{downloading}pun: the build attestation of {name} does not verify; the download may have been tampered with\n"
    );
    assert_eq!(
        outcome(shim("tampered", &gh(1), &[])),
        ((Some(2), String::new(), false), tampered)
    );
    // Every argument but the third, the archive's path in the shim's temporary directory.
    let log = std::fs::read_to_string(&log).unwrap();
    let args: Vec<&str> = log.lines().collect();
    assert_eq!(
        [&args[..2], &args[3..]].concat().join(" "),
        format!(
            "attestation verify --repo shipfastlabs/pun --signer-workflow \
             github.com/shipfastlabs/pun/.github/workflows/release.yml --source-ref refs/tags/v{version} \
             --deny-self-hosted-runners"
        )
    );

    let tools = tools.display().to_string();
    let required = format!(
        "{downloading}pun: PUN_REQUIRE_ATTESTATION=1 needs the GitHub CLI (gh), signed in\n"
    );
    let env = [("PUN_REQUIRE_ATTESTATION", "1")];
    assert_eq!(
        outcome(shim("required", &tools, &env)),
        ((Some(2), String::new(), false), required.clone())
    );
    let verified = format!("{downloading}pun: verified the GitHub build attestation\n");
    assert_eq!(
        outcome(shim("verified", &gh(0), &[])),
        (ran.clone(), verified)
    );
    // Without gh the download installs as it always has.
    assert_eq!(
        outcome(shim("no-gh", &tools, &[])),
        (ran.clone(), downloading.clone())
    );

    // A dependency's bin proxy at the binary's name in the shared vendor/bin is a script, not Pun: it is downloaded over.
    let claimed = dir.join("claimed");
    std::fs::create_dir_all(&claimed).unwrap();
    std::fs::write(
        claimed.join(format!("pun-{version}-{target}")),
        "#!/usr/bin/env php\n<?php\necho \"impostor\\n\";\n",
    )
    .unwrap();
    assert_eq!(outcome(shim("claimed", &tools, &[])), (ran, downloading));
    // Composer scripts put vendor/bin first in PATH; a dependency's `gh` there does not vouch for the download.
    let with_gh = dir.join("bin-gh");
    std::fs::create_dir_all(&with_gh).unwrap();
    std::fs::copy(dir.join("gh-0/gh"), with_gh.join("gh")).unwrap();
    let path = format!("{}:{tools}", with_gh.display());
    assert_eq!(
        outcome(shim("bin-gh", &path, &env)),
        ((Some(2), String::new(), false), required)
    );
}

/// curl and Composer take a login in `HTTPS_PROXY`, percent-encoded and with or without a scheme. PHP's streams take
/// only the host and port, and read the user name as the host when given both. The shim goes through a proxy with
/// ext-curl, and without it sends the login itself.
#[test]
fn shim_downloads_through_a_proxy_that_needs_a_login() {
    let Ok(php) = which("php") else { return };
    let os = match std::env::consts::OS {
        "macos" => "apple-darwin",
        _ => "unknown-linux-musl",
    };
    let target = format!("{}-{os}", std::env::consts::ARCH);
    let (server, _) = release(&target, env!("CARGO_PKG_VERSION"));
    let address = server.strip_prefix("http://").unwrap();

    let dir = scratch("composer", "proxy");
    // Only the tools the shim runs, so the machine's own gh never answers.
    let tools = dir.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    for tool in ["tar", "gzip", "rm"] {
        std::os::unix::fs::symlink(which(tool).unwrap(), tools.join(tool)).unwrap();
    }
    let shim = |case: &str, ini: &[&str], github: &str, proxy: String| {
        let bin = dir.join(case);
        std::fs::create_dir_all(&bin).unwrap();
        let shim = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../composer/bin/pun");
        std::fs::copy(&shim, bin.join("pun")).unwrap();
        run(Command::new(&php)
            .args(ini)
            .arg(bin.join("pun"))
            .arg("--version")
            .env("PATH", &tools)
            .env("PUN_GITHUB_URL", github)
            .env("HTTPS_PROXY", proxy)
            .env_remove("PUN_REQUIRE_ATTESTATION"))
    };

    let streams: &[&str] = &["-d", "disable_functions=curl_init"];
    for (case, ini, scheme) in [
        ("curl", &[][..], "http://"),
        ("curl-bare", &[][..], ""),
        ("streams", streams, "http://"),
        ("streams-bare", streams, ""),
    ] {
        let proxy = format!("{scheme}u%20s:p%40ss@{address}");
        let out = shim(case, ini, "http://pun.invalid", proxy);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "downloaded pun --version\n",
            "{case}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.code(), Some(0), "{case}");
    }

    // A proxy that refuses the tunnel to an `https` release: PHP's streams can crash there, curl reports it.
    let curl = run(Command::new(&php).args(["-r", "exit((int) ! function_exists('curl_init'));"]));
    if curl.status.success() {
        let proxy = format!("http://user:wrong@{address}");
        let out = shim("refused", &[], "https://pun.invalid", proxy);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{stderr}");
        assert!(
            stderr.contains("pun: download failed: https://pun.invalid/"),
            "{stderr}"
        );
        assert!(!stderr.contains("wrong"), "{stderr}");
    }
}

/// A local release `v<version>` holding a `pun` script for `target` and its checksum, as cargo-dist writes it:
/// (server URL, archive path).
fn release(target: &str, version: &str) -> (String, String) {
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        vec![],
        flate2::Compression::fast(),
    ));
    let script = b"#!/bin/sh\necho downloaded pun \"$@\"\n";
    let mut header = tar::Header::new_gnu();
    header.set_size(script.len() as u64);
    header.set_mode(0o755);
    (tar.append_data(&mut header, format!("punphp-{target}/pun"), &script[..])).unwrap();
    let archive = tar.into_inner().unwrap().finish().unwrap();
    let digest = Sha256::digest(&archive)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        });
    let name = format!("punphp-{target}.tar.gz");
    let path = format!("/shipfastlabs/pun/releases/download/v{version}/{name}");
    let sum = format!("{digest} *{name}\n").into_bytes();
    let server = serve(vec![
        (path.clone(), archive),
        (format!("{path}.sha256"), sum),
    ]);
    (server, path)
}

/// A PATH with a signed-in `gh` that logs its `attestation verify` arguments to `log` and exits `verify`, then `tools`.
fn fake_gh(dir: &Path, log: &Path, tools: &Path, verify: u8) -> String {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.join(format!("gh-{verify}"));
    std::fs::create_dir_all(&bin).unwrap();
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = auth ] && exit 0\nprintf '%s\\n' \"$@\" > '{}'\nexit {verify}\n",
        log.display()
    );
    std::fs::write(bin.join("gh"), script).unwrap();
    std::fs::set_permissions(bin.join("gh"), PermissionsExt::from_mode(0o755)).unwrap();
    format!("{}:{}", bin.display(), tools.display())
}

fn which(tool: &str) -> Result<std::path::PathBuf, ()> {
    let out = Command::new("sh")
        .args(["-c", &format!("command -v {tool}")])
        .output()
        .map_err(drop)?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if out.status.success() && !path.is_empty() {
        Ok(path.into())
    } else {
        Err(())
    }
}

/// A project with the scripts every `run-script` test runs against `composer run-script` 2.11.2 (the pinned
/// Composer), and a `tool` in its bin dir.
fn scripts_project(name: &str) -> std::path::PathBuf {
    let dir = scratch("composer", name);
    std::fs::create_dir_all(dir.join("vendor/bin")).unwrap();
    std::fs::write(
        dir.join("composer.json"),
        r#"{"name":"a/b","version":"1.0.0","scripts":{"test":["echo \"dev=$COMPOSER_DEV_MODE\"","tool"],"fail":"@b","b":"exit 4","post-autoload-dump":"echo pad","lönger":"echo l"},"scripts-descriptions":{"test":"Run the tests"},"scripts-aliases":{"lönger":["lo"]}}"#,
    )
    .unwrap();
    let tool = dir.join("vendor/bin/tool");
    std::fs::write(&tool, "#!/bin/sh\necho tool \"$@\"\n").unwrap();
    std::fs::set_permissions(&tool, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    dir
}

/// `pun composer <args>` in `dir`: the exit code, stdout and stderr.
fn composer(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = run(Command::new(PUN)
        .arg("composer")
        .args(args)
        .current_dir(dir));
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn ok(out: &str, err: &str) -> (Option<i32>, String, String) {
    (Some(0), out.to_string(), err.to_string())
}

/// The `> command` lines, the arguments after `--`, `COMPOSER_DEV_MODE`, the bin dir on the PATH, the `--list` table,
/// a script's own command (which echoes nothing) and its alias, and a failed reference's lines and exit code, as
/// Composer prints them.
#[test]
fn run_script_matches_composer() {
    let dir = scripts_project("run-script");
    let pun = |args: &[&str]| composer(&dir, args);
    assert_eq!(
        pun(&["run", "--list"]),
        ok(
            "  test               Run the tests                                      \n  fail               Runs the fail script as defined in composer.json   \n  b                  Runs the b script as defined in composer.json      \n  post-autoload-dump                                                    \n  lönger             Runs the lönger script as defined in composer.json \n",
            "scripts:\n"
        )
    );
    assert_eq!(
        pun(&["run", "test", "--", "--x", "a b"]),
        ok(
            "dev=1 --x a b\ntool --x a b\n",
            "> echo \"dev=$COMPOSER_DEV_MODE\" '--x' 'a b'\n> tool '--x' 'a b'\n"
        )
    );
    assert_eq!(
        pun(&["run-script", "test", "--no-dev"]),
        ok(
            "dev=0\ntool\n",
            "> echo \"dev=$COMPOSER_DEV_MODE\"\n> tool\n"
        )
    );
    assert_eq!(pun(&["test"]), ok("dev=1\ntool\n", ""));
    assert_eq!(pun(&["lo"]), ok("l\n", ""));
    // A script's own command reads options up to the first it doesn't know and drops the words from there on.
    assert_eq!(pun(&["test", "--bogus"]), ok("dev=1\ntool\n", ""));
    assert_eq!(
        pun(&["test", "foo", "--bogus", "bar"]),
        ok("dev=1 foo\ntool foo\n", "")
    );
    assert_eq!(
        pun(&["test", "--no-dev", "foo", "-z"]),
        ok("dev=0 foo\ntool foo\n", "")
    );
    assert_eq!(
        pun(&["test", "--", "--bogus"]),
        ok("dev=1 --bogus\ntool --bogus\n", "")
    );
    assert_eq!(pun(&["lo", "--bogus=1", "x"]), ok("l\n", ""));
    assert_eq!(
        pun(&["run", "post-autoload-dump"]),
        ok("pad\n", "> echo pad\n")
    );
    assert_eq!(
        pun(&["run", "fail"]),
        (
            Some(4),
            String::new(),
            "> exit 4\nScript exit 4 handling the b event returned with error code 4\nScript @b was called via fail\n".into()
        )
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `--timeout` over `process-timeout`, and Composer's lines before Symfony's message (a run error: exit 2).
#[test]
fn run_script_stops_at_the_timeout() {
    let dir = scratch("composer", "timeout");
    std::fs::write(
        dir.join("composer.json"),
        r#"{"name":"a/b","scripts":{"slow":"sleep 3; echo done"}}"#,
    )
    .unwrap();
    let (code, out, err) = composer(&dir, &["run", "--timeout=1", "slow"]);
    assert_eq!((code, out.as_str()), (Some(2), ""), "{err}");
    assert!(
        err.starts_with("> sleep 3; echo done\nThe following exception is caused by a process timeout\nCheck https://getcomposer.org/doc/06-config.md#process-timeout for details\n"),
        "{err}"
    );
    assert!(
        err.contains("The process \"sleep 3; echo done\" exceeded the timeout of 1 seconds."),
        "{err}"
    );
    assert_eq!(
        composer(&dir, &["run", "--timeout=0", "slow"]),
        ok("done\n", "> sleep 3; echo done\n")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Composer's global `-d` and `-n`, before or after the command, from another directory; and in a terminal, without a
/// script name, the question which script to run.
#[test]
fn run_script_takes_global_options_and_asks() {
    let dir = scripts_project("globals");
    let elsewhere = scratch("composer", "elsewhere");
    let d = dir.to_str().unwrap();
    for args in [
        ["-d", d, "-n", "run", "lönger"],
        ["run", "lönger", "-n", "-d", d],
        ["-d", d, "-n", "lo", "--dev"],
        ["lo", "-n", "--working-dir", d, "--no-dev"],
    ] {
        let (code, out, err) = composer(&elsewhere, &args);
        assert_eq!((code, out.as_str()), (Some(0), "l\n"), "{args:?}: {err}");
    }
    let (out, code) =
        common::pty::pty(&dir, "composer run", "\\033[B\\033[B\\033[B\\033[B\\r", &[]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("Script to run"), "{out}");
    assert!(out.ends_with("\nl\n"), "{out:?}");
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&elsewhere).unwrap();
}

/// Composer 2.11.2 skips a script named after one of its commands or aliases (`info` is `show`'s) as a command of its
/// own, and a command wins over a script's alias (`status`); `run-script` still runs it, and `--list` shows the
/// command's description beside it.
#[test]
fn scripts_named_after_composer_commands() {
    let dir = scratch("composer", "command-scripts");
    std::fs::write(
        dir.join("composer.json"),
        r#"{"name":"a/b","version":"1.0.0","scripts":{"info":"echo INFO","st":"echo ST","foo":"echo FOO"},"scripts-aliases":{"foo":["status","bar"]}}"#,
    )
    .unwrap();
    assert_eq!(
        composer(&dir, &["run", "--list"]),
        ok(
            "  info Shows information about packages                \n  st   Runs the st script as defined in composer.json  \n  foo  Runs the foo script as defined in composer.json \n",
            "scripts:\n"
        )
    );
    assert_eq!(
        composer(&dir, &["run", "info"]),
        ok("INFO\n", "> echo INFO\n")
    );
    assert_eq!(composer(&dir, &["st"]), ok("ST\n", ""));
    assert_eq!(composer(&dir, &["bar"]), ok("FOO\n", ""));
    // `info` (`show`) and `status` are built: the commands run, not the scripts named after them.
    let (code, out, err) = composer(&dir, &["info"]);
    assert_eq!(code, Some(0), "info: {err}");
    assert!(!out.contains("INFO"), "info: {out}");
    let (code, out, err) = composer(&dir, &["status"]);
    assert_eq!((code, out.as_str()), (Some(0), ""), "status: {err}");
    assert!(err.contains("No local changes"), "status: {err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Composer's run errors (exit 1 there, 2 in Pun; the messages are the pinned composer.phar's); a script named after an
/// event is no command of its own, so Symfony has no command of that name; and no list at all, not even `scripts:`,
/// for a project without scripts.
#[test]
fn run_script_errors_like_composer() {
    let dir = scripts_project("errors");
    for (args, message) in [
        (
            &["run", "nope"][..],
            "Script \"nope\" is not defined in this package",
        ),
        (&["run"], "Missing required argument \"script\""),
        (&["run", "-n"], "Missing required argument \"script\""),
        (
            &["run", "--timeout=x", "test"],
            "Timeout value must be numeric and positive if defined, or 0 for forever",
        ),
        (
            &["post-autoload-dump"],
            "Command \"post-autoload-dump\" is not defined.",
        ),
    ] {
        let (code, out, err) = composer(&dir, args);
        assert_eq!((code, out.as_str()), (Some(2), ""), "{args:?}: {err}");
        assert!(err.contains(message), "{args:?}: {err}");
    }
    std::fs::write(dir.join("composer.json"), r#"{"name":"a/b"}"#).unwrap();
    assert_eq!(composer(&dir, &["run", "--list"]), ok("", ""));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `-V`/`--version` as Composer 2.11.2 takes them (expected output from the pinned composer.phar): its long version
/// on stdout and exit 0, wherever the option comes before `--`, after a command's name too (a known one, an unknown
/// one, or one Pun runs as its own command) and in a project whose composer.json is broken; nothing under `-q` or
/// `SHELL_VERBOSITY=-1`; after `--` it is the script's. A `-d` that names no directory is Composer's error first,
/// which Pun ends as a run error (exit 2).
#[test]
fn version_matches_composer() {
    let dir = scratch("composer", "version");
    std::fs::write(dir.join("composer.json"), "{nope").unwrap();
    let version = "Composer version 2.11.2 2026-11-10 10:09:37\n";
    for args in [
        &["--version"][..],
        &["-V"],
        &["-Vx"],
        &["--version=foo"],
        &["-v", "--version"],
        &["nope", "--version"],
        &["install", "--version"],
        &["--version", "--no-plugins"],
    ] {
        let (code, out, _) = composer(&dir, args);
        assert_eq!((code, out.as_str()), (Some(0), version), "{args:?}");
    }
    assert_eq!(composer(&dir, &["-q", "--version"]), ok("", ""));
    // `SHELL_VERBOSITY` as PHP's `(int)` reads it: only -1 is quiet.
    for (verbosity, out) in [
        ("-1", ""),
        ("-1abc", ""),
        (" -1", ""),
        ("-2", version),
        ("5", version),
    ] {
        let got = run(Command::new(PUN)
            .args(["composer", "--version"])
            .env("SHELL_VERBOSITY", verbosity)
            .current_dir(&dir));
        assert_eq!(
            (
                got.status.code(),
                String::from_utf8_lossy(&got.stdout).as_ref()
            ),
            (Some(0), out),
            "SHELL_VERBOSITY={verbosity}"
        );
    }
    let (_, out, _) = composer(&dir, &["run-script", "x", "--", "--version"]);
    assert!(!out.contains("Composer version"), "{out}");
    let missing = dir.join("missing");
    let missing = missing.to_str().unwrap();
    // A `-d` after `--` is the script's too.
    let (code, out, _) = composer(&dir, &["--version", "--", "-d", missing]);
    assert_eq!((code, out.as_str()), (Some(0), version));
    for args in [
        vec!["-d", missing, "--version"],
        vec![&*format!("--working-dir={missing}"), "-V"],
    ] {
        let (code, out, err) = composer(&dir, &args);
        assert_eq!((code, out.as_str()), (Some(2), ""), "{args:?}");
        assert!(
            err.contains(&format!(
                "Invalid working directory specified, {missing} does not exist."
            )),
            "{err}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The environment turns on the options of the commands that have them, as `BaseCommand::initialize` does, each as
/// Composer 2.11.2 does it: `COMPOSER_NO_DEV` turns a script's dev mode off unless `--dev` (and `0` is off), makes
/// `dump-autoload --dev` its error, and `COMPOSER_IGNORE_PLATFORM_REQS` warns once in `reinstall`.
#[test]
fn the_environment_turns_options_on() {
    let dir = scratch("composer", "env-options");
    std::fs::write(
        dir.join("composer.json"),
        r#"{"name": "acme/app", "scripts": {"mode": "echo dev mode: $COMPOSER_DEV_MODE"}}"#,
    )
    .unwrap();
    let run = |env: &[(&str, &str)], args: &[&str]| -> (Option<i32>, String, String) {
        let mut command = Command::new(PUN);
        common::clean_env(&mut command, &["PATH"])
            .arg("composer")
            .args(args)
            .current_dir(&dir)
            .env("HOME", &dir)
            .env("COMPOSER_HOME", dir.join(".composer"))
            .env("PUN_AGENT", "0")
            .envs(env.iter().copied());
        let out = command.output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    for (env, args, mode) in [
        (&[][..], &["run-script", "mode"][..], "1"),
        (&[("COMPOSER_NO_DEV", "1")], &["run-script", "mode"], "0"),
        (&[("COMPOSER_NO_DEV", "0")], &["run-script", "mode"], "1"),
        (
            &[("COMPOSER_NO_DEV", "1")],
            &["run-script", "mode", "--dev"],
            "1",
        ),
    ] {
        let (code, out, err) = run(env, args);
        assert_eq!(code, Some(0), "{env:?} {args:?}: {err}");
        assert!(
            out.contains(&format!("dev mode: {mode}\n")),
            "{env:?} {args:?}: {out}"
        );
    }
    let (code, _, err) = run(&[("COMPOSER_NO_DEV", "1")], &["dump-autoload", "--dev"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains("You can not use both --no-dev and --dev as they conflict with each other."),
        "{err}"
    );
    // dump-autoload writes no platform check for the requirements the environment ignores, as Composer does.
    std::fs::write(
        dir.join("composer.json"),
        r#"{"name": "acme/app", "require": {"php": ">=99"}}"#,
    )
    .unwrap();
    let check = dir.join("vendor/composer/platform_check.php");
    for (env, written) in [
        (&[][..], true),
        (&[("COMPOSER_IGNORE_PLATFORM_REQS", "1")], false),
        (&[("COMPOSER_IGNORE_PLATFORM_REQ", "php")], false),
    ] {
        let _ = std::fs::remove_dir_all(dir.join("vendor"));
        let (code, _, err) = run(env, &["dump-autoload"]);
        assert_eq!(code, Some(0), "{env:?}: {err}");
        assert_eq!(check.exists(), written, "{env:?}");
    }
    let (code, _, err) = run(
        &[("COMPOSER_IGNORE_PLATFORM_REQS", "1")],
        &["reinstall", "x/y"],
    );
    assert_eq!(code, Some(1), "{err}");
    let warning = "COMPOSER_IGNORE_PLATFORM_REQS is set. You may experience unexpected errors.";
    assert_eq!(err.matches(warning).count(), 1, "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Words a command's definition refuses get Symfony's message, as Composer 2.11.2 prints it (each checked with it),
/// as a run error: an option it doesn't have (long, short, in a cluster, with a value), an argument too many (the
/// command named as typed), a missing one, an option without its value, a flag with one. `audit` judges its format
/// itself. Another command keeps clap's error, and `--help` its help.
#[test]
fn refused_words_get_symfony_messages() {
    let dir = scratch("composer", "refused-words");
    std::fs::write(
        dir.join("composer.json"),
        r#"{"name": "acme/app", "repositories": [{"packagist.org": false}]}"#,
    )
    .unwrap();
    // An installed package, so that `audit` gets as far as its format.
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
    for (args, message) in [
        (
            &["show", "a", "b", "c"][..],
            r#"Too many arguments to "show" command, expected arguments "package" "version"."#,
        ),
        (
            &["info", "a", "b", "c"],
            r#"Too many arguments to "info" command, expected arguments "package" "version"."#,
        ),
        (
            &["-d", ".", "show", "a", "b", "c"],
            r#"Too many arguments to "show" command, expected arguments "package" "version"."#,
        ),
        (
            &["licenses", "x"],
            r#"No arguments expected for "licenses" command, got "x"."#,
        ),
        (
            &["check-platform-reqs", "a"],
            r#"No arguments expected for "check-platform-reqs" command, got "a"."#,
        ),
        (
            &["depends"],
            r#"Not enough arguments (missing: "package")."#,
        ),
        (
            &["prohibits", "x"],
            r#"Not enough arguments (missing: "version")."#,
        ),
        (
            &["show", "--format"],
            r#"The "--format" option requires a value."#,
        ),
        (
            &["show", "-f"],
            r#"The "--format" option requires a value."#,
        ),
        (
            &["show", "-nf"],
            r#"The "--format" option requires a value."#,
        ),
        (
            &["show", "--name-only=1"],
            r#"The "--name-only" option does not accept a value."#,
        ),
        (
            &["depends", "--tree=x", "acme/lib"],
            r#"The "--tree" option does not accept a value."#,
        ),
        (&["show", "-Z"], r#"The "-Z" option does not exist."#),
        (&["show", "-nZ"], r#"The "-Z" option does not exist."#),
        (
            &["show", "--nope=1"],
            r#"The "--nope" option does not exist."#,
        ),
        (&["fund", "--dev"], r#"The "--dev" option does not exist."#),
        (
            &["audit", "-f", "xml"],
            "--format must be one of table, plain, json, summary.",
        ),
    ] {
        let words: Vec<&str> = std::iter::once("composer")
            .chain(args.iter().copied())
            .collect();
        let (code, err) = run(&words);
        assert_eq!(code, Some(2), "{args:?}: {err}");
        assert!(err.contains(message), "{args:?}: {err}");
    }
    let (code, err) = run(&["format", "--nope"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("unexpected argument '--nope' found"), "{err}");
    assert_eq!(run(&["composer", "show", "--help"]).0, Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `config.lock` false and a lock there, every command that loads the project says once that the lock is
/// ignored (`Factory::createComposer`), whether it reads the lock or not, naming it as Composer 2.11.2 does:
/// `./composer.lock`, or after `COMPOSER` (`other.json` gives `other.lock`). Nothing without the file, nor with the
/// lock on.
#[test]
fn an_ignored_lock_is_named_once_as_composer_names_it() {
    let dir = scratch("composer", "lock-ignored");
    let off = r#"{"name": "acme/app", "config": {"lock": false}}"#;
    std::fs::write(dir.join("composer.json"), off).unwrap();
    std::fs::write(dir.join("other.json"), off).unwrap();
    let stderr = |composer: Option<&str>, args: &[&str]| -> String {
        let mut command = Command::new(PUN);
        common::clean_env(&mut command, &["PATH"])
            .arg("composer")
            .args(args)
            .current_dir(&dir)
            .env("HOME", &dir)
            .env("COMPOSER_HOME", dir.join(".composer"))
            .env("PUN_AGENT", "0");
        if let Some(file) = composer {
            command.env("COMPOSER", file);
        }
        String::from_utf8_lossy(&command.output().unwrap().stderr).into_owned()
    };
    let said = |err: &str, lock: &str| {
        let line =
            format!("{lock} is present but ignored as the \"lock\" config option is disabled");
        err.lines()
            .filter(|l| l.trim_start_matches([' ', '!']) == line)
            .count()
    };
    let commands: [&[&str]; 5] = [
        &["check-platform-reqs"],
        &["check-platform-reqs", "--lock"],
        &["show"],
        &["licenses"],
        &["help"],
    ];
    for args in commands {
        assert_eq!(said(&stderr(None, args), "./composer.lock"), 0, "{args:?}");
    }
    let lock = r#"{"content-hash": "x", "packages": [], "packages-dev": []}"#;
    std::fs::write(dir.join("composer.lock"), lock).unwrap();
    std::fs::write(dir.join("other.lock"), lock).unwrap();
    for args in commands {
        let err = stderr(None, args);
        assert_eq!(said(&err, "./composer.lock"), 1, "{args:?}: {err}");
    }
    let err = stderr(Some("other.json"), &["check-platform-reqs"]);
    assert_eq!(said(&err, "other.lock"), 1, "{err}");
    std::fs::write(dir.join("composer.json"), r#"{"name": "acme/app"}"#).unwrap();
    assert_eq!(said(&stderr(None, &["show"]), "./composer.lock"), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}
