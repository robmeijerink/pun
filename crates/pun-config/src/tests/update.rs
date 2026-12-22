//! `pun migrate --update`. Expected files are written by hand from the spellings in context/plan/config.md §3.

use super::*;
use crate::migrate::update;

fn updated(text: &str) -> (String, Vec<String>) {
    let root = dir(&[]);
    let u = update(&root, text).unwrap();
    let show = |t: &str| from_toml(&root, t).unwrap().show();
    let again = update(&root, &u.toml).unwrap();
    assert_eq!((again.toml.as_str(), again.changes.len()), (&*u.toml, 0));
    if !text.contains("prefer-array-append") {
        assert_eq!(show(&u.toml), show(text), "{}", u.toml);
    }
    (u.toml, u.changes)
}

#[test]
fn rewrites_every_old_spelling_and_keeps_comments() {
    let (toml, changes) = updated(
        r#"# Our config.
[format]
preset = "laravel" # house style

# Only what differs.
[format.rules]
"arrays/syntax" = false # legacy code
# Views too.
"laravel/blade" = true
"operators/concat-spacing" = "one"

# Whole groups.
[lint.groups]
style = "warn" # soon an error

# Single rules.
[lint.rules]
"arrays/prefer-array-append" = "off"

[[lint.overrides]]
files = ["tests/**"]
rules = { "arrays/prefer-array-append" = "error" }
"#,
    );
    assert_eq!(
        toml,
        r#"# Our config.
[format]
preset = "laravel" # house style
# Views too.
blade = "prettier"

# Only what differs.
[format.rules]
"arrays/syntax" = "off" # legacy code
"operators/concat-spacing" = "one"

# Single rules.
[lint.rules]
# Whole groups.
style = "warn" # soon an error
"style/no-array-push" = "off"

[[lint.overrides]]
files = ["tests/**"]
rules = { "style/no-array-push" = "error" }
"#
    );
    assert_eq!(changes.len(), 5, "{changes:?}");
}

#[test]
fn updates_partial_files() {
    for (old, new) in [
        // A native engine stays native.
        (
            "[format]\nblade = \"native\"\n\n[format.rules]\n\"laravel/blade\" = true\n",
            "[format]\nblade = \"native\"\n",
        ),
        // Blade off stays off, whatever the engine.
        (
            "[format]\nblade = \"native\"\n\n[format.rules]\n\"laravel/blade\" = false\n",
            "[format]\nblade = \"native\"\n\n[format.rules]\n\"laravel/blade\" = \"off\"\n",
        ),
        (
            "[lint.groups]\nstyle = \"warn\"\n",
            "[lint.rules]\nstyle = \"warn\"\n",
        ),
        // Inline tables and dotted keys.
        (
            "[format]\nrules = { \"arrays/syntax\" = false }\n",
            "[format]\nrules = { \"arrays/syntax\" = \"off\" }\n",
        ),
        (
            "format.rules.\"arrays/syntax\" = false\n",
            "format.rules.\"arrays/syntax\" = \"off\"\n",
        ),
        (
            "[lint]\ngroups.style = \"warn\"\n",
            "[lint]\nrules.style = \"warn\"\n",
        ),
        // An option's `true` is a value, not a switch.
        (
            "[format.rules]\r\n\"imports/ordered\" = { case-sensitive = true }\r\n\"strings/single-quote\" = true\r\n",
            "[format.rules]\r\n\"imports/ordered\" = { case-sensitive = true }\r\n\"strings/single-quote\" = \"on\"\r\n",
        ),
    ] {
        assert_eq!(updated(old).0, new, "{old}");
    }
    let (toml, _) =
        updated("# Top.\n[format.rules]\n\"laravel/blade\" = true\n\"arrays/syntax\" = \"long\"\n");
    let table: toml::Table = toml::from_str(&toml).unwrap();
    assert_eq!(
        table["format"]["blade"].as_str(),
        Some("prettier"),
        "{toml}"
    );
    assert!(toml.starts_with("# Top.\n[format]\n"), "{toml}");
}

#[test]
fn leaves_a_current_file_alone_and_rejects_a_broken_one() {
    let current = "[lint]\npreset='strict'\n[lint.rules]\nstyle   = \"warn\"\n";
    assert_eq!(updated(current), (current.to_string(), vec![]));
    let error = |t: &str| update(&dir(&[]), t).err().unwrap().to_string();
    assert!(error("[format").contains("invalid"));
    let both = "[lint.groups]\nstyle = \"warn\"\n[lint.rules]\nstyle = \"off\"\n";
    assert!(error(both).contains("the group `style` is in both [lint.groups] and [lint.rules]"));
}

/// The old and new spellings mean the same, and `blade` alone turns Blade on.
#[test]
fn old_and_new_spellings_resolve_alike() {
    let show = |t: &str| from_toml(&dir(&[]), t).unwrap().show();
    for (old, new) in [
        (
            "[format.rules]\n\"arrays/syntax\" = false\n\"strings/no-binary\" = true\n",
            "[format.rules]\n\"arrays/syntax\" = \"off\"\n\"strings/no-binary\" = \"on\"\n",
        ),
        (
            "[lint.groups]\nstyle = \"warn\"\n[lint.rules]\n\"style/no-array-push\" = \"off\"\n",
            "[lint.rules]\n\"style/no-array-push\" = \"off\"\nstyle = \"warn\"\n",
        ),
        (
            "[format.rules]\n\"laravel/blade\" = true\n",
            "[format]\nblade = \"prettier\"\n",
        ),
    ] {
        assert_eq!(show(old), show(new), "{new}");
    }
    let native = show("[format]\nblade = \"native\"\n");
    assert_eq!(native["format"]["blade"], "native");
    assert_eq!(native["format"]["rules"]["laravel/blade"], "on");
    let off = show("[format]\nblade = \"native\"\n[format.rules]\n\"laravel/blade\" = \"off\"\n");
    assert!(off["format"].get("blade").is_none());
}
