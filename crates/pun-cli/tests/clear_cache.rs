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
            // The lock beside the package caches (`pun_packages::store::lock_caches`) stays.
            "packages.lock",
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

/// Writes `count` packages `acme/p000`… as `tar` dists of 20 PHP files each under `dir/dists`, and a project in
/// `dir/project` that requires them all from a `package` repository.
fn many_packages(dir: &Path, count: usize) {
    let dists = dir.join("dists");
    std::fs::create_dir_all(&dists).unwrap();
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let mut packages = vec![];
    for i in 0..count {
        let name = format!("p{i:03}");
        let path = dists.join(format!("{name}.tar.gz"));
        let gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&path).unwrap(),
            flate2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(gz);
        for file in 0..20 {
            let data = format!("<?php // acme/{name} {file}\n{}", "x".repeat(2000));
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            tar.append_data(
                &mut header,
                format!("{name}/src/F{file}.php"),
                data.as_bytes(),
            )
            .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
        packages.push(serde_json::json!({
            "name": format!("acme/{name}"),
            "version": "1.0.0",
            "dist": {"type": "tar", "url": format!("file://{}", path.display())},
        }));
    }
    let require: serde_json::Map<String, serde_json::Value> = (packages.iter())
        .map(|p| (p["name"].as_str().unwrap().to_string(), "1.0.0".into()))
        .collect();
    let manifest = serde_json::json!({
        "name": "acme/app",
        "repositories": [{"packagist.org": false}, {"type": "package", "package": packages}],
        "require": require,
    });
    std::fs::write(dir.join("project/composer.json"), manifest.to_string()).unwrap();
}

/// `pun <args>` in `dir/project`, with its homes and caches in `dir`.
fn pun_in(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(PUN);
    common::clean_env(&mut command, &["PATH"])
        .args(args)
        .current_dir(dir.join("project"))
        .env("PUN_AGENT", "0")
        .env("HOME", dir)
        .env("COMPOSER_HOME", dir.join("home"))
        .env("COMPOSER_CACHE_DIR", dir.join("composer"))
        .env("PUN_CACHE_DIR", dir.join("pun"));
    command
}

/// `pun install` and `pun composer clear-cache` side by side: the clear waits until the install is done with Pun's
/// package caches, so neither fails, `vendor/` is whole, and the store is gone after. The clear starts once the
/// install fills the store; without the lock, both failed in about half the runs.
#[test]
fn waits_for_an_install_beside_it() {
    let dir = scratch("clear-cache", "beside");
    many_packages(&dir, 200);
    let (project, store) = (dir.join("project"), dir.join("pun/store"));
    let pun = |args: &[&str]| pun_in(&dir, args);
    let first = pun(&["update"]).output().unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let mut waited = false;
    for _ in 0..3 {
        std::fs::remove_dir_all(project.join("vendor")).unwrap();
        let _ = std::fs::remove_dir_all(&store);
        let mut install = (pun(&["install"]).stdout(std::process::Stdio::null()))
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        while !store.exists() && install.try_wait().unwrap().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let clear = pun(&["composer", "clear-cache"]).output().unwrap();
        let installed = install.wait_with_output().unwrap();
        let err = String::from_utf8_lossy(&clear.stderr);
        assert!(
            installed.status.success(),
            "{}",
            String::from_utf8_lossy(&installed.stderr)
        );
        assert!(clear.status.success(), "{err}");
        waited |= err.contains("Waiting for the other pun commands using Pun's package caches");
        assert!(!store.exists(), "{err}");
        let files = tree(&project.join("vendor/acme"));
        assert_eq!(
            (files.iter())
                .filter(|f| Path::new(f).extension().is_some_and(|e| e == "php"))
                .count(),
            200 * 20
        );
    }
    assert!(waited, "the clear never ran beside the install");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Runs `command` to its end within a minute, else kills it and fails, as the hang it guards against would never end:
/// the exit code, and stdout then stderr.
fn finish(mut command: Command, what: &str) -> (Option<i32>, String) {
    use std::io::Read;
    let mut child = (command.stdout(std::process::Stdio::piped()))
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let read = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = pipe.read_to_string(&mut text);
            text
        })
    };
    let out = read(Box::new(child.stdout.take().unwrap()));
    let err = read(Box::new(child.stderr.take().unwrap()));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            panic!("`{what}` hangs");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let code = child.wait().unwrap().code();
    (code, out.join().unwrap() + &err.join().unwrap())
}

/// A `clear-cache` that a pun command runs, here as its `post-autoload-dump` script, doesn't wait for the lock that
/// command holds, which would never come: Pun's caches stay, saying so, and `install`, `update` and `require` finish.
#[test]
fn leaves_pun_caches_to_the_command_running_it() {
    let dir = scratch("clear-cache", "script");
    many_packages(&dir, 3);
    let (project, store) = (dir.join("project"), dir.join("pun/store"));
    let file = project.join("composer.json");
    let mut manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    manifest["require"]
        .as_object_mut()
        .unwrap()
        .remove("acme/p002");
    manifest["scripts"] =
        serde_json::json!({"post-autoload-dump": format!("'{PUN}' composer clear-cache")});
    std::fs::write(&file, manifest.to_string()).unwrap();
    for args in [&["install"][..], &["update"], &["require", "acme/p002"]] {
        let (code, out) = finish(pun_in(&dir, args), &format!("pun {}", args.join(" ")));
        assert_eq!(code, Some(0), "{out}");
        assert!(
            out.contains("Leaving Pun's package caches as they are: the pun command running this one uses them"),
            "{out}"
        );
        assert!(store.is_dir(), "{out}");
    }
    assert!(project.join("vendor/acme/p002/src/F0.php").is_file());
    std::fs::remove_dir_all(&dir).unwrap();
}
