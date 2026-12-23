//! `pun composer clear-cache` (`clearcache`, `cc`): Composer's caches as Composer 2.11.2 clears them (the clearing
//! itself is ported and checked against Composer in `pun_packages::clear_cache`), from the project's config or, without
//! a project Composer loads, the global one; with a full clear, Pun's own package caches too, and none of Pun's other
//! caches.

mod common;

use common::{PUN, scratch};
use std::path::Path;
use std::process::Command;

/// Every path below `dir`, sorted.
fn tree(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        out.push(name.clone());
        if path.is_dir() {
            out.extend(tree(&path).into_iter().map(|p| format!("{name}/{p}")));
        }
    }
    out.sort();
    out
}

fn write(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "x").unwrap();
}

/// `pun composer <args>` in `dir`'s `project`, with `dir/home` as `COMPOSER_HOME` and `dir/pun` as Pun's cache: the
/// exit code and stderr.
fn run_in(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
        .arg("composer")
        .args(args)
        .current_dir(dir.join("project"))
        .env("PUN_AGENT", "0")
        .env("HOME", dir)
        .env("COMPOSER_HOME", dir.join("home"))
        .env("PUN_CACHE_DIR", dir.join("pun"))
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn clears_composer_and_pun_package_caches() {
    let dir = scratch("clear-cache", "run");
    let (composer, pun, home, project) = (
        dir.join("composer"),
        dir.join("pun"),
        dir.join("home"),
        dir.join("project"),
    );
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    let fill = || {
        for file in [
            "files/acme/a/1.0.zip",
            "repo/x/provider.json",
            "vcs/mirror/HEAD",
            "other.txt",
        ] {
            write(&composer.join(file));
        }
        for file in [
            "metadata/v1/a",
            "store/v1/ab/abc/f",
            "autoload/v1/a.txt",
            "classes/v1/b",
            "x/tool",
        ] {
            write(&pun.join(file));
        }
    };
    let run = |args: &[&str]| run_in(&dir, args);
    // Without a project, the global config's cache-dir.
    std::fs::write(
        home.join("config.json"),
        format!(r#"{{"config": {{"cache-dir": "{}"}}}}"#, composer.display()),
    )
    .unwrap();
    fill();
    let (code, err) = run(&["cc"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(err.ends_with("All caches cleared.\n"), "{err}");
    assert!(
        err.contains(&format!(
            "Clearing cache (Pun's package store): {}",
            pun.join("store").display()
        )),
        "{err}"
    );
    // Empty, as Composer leaves it: the .htaccess it writes on loading goes too.
    assert!(tree(&composer).is_empty());
    assert_eq!(
        tree(&pun),
        [
            "autoload",
            "autoload/v1",
            "autoload/v1/a.txt",
            "classes",
            "classes/v1",
            "classes/v1/b",
            "x",
            "x/tool"
        ]
    );

    // --gc keeps what is recent, and Pun's caches.
    fill();
    let (code, err) = run(&["clearcache", "--gc"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(err.ends_with("All caches garbage-collected.\n"), "{err}");
    assert!(pun.join("metadata/v1/a").exists() && pun.join("store/v1/ab/abc/f").exists());
    assert!(composer.join("files/acme/a/1.0.zip").exists());

    // The project's config wins; -q says nothing.
    let local = dir.join("local");
    write(&local.join("repo/x/provider.json"));
    std::fs::write(
        project.join("composer.json"),
        format!(r#"{{"config": {{"cache-dir": "{}"}}}}"#, local.display()),
    )
    .unwrap();
    assert_eq!(run(&["clear-cache", "-q"]), (Some(0), String::new()));
    assert!(tree(&local).is_empty());
    assert!(composer.join("files/acme/a/1.0.zip").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A composer.json Composer refuses (its schema here) is no project to it (`tryComposer`): the global config's cache
/// goes, the refused one's stays, as Composer 2.11.2 does it. JSON it can't read stops it, with `--no-plugins` too,
/// and clears nothing.
#[test]
fn takes_the_global_config_where_composer_refuses_the_project() {
    let dir = scratch("clear-cache", "refused");
    let (global, local) = (dir.join("global"), dir.join("local"));
    std::fs::create_dir_all(dir.join("home")).unwrap();
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::write(
        dir.join("home/config.json"),
        format!(r#"{{"config": {{"cache-dir": "{}"}}}}"#, global.display()),
    )
    .unwrap();
    write(&global.join("repo/x/provider.json"));
    write(&local.join("repo/x/provider.json"));
    std::fs::write(
        dir.join("project/composer.json"),
        format!(
            r#"{{"name": "Acme App", "config": {{"cache-dir": "{}"}}}}"#,
            local.display()
        ),
    )
    .unwrap();
    assert_eq!(
        run_in(&dir, &["clear-cache", "-q"]),
        (Some(0), String::new())
    );
    assert!(tree(&global).is_empty());
    assert!(local.join("repo/x/provider.json").exists());
    write(&global.join("repo/x/provider.json"));
    std::fs::write(
        dir.join("project/composer.json"),
        "{\"name\": \"acme/app\",}",
    )
    .unwrap();
    for args in [&["clear-cache"][..], &["clear-cache", "--no-plugins"]] {
        let (code, err) = run_in(&dir, args);
        assert_eq!(code, Some(2), "{err}");
        assert!(err.contains("does not contain valid JSON"), "{err}");
    }
    assert!(global.join("repo/x/provider.json").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
