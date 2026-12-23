//! `GitDownloader`: a package installed from its git source, for one that has no dist archive.

use super::git::{
    self, Remote, URL, branch_of, captures, refuse, run, sanitize, strip_credentials,
};
use super::{is_local, network_off};
use crate::error::{Error, Result, bail};
use crate::fetch::Fetcher;
use crate::lock::LockedPackage;
use pcre2::bytes::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A package's git source, checked before git sees any of it.
struct Source {
    /// The address git clones: the lock's, or the real path of a local one.
    url: String,
    /// The address the lock has.
    locked: String,
    reference: String,
    version: String,
}

impl Source {
    fn of(package: &LockedPackage, base: &Path) -> Result<Source> {
        let get =
            |key: &str| (package.get("source").and_then(|s| s.get(key))).and_then(Value::as_str);
        let kind = get("type").unwrap_or("none");
        if kind != "git" {
            bail!(
                "it has no dist archive, and installing from {kind} sources is not supported yet"
            );
        }
        let (Some(locked), Some(reference)) =
            (get("url"), get("reference").filter(|r| !r.is_empty()))
        else {
            bail!("its source has no url or no reference");
        };
        refuse(locked)?;
        refuse(reference)?;
        Ok(Source {
            url: real_url(locked, base)?,
            locked: locked.into(),
            reference: reference.into(),
            version: package.version().into(),
        })
    }

    /// Brings the mirror in Composer's cache up to the locked commit; its path when it has it, none for a local
    /// repository, which is cloned as it is.
    fn mirror(&self, remote: &Remote) -> Result<Option<PathBuf>> {
        if is_local(&self.url) || remote.fetcher.vcs.vcs_cache.is_none() {
            return Ok(None);
        }
        let dir = remote.mirror(&self.url)?;
        let lock = git::lock(&dir);
        let _held = lock.lock().expect("the mirror");
        let has = remote.has(&self.url, &dir, &self.reference, &self.version)?;
        Ok(has.then_some(dir))
    }
}

/// `VcsDownloader::prepareUrls`: a local path absolute and resolved, as git's remotes keep it.
fn real_url(url: &str, base: &Path) -> Result<String> {
    if !is_local(url) {
        return Ok(url.into());
    }
    let (scheme, path) = match url.strip_prefix("file://") {
        Some(path) => ("file://", path),
        None => ("", url),
    };
    let path = std::fs::canonicalize(base.join(git::url_decode(path)))
        .map_err(|e| Error::msg(format!("its source {url} can't be opened: {e}")))?;
    Ok(format!("{scheme}{}", path.to_string_lossy()))
}

/// Runs a command in a checkout, and fails when it does.
fn must(dir: &Path, args: &[&str]) -> Result<String> {
    let out = run(dir, args)?;
    if !out.ok {
        bail!(
            "{}",
            sanitize(&format!("git {}: {}", args.join(" "), out.stderr.trim()))
        );
    }
    Ok(out.text())
}

/// Only fetches what `package` needs into Composer's cache, for `--download-only`.
pub(crate) fn fetch(fetcher: &Fetcher, package: &LockedPackage, base: &Path) -> Result<()> {
    Source::of(package, base)?.mirror(&Remote { fetcher })?;
    Ok(())
}

/// `doInstall`, or `doUpdate` when `checkout` says `target` is the package's own checkout: `target` at the locked
/// commit, on the branch the version names, with the remotes `origin` and `composer`. An update keeps what the
/// checkout holds besides.
pub(crate) fn install(
    fetcher: &Fetcher,
    package: &LockedPackage,
    target: &Path,
    base: &Path,
    checkout: bool,
) -> Result<()> {
    let source = Source::of(package, base)?;
    let remote = Remote { fetcher };
    let mirror = source.mirror(&remote)?;
    if mirror.is_none() && !matches!(network_off().as_str(), "" | "0") {
        bail!(
            "the locked commit is not in the cache, and the network is off (COMPOSER_DISABLE_NETWORK)"
        );
    }
    let clean = strip_credentials(&source.url);
    let cached = mirror.as_ref().map(|m| format!("{}/", m.display()));
    let path = target.to_string_lossy();
    if checkout {
        let commit = format!("{}^{{commit}}", source.reference);
        if !run(target, &["rev-parse", "--quiet", "--verify", &commit])?.ok {
            if let Some(cached) = &cached {
                must(target, &["remote", "set-url", "composer", "--", cached])?;
                must(target, &["fetch", "composer"])?;
                must(target, &["fetch", "--tags", "composer"])?;
            } else {
                let fetch: &[&[&str]] = &[
                    &["remote", "set-url", "composer", "--", URL],
                    &["fetch", "composer"],
                    &["fetch", "--tags", "composer"],
                ];
                remote.run(fetch, &source.url, target, false)?;
            }
        }
        must(target, &["remote", "set-url", "composer", "--", &clean])?;
        update_to_commit(target, &source)?;
        let origin = remote_url(target, "origin")?;
        if origin == remote_url(target, "composer")? && origin.as_ref() != Some(&source.locked) {
            set_origin(fetcher, target, &source.locked)?;
        }
        return Ok(());
    }
    crate::fetch::remove(target)?;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if let Some(cached) = &cached {
        let clone = [
            "clone",
            "--no-checkout",
            "--dissociate",
            "--reference",
            cached,
        ];
        let clone: Vec<&str> = clone.into_iter().chain(["--", cached, &path]).collect();
        let parent = target.parent().unwrap_or(base);
        must(parent, &clone)?;
        must(target, &["remote", "set-url", "origin", "--", &clean])?;
        must(target, &["remote", "add", "composer", "--", &clean])?;
    } else {
        let clone: &[&[&str]] = &[
            &["clone", "--no-checkout", "--", URL, &path],
            &["remote", "add", "composer", "--", URL],
            &["fetch", "composer"],
        ];
        remote.run(clone, &source.url, target, true)?;
        must(target, &["remote", "set-url", "origin", "--", &clean])?;
        must(target, &["remote", "set-url", "composer", "--", &clean])?;
    }
    if source.url == source.locked {
        set_push_url(fetcher, target, &source.url)?;
    } else {
        set_origin(fetcher, target, &source.locked)?;
    }
    update_to_commit(target, &source)
}

