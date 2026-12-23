//! `pun composer global <command>` as Composer 2.11.2 runs it (expected files and exit codes from the pinned
//! composer.phar, run the same way): the command runs in Composer's home, made when missing, on its composer.json
//! whatever `COMPOSER` says; `global config` makes that composer.json; a `-d` still names where the command runs.

mod common;

use common::{PUN, scratch};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

#[test]
fn runs_commands_in_composer_home() {
    let dir = scratch("global", "home");
    let (home, user, src) = (dir.join("home"), dir.join("user"), dir.join("src/x"));
    std::fs::create_dir_all(src.join("bin")).unwrap();
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(
        src.join("composer.json"),
        r#"{"name": "acme/x", "version": "1.0.0", "bin": ["bin/x"]}"#,
    )
    .unwrap();
    std::fs::write(src.join("bin/x"), "#!/bin/sh\necho x\n").unwrap();
    std::fs::set_permissions(
        src.join("bin/x"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let pun = |args: &[&str], cwd: &Path, composer: Option<&str>| {
        let mut command = Command::new(PUN);
        common::clean_env(&mut command, &["PATH"])
            .arg("composer")
            .args(args)
            .current_dir(cwd)
            .env("PUN_AGENT", "0")
            .env("COMPOSER_ROOT_VERSION", "1.0.0")
            .env("HOME", &user)
            .env("COMPOSER_HOME", &home);
        if let Some(file) = composer {
            command.env("COMPOSER", file);
        }
        let out = command.output().unwrap();
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    };
    let changed = format!("Changed current directory to {}", home.display());

    // `global config` makes the home and its composer.json.
    let repository = r#"{"type": "path", "url": "../src/*"}"#;
    let (code, _, err) = pun(
        &["global", "config", "repositories.local", repository],
        &user,
        None,
    );
    assert_eq!(code, Some(0), "{err}");
    assert!(err.contains(&changed), "{err}");
    let (code, _, err) = pun(
        &["global", "config", "repositories.packagist.org", "false"],
        &user,
        None,
    );
    assert_eq!(code, Some(0), "{err}");
    let (code, _, err) = pun(&["g", "require", "acme/x"], &user, None);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        std::fs::read_to_string(home.join("composer.json")).unwrap(),
        "{\n    \"repositories\": [{\n        \"packagist.org\": false\n    },{\n        \"name\": \"local\",\n        \"type\": \"path\",\n        \"url\": \"../src/*\"\n    }],\n    \"require\": {\n        \"acme/x\": \"^1.0\"\n    }\n}\n"
    );
    assert!(home.join("vendor/bin/x").exists());

    // `COMPOSER` doesn't apply; -q leaves the line about the directory out.
    let (code, out, err) = pun(
        &["global", "show", "--format=json", "-q"],
        &user,
        Some("other.json"),
    );
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert_eq!(out, "");
    let (code, out, _) = pun(
        &["global", "show", "--format=json"],
        &user,
        Some("other.json"),
    );
    let list: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        (code, &list["installed"][0]["name"]),
        (Some(0), &Value::from("acme/x"))
    );

    // A -d still names where the command runs: there is no composer.json there.
    let (code, _, err) = pun(
        &["-d", user.to_str().unwrap(), "global", "show"],
        &user,
        None,
    );
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains(&changed), "{err}");

    let (code, _, err) = pun(&["global"], &user, None);
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains("Not enough arguments (missing: \"command-name\")."),
        "{err}"
    );
    let (code, _, err) = pun(&["global", "nope"], &user, None);
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains(&changed) && err.contains("Command \"nope\" is not defined."),
        "{err}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `GlobalCommand` reads the config before it changes directory, as Composer 2.11.2 does: that makes the home with its
/// `.htaccess`, then a malformed `COMPOSER_AUTH` stops it before it says it changed directory.
#[test]
fn reads_the_config_before_it_changes_directory() {
    let dir = scratch("global", "auth");
    let home = dir.join("home");
    let out = common::clean_env(&mut Command::new(PUN), &["PATH"])
        .args(["composer", "global", "config", "cache-dir"])
        .current_dir(&dir)
        .env("PUN_AGENT", "0")
        .env("HOME", &dir)
        .env("COMPOSER_HOME", &home)
        .env("COMPOSER_AUTH", "{bad")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(
        err.contains(
            "COMPOSER_AUTH environment variable is malformed, should be a valid JSON object"
        ),
        "{err}"
    );
    assert!(!err.contains("Changed current directory"), "{err}");
    assert_eq!(
        std::fs::read_to_string(home.join(".htaccess")).unwrap(),
        "Deny from all"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Where Composer can't have its home, `global` stops with Composer 2.11.2's error, before it says it changed
/// directory: without `HOME` or `COMPOSER_HOME`, a home below a file, a home that is a file, and one it can't enter.
#[test]
fn stops_where_it_can_have_no_home() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("global", "no-home");
    std::fs::write(dir.join("file"), "x").unwrap();
    std::fs::create_dir_all(dir.join("locked")).unwrap();
    std::fs::set_permissions(dir.join("locked"), std::fs::Permissions::from_mode(0o000)).unwrap();
    let run = |home: Option<&Path>| {
        let mut command = Command::new(PUN);
        common::clean_env(&mut command, &["PATH"])
            .args(["composer", "global", "config", "cache-dir"])
            .current_dir(&dir)
            .env("PUN_AGENT", "0");
        if let Some(home) = home {
            command.env("HOME", &dir).env("COMPOSER_HOME", home);
        }
        let out = command.output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let cases = [
        (None, "The HOME or COMPOSER_HOME environment variable must be set for composer to run correctly".to_string()),
        (Some(dir.join("file/home")), format!("{} does not exist and could not be created:", dir.join("file/home").display())),
        (Some(dir.join("file")), format!("{} exists and is not a directory.", dir.join("file").display())),
        (Some(dir.join("locked")), format!("Could not switch to home directory \"{}\"", dir.join("locked").display())),
    ];
    for (home, message) in cases {
        let (code, err) = run(home.as_deref());
        assert_eq!(code, Some(2), "{err}");
        assert!(err.contains(&message), "{message}\n{err}");
        assert!(!err.contains("Changed current directory"), "{err}");
    }
    std::fs::set_permissions(dir.join("locked"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
