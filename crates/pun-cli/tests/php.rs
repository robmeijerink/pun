mod common;

use common::{clean_env, scratch, write_files};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

const PUN: &str = env!("CARGO_BIN_EXE_pun");

fn command(program: &str, dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    clean_env(command.args(args), &["PATH"])
        .current_dir(dir)
        .env("PUN_AGENT", "0")
        .env("PUN_CACHE_DIR", dir.join("cache"));
    command
}

/// The output, errors and exit code of a run that gets `stdin`.
fn output(mut command: Command, stdin: &str) -> (String, String, Option<i32>) {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A run that reads no input may have closed it.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = child.wait_with_output().unwrap();
    let s = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (s(out.stdout), s(out.stderr), out.status.code())
}

fn pun(dir: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    output(command(PUN, dir, args), "")
}

/// Writes `file` with one fixed modification time, as an archive's files have.
fn dated(dir: &Path, file: &str, code: &str) {
    write_files(dir, &[(file, code)]);
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let file = std::fs::File::options().append(true).open(dir.join(file));
    file.unwrap().set_modified(time).unwrap();
}

/// The cached copies of `file` below the cache folder.
fn cached(dir: &Path, file: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut dirs = vec![dir.join("cache/opcache")];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                dirs.push(e.path());
            } else if e.path().ends_with(format!("{file}.bin")) {
                found.push(e.path());
            }
        }
    }
    found
}

#[test]
fn runs_a_file_as_php_does() {
    let dir = scratch("php", "file");
    let code = "<?php\nfwrite(STDERR, 'err');\necho json_encode([$argv, PHP_SAPI, stream_get_contents(STDIN), ini_get('memory_limit')]);\nexit(7);\n";
    let artisan = format!("#!/usr/bin/env php\n{code}");
    write_files(&dir, &[("index.php", code), ("artisan", &artisan)]);
    for args in [
        &["index.php"][..],
        &["index.php", "check", "--help", "-V", "", "--", "a b"],
        &["artisan", "migrate", "--force"],
        &["-d", "memory_limit=77M", "artisan", "-d", "x"],
        &["-dmemory_limit=78M", "-f", "index.php", "a"],
        &["-r", "echo PHP_VERSION; exit(3);"],
        &["missing.php"],
    ] {
        let php = output(command("php", &dir, args), "input");
        assert_eq!(output(command(PUN, &dir, args), "input"), php, "{args:?}");
    }
}

#[test]
fn runs_only_php_files_and_keeps_its_own_commands() {
    let dir = scratch("php", "names");
    let code = "#!/usr/bin/env php\n<?php echo 'the file';";
    write_files(
        &dir,
        &[
            ("check", code),
            ("i", code),
            ("deploy", "#!/bin/sh\necho no\n"),
            ("README.md", "# <?php"),
        ],
    );
    for name in ["check", "i"] {
        let (out, _, code) = pun(&dir, &[name, "--help"]);
        assert!(out.contains("Usage: pun "), "{name}: {out}");
        assert_eq!(code, Some(0));
        let path = format!("./{name}");
        assert_eq!(pun(&dir, &[&path]).0, "the file");
    }
    for name in ["deploy", "README.md", "missing"] {
        let (out, err, code) = pun(&dir, &[name]);
        assert_eq!((out.as_str(), code), ("", Some(2)), "{name}");
        assert!(err.contains("unrecognized subcommand"), "{name}: {err}");
    }
}