fn remote_url(target: &Path, name: &str) -> Result<Option<String>> {
    let out = run(target, &["config", &format!("remote.{name}.url")])?;
    Ok(out.ok.then(|| out.text().trim().to_string()))
}

/// `updateOriginUrl`: the remote as the lock spells it, less any login.
fn set_origin(fetcher: &Fetcher, target: &Path, url: &str) -> Result<()> {
    must(
        target,
        &["remote", "set-url", "origin", "--", &strip_credentials(url)],
    )?;
    set_push_url(fetcher, target, url)
}

/// `setPushUrl`: pushes to GitHub over ssh, where the user's key is.
fn set_push_url(fetcher: &Fetcher, target: &Path, url: &str) -> Result<()> {
    let domains = fetcher.github_domains();
    let domains: Vec<String> = domains.iter().map(|d| crate::php::preg_quote(d)).collect();
    let hub = Regex::new(&format!(
        r"^(?:https?|git)://({})/([^/]+)/([^/]+?)(?:\.git)?$",
        domains.join("|")
    ))?;
    let Some(c) = captures(&hub, url) else {
        return Ok(());
    };
    let part = |i: usize| c[i].clone().unwrap_or_default();
    let (host, owner, name) = (part(1), part(2), part(3));
    let protocols = fetcher.vcs.github_protocols(fetcher.secure_http());
    let push = if protocols.iter().any(|p| p == "ssh") {
        format!("git@{host}:{owner}/{name}.git")
    } else {
        format!("https://{host}/{owner}/{name}.git")
    };
    must(
        target,
        &["remote", "set-url", "--push", "origin", "--", &push],
    )?;
    Ok(())
}

/// `updateToCommit`: checks the reference out, on the branch the version names when the remote has it.
fn update_to_commit(target: &Path, source: &Source) -> Result<()> {
    let reference = source.reference.as_str();
    let mut branch = branch_of(&source.version);
    let ok = |args: &[&str]| -> Result<bool> { Ok(run(target, args)?.ok) };
    let listed = run(target, &["branch", "-r"])?.lines();
    let remote = |name: &str| {
        listed
            .iter()
            .any(|l| l.trim() == format!("composer/{name}"))
    };
    let commit = reference.len() == 40 && reference.bytes().all(|b| b.is_ascii_hexdigit());
    // A branch name comes from the lock's version: one git would read as an option is no branch.
    if refuse(&branch).is_ok() {
        if !commit && remote(reference) {
            let at = format!("composer/{reference}");
            if ok(&["checkout", "-B", &branch, &at, "--"])? && ok(&["reset", "--hard", &at, "--"])?
            {
                return Ok(());
            }
        }
        if commit {
            if !remote(&branch) && remote(&format!("v{branch}")) {
                branch = format!("v{branch}");
            }
            let at = format!("composer/{branch}");
            if (ok(&["checkout", &branch, "--"])? || ok(&["checkout", "-B", &branch, &at, "--"])?)
                && ok(&["reset", "--hard", reference, "--"])?
            {
                return Ok(());
            }
        }
    }
    let checked_out = must(target, &["checkout", reference, "--"])
        .and_then(|_| must(target, &["reset", "--hard", reference, "--"]));
    checked_out.map(drop).map_err(|e| {
        let gone = if e.to_string().contains(reference) {
            "\nIt looks like the commit is not in the repository any more: update the package to resolve this."
        } else {
            ""
        };
        Error::msg(format!("{e}{gone}"))
    })
}

/// `cleanChanges`, before the checkout in `dir` is updated or removed: fails when it has work that would be lost,
/// commits on no remote or edits to tracked files. With `discard-changes: true` such edits are dropped, and the
/// untracked files with them.
pub(crate) fn changes(fetcher: &Fetcher, dir: &Path) -> Result<()> {
    let discard = fetcher.vcs.discard_changes;
    if !discard && let Some(unpushed) = crate::status::unpushed(dir) {
        bail!(
            "Source directory {} has unpushed changes on the current branch: \n{unpushed}",
            dir.display()
        );
    }
    let edits = must(dir, &["status", "--porcelain", "--untracked-files=no"])?;
    if edits.trim().is_empty() {
        return Ok(());
    }
    if !discard {
        bail!(
            "Source directory {} has uncommitted changes.",
            dir.display()
        );
    }
    must(dir, &["clean", "-df"])?;
    must(dir, &["reset", "--hard"])?;
    Ok(())
}
