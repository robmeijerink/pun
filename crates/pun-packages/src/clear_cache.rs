//! `composer clear-cache` (Composer 2.11.2's `ClearCacheCommand`, with its `Cache` and the parts of Symfony's `Finder`
//! that `Cache` uses): each of Composer's cache directories emptied, or with `--gc` garbage-collected.

use crate::composer_config::{Config, intval, php_string};
use crate::error::Result;
use crate::manifest_edit::Php;
use std::path::{Path, PathBuf};

/// The directory names Symfony's `Finder` leaves out by default (`ignoreVCS`), at any depth.
const VCS: [&str; 9] = [
    ".svn",
    "_svn",
    "CVS",
    "_darcs",
    ".arch-params",
    ".monotone",
    ".bzr",
    ".git",
    ".hg",
];

/// `ClearCacheCommand::execute` with `config` at `now`: the cache directories (`cache-vcs-dir`, `cache-repo-dir`,
/// `cache-files-dir`, then `cache-dir`, which `gc` leaves out) emptied, or garbage-collected, and what it says of each.
/// A directory `/dev/null` names (`--no-cache`), one that doesn't exist, and one Pun can't write unless
/// `cache-read-only`, are left alone, saying so; `cache-read-only` leaves every one but the VCS mirrors' alone.
pub fn run(config: &mut Config, gc: bool, now: i64) -> Result<Vec<String>> {
    let mut said = vec![];
    let read_only = config.flag("cache-read-only")?;
    for key in [
        "cache-vcs-dir",
        "cache-repo-dir",
        "cache-files-dir",
        "cache-dir",
    ] {
        if key == "cache-dir" && gc {
            continue;
        }
        let path = config.text(key)?.unwrap_or_default();
        if !usable(&path) {
            said.push(format!("Cache is not enabled ({key}): {path}"));
            continue;
        }
        let Ok(root) = std::fs::canonicalize(&path) else {
            said.push(format!("Cache directory does not exist ({key}): {path}"));
            continue;
        };
        let shown = root.display();
        // `Cache::isEnabled`: a cache it may write must be writable.
        if !read_only && rustix::fs::access(&root, rustix::fs::Access::WRITE_OK).is_err() {
            said.push(format!("Cannot create cache directory {shown}/, or directory is not writable. Proceeding without cache. See also cache-read-only config if your filesystem is read-only."));
            said.push(format!("Cache is not enabled ({key}): {shown}"));
            continue;
        }
        if gc {
            said.push(format!("Garbage-collecting cache ({key}): {shown}"));
            match key {
                "cache-files-dir" if !read_only => {
                    let ttl = number(&config.get("cache-files-ttl", false)?);
                    let size = number(&config.get("cache-files-maxsize", false)?);
                    collect(&root, ttl, size, now);
                }
                "cache-repo-dir" if !read_only => {
                    collect(
                        &root,
                        number(&config.get("cache-ttl", false)?),
                        1 << 30,
                        now,
                    );
                }
                // `gcVcsCache` doesn't look at `cache-read-only`.
                "cache-vcs-dir" => {
                    collect_vcs(&root, number(&config.get("cache-ttl", false)?), now);
                }
                _ => {}
            }
        } else {
            said.push(format!("Clearing cache ({key}): {shown}"));
            if !read_only {
                empty(&root);
            }
        }
    }
    said.push(
        if gc {
            "All caches garbage-collected."
        } else {
            "All caches cleared."
        }
        .into(),
    );
    Ok(said)
}

/// `Cache::isUsable`: a path through `/dev/null` (or Windows' `nul`, `$null`) names no cache.
fn usable(path: &str) -> bool {
    static NULL: std::sync::LazyLock<pcre2::bytes::Regex> = std::sync::LazyLock::new(|| {
        pcre2::bytes::Regex::new(r"(^|[\\/])(\$null|nul|NUL|/dev/null)([\\/]|$)")
            .expect("valid pattern")
    });
    !NULL.is_match(path.as_bytes()).unwrap_or(false)
}

