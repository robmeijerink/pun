//! Composer 2.11.2's `status`: which installed packages differ from what was installed. A package installed from a
//! dist archive is compared with the archive's files (`FileDownloader::getLocalChanges` and its `Comparer`), read
//! from Pun's store when it holds them intact, else from the archive in Composer's cache; a path package with its
//! source directory. A package installed from a git source is asked through git: its uncommitted changes, its commits
//! on no remote, and a HEAD that moved from the locked reference (`GitDownloader` and `VersionGuesser`).

use crate::error::{Context, Result, bail};
use crate::fetch::{Fetcher, unpack};
use crate::lock::LockedPackage;
use crate::query::View;
use crate::store::Store;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One file of a tree as Composer's `Comparer::doTree` sees it: a symbolic link by its target, a non-empty regular
/// file by its contents (an empty file is not seen).
#[derive(Debug)]
enum Item {
    Link(PathBuf),
    File {
        path: PathBuf,
        len: u64,
        id: (u64, u64),
    },
}

/// The tree below `dir`, by path (`./src/A.php`), and the newest modification time of its files.
fn tree(dir: &Path) -> std::io::Result<(BTreeMap<String, Item>, Option<std::time::SystemTime>)> {
    fn walk(
        dir: &Path,
        rel: &str,
        out: &mut BTreeMap<String, Item>,
        newest: &mut Option<std::time::SystemTime>,
    ) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let name = format!("{rel}/{}", entry.file_name().to_string_lossy());
            let meta = std::fs::symlink_metadata(entry.path())?;
            if meta.file_type().is_symlink() {
                out.insert(name, Item::Link(std::fs::read_link(entry.path())?));
            } else if meta.is_dir() {
                walk(&entry.path(), &name, out, newest)?;
            } else if meta.is_file() {
                // An empty file counts for when the tree was last edited, though the comparison skips it.
                let modified = meta.modified()?;
                *newest = Some(newest.map_or(modified, |n| n.max(modified)));
                if meta.len() == 0 {
                    continue;
                }
                out.insert(
                    name,
                    Item::File {
                        path: entry.path(),
                        len: meta.len(),
                        id: (meta.dev(), meta.ino()),
                    },
                );
            }
        }
        Ok(())
    }
    let (mut out, mut newest) = (BTreeMap::new(), None);
    walk(dir, ".", &mut out, &mut newest)?;
    Ok((out, newest))
}

fn same(left: &Item, right: &Item) -> std::io::Result<bool> {
    Ok(match (left, right) {
        (Item::Link(from), Item::Link(to)) => from == to,
        (Item::File { id: one, .. }, Item::File { id: other, .. }) if one == other => true,
        (
            Item::File {
                path: here,
                len: size,
                ..
            },
            Item::File {
                path: there,
                len: other_size,
                ..
            },
        ) => size == other_size && std::fs::read(here)? == std::fs::read(there)?,
        _ => false,
    })
}

/// `Comparer::doCompare` of `installed` against `reference`: each file changed, removed and added, in that order
/// (`changed ./src/A.php`).
fn compare(
    reference: &BTreeMap<String, Item>,
    installed: &BTreeMap<String, Item>,
) -> std::io::Result<Vec<String>> {
    let (mut changed, mut removed) = (vec![], vec![]);
    for (path, item) in reference {
        match installed.get(path) {
            Some(other) if !same(item, other)? => changed.push(format!("changed {path}")),
            Some(_) => {}
            None => removed.push(format!("removed {path}")),
        }
    }
    let added = (installed.keys())
        .filter(|p| !reference.contains_key(*p))
        .map(|p| format!("added {p}"));
    Ok(changed.into_iter().chain(removed).chain(added).collect())
}

/// A checkout's version and reference.
pub type Pin = (String, String);

/// What `status` found in the installed packages, each by its install path.
#[derive(Debug, Default)]
pub struct Status {
    /// The packages with local changes, with what changed (or why they count as changed).
    pub changes: Vec<(PathBuf, Vec<String>)>,
    /// The git packages with commits on no remote, with git's account of them.
    pub unpushed: Vec<(PathBuf, String)>,
    /// The packages whose checkout moved from the locked reference: (version, reference) before and now.
    pub versions: Vec<(PathBuf, Pin, Pin)>,
}

