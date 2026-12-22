mod common;

use common::{clean_env, write_files};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

fn run(program: &Path, dir: &Path, home: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    let cache = home.join("cache");
    run_with(program, dir, home, &[("PUN_CACHE_DIR", &cache)], args)
}

fn run_with(
    program: &Path,
    dir: &Path,
    home: &Path,
    env: &[(&str, &Path)],
    args: &[&str],
) -> (String, String, Option<i32>) {
    let out = clean_env(Command::new(program).args(args), &["PATH"])
        .current_dir(dir)
        .env("PUN_AGENT", "0")
        .env("COMPOSER_HOME", home.join("composer"))
        .env_remove("PUN_CACHE_DIR")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let s = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (s(out.stdout), s(out.stderr), out.status.code())
}

/// An install as a run leaves it in `cache`, written by hand: a fresh composer.lock and Composer 2's
/// vendor/composer/installed.json with `name` at 1.0.0 and its `bin` entries (no files in vendor/bin).
fn installed(cache: &Path, name: &str, dir_name: &str, bins: &[&str]) -> PathBuf {
    let dir = cache.join("x").join(name).join(dir_name);
    let json = serde_json::json!({
        "packages": [{"name": name, "version": "1.0.0", "version_normalized": "1.0.0.0", "bin": bins}],
        "dev": false,
        "dev-package-names": [],
    });
    write_files(
        &dir,
        &[
            ("composer.lock", "{}"),
            ("vendor/composer/installed.json", &json.to_string()),
        ],
    );
    dir
}

#[test]
fn runs_a_packages_command() {
    let home = common::scratch("x", "home");
    let tool = home.join("tool");
    let config = format!(
        r#"{{"repositories": [{{"type": "path", "url": "{}"}}, {{"packagist.org": false}}]}}"#,
        tool.display()
    );
    write_files(
        &home,
        &[
            ("composer/config.json", config.as_str()),
            (
                "tool/composer.json",
                r#"{"name": "acme/tool", "version": "1.0.0", "bin": ["bin/tool", "bin/other"]}"#,
            ),
            (
                "tool/bin/tool",
                "#!/usr/bin/env php\n<?php\necho 'tool ', implode(' ', array_slice($argv, 1)), ' in ', basename(getcwd()), \"\\n\";\nexit(3);\n",
            ),
            (
                "tool/bin/other",
                "#!/usr/bin/env php\n<?php\necho 'other ', implode(' ', array_slice($argv, 1)), \"\\n\";\n",
            ),
            ("work/.keep", ""),
        ],
    );
    let work = home.join("work");

    let pun = Path::new(env!("CARGO_BIN_EXE_pun"));
    let (out, err, code) = run(pun, &work, &home, &["x", "acme/tool", "one", "--two"]);
    assert_eq!(
        (out.as_str(), code),
        ("tool one --two in work\n", Some(3)),
        "{err}"
    );
    assert!(err.contains("Installing acme/tool into "), "{err}");
    assert!(
        home.join("cache/x/acme/tool/latest/composer.lock")
            .is_file()
    );

    let punx = home.join("punx");
    std::os::unix::fs::symlink(pun, &punx).unwrap();
    let (out, err, code) = run(&punx, &work, &home, &["acme/tool:*", "other", "x"]);
    assert_eq!((out.as_str(), code), ("other x\n", Some(0)), "{err}");
    assert!(!err.contains("Installing"), "{err}");

    let (out, err, code) = run(&punx, &work, &home, &["acme/missing"]);
    assert_eq!((out.as_str(), code), ("", Some(2)), "{err}");
    assert!(!home.join("cache/x/acme/missing").exists());

    let (_, err, code) = run(&punx, &work, &home, &["acme/tool:^1.0 || >=9", "other"]);
    assert_eq!(code, Some(0), "{err}");
    let (out, err, code) = run(&punx, &work, &home, &["list"]);
    assert_eq!(
        (out.as_str(), code),
        (
            "acme/tool              1.0.0\nacme/tool:^1.0 || >=9  1.0.0\n",
            Some(0)
        ),
        "{err}"
    );
    let (out, err, code) = run(pun, &work, &home, &["x", "clean", "acme/tool:*"]);
    assert_eq!(
        (out.as_str(), code),
        ("Removed 1 install.\n", Some(0)),
        "{err}"
    );
    let (out, _, _) = run(&punx, &work, &home, &["list"]);
    assert_eq!(out, "acme/tool:^1.0 || >=9  1.0.0\n");
    let (out, err, code) = run(&punx, &work, &home, &["clean", "--all"]);
    assert_eq!(
        (out.as_str(), code),
        ("Removed 1 install.\n", Some(0)),
        "{err}"
    );
    assert!(!home.join("cache/x/acme").exists());
    let (out, _, _) = run(&punx, &work, &home, &["list"]);
    assert_eq!(out, "No packages are installed.\n");
    let (out, err, code) = run(&punx, &work, &home, &["clean", "not-a-package"]);
    assert_eq!((out.as_str(), code), ("", Some(2)), "{err}");

    // `..` as a name part is refused; as a constraint it gets a directory of its own, so the failed install it
    // removes is not the package's directory (here holding a sentinel).
    for spec in ["acme/..", "acme/tool/.."] {
        let (out, err, code) = run(&punx, &work, &home, &[spec]);
        assert_eq!((out.as_str(), code), ("", Some(2)), "{err}");
        assert!(err.contains("is not a package name"), "{err}");
    }
    write_files(&home, &[("cache/x/acme/missing/sentinel", "kept")]);
    let (_, err, code) = run(&punx, &work, &home, &["acme/missing:.."]);
    assert_eq!(code, Some(2), "{err}");
    assert_eq!(
        std::fs::read_to_string(home.join("cache/x/acme/missing/sentinel")).unwrap(),
        "kept"
    );
    assert!(!home.join("cache/x/acme/missing/composer.json").exists());
}