/// An integer setting, as PHP's `(int)` reads what `Config::get` gives.
fn number(value: &Php) -> i64 {
    intval(&php_string(value))
}

/// When `path` was last changed, or last read with `accessed`, in seconds since the epoch.
fn time(path: &Path, accessed: bool) -> i64 {
    let at =
        std::fs::metadata(path).and_then(|m| if accessed { m.accessed() } else { m.modified() });
    (at.ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs().cast_signed())
}

/// Whether `Finder`'s defaults leave the entry `name` out: a dot file or directory (`ignoreDotFiles`), or a VCS
/// directory (`ignoreVCS`).
fn ignored(name: &str, dir: bool) -> bool {
    (name.starts_with('.') && name.len() > 1) || (dir && VCS.contains(&name))
}

/// The files `Finder::create()->in($root)->files()` finds: every one below `root`, symlinked directories not entered,
/// what `ignored` leaves out skipped.
fn files(root: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let (path, name) = (
            entry.path(),
            entry.file_name().to_string_lossy().into_owned(),
        );
        let real_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        if ignored(&name, path.is_dir()) {
            continue;
        }
        if real_dir {
            found.extend(files(&path));
        } else if path.is_file() {
            found.push(path);
        }
    }
    found
}

/// `Filesystem::size`: the bytes of every file below `path` (dot files too), symlinked directories not entered.
fn size(path: &Path) -> i64 {
    (std::fs::read_dir(path).into_iter().flatten().flatten())
        .map(|entry| {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                size(&path)
            } else {
                std::fs::metadata(&path)
                    .ok()
                    .filter(std::fs::Metadata::is_file)
                    .map_or(0, |m| m.len().cast_signed())
            }
        })
        .sum()
}

/// `Cache::gc`: the files last changed `ttl` seconds or more before `now` go, then, while the directory holds more than
/// `max` bytes, the files least recently read.
fn collect(root: &Path, ttl: i64, max: i64, now: i64) {
    for file in files(root) {
        if time(&file, false) <= now - ttl {
            let _ = std::fs::remove_file(&file);
        }
    }
    let mut total = size(root);
    if total <= max {
        return;
    }
    let mut by_access: Vec<(i64, PathBuf)> = (files(root).into_iter())
        .map(|file| (time(&file, true), file))
        .collect();
    by_access.sort_by_key(|(accessed, _)| *accessed);
    for (_, file) in by_access {
        if total <= max {
            break;
        }
        total -= std::fs::metadata(&file).map_or(0, |m| m.len().cast_signed());
        let _ = std::fs::remove_file(&file);
    }
}