impl Status {
    /// Composer's exit code: 1 for local changes, plus 2 for unpushed changes, plus 4 for version variations.
    pub fn code(&self) -> u8 {
        u8::from(!self.changes.is_empty())
            + 2 * u8::from(!self.unpushed.is_empty())
            + 4 * u8::from(!self.versions.is_empty())
    }
}

/// Where the files a package was installed from are found.
pub struct Sources<'a> {
    pub fetcher: &'a Fetcher,
    /// Pun's cache, which holds the store; `None` under `--no-cache`.
    pub cache: Option<&'a Path>,
    /// The project's root, which a path package's URL is relative to.
    pub root: &'a Path,
}

/// A package's per-package results.
#[derive(Default)]
struct Found {
    changes: Option<Vec<String>>,
    unpushed: Option<String>,
    version: Option<(Pin, Pin)>,
}

/// `StatusCommand::doExecute` on `installed` (installed.json's packages), whose `install-path`s are relative to
/// `vendor/composer`. The packages are checked in parallel; the results keep installed.json's order.
pub fn status(vendor: &Path, installed: &[LockedPackage], sources: &Sources) -> Status {
    let found: Vec<(PathBuf, Found)> = (installed.par_iter())
        .filter_map(|p| {
            let path = p.get("install-path").and_then(Value::as_str)?;
            let target = normalize(&vendor.join("composer").join(path));
            let found = check(p, &target, sources);
            Some((target, found))
        })
        .collect();
    let mut status = Status::default();
    for (target, found) in found {
        if let Some(c) = found.changes {
            status.changes.push((target.clone(), c));
        }
        if let Some(u) = found.unpushed {
            status.unpushed.push((target.clone(), u));
        }
        if let Some((before, now)) = found.version {
            status.versions.push((target, before, now));
        }
    }
    status
}

/// Composer's downloaders by type, in the order `Factory::createDownloadManager` sets them: the class, and whether it
/// installs a `source` or a `dist`.
const DOWNLOADERS: [(&str, &str, &str); 13] = [
    ("git", "GitDownloader", "source"),
    ("svn", "SvnDownloader", "source"),
    ("fossil", "FossilDownloader", "source"),
    ("hg", "HgDownloader", "source"),
    ("perforce", "PerforceDownloader", "source"),
    ("zip", "ZipDownloader", "dist"),
    ("rar", "RarDownloader", "dist"),
    ("tar", "TarDownloader", "dist"),
    ("gzip", "GzipDownloader", "dist"),
    ("xz", "XzDownloader", "dist"),
    ("phar", "PharDownloader", "dist"),
    ("file", "FileDownloader", "dist"),
    ("path", "PathDownloader", "dist"),
];

/// `DownloadManager::getDownloaderForPackage`, which `StatusCommand` asks for each package of the local repository
/// (`getCanonicalPackages`: each name once, an alias as its package) before it looks at the files: Composer stops at
/// the first whose installation source names no downloader of that kind. A metapackage has none to ask for.
pub fn downloaders<'a>(packages: impl IntoIterator<Item = View<'a>>) -> Result<()> {
    let mut seen: Vec<&str> = vec![];
    for view in packages {
        let package = view.package;
        if package.alias_of.is_some() || seen.contains(&package.name.as_str()) {
            continue;
        }
        seen.push(&package.name);
        if package.kind == "metapackage" {
            continue;
        }
        // A package as PHP prints it: `getUniqueName`.
        let unique = format!("{}-{}", package.name, package.version);
        let Some(source @ ("dist" | "source")) =
            (view.data.get("installation-source")).and_then(Value::as_str)
        else {
            bail!("Package {unique} does not have an installation source set");
        };
        let Some(kind) = (view.data.get(source))
            .and_then(|d| d.get("type"))
            .and_then(Value::as_str)
        else {
            bail!(
                "Composer\\Downloader\\DownloadManager::getDownloader(): Argument #1 ($type) must be of type string, null given"
            );
        };
        let kind = kind.to_ascii_lowercase();
        let Some((_, class, installs)) = DOWNLOADERS.iter().find(|d| d.0 == kind) else {
            let types: Vec<&str> = DOWNLOADERS.iter().map(|d| d.0).collect();
            bail!(
                "Unknown downloader type: {kind}. Available types: {}.",
                types.join(", ")
            );
        };
        if *installs != source {
            bail!(
                "Downloader \"Composer\\Downloader\\{class}\" is a {installs} type downloader and can not be used to download {source} for package {unique}"
            );
        }
    }
    Ok(())
}

