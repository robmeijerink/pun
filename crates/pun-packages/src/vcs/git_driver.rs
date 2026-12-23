//! `GitDriver`: a repository read with git alone, through a mirror in Composer's cache or, for a local path, in place.

use super::git::{self, Output, Remote, URL, captures, refuse, run, sanitize};
use super::{Driver, Info, InfoCache, cache_name, composer_json, is_local, name_of, platform_path};
use crate::error::{Result, bail};
use crate::fetch::Fetcher;
use crate::resolver::locker::from_unix;
use indexmap::IndexMap;
use pcre2::bytes::Regex;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::LazyLock;

pub(super) struct GitDriver {
    url: String,
    dir: PathBuf,
    root: String,
    tags: IndexMap<String, String>,
    branches: IndexMap<String, String>,
    cache: InfoCache,
}

/// `GitDriver::supports`: whether git reads `url`, by its address or, for a local path, as a repository; `deep` asks
/// the server.
pub(super) fn supports(fetcher: &Fetcher, url: &str, deep: bool) -> Result<bool> {
    static GIT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(^git://|\.git/?$|git(?:olite)?@|//git\.|//github.com/)")
            .expect("valid pattern")
    });
    if GIT.is_match(url.as_bytes())? {
        return Ok(true);
    }
    if let Some(dir) = git::local_path(url, &fetcher.vcs.root) {
        if !dir.is_dir() {
            return Ok(false);
        }
        let out = run(&dir, &["tag"])?;
        if out.ok {
            return Ok(true);
        }
        git::check_owner(&out, &dir)?;
    }
    if !deep {
        return Ok(false);
    }
    fetcher.prohibited(url)?;
    let list: &[&[&str]] = &[&["ls-remote", "--heads", "--", URL]];
    let found = Remote { fetcher }.run(list, url, &std::env::temp_dir(), false);
    Ok(found.is_ok())
}

impl GitDriver {
    /// `GitDriver::initialize`.
    pub(super) fn open(fetcher: &Fetcher, url: &str) -> Result<GitDriver> {
        static DOT_GIT: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"[\\/]\.git/?$").expect("valid pattern"));
        refuse(url)?;
        let settings = &fetcher.vcs;
        let remote = Remote { fetcher };
        let (url, dir, cache_url, fresh) = if is_local(url) {
            let url = platform_path(url);
            let at = DOT_GIT
                .find(url.as_bytes())?
                .map_or(url.len(), |m| m.start());
            let url = &url[..at];
            let dir = settings.root.join(url);
            if !dir.is_dir() {
                bail!(
                    "Failed to read package information from {} as the path does not exist",
                    sanitize(url)
                );
            }
            let real = std::fs::canonicalize(&dir)?;
            (url, dir, real.to_string_lossy().into_owned(), true)
        } else {
            let dir = remote.mirror(url)?;
            let new = !dir.is_dir();
            let lock = git::lock(&dir);
            let _held = lock.lock().expect("the mirror");
            let synced = remote.sync(url, &dir)?;
            if !synced && !dir.is_dir() {
                bail!(
                    "Failed to clone {} to read package information from it",
                    sanitize(url)
                );
            }
            // Since git 2.48, an update of a mirror moves its HEAD to the remote's.
            let fresh = synced && (new || git::version().is_some_and(|v| v >= (2, 48)));
            (url, dir, url.to_string(), fresh)
        };
        let shown = run(&dir, &["show-ref", "--tags", "--dereference"])?;
        git::check_owner(&shown, &dir)?;
        let tags = tags(&shown);
        let branches = branches(&run(&dir, &["branch", "--no-color", "--no-abbrev", "-v"])?);
        let asked = if fresh {
            None
        } else {
            default_branch(&remote, url, &dir)
        };
        let root = match asked {
            Some(root) => root,
            None => current(&run(&dir, &["branch", "--no-color"])?),
        };
        Ok(GitDriver {
            url: url.into(),
            dir,
            root,
            tags,
            branches,
            cache: InfoCache::new(settings, &[&cache_name(&cache_url)]),
        })
    }

    fn read(&self, identifier: &str) -> Info {
        refuse(identifier)?;
        let file = run(&self.dir, &["show", &format!("{identifier}:composer.json")])?;
        if file.stdout.trim_ascii().is_empty() {
            return Ok(None);
        }
        composer_json(&file.stdout, identifier, || {
            // The second line, below git's own `commit <id>`, which `--no-commit-header` drops since git 2.33.
            let out = run(&self.dir, &["rev-list", "-n1", "--format=%at", identifier])?;
            let time = out.lines().last().and_then(|t| t.parse().ok());
            Ok(time.map(from_unix))
        })
    }
}

/// `getTags`: an annotated tag's commit takes the tag object's place.
fn tags(out: &Output) -> IndexMap<String, String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([a-f0-9]{40}) refs/tags/(\S+?)(\^\{\})?$").expect("valid pattern")
    });
    (out.lines().iter())
        .filter_map(|l| {
            let c = captures(&TAG, l)?;
            Some((c[2].clone()?, c[1].clone()?))
        })
        .collect()
}

fn branches(out: &Output) -> IndexMap<String, String> {
    static HEAD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^ *[^/]+/HEAD ").expect("valid pattern"));
    static BRANCH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\* )? *(\S+) *([a-f0-9]+)(?: .*)?$").expect("valid pattern")
    });
    (out.lines().iter())
        .filter(|l| !HEAD.is_match(l.as_bytes()).unwrap_or(false))
        .filter_map(|l| {
            let c = captures(&BRANCH, l)?;
            Some((c[1].clone()?, c[2].clone()?))
        })
        .filter(|(name, _)| !name.starts_with('-'))
        .collect()
}

/// The branch HEAD names; `master` when it names none.
fn current(out: &Output) -> String {
    static CURRENT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\* +(\S+)").expect("valid pattern"));
    let lines = out.lines();
    if lines.iter().any(|l| l == "* master") {
        return "master".into();
    }
    (lines.iter().find_map(|l| captures(&CURRENT, l)?[1].clone()))
        .unwrap_or_else(|| "master".into())
}

/// `getMirrorDefaultBranch`: the remote's HEAD, for a mirror whose own may be out of date.
pub(super) fn default_branch(remote: &Remote, url: &str, dir: &std::path::Path) -> Option<String> {
    if !matches!(super::network_off().as_str(), "" | "0") {
        return None;
    }
    let commands: &[&[&str]] = &[
        &["remote", "set-url", "origin", "--", URL],
        &["remote", "show", "origin"],
    ];
    let out = remote.run(commands, url, dir, false);
    let clean = git::strip_credentials(url);
    run(dir, &["remote", "set-url", "origin", "--", &clean]).ok()?;
    (out.ok()?.lines().iter())
        .find_map(|l| l.trim().strip_prefix("HEAD branch: ").map(str::to_string))
}

impl Driver for GitDriver {
    fn root(&self) -> &str {
        &self.root
    }

    fn tags(&self) -> &IndexMap<String, String> {
        &self.tags
    }

    fn branches(&self) -> &IndexMap<String, String> {
        &self.branches
    }

    fn info(&self, identifier: &str) -> Info {
        self.cache.info(identifier, || self.read(identifier))
    }

    fn root_name(&self) -> Result<Option<String>> {
        name_of(self.info(&self.root))
    }

    fn source(&self, identifier: &str) -> Value {
        json!({"type": "git", "url": self.url, "reference": identifier})
    }

    fn dist(&self, _identifier: &str) -> Value {
        Value::Null
    }
}