/// `Cache::gcVcsCache`: the mirrors (the directories right below `root`) last changed `ttl` seconds or more before
/// `now` go.
fn collect_vcs(root: &Path, ttl: i64, now: i64) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let (path, name) = (
            entry.path(),
            entry.file_name().to_string_lossy().into_owned(),
        );
        if path.is_dir() && !ignored(&name, true) && time(&path, false) <= now - ttl {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

/// `Filesystem::emptyDirectory`: everything in `root` goes, dot files and VCS directories too; `root` stays.
fn empty(root: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let path = entry.path();
        let _ = if entry.file_type().is_ok_and(|t| t.is_dir()) {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::time::{Duration, SystemTime};

    const DAY: u64 = 86_400;

    /// A file of `size` bytes last changed `changed` days ago and last read `read` days ago, or a directory's times.
    fn age(path: &Path, changed: u64, read: u64) {
        let now = SystemTime::now();
        let times = std::fs::FileTimes::new()
            .set_modified(now - Duration::from_secs(changed * DAY))
            .set_accessed(now - Duration::from_secs(read * DAY));
        let file = if path.is_dir() {
            std::fs::File::open(path)
        } else {
            std::fs::File::options().write(true).open(path)
        };
        file.unwrap().set_times(times).unwrap();
    }

    /// The cache of the oracle runs: old and new files, dot files and a VCS directory, repository metadata, mirrors.
    fn layout(cache: &Path) {
        let file = |rel: &str, size: usize, changed: u64, read: u64| {
            let path = cache.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![b'x'; size]).unwrap();
            age(&path, changed, read);
        };
        file("files/acme/a/old.zip", 100, 200, 200);
        file("files/acme/a/new.zip", 600, 1, 50);
        file("files/acme/b/new2.zip", 600, 1, 10);
        file("files/.hidden-old", 10, 200, 200);
        file("files/CVS/old", 10, 200, 200);
        file("files/acme/.dot/old", 10, 200, 200);
        file(
            "repo/https---repo.packagist.org/provider-old.json",
            50,
            200,
            200,
        );
        file(
            "repo/https---repo.packagist.org/provider-new.json",
            50,
            1,
            1,
        );
        file("repo/.old", 5, 200, 200);
        for mirror in ["mirror-old", "mirror-new", ".git", ".hidden"] {
            file(&format!("vcs/{mirror}/HEAD"), 5, 1, 1);
        }
        for (mirror, days) in [
            ("mirror-old", 200),
            ("mirror-new", 1),
            (".git", 200),
            (".hidden", 200),
        ] {
            age(&cache.join("vcs").join(mirror), days, days);
        }
        file("other/thing.txt", 5, 1, 1);
        file(".top-dot", 5, 1, 1);
    }

    /// Every path below `dir`, directories too, sorted.
    fn tree(dir: &Path) -> Vec<String> {
        let mut out = vec![];
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            out.push(
                path.strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
            if path.is_dir() {
                out.extend(
                    tree(&path)
                        .into_iter()
                        .map(|p| format!("{}/{p}", entry.file_name().to_string_lossy())),
                );
            }
        }
        out.sort();
        out
    }

    /// A directory of its own for `name`, by its real path.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pun-clear-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    /// `clear-cache` (with `gc`, `--gc`) run in `dir` with the project's `settings`.
    fn clear(dir: &Path, settings: &Value, gc: bool) -> Vec<String> {
        let now = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .cast_signed();
        let manifest = json!({"config": settings});
        let mut config = Config::of_project(
            dir,
            manifest.as_object(),
            None,
            None,
            None,
            std::rc::Rc::new(|_| None),
        );
        run(&mut config, gc, now).unwrap()
    }

    /// Composer 2.11.2's `clear-cache` on the same cache (its own run, the trees it left and what it said): a clear
    /// empties every directory; `--gc` keeps dot files and VCS directories, takes the files and the mirrors past the
    /// ttl, then the least recently read files past `cache-files-maxsize`; `cache-read-only` leaves all but the
    /// mirrors.
    #[test]
    fn clears_as_composer() {
        let dir = scratch("run");
        let cache = dir.join("cache");
        let run = |settings: Value, gc: bool| clear(&dir, &settings, gc);
        let settings = json!({"cache-dir": cache});
        let shown = cache.display();

        layout(&cache);
        assert_eq!(
            run(settings.clone(), false),
            [
                format!("Clearing cache (cache-vcs-dir): {shown}/vcs"),
                format!("Clearing cache (cache-repo-dir): {shown}/repo"),
                format!("Clearing cache (cache-files-dir): {shown}/files"),
                format!("Clearing cache (cache-dir): {shown}"),
                "All caches cleared.".to_string(),
            ]
        );
        assert!(tree(&cache).is_empty());

        let kept = [
            ".top-dot",
            "files",
            "files/.hidden-old",
            "files/CVS",
            "files/CVS/old",
            "files/acme",
            "files/acme/.dot",
            "files/acme/.dot/old",
            "files/acme/a",
            "files/acme/a/new.zip",
            "files/acme/b",
            "files/acme/b/new2.zip",
            "other",
            "other/thing.txt",
            "repo",
            "repo/.old",
            "repo/https---repo.packagist.org",
            "repo/https---repo.packagist.org/provider-new.json",
            "vcs",
            "vcs/.git",
            "vcs/.git/HEAD",
            "vcs/.hidden",
            "vcs/.hidden/HEAD",
            "vcs/mirror-new",
            "vcs/mirror-new/HEAD",
        ];
        layout(&cache);
        assert_eq!(
            run(settings, true),
            [
                format!("Garbage-collecting cache (cache-vcs-dir): {shown}/vcs"),
                format!("Garbage-collecting cache (cache-repo-dir): {shown}/repo"),
                format!("Garbage-collecting cache (cache-files-dir): {shown}/files"),
                "All caches garbage-collected.".to_string(),
            ]
        );
        assert_eq!(tree(&cache), kept);

        std::fs::remove_dir_all(&cache).unwrap();
        layout(&cache);
        run(
            json!({"cache-dir": cache, "cache-files-maxsize": "700", "cache-ttl": 100 * DAY}),
            true,
        );
        let without = |gone: &[&str]| -> Vec<&str> {
            kept.iter().copied().filter(|p| !gone.contains(p)).collect()
        };
        assert_eq!(tree(&cache), without(&["files/acme/a/new.zip"]));

        std::fs::remove_dir_all(&cache).unwrap();
        layout(&cache);
        run(json!({"cache-dir": cache, "cache-read-only": true}), true);
        let mut read_only = kept.to_vec();
        read_only.extend([
            "files/acme/a/old.zip",
            "repo/https---repo.packagist.org/provider-old.json",
        ]);
        read_only.sort_unstable();
        assert_eq!(tree(&cache), read_only);
        assert_eq!(
            run(json!({"cache-dir": cache, "cache-read-only": true}), false).len(),
            5
        );
        assert_eq!(tree(&cache), read_only);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Composer 2.11.2's `clear-cache` (its own run): a cache `/dev/null` names (`--no-cache`), one that doesn't
    /// exist, and one that can't be written are left alone, saying so; clearing `cache-dir` still takes what is in it.
    #[test]
    fn leaves_caches_alone_as_composer() {
        let dir = scratch("alone");
        let cache = dir.join("cache");
        let run = |settings: Value, gc: bool| clear(&dir, &settings, gc);
        let settings = json!({"cache-dir": cache});
        let shown = cache.display();
        assert_eq!(
            run(json!({"cache-dir": "/dev/null"}), false),
            [
                "Cache is not enabled (cache-vcs-dir): /dev/null/vcs",
                "Cache is not enabled (cache-repo-dir): /dev/null/repo",
                "Cache is not enabled (cache-files-dir): /dev/null/files",
                "Cache is not enabled (cache-dir): /dev/null",
                "All caches cleared.",
            ]
        );

        std::fs::create_dir_all(cache.join("repo")).unwrap();
        std::fs::set_permissions(
            cache.join("repo"),
            std::os::unix::fs::PermissionsExt::from_mode(0o555),
        )
        .unwrap();
        assert_eq!(
            run(settings, false),
            [
                format!("Cache directory does not exist (cache-vcs-dir): {shown}/vcs"),
                format!(
                    "Cannot create cache directory {shown}/repo/, or directory is not writable. Proceeding without cache. See also cache-read-only config if your filesystem is read-only."
                ),
                format!("Cache is not enabled (cache-repo-dir): {shown}/repo"),
                format!("Cache directory does not exist (cache-files-dir): {shown}/files"),
                format!("Clearing cache (cache-dir): {shown}"),
                "All caches cleared.".to_string(),
            ]
        );
        // Clearing `cache-dir` took the unwritable directory with it, as Composer's does.
        assert!(!cache.join("repo").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