/// `path` with its `..` and `.` folded away, as Composer's `getInstallPath` names it.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn check(p: &LockedPackage, target: &Path, sources: &Sources) -> Found {
    let source = p.get("installation-source").and_then(Value::as_str);
    let kind = |k: &str| {
        (p.get(k).and_then(|d| d.get("type")))
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let mut found = Found::default();
    match (source, kind("dist"), kind("source")) {
        (Some("dist"), dist @ ("zip" | "tar" | "path"), _) => {
            let mut lines = vec![];
            if std::fs::symlink_metadata(target).is_ok_and(|m| m.file_type().is_symlink()) {
                lines.push(format!("{} is a symbolic link.", target.display()));
            }
            match dist_changes(p, dist, target, sources) {
                Ok(c) if !c.is_empty() => lines = c,
                Ok(_) => {}
                Err(e) => lines = vec![format!("Failed to detect changes: {e:#}")],
            }
            found.changes = (!lines.is_empty()).then_some(lines);
            if dist == "path" {
                let reference = (p.dist())
                    .and_then(|d| d.get("reference"))
                    .and_then(Value::as_str);
                found.version = moved(p, target, reference);
            }
        }
        (Some("source"), _, "git") => {
            if target.join(".git").is_dir() {
                found.changes = git(target, &["status", "--porcelain", "--untracked-files=no"])
                    .filter(|s| !s.is_empty())
                    .map(|s| s.lines().map(String::from).collect());
                found.unpushed = unpushed(target);
            }
            let reference =
                (p.get("source").and_then(|s| s.get("reference"))).and_then(Value::as_str);
            found.version = moved(p, target, reference);
        }
        _ => {}
    }
    found
}

