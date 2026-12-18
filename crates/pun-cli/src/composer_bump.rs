//! `pun composer bump`: Composer 2.11.2's `BumpCommand`: raises the lower bound of composer.json's requirements to
//! the locked versions (the installed ones when there is no lock), editing the file in place, then refreshes the
//! lock's content-hash and keeps its modification time, with Composer's exit codes. The report is Pun's own.

use crate::Exit;
use crate::composer::{Globals, color};
use crate::install::project;
use crate::render::{Look, Role};
use anyhow::{Context, Result, bail};
use pun_packages::lock::{Lock, LockedPackage, content_hash};
use pun_packages::manifest_edit::{BumpScope, bump};
use serde_json::{Map, Value};

#[derive(clap::Args)]
pub(crate) struct BumpArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// Bump only these packages; `*` matches any part of a name, and a constraint after `:`, `=` or a space is
    /// ignored.
    packages: Vec<String>,
    /// Bump only the requirements in `require-dev`.
    #[arg(short = 'D', long)]
    dev_only: bool,
    /// Bump only the requirements in `require`.
    #[arg(short = 'R', long)]
    no_dev_only: bool,
    /// List the requirements that would change, and change nothing (exits 1 when one would).
    #[arg(long)]
    dry_run: bool,
}

/// `pun composer bump`.
pub(crate) fn run(a: &BumpArgs, globals: &Globals) -> Result<Exit> {
    let project = project(globals.working_dir.as_ref(), false)?;
    let look = Look::stderr(color());
    let warn = look.paint(Role::Warning, look.glyph("⚠", "!"));
    let path = &project.manifest_path;
    let file = format!(
        "./{}",
        path.strip_prefix(&project.root).unwrap_or(path).display()
    );
    let text = std::fs::read_to_string(path).with_context(|| format!("{file} is not readable."))?;

    // `doBump`: with `lock` off Composer still asks the locker for its packages, and fails.
    if !project.use_lock {
        bail!("No lockfile found. Unable to read locked packages");
    }
    let lock = if let Some(lock) = &project.lock {
        if lock.content_hash != content_hash(&project.manifest) {
            eprintln!(
                " {} The lock file is not up to date with the latest changes in composer.json. Run the appropriate `update` to fix that before you use the `bump` command.",
                look.paint(Role::Error, look.glyph("✖", "x"))
            );
            return Ok(Exit::RunError);
        }
        lock.clone()
    } else {
        // The installed packages, those whose directory is gone left out, as Composer's local repository has them.
        let vendor =
            pun_packages::install::dirs(&project.root.to_string_lossy(), &project.manifest).vendor;
        let vendor = std::path::Path::new(&vendor);
        let installed = pun_packages::installed::read_installed(vendor)?;
        let packages: Vec<LockedPackage> = (crate::composer_audit::present(&installed, vendor)
            .into_iter())
        .cloned()
        .collect();
        Lock {
            content_hash: String::new(),
            settings: Map::new(),
            packages,
            packages_dev: vec![],
            dev_missing: false,
        }
    };

    if project.manifest.get("type").and_then(Value::as_str) != Some("project") && !a.dev_only {
        eprintln!(
            " {warn} Bumping requirements is not recommended for libraries: it narrows them for the packages that require this one."
        );
        if project.manifest.get("type").is_none() {
            eprintln!(
                " {warn} If this is not a library, set its type with `pun composer config type project`, or use --dev-only to bump only \"require-dev\"."
            );
        }
    }
    let scope = match (a.dev_only, a.no_dev_only) {
        (true, true) => None,
        (true, false) => Some(BumpScope::DevOnly),
        (false, true) => Some(BumpScope::NoDevOnly),
        (false, false) => Some(BumpScope::All),
    };
    let (bumped, changes) = match scope {
        Some(scope) => bump(&text, &lock, scope, &a.packages)?,
        None => (text, vec![]),
    };
    if changes.is_empty() {
        eprintln!("No requirements to update in {file}.");
        return Ok(Exit::Success);
    }
    let arrow = look.glyph("→", "->");
    if a.dry_run {
        eprintln!("{file} would be updated with:");
    } else {
        std::fs::write(path, &bumped).with_context(|| format!("{file} is not writable."))?;
        let ok = look.paint(Role::Ok, look.glyph("✔", "+"));
        eprintln!(
            " {ok} {file}: {}",
            crate::agent::count(changes.len(), "change")
        );
    }
    for c in &changes {
        eprintln!(
            "   {}.{}: {} {arrow} {}",
            c.section, c.name, c.before, c.after
        );
    }
    if a.dry_run {
        return Ok(Exit::Failure);
    }
    if project.lock.is_some() {
        let manifest: Map<String, Value> =
            serde_json::from_str(&bumped).with_context(|| format!("invalid {file}"))?;
        update_hash(&project.lock_path, &content_hash(&manifest))?;
    }
    Ok(Exit::Success)
}

/// `Locker::updateHash`: the lock written again with the new content-hash, keeping its modification time.
fn update_hash(path: &std::path::Path, hash: &str) -> Result<()> {
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let text =
        std::fs::read_to_string(path).with_context(|| format!("can't read {}", path.display()))?;
    let mut lock: Map<String, Value> =
        serde_json::from_str(&text).with_context(|| format!("invalid {}", path.display()))?;
    lock.insert("content-hash".into(), hash.into());
    // `fixupJsonDataType`: the stability flags sorted by name.
    if let Some(Value::Object(flags)) = lock.get_mut("stability-flags") {
        flags.sort_keys();
    }
    let mut out = pun_packages::php::json_pretty(&Value::Object(lock));
    for key in ["stability-flags", "platform", "platform-dev"] {
        out = out.replace(
            &format!("\n    \"{key}\": [],"),
            &format!("\n    \"{key}\": {{}},"),
        );
    }
    out.push('\n');
    std::fs::write(path, out).with_context(|| format!("can't write {}", path.display()))?;
    if let Some(t) = mtime {
        let _ = std::fs::File::options()
            .write(true)
            .open(path)
            .and_then(|f| f.set_modified(t));
    }
    Ok(())
}