/// The JIT is on for a run with `--jit` only, and the script gets the words after it as `php` gives them.
#[test]
fn compiles_to_machine_code_with_jit() {
    let dir = scratch("php", "jit");
    write_files(
        &dir,
        &[(
            "calc.php",
            "<?php echo json_encode([opcache_get_status(false)['jit']['on'] ?? false, $argv]);",
        )],
    );
    let (out, err, _) = pun(&dir, &["--jit", "calc.php", "--jit", "x"]);
    assert_eq!(out, r#"[true,["calc.php","--jit","x"]]"#, "{err}");
    assert_eq!(pun(&dir, &["calc.php"]).0, r#"[false,["calc.php"]]"#);
    let (_, err, code) = pun(&dir, &["--jit"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("--jit needs a PHP file to run"), "{err}");
}

#[test]
fn names_the_php_it_can_not_find() {
    let dir = scratch("php", "missing");
    write_files(&dir, &[("index.php", "<?php echo 1;")]);
    let mut run = command(PUN, &dir, &["index.php"]);
    run.env("PHP_BINARY", "/nowhere/php");
    let (out, err, code) = output(run, "");
    assert_eq!((out.as_str(), code), ("", Some(2)));
    assert!(
        err.contains("can't find PHP (/nowhere/php): install it, or set PHP_BINARY to its path"),
        "{err}"
    );
}

#[test]
fn caches_compiled_code_and_runs_an_edit() {
    let dir = scratch("php", "cache");
    write_files(&dir, &[("index.php", "<?php require 'lib.php';")]);
    dated(&dir, "lib.php", "<?php echo 'one';");
    assert_eq!(pun(&dir, &["index.php"]).0, "one");
    assert_eq!(cached(&dir, "lib.php").len(), 1);
    write_files(&dir, &[("lib.php", "<?php echo 'two';")]);
    assert_eq!(pun(&dir, &["index.php"]).0, "two");
}

/// opcache takes a file with an unchanged modification time for unchanged.
#[test]
fn runs_new_code_after_an_install_or_a_new_phar() {
    let dir = scratch("php", "stale");
    let installed = "vendor/composer/installed.json";
    write_files(
        &dir,
        &[
            (installed, r#"{"packages": [1]}"#),
            ("artisan", "<?php require 'vendor/lib.php';"),
        ],
    );
    dated(&dir, "vendor/lib.php", "<?php echo 'one';");
    assert_eq!(pun(&dir, &["artisan"]).0, "one");
    dated(&dir, "vendor/lib.php", "<?php echo 'two';");
    assert_eq!(pun(&dir, &["artisan"]).0, "one", "the cached code runs");
    write_files(&dir, &[(installed, r#"{"packages": [2]}"#)]);
    assert_eq!(pun(&dir, &["artisan"]).0, "two");
    assert_eq!(cached(&dir, "lib.php").len(), 1, "the old folder is gone");

    let phar =
        |version: &str| format!("<?php require 'lib.php'; echo '{version}'; __HALT_COMPILER();");
    write_files(&dir, &[("tool/tool.phar", &phar("1"))]);
    dated(&dir, "tool/lib.php", "<?php echo 'one';");
    let run = || {
        let mut run = command(PUN, &dir, &["tool.phar"]);
        run.current_dir(dir.join("tool"));
        output(run, "").0
    };
    assert_eq!(run(), "one1");
    write_files(&dir, &[("tool/tool.phar", &phar("20"))]);
    dated(&dir, "tool/lib.php", "<?php echo 'two';");
    assert_eq!(run(), "two20");
}

#[test]
fn child_processes_share_the_cache() {
    let dir = scratch("php", "child");
    write_files(
        &dir,
        &[(
            "artisan",
            "<?php\n$get = 'echo ini_get(\"opcache.file_cache\"), \"|\", ini_get(\"opcache.file_cache_only\");';\neval($get);\necho \"\\n\";\npassthru(escapeshellarg(PHP_BINARY).' -r '.escapeshellarg($get));\n",
        )],
    );
    let (out, err, _) = pun(&dir, &["artisan", "test"]);
    let (own, child) = out.split_once('\n').unwrap_or_else(|| panic!("{out}{err}"));
    let files = own.strip_suffix("|1").unwrap();
    assert!(
        Path::new(files).starts_with(dir.join("cache/opcache")),
        "{own}"
    );
    assert_eq!(child, format!("{files}|0"));
    // The web server `artisan serve` starts keeps PHP's own settings.
    let (out, _, _) = pun(&dir, &["artisan", "serve"]);
    assert_eq!(out, format!("{files}|1\n|0"));
}

/// PHP stops with a fatal error when the cache folder is missing or can't be written to.
#[test]
fn runs_without_a_cache_folder() {
    let dir = scratch("php", "no-cache");
    write_files(
        &dir,
        &[
            ("file", ""),
            ("index.php", "<?php echo 'ran';"),
            (
                "clean.php",
                "<?php\nexec('rm -rf '.escapeshellarg(getenv('PUN_CACHE_DIR')));\nrequire 'index.php';\npassthru(escapeshellarg(PHP_BINARY).' index.php');\n",
            ),
        ],
    );
    let mut run = command(PUN, &dir, &["index.php"]);
    run.env("PUN_CACHE_DIR", dir.join("file"));
    assert_eq!(output(run, "").0, "ran");
    let (out, err, code) = pun(&dir, &["clean.php"]);
    assert_eq!((out.as_str(), code), ("ranran", Some(0)), "{err}");
}

/// Starts a server at `address`, waits for it, and gives what `check` makes of it. The server is stopped as a user
/// stops it.
fn while_serving<T>(mut server: Command, address: &str, check: impl FnOnce() -> T) -> T {
    let mut server = server
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // `pun serve` tries the port first, so a connection alone doesn't mean the server is up.
    for _ in 0..200 {
        if request(address, "/").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let result = check();
    let stopped = Command::new("kill").arg(server.id().to_string()).status();
    assert!(stopped.unwrap().success());
    server.wait().unwrap();
    // Nothing is left running; PHP's workers stop a moment after the server.
    let stopped = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        std::net::TcpStream::connect(address).is_err()
    });
    assert!(stopped);
    result
}

fn free_port() -> u16 {
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    socket.local_addr().unwrap().port()
}

fn request(address: &str, path: &str) -> Option<String> {
    let mut stream = std::net::TcpStream::connect(address).ok()?;
    // In one write: PHP's server gives no answer to a request that comes in pieces.
    let request = format!("GET {path} HTTP/1.0\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    Some(answer.split_once("\r\n\r\n")?.1.to_owned())
}

fn get(address: &str, path: &str) -> String {
    request(address, path).unwrap_or_else(|| panic!("no answer for {path}"))
}

#[test]
fn serves_a_folder_with_dash_s() {
    let dir = scratch("php", "dash-s");
    write_files(&dir, &[("public/index.php", "<?php echo PHP_SAPI;")]);
    let address = format!("127.0.0.1:{}", free_port());
    let server = command(PUN, &dir, &["-S", &address, "-t", "public"]);
    let body = while_serving(server, &address, || get(&address, "/"));
    assert_eq!(body, "cli-server");
}

/// A project FrankenPHP's PHP can't run gets PHP's own server, with the requests routed as FrankenPHP does.
#[test]
fn serve_falls_back_to_php() {
    let dir = scratch("php", "fallback");
    write_files(
        &dir,
        &[
            (
                "composer.json",
                r#"{"name": "acme/app", "require": {"php": ">=8.3 <8.6"}}"#,
            ),
            (
                "public/index.php",
                "<?php echo basename(getcwd()), ' ', $_SERVER['SCRIPT_NAME'], ' ', $_SERVER['REQUEST_URI'], ' ', getenv('PHP_CLI_SERVER_WORKERS') > 1 ? 'workers' : 'one';",
            ),
            ("public/robots.txt", "a file"),
            ("public/admin/index.php", "<?php echo 'admin';"),
        ],
    );
    let port = free_port().to_string();
    let address = format!("127.0.0.1:{port}");
    let mut server = command(PUN, &dir, &["serve", "--port", &port]);
    server.env("PUN_CACHE_DIR", dir.join("cache"));
    while_serving(server, &address, || {
        for (path, body) in [
            ("/", "public /index.php / workers"),
            ("/users/1?a=b", "public /index.php /users/1?a=b workers"),
            ("/app.js?v=1", "public /index.php /app.js?v=1 workers"),
            ("/robots.txt", "a file"),
            ("/admin/", "admin"),
        ] {
            assert_eq!(get(&address, path), body, "{path}");
        }
    });
    // The port is taken, and the reason names the package.
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let taken = taken.local_addr().unwrap().port().to_string();
    let (_, err, code) = pun(&dir, &["serve", "-p", &taken]);
    assert_eq!(code, Some(2));
    assert!(
        err.contains(&format!("can't listen on 127.0.0.1:{taken}")),
        "{err}"
    );
}

/// A `frankenphp` on the PATH that prints what it gets.
fn frankenphp(dir: &Path, php: &str) -> String {
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = php-cli ]; then echo '[\"{php}\", [\"Core\", \"imagick\"]]'; exit; fi\necho \"$@\"; pwd; cat \"$5\"\n"
    );
    write_files(dir, &[("bin/frankenphp", &script)]);
    let file = std::fs::File::open(dir.join("bin/frankenphp")).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    file.set_permissions(mode).unwrap();
    format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap()
    )
}

#[test]
fn serve_uses_the_frankenphp_on_the_path() {
    let dir = scratch("php", "frankenphp");
    write_files(
        &dir,
        &[
            (
                "composer.json",
                r#"{"name": "acme/app", "require": {"php": "~8.4.0", "ext-imagick": "*"}}"#,
            ),
            ("web/index.php", ""),
        ],
    );
    let port = free_port().to_string();
    let mut run = command(PUN, &dir, &["serve", "--port", &port, "--host", "0.0.0.0"]);
    run.env("PATH", frankenphp(&dir, "8.4.9"));
    let (out, err, code) = output(run, "");
    assert_eq!(code, Some(0), "{err}");
    let config = dir.join(format!("cache/serve/{port}.caddyfile"));
    let started = format!(
        "run --adapter caddyfile --config {}\n{}\n",
        config.display(),
        dir.join("web").display()
    );
    let config = out
        .strip_prefix(&started)
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        config.contains(&format!("http://:{port} {{\n\tbind 0.0.0.0\n")),
        "{config}"
    );
    assert_eq!(
        err,
        format!(
            "Serving ./web at http://0.0.0.0:{port}\nFrankenPHP, PHP 8.4.9. Press Ctrl+C to stop.\n"
        )
    );
}

/// The Caddyfile that `pun serve --worker` gives FrankenPHP for a project with `lock`'s packages, or its error.
fn worker(name: &str, lock: &str, files: &[(&str, &str)]) -> (PathBuf, Result<String, String>) {
    let dir = scratch("php", name);
    let lock = format!(r#"{{"packages": [{lock}]}}"#);
    write_files(
        &dir,
        &[
            ("composer.json", r#"{"name": "acme/app"}"#),
            ("composer.lock", &lock),
            ("public/index.php", ""),
            ("src/a.php", ""),
            ("var/cache/b.php", ""),
        ],
    );
    write_files(&dir, files);
    let port = free_port().to_string();
    let mut run = command(PUN, &dir, &["serve", "--worker", "--port", &port]);
    run.env("PATH", frankenphp(&dir, "8.4.9"));
    let (out, err, code) = output(run, "");
    let result = if code == Some(0) { Ok(out) } else { Err(err) };
    (dir, result)
}

/// A Laravel app runs through Octane's worker, the project's own file when it has one. A Symfony app is its own worker.
/// FrankenPHP 1.14.2 served both kinds of app with such a configuration. It restarts them on a change in the project's
/// folders, but not in those the app writes to.
#[test]
fn serve_keeps_an_app_in_memory() {
    let octane = r#"{"name": "laravel/octane", "version": "v2.28.0"}"#;
    let (dir, out) = worker("octane", octane, &[]);
    let config = out.unwrap();
    let path = |file: &str| dir.join(file).display().to_string();
    let script = path("cache/serve/octane.php");
    for line in [
        format!("file \"{script}\""),
        "match *".into(),
        format!("env APP_BASE_PATH \"{}\"", dir.display()),
        format!("env APP_PUBLIC_PATH \"{}\"", path("public")),
        format!("watch \"{}\"", path("src/**/*.{php,json,twig,yaml,yml}")),
        format!("watch \"{}\"", path(".env*")),
    ] {
        assert!(
            config.lines().any(|l| l.trim() == line),
            "no {line}: {config}"
        );
    }
    assert!(!config.contains(&path("var/")), "{config}");
    assert!(
        std::fs::read_to_string(script)
            .unwrap()
            .contains("octane/bin/frankenphp-worker.php")
    );

    let own = ("public/frankenphp-worker.php", "<?php");
    let (dir, out) = worker("octane-own", octane, &[own]);
    let config = out.unwrap();
    let file = format!("file \"{}\"", dir.join(own.0).display());
    assert!(config.contains(&file), "{config}");

    let runtime = r#"{"name": "symfony/runtime", "version": "v7.4.0"}"#;
    let (dir, out) = worker("runtime", runtime, &[]);
    let config = out.unwrap();
    let file = format!("file \"{}\"", dir.join("public/index.php").display());
    assert!(config.contains(&file), "{config}");
}

#[test]
fn serve_says_why_an_app_cant_stay_in_memory() {
    for (name, lock, reason) in [
        (
            "no-octane",
            r#"{"name": "laravel/framework", "version": "v13.0.0"}"#,
            "--worker needs Laravel Octane: run `pun require laravel/octane` first",
        ),
        (
            "old-runtime",
            r#"{"name": "symfony/runtime", "version": "v7.3.4"}"#,
            "symfony/runtime 7.4 or later",
        ),
        (
            "no-frankenphp",
            r#"{"name": "laravel/octane", "version": "v2.28.0", "require": {"ext-imap": "*"}}"#,
            "--worker needs FrankenPHP: laravel/octane needs the imap extension, which FrankenPHP lacks",
        ),
    ] {
        let err = worker(name, lock, &[]).1.unwrap_err();
        assert!(err.contains(reason), "{name}: {err}");
    }
}

#[test]
fn serve_needs_a_folder() {
    let dir = scratch("php", "no-folder");
    write_files(&dir, &[("index.html", "")]);
    let (_, err, code) = pun(&dir, &["serve"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("name the folder to serve"), "{err}");
    let (_, err, _) = pun(&dir, &["serve", "index.html"]);
    assert!(err.contains("index.html is not a folder"), "{err}");
}