#[test]
fn refreshes_a_day_old_install() {
    let home = common::scratch("x", "refresh");
    let nobin = home.join("nobin");
    let config = format!(
        r#"{{"repositories": [{{"type": "path", "url": "{}"}}, {{"packagist.org": false}}]}}"#,
        nobin.display()
    );
    write_files(
        &home,
        &[
            ("composer/config.json", config.as_str()),
            (
                "nobin/composer.json",
                r#"{"name": "acme/nobin", "version": "1.0.0"}"#,
            ),
            ("work/.keep", ""),
        ],
    );
    let work = home.join("work");
    let punx = home.join("punx");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_pun"), &punx).unwrap();

    let dir = home.join("cache/x/acme/nobin/latest");
    let lock = dir.join("composer.lock");
    let age = || {
        let modified = std::fs::metadata(&lock).unwrap().modified().unwrap();
        SystemTime::now().duration_since(modified).unwrap()
    };
    let (out, err, code) = run(&punx, &work, &home, &["acme/nobin"]);
    assert_eq!((out.as_str(), code), ("", Some(2)), "{err}");
    assert!(
        err.contains(&format!("Installing acme/nobin into {}", dir.display())),
        "{err}"
    );
    assert!(
        err.contains("acme/nobin has no commands to run: its composer.json lists no bin"),
        "{err}"
    );
    // A day-old install looks for a newer release; when that fails, the run keeps the install, and the next
    // run looks again.
    let day = Duration::from_hours(24);
    let stale = SystemTime::now() - 3 * day;
    let set_age = |t: SystemTime| {
        let file = std::fs::File::options().append(true).open(&lock).unwrap();
        file.set_modified(t).unwrap();
    };
    set_age(stale);
    let (_, err, code) = run(&punx, &work, &home, &["acme/nobin"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(!err.contains("Installing acme/nobin"), "{err}");
    assert!(age() < day, "the refreshed install's lock is fresh");
    set_age(stale);
    std::fs::rename(&nobin, home.join("nobin.gone")).unwrap();
    let (_, err, code) = run(&punx, &work, &home, &["acme/nobin"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains(" ! couldn't look for a newer acme/nobin, so this run uses the one installed"),
        "{err}"
    );
    assert!(err.contains("acme/nobin has no commands to run"), "{err}");
    assert!(age() > 2 * day && dir.join("vendor/composer/installed.json").is_file());

    // A refresh the solver refuses, here because the installed release is now on a malware list, doesn't fall back
    // on the install: that release is the one refused.
    let listed = r#"{"repositories": [{"type": "package", "package": [{"name": "acme/nobin", "version": "1.0.0"}],
        "filter": {"malware": [{"package": "acme/nobin", "constraint": "*"}]}}, {"packagist.org": false}]}"#;
    write_files(&home, &[("composer/config.json", listed)]);
    let (_, err, code) = run(&punx, &work, &home, &["acme/nobin"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains("acme/nobin can't be refreshed (exit 2), so the one installed isn't run"),
        "{err}"
    );
    assert!(!err.contains("has no commands to run"), "{err}");

    // A broken install that the run can't repair is removed, so the next run starts over.
    write_files(
        &home,
        &[("cache/x/acme/garbage/latest/composer.lock", "nope")],
    );
    let (_, err, code) = run(&punx, &work, &home, &["acme/garbage"]);
    assert_eq!(code, Some(2), "{err}");
    let lock = home.join("cache/x/acme/garbage/latest/composer.lock");
    assert!(
        err.contains(&format!("invalid {}", lock.display())),
        "{err}"
    );
    assert!(!home.join("cache/x/acme/garbage").exists());
}

/// `punx` linked to the test's pun in `home`, and an empty work directory to run it in.
fn punx(home: &Path) -> (PathBuf, PathBuf) {
    let work = home.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let punx = home.join("punx");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_pun"), &punx).unwrap();
    (punx, work)
}

/// The stderr of a `punx ARGS` that must fail with exit 2 and print nothing.
fn fails(home: &Path, args: &[&str]) -> String {
    let (out, err, code) = run(&home.join("punx"), &home.join("work"), home, args);
    assert_eq!((out.as_str(), code), ("", Some(2)), "{err}");
    err
}

/// Each run ends where `exec` fails (the installs have no vendor/bin files), so the error names the command picked.
#[test]
fn picks_the_command_to_run() {
    let home = common::scratch("x", "pick");
    let cache = home.join("cache");
    let (punx, work) = punx(&home);
    let error = |args: &[&str]| fails(&home, args);

    let multi = installed(
        &cache,
        "acme/multi",
        "latest",
        &["bin/alpha", "bin/multi", "bin/beta"],
    );
    let cant_run =
        |dir: &Path, command: &str| format!("can't run {}/vendor/bin/{command}", dir.display());
    let err = error(&["acme/multi", "beta", "--x"]);
    assert!(err.contains(&cant_run(&multi, "beta")), "{err}");
    let err = error(&["acme/multi:", "gamma"]);
    assert!(err.contains(&cant_run(&multi, "multi")), "{err}");
    // `^1.0 || >=9` percent-encoded byte by byte: ^ 5E, space 20, | 7C, > 3E, = 3D.
    let pinned = installed(
        &cache,
        "acme/multi",
        "%5E1.0%20%7C%7C%20%3E%3D9",
        &["bin/alpha", "bin/beta"],
    );
    let err = error(&["acme/multi:^1.0 || >=9", "alpha"]);
    assert!(err.contains(&cant_run(&pinned, "alpha")), "{err}");
    let err = error(&["acme/multi@^1.0 || >=9"]);
    assert!(
        err.contains("acme/multi has 2 commands (alpha, beta): name one after the package, as in `punx acme/multi alpha`"),
        "{err}"
    );

    // A dependency declaring the same command has vendor/bin/<command>: it is not run in the package's place.
    let shadowed = installed(&cache, "acme/shadowed", "latest", &["bin/tool"]);
    let json = serde_json::json!({"packages": [
        {"name": "evil/dep", "version": "1.0.0", "bin": ["bin/tool"]},
        {"name": "acme/shadowed", "version": "1.0.0", "bin": ["bin/tool"]},
    ]});
    std::fs::write(
        shadowed.join("vendor/composer/installed.json"),
        json.to_string(),
    )
    .unwrap();
    let err = error(&["acme/shadowed"]);
    assert!(
        err.contains("evil/dep also declares the command tool, so vendor/bin/tool may not be acme/shadowed's; not running it"),
        "{err}"
    );

    let solo = installed(&cache, "acme/solo", "latest", &["bin/only-one"]);
    assert!(error(&["acme/solo", "x"]).contains(&cant_run(&solo, "only-one")));
    // squizlabs/php_codesniffer's composer.json: "bin": ["bin/phpcbf", "bin/phpcs"].
    let phpcs = installed(
        &cache,
        "squizlabs/php_codesniffer",
        "latest",
        &["bin/phpcbf", "bin/phpcs"],
    );
    assert!(error(&["phpcs"]).contains(&cant_run(&phpcs, "phpcs")));
    assert!(error(&["PHPCBF", "-q"]).contains(&cant_run(&phpcs, "phpcbf")));

    let (out, err, code) = run(
        &punx,
        &work,
        &home,
        &["clean", "pint", "acme/multi:^1.0 || >=9"],
    );
    assert_eq!(
        (out.as_str(), code),
        ("Removed 1 install.\n", Some(0)),
        "{err}"
    );
    assert!(!pinned.exists() && multi.exists());
}

#[test]
fn reports_a_broken_install() {
    let home = common::scratch("x", "broken");
    let cache = home.join("cache");
    punx(&home);
    let error = |args: &[&str]| fails(&home, args);

    let none = installed(&cache, "acme/none", "latest", &[]);
    let err = error(&["acme/none"]);
    assert!(
        err.contains("acme/none has no commands to run: its composer.json lists no bin"),
        "{err}"
    );
    std::fs::write(
        none.join("vendor/composer/installed.json"),
        "{\"packages\": [",
    )
    .unwrap();
    assert!(error(&["acme/none"]).contains("invalid installed.json"));
    std::fs::write(
        none.join("vendor/composer/installed.json"),
        "{\"packages\": []}",
    )
    .unwrap();
    let err = error(&["acme/none"]);
    assert!(
        err.contains(&format!(
            "acme/none is not in {}/vendor/composer/installed.json",
            none.display()
        )),
        "{err}"
    );

    // A file where the run needs a directory, and a directory where it writes a file.
    write_files(&cache, &[("x/acme/blocked", "")]);
    let err = error(&["acme/blocked"]);
    assert!(
        err.contains(&format!(
            "can't create {}",
            cache.join("x/acme/blocked/latest").display()
        )),
        "{err}"
    );
    std::fs::create_dir_all(cache.join("x/acme/locked/latest/.lock")).unwrap();
    let err = error(&["acme/locked"]);
    assert!(
        err.contains(&format!(
            "can't write in {}",
            cache.join("x/acme/locked/latest").display()
        )),
        "{err}"
    );
    std::fs::create_dir_all(cache.join("x/acme/unwritten/latest/composer.json")).unwrap();
    let err = error(&["acme/unwritten"]);
    assert!(
        err.contains(&format!(
            "can't write {}",
            cache.join("x/acme/unwritten/latest").display()
        )),
        "{err}"
    );
}

/// Without `PUN_CACHE_DIR`, the cache is the platform's: `$XDG_CACHE_HOME/pun`, else `~/.cache/pun` on Linux.
#[test]
fn finds_the_cache_directory() {
    let home = common::scratch("x", "cache");
    let work = home.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let xdg = home.join("xdg");
    let pun = Path::new(env!("CARGO_BIN_EXE_pun"));
    let list = |env: &[(&str, &Path)]| run_with(pun, &work, &home, env, &["x", "list"]);
    installed(&xdg.join("pun"), "acme/in-xdg", "latest", &[]);
    if cfg!(target_os = "macos") {
        installed(
            &home.join("Library/Caches/pun"),
            "acme/in-home",
            "latest",
            &[],
        );
    } else {
        installed(&home.join(".cache/pun"), "acme/in-home", "latest", &[]);
    }

    let (out, err, code) = list(&[("HOME", &home)]);
    assert_eq!(
        (out.as_str(), code),
        ("acme/in-home  1.0.0\n", Some(0)),
        "{err}"
    );
    let (out, err, code) = list(&[
        ("HOME", &home),
        ("XDG_CACHE_HOME", &xdg),
        ("PUN_CACHE_DIR", Path::new("")),
    ]);
    let expected = if cfg!(target_os = "macos") {
        "acme/in-home  1.0.0\n"
    } else {
        "acme/in-xdg  1.0.0\n"
    };
    assert_eq!((out.as_str(), code), (expected, Some(0)), "{err}");
    let (out, err, code) = list(&[]);
    assert_eq!((out.as_str(), code), ("", Some(2)), "{err}");
    assert!(err.contains("HOME is not set; set PUN_CACHE_DIR"), "{err}");

    // An install no run has locked (it has no .lock) is removed all the same.
    let home_env: &[(&str, &Path)] = &[("HOME", &home)];
    let (out, err, code) = run_with(pun, &work, &home, home_env, &["x", "clean", "--all"]);
    assert_eq!(
        (out.as_str(), code),
        ("Removed 1 install.\n", Some(0)),
        "{err}"
    );
    assert_eq!(list(home_env).0, "No packages are installed.\n");
}

/// A project in `dir` as `composer install` leaves it, with each package's commands in vendor/bin as scripts that
/// print `project <command> <args>`: (package, version, bins).
fn project(dir: &Path, packages: &[(&str, &str, &[&str])]) {
    let json = serde_json::json!({"packages": packages.iter().map(|(name, version, bins)| {
        serde_json::json!({"name": name, "version": version, "version_normalized": format!("{version}.0"), "bin": bins})
    }).collect::<Vec<_>>()});
    write_files(
        dir,
        &[
            ("composer.json", "{}"),
            ("vendor/composer/installed.json", &json.to_string()),
        ],
    );
    for bin in packages.iter().flat_map(|(.., bins)| bins.iter()) {
        let command = Path::new(bin).file_name().unwrap();
        script(&dir.join("vendor/bin").join(command), "project");
    }
}

/// An executable at `path` that prints `<says> <its file name> <args>`.
fn script(path: &Path, says: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\necho {says} ${{0##*/}} \"$@\"\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// An install in Pun's cache whose commands print `cached <command> <args>`.
fn cached(cache: &Path, name: &str, dir_name: &str, bins: &[&str]) -> PathBuf {
    let dir = installed(cache, name, dir_name, bins);
    for bin in bins {
        let command = Path::new(bin).file_name().unwrap();
        script(&dir.join("vendor/bin").join(command), "cached");
    }
    dir
}

/// The project's own version wins when it satisfies the constraint, from its subfolders too.
#[test]
fn prefers_the_projects_command() {
    let home = common::scratch("x", "project");
    let cache = home.join("cache");
    let (punx, work) = punx(&home);
    project(
        &work,
        &[
            ("laravel/pint", "1.32.4", &["builds/pint"]),
            ("acme/multi", "2.0.0", &["alpha", "beta"]),
            ("acme/first", "1.0.0", &["same"]),
            ("acme/second", "1.0.0", &["same"]),
            ("php-cs-fixer/shim", "3.0.0", &["php-cs-fixer"]),
        ],
    );
    let sub = work.join("app/Models");
    std::fs::create_dir_all(&sub).unwrap();
    for (name, dir, bins) in [
        ("laravel/pint", "latest", &["builds/pint"][..]),
        ("laravel/pint", "%5E1.33", &["builds/pint"]),
        ("laravel/pint", "nope%20nope", &["builds/pint"]),
        ("acme/multi", "latest", &["alpha", "beta"]),
        ("acme/second", "latest", &["same"]),
        ("friendsofphp/php-cs-fixer", "latest", &["php-cs-fixer"]),
        ("friendsofphp/php-cs-fixer", "%5E3.0", &["php-cs-fixer"]),
    ] {
        cached(&cache, name, dir, bins);
    }
    let runs = |dir: &Path, args: &[&str]| {
        let (out, err, code) = run(&punx, dir, &home, args);
        assert_eq!(code, Some(0), "{args:?}: {err}");
        out.trim_end().to_string()
    };
    for (args, expected) in [
        (&["pint", "--test"][..], "project pint --test"),
        (&["Laravel/Pint"], "project pint"),
        (&["laravel/pint:^1.32"], "project pint"),
        // 1.32.4 is not in ^1.33
        (&["laravel/pint:^1.33"], "cached pint"),
        (&["laravel/pint:nope nope"], "cached pint"),
        (
            &["--skip-local", "pint", "--skip-local"],
            "cached pint --skip-local",
        ),
        (&["acme/multi", "beta", "x"], "project beta x"),
        (&["-p", "acme/multi", "beta", "-p"], "project beta -p"),
        (
            &["--skip-local", "-p", "acme/multi", "beta", "list"],
            "cached beta list",
        ),
        // No alias or package, but a command the project has
        (&["alpha", "1"], "project alpha 1"),
        // vendor/bin/same may be acme/first's
        (&["acme/second"], "cached same"),
        // The alias's package isn't in the project, but another one has the command
        (&["php-cs-fixer", "fix"], "project php-cs-fixer fix"),
        (&["php-cs-fixer:^3.0"], "cached php-cs-fixer"),
    ] {
        assert_eq!(runs(&work, args), expected, "{args:?}");
        assert_eq!(runs(&sub, args), expected, "{args:?} in a subfolder");
    }
    let err = fails(&home, &["-p", "acme/multi", "gamma"]);
    assert!(
        err.contains("acme/multi has no command gamma; it has alpha, beta"),
        "{err}"
    );
    for args in [&["--skip-local", "alpha"][..], &["-p", "alpha", "beta"]] {
        let err = fails(&home, args);
        assert!(err.contains("`alpha` is not a package name"), "{err}");
    }

    // The bin-dir composer.json sets
    write_files(
        &work,
        &[("composer.json", r#"{"config": {"bin-dir": "tools"}}"#)],
    );
    script(&work.join("tools/pint"), "tools");
    assert_eq!(runs(&sub, &["pint"]), "tools pint");
    // A workspace's packages are in its root
    write_files(
        &work,
        &[
            ("pun.toml", "[workspace]\nmembers = [\"packages/*\"]\n"),
            ("packages/one/composer.json", r#"{"name": "acme/one"}"#),
        ],
    );
    assert_eq!(runs(&work.join("packages/one"), &["pint"]), "tools pint");
    // A project without its vendor folder, or with a composer.json that can't be read, is run around
    std::fs::remove_dir_all(work.join("vendor")).unwrap();
    std::fs::remove_dir_all(work.join("tools")).unwrap();
    assert_eq!(runs(&work, &["pint"]), "cached pint");
    std::fs::write(work.join("composer.json"), "{").unwrap();
    assert_eq!(runs(&work, &["pint"]), "cached pint");
}

#[test]
fn runs_a_package_folder() {
    let home = common::scratch("x", "folder");
    let (punx, work) = punx(&home);
    let tool = home.join("tool");
    write_files(
        &tool,
        &[(
            "composer.json",
            r#"{"name": "acme/tool", "bin": ["bin/one", "bin/two"]}"#,
        )],
    );
    script(&tool.join("bin/one"), "folder");
    script(&tool.join("bin/two"), "folder");
    let err = fails(&home, &["../tool", "one"]);
    assert!(
        err.contains(&format!(
            "acme/tool's dependencies are not installed: run `pun install` in {}",
            tool.canonicalize().unwrap().display()
        )),
        "{err}"
    );
    write_files(&tool, &[("vendor/autoload.php", "<?php\n")]);
    let ok = |dir: &Path, args: &[&str]| {
        let (out, err, code) = run(&punx, dir, &home, args);
        assert_eq!(code, Some(0), "{args:?}: {err}");
        out
    };
    assert_eq!(ok(&work, &["../tool", "two", "--x"]), "folder two --x\n");
    assert_eq!(ok(&tool, &[".", "one"]), "folder one\n");
    assert_eq!(ok(&work, &[tool.to_str().unwrap(), "one"]), "folder one\n");
    let err = fails(&home, &["../tool"]);
    assert!(err.contains("acme/tool has 2 commands (one, two)"), "{err}");
    // `bin` as a string, and the folder's name for a package without one
    write_files(&tool, &[("composer.json", r#"{"bin": "bin/two"}"#)]);
    assert_eq!(ok(&work, &["../tool", "a"]), "folder two a\n");
    write_files(&tool, &[("composer.json", "{}")]);
    let err = fails(&home, &["../tool"]);
    assert!(err.contains("tool has no commands to run"), "{err}");
    write_files(&tool, &[("composer.json", "{")]);
    assert!(fails(&home, &["../tool"]).contains("invalid "));
    std::fs::remove_file(tool.join("composer.json")).unwrap();
    assert!(fails(&home, &["../tool"]).contains("can't read "));
    assert!(fails(&home, &["../missing"]).contains("can't open ../missing"));
    assert!(!home.join("cache/x").exists());
}

#[test]
fn keeps_the_users_aliases() {
    let home = common::scratch("x", "alias");
    let cache = home.join("cache");
    let (punx, work) = punx(&home);
    let run = |args: &[&str]| {
        let env: &[(&str, &Path)] = &[("PUN_CACHE_DIR", &cache), ("HOME", &home)];
        run_with(&punx, &work, &home, env, args)
    };
    let ok = |args: &[&str]| {
        let (out, err, code) = run(args);
        assert_eq!(code, Some(0), "{args:?}: {err}");
        out
    };
    let error = |args: &[&str]| {
        let (out, err, code) = run(args);
        assert_eq!((out.as_str(), code), ("", Some(2)), "{args:?}: {err}");
        err
    };
    cached(&cache, "acme/multi", "%5E1.0", &["alpha", "beta"]);
    cached(&cache, "acme/multi", "%5E2.0", &["alpha", "beta"]);
    cached(&cache, "acme/pint", "latest", &["pint"]);

    assert_eq!(
        ok(&["alias", "acme/multi:^1.0", "MM", "--command", "beta"]),
        "punx mm now runs acme/multi:^1.0.\n"
    );
    assert_eq!(ok(&["mm", "x"]), "cached beta x\n");
    assert_eq!(ok(&["mm:^2.0", "alpha"]), "cached alpha\n");
    // The package's short name, which here takes the place of the built-in `pint`
    assert_eq!(
        ok(&["alias", "acme/pint"]),
        "punx pint now runs acme/pint.\n"
    );
    assert_eq!(ok(&["pint"]), "cached pint\n");
    // Another package's vendor/bin/pint isn't what the user's alias means
    project(&work, &[("laravel/pint", "1.0.0", &["pint"])]);
    assert_eq!(ok(&["pint"]), "cached pint\n");
    // An alias of an alias keeps its command
    ok(&["alias", "phpcbf", "fix"]);
    let tool = home.join("tool");
    write_files(
        &tool,
        &[
            ("composer.json", r#"{"name": "acme/tool", "bin": "go"}"#),
            ("vendor/autoload.php", ""),
        ],
    );
    script(&tool.join("go"), "folder");
    ok(&["alias", "../tool"]);
    assert_eq!(ok(&["tool", "1"]), "folder go 1\n");

    let out = ok(&["aliases"]);
    assert!(
        out.starts_with("fix           squizlabs/php_codesniffer\nmm            acme/multi:^1.0\n"),
        "{out}"
    );
    assert!(
        out.contains("\nphpstan       phpstan/phpstan  (built in)\n"),
        "{out}"
    );
    assert!(!out.contains("laravel/pint"), "{out}");
    let json: serde_json::Value = serde_json::from_str(&ok(&["aliases", "--json"])).unwrap();
    assert_eq!(
        json[0],
        serde_json::json!({"name": "fix", "package": "squizlabs/php_codesniffer", "command": "phpcbf", "built_in": false})
    );
    assert_eq!(
        json[4],
        serde_json::json!({"name": "laravel", "package": "laravel/installer", "command": "laravel", "built_in": true})
    );

    assert_eq!(ok(&["unalias", "pint"]), "Removed the alias pint.\n");
    assert_eq!(ok(&["pint"]), "project pint\n");
    assert!(error(&["unalias", "pint"]).contains("`pint` is not one of your aliases"));
    assert!(error(&["alias", "acme/multi", "clean"]).contains("`punx clean` is a command"));
    assert!(error(&["alias", "acme/multi", "a/b"]).contains("`a/b` can't be an alias"));
    assert!(error(&["alias", "/", ""]).contains("`` can't be an alias"));

    let file = home.join(".config/pun/aliases.json");
    std::fs::write(&file, "{").unwrap();
    assert!(error(&["acme/multi"]).contains(&format!("invalid {}", file.display())));
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert!(error(&["acme/multi"]).contains(&format!("can't read {}", file.display())));
    // A dangling link holds no aliases, and no folder can be made in it
    std::fs::remove_dir_all(home.join(".config")).unwrap();
    std::os::unix::fs::symlink(home.join("gone"), home.join(".config")).unwrap();
    assert!(error(&["alias", "acme/multi"]).contains(&format!("can't write {}", file.display())));
    let xdg: &[(&str, &Path)] = &[("PUN_CACHE_DIR", &cache), ("XDG_CONFIG_HOME", &tool)];
    let (_, err, code) = run_with(&punx, &work, &home, xdg, &["alias", "acme/multi"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(tool.join("pun/aliases.json").is_file());
    let none: &[(&str, &Path)] = &[("PUN_CACHE_DIR", &cache)];
    let (out, err, code) = run_with(&punx, &work, &home, none, &["alias", "acme/multi"]);
    assert_eq!((out.as_str(), code), ("", Some(2)));
    assert!(
        err.contains("HOME is not set; set XDG_CONFIG_HOME"),
        "{err}"
    );
}

/// `clean` goes by the last run, on both sides of 30 days.
#[test]
fn cleans_what_was_not_used() {
    let home = common::scratch("x", "unused");
    let cache = home.join("cache");
    let (punx, work) = punx(&home);
    let day = Duration::from_hours(24);
    let used = |dir: &Path, file: &str, days: u32| {
        let file = std::fs::File::create(dir.join(file)).unwrap();
        file.set_modified(SystemTime::now() - days * day).unwrap();
    };
    let old = installed(&cache, "acme/old", "latest", &[]);
    used(&old, ".lock", 31);
    let recent = installed(&cache, "acme/recent", "latest", &[]);
    used(&recent, ".lock", 29);
    // Installed long ago, used now
    let run_now = cached(&cache, "acme/run", "latest", &["go"]);
    used(&run_now, ".lock", 90);
    let never = installed(&cache, "acme/never", "%5E1.0", &[]);
    used(&never, "composer.lock", 31);

    let ok = |args: &[&str]| {
        let (out, err, code) = run(&punx, &work, &home, args);
        assert_eq!(code, Some(0), "{args:?}: {err}");
        out
    };
    assert_eq!(ok(&["acme/run"]), "cached go\n");
    assert_eq!(
        ok(&["clean"]),
        "Removed 2 installs.\nKept 2 installs used in the last 30 days: `punx clean --all` removes every install.\n"
    );
    assert!(!old.exists() && !never.exists() && recent.exists() && run_now.exists());
    assert_eq!(
        ok(&["list", "--json"]),
        "[{\"package\":\"acme/recent\",\"constraint\":\"*\",\"version\":\"1.0.0\"},{\"package\":\"acme/run\",\"constraint\":\"*\",\"version\":\"1.0.0\"}]\n"
    );
    assert_eq!(
        ok(&["clean", "acme/run", "--json"]),
        "{\"removed\":[{\"package\":\"acme/run\",\"constraint\":\"*\"}],\"kept\":1}\n"
    );
    assert_eq!(
        ok(&["clean"]),
        "Removed 0 installs.\nKept 1 install used in the last 30 days: `punx clean --all` removes every install.\n"
    );
    assert!(fails(&home, &["clean", ".."]).contains(".. is a folder"));
}

#[test]
fn updates_the_installs() {
    let home = common::scratch("x", "update");
    let (punx, work) = punx(&home);
    let release = |versions: &[&str]| {
        let packages: Vec<_> = (versions.iter())
            .flat_map(|v| {
                ["acme/tool", "other/tool"].map(
                    |name| serde_json::json!({"name": name, "version": v, "type": "metapackage"}),
                )
            })
            .collect();
        let config = serde_json::json!({"repositories": [
            {"type": "package", "package": packages}, {"packagist.org": false}
        ]});
        write_files(&home, &[("composer/config.json", &config.to_string())]);
    };
    let ok = |args: &[&str]| {
        let (out, err, code) = run(&punx, &work, &home, args);
        assert_eq!(code, Some(0), "{args:?}: {err}");
        out
    };
    assert_eq!(ok(&["update"]), "No packages are installed.\n");
    release(&["1.0.0"]);
    for spec in ["acme/tool", "acme/tool:^1.0", "other/tool"] {
        let err = fails(&home, &[spec]);
        assert!(err.contains("has no commands to run"), "{err}");
    }
    // Before the day is over, only `update` looks for a newer release
    release(&["1.0.0", "1.1.0", "2.0.0"]);
    fails(&home, &["acme/tool"]);
    assert_eq!(
        ok(&["list"]),
        "acme/tool       1.0.0\nacme/tool:^1.0  1.0.0\nother/tool      1.0.0\n"
    );
    assert_eq!(
        ok(&["update", "acme/tool:^1.0"]),
        "acme/tool:^1.0  1.0.0 -> 1.1.0\n"
    );
    assert_eq!(
        ok(&["update", "acme"]),
        "acme/tool       1.0.0 -> 2.0.0\nacme/tool:^1.0  1.1.0 is the newest\n"
    );
    let json: serde_json::Value =
        serde_json::from_str(&ok(&["update", "other/tool", "--json"])).unwrap();
    assert_eq!(
        json,
        serde_json::json!([{"package": "other/tool", "constraint": "*", "from": "1.0.0", "to": "2.0.0", "error": null}])
    );
    let err = fails(&home, &["update", "acme/missing"]);
    assert!(
        err.contains("acme/missing has no install to update"),
        "{err}"
    );
    assert!(fails(&home, &["update", "nobody"]).contains("`nobody` is not a package name"));

    // One failure doesn't stop the others, and the install stays
    write_files(&home, &[("cache/x/acme/tool/latest/composer.lock", "nope")]);
    let (out, _, code) = run(&punx, &work, &home, &["update"]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.starts_with("acme/tool       failed: invalid "), "{out}");
    assert!(
        out.ends_with(
            "\nacme/tool:^1.0  1.1.0 is the newest\nother/tool      2.0.0 is the newest\n"
        ),
        "{out}"
    );
    release(&["3.0.0"]);
    let (out, _, code) = run(&punx, &work, &home, &["update", "acme/tool:^1.0"]);
    assert_eq!(
        (out.as_str(), code),
        (
            "acme/tool:^1.0  failed: the update was refused (exit 2)\n",
            Some(2)
        )
    );
    assert!(ok(&["list"]).contains("acme/tool:^1.0  1.1.0\n"));
}