/// The changes of a dist install: against its source directory for a path package, else against the archive's
/// files.
fn dist_changes(
    p: &LockedPackage,
    dist: &str,
    target: &Path,
    sources: &Sources,
) -> Result<Vec<String>> {
    if !target.exists() {
        return Ok(vec![]);
    }
    let (installed, _) = tree(target)?;
    if dist == "path" {
        let url = (p.dist().and_then(|d| d.get("url")))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let (reference, _) = tree(&sources.root.join(url))?;
        return Ok(compare(&reference, &installed)?);
    }
    // The store's entry, when nothing in it was modified after it was stored: a file edited in place through a
    // hardlink in vendor/ changed the store too, which then can't say what the archive held.
    if let (Some(cache), Some(key)) = (sources.cache, Store::key(p))
        && let Some(entry) = Store::entry(cache, &key)
        && let Ok(stored) = std::fs::metadata(&entry).and_then(|m| m.modified())
        && let Ok((reference, newest)) = tree(&entry)
        && newest.is_none_or(|n| n <= stored)
    {
        return Ok(compare(&reference, &installed)?);
    }
    let (bytes, _) = sources.fetcher.archive(&p.0)?;
    let scratch = std::env::temp_dir().join(format!(
        "pun-status-{}-{}",
        std::process::id(),
        crate::php::sha1(target.as_os_str().as_encoded_bytes())
    ));
    let into = scratch.join("package");
    let result = unpack(dist, &bytes, &into)
        .and_then(|()| tree(&into).context("reading the archive's files"))
        .and_then(|(reference, _)| Ok(compare(&reference, &installed)?));
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

/// Runs git in `dir` as Composer does (`GitUtil::cleanEnv`); its trimmed output when it succeeds.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = crate::env::apply(&mut Command::new("git"))
        .args(args)
        .current_dir(dir)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_ASKPASS")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `GitDownloader::getUnpushedChanges`: the commits of the checked-out branch that no remote branch of its name
/// has, after a `git fetch --all` when there are some.
pub(crate) fn unpushed(dir: &Path) -> Option<String> {
    let mut refs = git(dir, &["show-ref", "--head", "-d"])?;
    let head = (refs.lines())
        .find_map(|l| l.strip_suffix(" HEAD"))
        .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?
        .to_string();
    let candidates: Vec<String> = (refs.lines())
        .filter_map(|l| l.strip_prefix(&format!("{head} refs/heads/")))
        .map(String::from)
        .collect();
    let mut branch = candidates.first()?.clone();
    let mut changes = None;
    for attempt in 0..=1 {
        let mut remotes = vec![];
        for candidate in &candidates {
            let suffix = format!("/{candidate}");
            let found: Vec<String> = (refs.lines())
                .filter_map(|l| l.split_once(" refs/remotes/").map(|(_, r)| r))
                .filter(|r| r.ends_with(&suffix) && !r[..r.len() - suffix.len()].contains('/'))
                .map(String::from)
                .collect();
            if !found.is_empty() {
                branch.clone_from(candidate);
                remotes = found;
                break;
            }
        }
        if remotes.is_empty() {
            changes = Some(format!(
                "Branch {branch} could not be found on any remote and appears to be unpushed"
            ));
        } else {
            changes = None;
            for remote in &remotes {
                let diff = git(
                    dir,
                    &[
                        "diff",
                        "--name-status",
                        &format!("{remote}...{branch}"),
                        "--",
                    ],
                )?;
                if changes
                    .as_ref()
                    .is_none_or(|c: &String| diff.len() < c.len())
                {
                    changes = Some(diff);
                }
            }
        }
        if changes.as_ref().is_some_and(|c| !c.is_empty()) && attempt == 0 {
            git(dir, &["fetch", "--all"]);
            refs = git(dir, &["show-ref", "--head", "-d"])?;
        }
        if changes.as_ref().is_none_or(String::is_empty) {
            break;
        }
    }
    changes.filter(|c| !c.is_empty())
}

/// `VersionGuesser::guessGitVersion`'s commit and pretty version of the checkout at `dir`: the current branch's
/// head as `dev-<branch>` (`<x>.x-dev` for a version branch), or a detached head by its exact tag, else as
/// `dev-<commit>`.
fn guess(dir: &Path) -> Option<(String, String)> {
    let branches = git(dir, &["branch", "-a", "--no-color", "--no-abbrev", "-v"])?;
    let current = branches.lines().find_map(|l| l.strip_prefix("* "))?;
    let detached = current.starts_with("(no branch)")
        || current.starts_with("(detached ")
        || current.starts_with("(HEAD detached at");
    let (name, rest) = if detached {
        let end = current.find(')')? + 1;
        (&current[..end], current[end..].trim_start())
    } else {
        current.split_once(' ')?
    };
    let commit = rest.split_whitespace().next()?.to_string();
    if detached {
        let tag = git(dir, &["describe", "--exact-match", "--tags"]);
        return Some((
            commit.clone(),
            tag.unwrap_or_else(|| format!("dev-{commit}")),
        ));
    }
    let normalized = crate::version::normalize_branch(name);
    let pretty = if normalized.starts_with("dev-") {
        format!("dev-{name}")
    } else {
        normalized.replace(".9999999", ".x")
    };
    Some((commit, pretty))
}

/// A checkout at `dir` whose commit is not the locked `reference` (nor its version is): the version and reference
/// before, and now.
fn moved(p: &LockedPackage, dir: &Path, reference: Option<&str>) -> Option<(Pin, Pin)> {
    let reference = reference.filter(|r| !r.is_empty())?;
    if !dir.exists() {
        return None;
    }
    let (commit, pretty) = guess(dir)?;
    (commit != reference && pretty != reference).then(|| {
        (
            (p.version().to_string(), reference.to_string()),
            (pretty, commit),
        )
    })
}
