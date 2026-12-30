//! Version control repositories (`vcs`, `git`, `github` and `gitlab`), a port of Composer's `VcsRepository` and its
//! drivers: each tag and branch whose composer.json names a version is a package. Bitbucket's and Forgejo's APIs,
//! Subversion, Mercurial, Fossil and Perforce are not read.

mod git;
mod git_driver;
mod github;
mod gitlab;
mod source;
#[cfg(test)]
mod tests;

pub(crate) use git::git_config;
pub(crate) use source::{changes, fetch as fetch_source, install as install_source};

use crate::composer_config::Config;
use crate::constraint::{self, Constraint};
use crate::error::{Error, Result, bail};
use crate::fetch::{Fetcher, Page, redact};
use crate::resolver::filters::{Advisory, ListEntry};
use crate::resolver::package::{Origin, Package, load};
use crate::resolver::pool::{ArrayRepository, Found, Loaded, Repository, Stabilities};
use crate::version::{normalize, normalize_branch};
use git::{captures, replace, sanitize};
use git_driver::GitDriver;
use indexmap::IndexMap;
use pcre2::bytes::Regex;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The settings the drivers read, besides the credentials and `secure-http`.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The project's directory, which relative repository paths start from.
    pub(crate) root: PathBuf,
    /// Composer's `cache-repo-dir` and `cache-vcs-dir`; none without a cache.
    pub(crate) repo_cache: Option<PathBuf>,
    pub(crate) vcs_cache: Option<PathBuf>,
    /// `cache-read-only`: Composer's cache is read, never written.
    pub(crate) read_only: bool,
    github_protocols: Vec<String>,
    gitlab_protocol: Option<String>,
    forgejo_domains: Vec<String>,
    use_github_api: bool,
    discard_changes: bool,
}

impl Settings {
    /// Composer's defaults, in the cache directory `cache`.
    pub(crate) fn in_cache(cache: Option<&Path>) -> Settings {
        Settings {
            root: PathBuf::from("."),
            repo_cache: cache.map(|c| c.join("repo")),
            vcs_cache: cache.map(|c| c.join("vcs")),
            read_only: false,
            github_protocols: ["https", "ssh", "git"].map(String::from).to_vec(),
            gitlab_protocol: None,
            forgejo_domains: vec!["codeberg.org".into()],
            use_github_api: true,
            discard_changes: false,
        }
    }

    /// The settings `config` holds for the project in `root`; `cache` is whether there is a cache directory.
    pub fn from_config(root: &Path, config: &mut Config, cache: bool) -> Result<Settings> {
        let mut dir = |key: &str| -> Result<Option<PathBuf>> {
            static NULL: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"(^|/)(\$null|nul|NUL|/dev/null)(/|$)").expect("valid pattern")
            });
            let path = config.text(key)?.filter(|_| cache);
            Ok(path
                .filter(|p| !NULL.is_match(p.as_bytes()).unwrap_or(true))
                .map(PathBuf::from))
        };
        let (repo_cache, vcs_cache) = (dir("cache-repo-dir")?, dir("cache-vcs-dir")?);
        let gitlab_protocol = config.text("gitlab-protocol")?;
        if let Some(p) = &gitlab_protocol
            && !["git", "http", "https"].contains(&p.as_str())
        {
            bail!("gitlab-protocol must be one of git, http.");
        }
        Ok(Settings {
            root: root.into(),
            repo_cache,
            vcs_cache,
            read_only: config.flag("cache-read-only")?,
            github_protocols: config.strings("github-protocols"),
            gitlab_protocol,
            forgejo_domains: config.strings("forgejo-domains"),
            use_github_api: config.flag("use-github-api")?,
            discard_changes: config.flag("discard-changes")?,
        })
    }

    /// `github-protocols`, without `git` under `secure-http`.
    fn github_protocols(&self, secure_http: bool) -> Vec<String> {
        (self.github_protocols.iter())
            .filter(|p| !(secure_http && *p == "git"))
            .cloned()
            .collect()
    }
}

/// `COMPOSER_DISABLE_NETWORK`, empty when it isn't set: `prime` only lets the mirrors be brought up to date.
fn network_off() -> String {
    crate::env::var("COMPOSER_DISABLE_NETWORK").unwrap_or_default()
}

/// `Filesystem::isLocalPath`.
fn is_local(url: &str) -> bool {
    static LOCAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(file://|/|/?[a-z]:[\\/]|\.\.[\\/]|[a-z0-9_.-]+[\\/])")
            .expect("valid pattern")
    });
    LOCAL.is_match(url.as_bytes()).unwrap_or(false)
}

/// `Filesystem::getPlatformPath`.
fn platform_path(url: &str) -> &str {
    match url.get(..7) {
        Some(scheme) if scheme.eq_ignore_ascii_case("file://") => &url[7..],
        _ => url,
    }
}

/// The name Composer's cache gives a repository's directory: `Url::sanitize` of its address, with a dash for every
/// character but letters, digits and dots.
fn cache_name(url: &str) -> String {
    static LOGIN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:([a-z0-9][a-z0-9+.-]*://)|\A)([^:/\s?#]*)(?::([^\s/?#]*))?@")
            .expect("valid pattern")
    });
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"([&?]access_token=)[^&]+").expect("valid pattern"));
    static GITHUB_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([a-f0-9]{12,}|gh[a-z]_[a-zA-Z0-9_.-]+|github_pat_[a-zA-Z0-9_]+)$")
            .expect("valid pattern")
    });
    static OTHER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("(?i)[^a-z0-9.]").expect("valid pattern"));
    const KINDS: [&str; 5] = [
        "private-token",
        "x-token-auth",
        "oauth2",
        "gitlab-ci-token",
        "x-oauth-basic",
    ];
    let url = replace(&TOKEN, url, &mut |c| format!("{}***", git::group(c, 1)));
    let url = replace(&LOGIN, &url, &mut |c| {
        let mut user = git::group(c, 2);
        let secret = GITHUB_TOKEN.is_match(user.as_bytes()).unwrap_or(false) || user.len() >= 12;
        if secret && !KINDS.contains(&user.as_str()) {
            user = format!("{}***", user.chars().take(3).collect::<String>());
        }
        let hidden = if git::group(c, 3).is_empty() {
            "@"
        } else {
            ":***@"
        };
        format!("{}{user}{hidden}", git::group(c, 1))
    });
    replace(&OTHER, &url, &mut |c| "-".repeat(c[0].len()))
}

/// Why a version could not be read.
enum Failure {
    /// The host has no such file or commit.
    Missing,
    /// The version is left out, and the rest is read.
    Skip(Error),
    /// The host refused to show it, with HTTP 401 or 403.
    Refused(u16, Error),
    /// The host couldn't be asked. What is missing is unknown, as after a refusal, so nothing is resolved without it.
    Stop(Error),
}

impl From<Error> for Failure {
    fn from(e: Error) -> Failure {
        Failure::Skip(e)
    }
}

type Info = std::result::Result<Option<Map<String, Value>>, Failure>;

/// Each commit's composer.json, or why it is to be left out.
type Infos<'i> = HashMap<&'i str, Result<Option<Map<String, Value>>>>;

/// `VcsDriverInterface`.
trait Driver: Sync {
    /// The default branch.
    fn root(&self) -> &str;
    fn tags(&self) -> &IndexMap<String, String>;
    fn branches(&self) -> &IndexMap<String, String>;
    /// composer.json at `identifier`, with the commit's time and what the host knows of the repository.
    fn info(&self, identifier: &str) -> Info;
    /// The `name` in the default branch's composer.json, empty when it has none; none when there is no such file.
    fn root_name(&self) -> Result<Option<String>>;
    fn source(&self, identifier: &str) -> Value;
    fn dist(&self, identifier: &str) -> Value;
}

/// The `name` of a composer.json that was read, for [`Driver::root_name`].
fn name_of(info: Info) -> Result<Option<String>> {
    match info {
        Ok(Some(data)) => Ok(Some(
            (data.get("name").and_then(Value::as_str))
                .filter(|n| *n != "0")
                .unwrap_or_default()
                .into(),
        )),
        // `hasComposerFile` takes every failure of the host for "no file"; the tags then fail with the reason.
        Ok(None) | Err(Failure::Missing | Failure::Skip(_)) => Ok(None),
        Err(Failure::Refused(_, e) | Failure::Stop(e)) => Err(e),
    }
}

/// Composer's `Cache` for one repository's composer.json files, by commit: shared with Composer.
struct InfoCache {
    dir: Option<PathBuf>,
    read_only: bool,
}

impl InfoCache {
    /// The cache at `path` below `cache-repo-dir`.
    fn new(settings: &Settings, path: &[&str]) -> InfoCache {
        // A part of a URL never leaves the cache directory.
        let safe = |p: &&str| !matches!(*p, "" | "." | "..") && !p.contains('/');
        let dir = (settings.repo_cache.as_ref())
            .filter(|_| path.iter().all(safe))
            .map(|c| path.iter().fold(c.clone(), |d, p| d.join(p)));
        InfoCache {
            dir,
            read_only: settings.read_only,
        }
    }

    fn file(&self, identifier: &str) -> Option<PathBuf> {
        let commit = identifier.len() == 40
            && (identifier.bytes()).all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
        (commit.then_some(self.dir.as_ref()?)).map(|d| d.join(identifier))
    }

    /// `getComposerInformation`: the cached file, else what `read` gives, kept for the next time.
    fn info(&self, identifier: &str, read: impl FnOnce() -> Info) -> Info {
        let file = self.file(identifier);
        if let Some(text) = file.as_ref().and_then(|f| std::fs::read(f).ok()) {
            match serde_json::from_slice(&text) {
                Ok(Value::Object(o)) => return Ok(Some(o)),
                Ok(Value::Null) => return Ok(None),
                _ => {}
            }
        }
        let info = read()?;
        if let Some(file) = file.filter(|_| !self.read_only) {
            let value = info.clone().map_or(Value::Null, Value::Object);
            // The cache is best effort, as Composer's.
            let _ = crate::fetch::store(&file, crate::php::json_compact(&value).as_bytes());
        }
        Ok(info)
    }
}

/// `getBaseComposerInformation`: the composer.json `text`, with the commit's `time` unless it has its own.
fn composer_json(
    text: &[u8],
    identifier: &str,
    time: impl FnOnce() -> std::result::Result<Option<String>, Failure>,
) -> Info {
    if text.is_empty() || text == b"0" {
        return Ok(None);
    }
    let json: Value = serde_json::from_slice(text).map_err(|e| {
        Error::msg(format!(
            "\"{identifier}:composer.json\" does not contain valid JSON: {e}"
        ))
    })?;
    let Value::Object(mut composer) = crate::php::array(&json) else {
        return Ok(None);
    };
    let timed = (composer.get("time")).is_some_and(|t| {
        !matches!(t, Value::Null | Value::Bool(false))
            && t.as_str().is_none_or(|t| !t.is_empty() && t != "0")
    });
    if !timed && let Some(time) = time()? {
        composer.insert("time".into(), time.into());
    }
    Ok(Some(composer))
}

/// What a hosting service answered, as `TransportException` codes it.
fn answer(page: Page, url: &str) -> std::result::Result<Page, Failure> {
    let shown = redact(url);
    let refused = |status: u16| {
        let hint = if page.rate_limited {
            "the API limit is used up; a token for the host in auth.json raises it"
        } else {
            "check the token for the host in auth.json"
        };
        Error::msg(format!("HTTP {status} from {shown} ({hint})"))
    };
    match page.status {
        200..=299 => Ok(page),
        404 => Err(Failure::Missing),
        status @ (401 | 403) => Err(Failure::Refused(status, refused(status))),
        429 => Err(Failure::Stop(refused(429))),
        status => {
            let error = Error::msg(format!("HTTP {status} from {shown}"));
            Err(if status >= 500 {
                Failure::Stop(error)
            } else {
                Failure::Skip(error)
            })
        }
    }
}

/// A page of a hosting service's API.
fn api(fetcher: &Fetcher, url: &str) -> std::result::Result<Page, Failure> {
    // An address that couldn't be reached says nothing about what is there. Composer leaves the version out.
    let page = fetcher.api(url).map_err(|e| {
        Failure::Stop(Error::msg(format!(
            "reading {}: {}",
            redact(url),
            sanitize(&format!("{e:#}"))
        )))
    })?;
    answer(page, url)
}

fn json(page: &Page, url: &str) -> Result<Value> {
    serde_json::from_slice(&page.body)
        .map_err(|e| Error::msg(format!("{} does not contain valid JSON: {e}", redact(url))))
}

/// A failure as the reason nothing can be read.
fn stopped(failure: Failure, url: &str) -> Error {
    match failure {
        Failure::Missing => Error::msg(format!("HTTP 404 from {}", redact(url))),
        Failure::Skip(e) | Failure::Refused(_, e) | Failure::Stop(e) => e,
    }
}

/// The host's description of a repository, or why it doesn't show it, after which git may still read it; whether it
/// was asked again with another token, whose answer Composer takes as it is.
type Described = std::result::Result<(Page, bool), Error>;

/// `getContents` for the repository's own data.
fn describe(fetcher: &Fetcher, origin: &str, url: &str) -> Result<Described> {
    let failure = match api(fetcher, url) {
        Ok(page) => return Ok(Ok((page, false))),
        Err(failure @ (Failure::Missing | Failure::Refused(..))) => failure,
        Err(failure) => return Err(stopped(failure, url)),
    };
    let forbidden = matches!(failure, Failure::Refused(403, _));
    if !(forbidden && fetcher.has_gitlab_token(origin)) && fetcher.authorize(origin) {
        let page = api(fetcher, url).map_err(|f| stopped(f, url))?;
        return Ok(Ok((page, true)));
    }
    Ok(Err(stopped(failure, url)))
}

/// `support`, as an object: a composer.json's own unless it isn't one.
fn support(composer: &mut Map<String, Value>) -> &mut Map<String, Value> {
    let slot = composer.entry("support").or_insert(Value::Null);
    if !slot.is_object() {
        *slot = Value::Object(Map::new());
    }
    slot.as_object_mut().expect("an object")
}

/// Whether `isset($map[$key])`.
fn isset(map: &Map<String, Value>, key: &str) -> bool {
    map.get(key).is_some_and(|v| !v.is_null())
}

/// The first tag at `identifier`, else the first branch, else the commit itself: what a source link names.
fn label<'a>(driver: &'a dyn Driver, identifier: &'a str) -> &'a str {
    let named = |refs: &'a IndexMap<String, String>| {
        (refs.iter().find(|(_, id)| *id == identifier))
            .map(|(name, _)| name.as_str())
            .filter(|n| *n != "0")
    };
    (named(driver.tags()).or_else(|| named(driver.branches()))).unwrap_or(identifier)
}

/// A repository whose tags and branches are the versions of one package; read at the first question about a package.
pub(crate) struct VcsRepository<'a> {
    fetcher: &'a Fetcher,
    config: Map<String, Value>,
    kind: String,
    url: String,
    packages: Option<ArrayRepository>,
}

impl<'a> VcsRepository<'a> {
    /// The repository of `config`, whose `url` is `url` once its variables are expanded.
    pub(crate) fn new(
        fetcher: &'a Fetcher,
        config: &Map<String, Value>,
        url: String,
    ) -> VcsRepository<'a> {
        let kind = config.get("type").and_then(Value::as_str);
        VcsRepository {
            fetcher,
            config: config.clone(),
            kind: kind.unwrap_or("vcs").into(),
            url,
            packages: None,
        }
    }

    fn packages(&mut self) -> Result<&mut ArrayRepository> {
        if self.packages.is_none() {
            self.packages = Some(ArrayRepository::of(self.read()?));
        }
        Ok(self.packages.as_mut().expect("just read"))
    }

    fn flag(&self, key: &str) -> Option<bool> {
        self.config.get(key).and_then(Value::as_bool)
    }

    /// `getDriver`: the driver the type names, else the first that takes the URL, in Composer's order; the ones Pun
    /// doesn't have are named in the error, never passed over for another.
    fn driver(&self) -> Result<Box<dyn Driver + 'a>> {
        static BITBUCKET: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)^https?://bitbucket\.org/([^/]+)/([^/]+?)(\.git|/?)?$")
                .expect("valid pattern")
        });
        static FORGEJO: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:https?://([^/]+)/|git@([^:]+):/?)[^/]+/[^/]+?(?:\.git|/)?$")
                .expect("valid pattern")
        });
        static OTHERS: LazyLock<[(&str, Regex); 3]> = LazyLock::new(|| {
            [
                (
                    "hg",
                    r"(?i)(^(?:https?|ssh)://(?:[^@]+@)?bitbucket.org|https://(?:.*?)\.kilnhg.com)",
                ),
                (
                    "fossil",
                    r"(?i)(^(?:https?|ssh)://(?:[^@]@)?(?:chiselapp\.com|fossil\.))|(?-i:/fossil/|\.fossil)",
                ),
                ("svn", r"(?i)(^svn://|^svn\+ssh://|svn\.)"),
            ]
            .map(|(kind, p)| (kind, Regex::new(p).expect("valid pattern")))
        });
        let url = self.url.as_str();
        git::refuse(url)?;
        let (f, git) = (self.fetcher, self.flag("allow-git-fallback") != Some(false));
        let hub = || -> Result<Box<dyn Driver + 'a>> {
            let api = f.vcs.use_github_api && self.flag("no-api") != Some(true);
            Ok(Box::new(github::GitHubDriver::open(f, url, api, git)?))
        };
        let lab = || -> Result<Box<dyn Driver + 'a>> {
            let insecure = self.flag("secure-http") == Some(false);
            Ok(Box::new(gitlab::GitLabDriver::open(f, url, insecure, git)?))
        };
        let plain = || -> Result<Box<dyn Driver + 'a>> { Ok(Box::new(GitDriver::open(f, url)?)) };
        match self.kind.as_str() {
            "github" => return hub(),
            "gitlab" => return lab(),
            "git" => return plain(),
            _ => {}
        }
        if github::supports(f, url) {
            return hub();
        }
        if gitlab::supports(f, url) {
            return lab();
        }
        if BITBUCKET.is_match(url.as_bytes())? {
            bail!(
                "Pun does not read Bitbucket repositories yet ({}); a repository of type \"git\" reads it with git alone",
                sanitize(url)
            );
        }
        let forge = (captures(&FORGEJO, url)).and_then(|c| c[1].clone().or_else(|| c[2].clone()));
        if forge.is_some_and(|h| f.vcs.forgejo_domains.contains(&h.to_ascii_lowercase())) {
            bail!(
                "Pun does not read Forgejo repositories yet ({}); a repository of type \"git\" reads it with git alone",
                sanitize(url)
            );
        }
        if git_driver::supports(f, url, false)? {
            return plain();
        }
        for (kind, pattern) in OTHERS.iter() {
            if pattern.is_match(url.as_bytes())? {
                bail!("Pun does not read {kind} repositories ({})", sanitize(url));
            }
        }
        if git_driver::supports(f, url, true)? {
            return plain();
        }
        bail!(
            "No driver found to handle VCS repository {}: git can't read it, and Pun reads no other version control system",
            sanitize(url)
        )
    }

    /// `VcsRepository::initialize`.
    fn read(&self) -> Result<Vec<Map<String, Value>>> {
        let driver = self.driver()?;
        let driver = driver.as_ref();
        let found = driver.root_name()?;
        let has_root = found.is_some();
        let package_name = found.filter(|n| !n.is_empty());

        let tags: Vec<(String, &String, String)> = (driver.tags().iter())
            .filter_map(|(tag, id)| {
                let tag = tag.replace("release-", "");
                let parsed = normalize(&tag).ok()?;
                Some((tag, id, parsed))
            })
            .collect();
        let branches: Vec<(&String, &String, String, String)> =
            (self.branches(driver, has_root)?.into_iter())
                .filter_map(|(branch, id)| {
                    let (version, parsed) = branch_version(branch)?;
                    Some((branch, id, version, parsed))
                })
                .collect();
        let wanted: HashSet<&str> = (tags.iter().map(|t| t.1))
            .chain(branches.iter().map(|b| b.1))
            .map(String::as_str)
            .collect();
        let infos = read_all(driver, wanted)?;

        let mut packages: Vec<Map<String, Value>> = vec![];
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut add = |mut data: Map<String, Value>, id: &str| -> Result<()> {
            if let Some(name) = &package_name {
                data.insert("name".into(), name.as_str().into());
            }
            // `preProcess`: only Packagist says when a version was published.
            data.shift_remove("published-time");
            if !isset(&data, "dist") {
                data.insert("dist".into(), driver.dist(id));
            }
            if !isset(&data, "source") {
                data.insert("source".into(), driver.source(id));
            }
            let reference = (data.get("source").and_then(|s| s.get("reference")))
                .filter(|r| !r.is_null())
                .cloned();
            if let (Some(Value::Object(dist)), Some(reference)) = (data.get_mut("dist"), reference)
                && !isset(dist, "reference")
            {
                dist.insert("reference".into(), reference);
            }
            // A version the loader can't read is left out here, where the rest of the repository still is one.
            load(data.clone(), Origin::Locked, &mut vec![])?;
            packages.push(data);
            Ok(())
        };
        for (tag, id, parsed) in &tags {
            // Composer leaves a tag out for any fault in it, without a word.
            let Some(Ok(Some(data))) = infos.get(id.as_str()) else {
                continue;
            };
            let Some((data, version)) = tagged(data, tag, parsed) else {
                continue;
            };
            let name = (package_name.as_deref())
                .or_else(|| data.get("name").and_then(Value::as_str))
                .unwrap_or_default()
                .to_ascii_lowercase();
            if seen.contains(&(name.clone(), version.clone())) {
                continue;
            }
            if add(data, id).is_ok() {
                seen.insert((name, version));
            }
        }
        for (branch, id, version, parsed) in &branches {
            let mut data = match infos.get(id.as_str()) {
                Some(Ok(Some(data))) => data.clone(),
                Some(Err(e)) => {
                    self.skipped(branch, e);
                    continue;
                }
                _ => continue,
            };
            data.insert("version".into(), version.as_str().into());
            data.insert("version_normalized".into(), parsed.as_str().into());
            data.shift_remove("default-branch");
            if driver.root() == branch.as_str() {
                data.insert("default-branch".into(), true.into());
            }
            if let Err(e) = add(data, id) {
                self.skipped(branch, &e);
            }
        }
        if packages.is_empty() {
            bail!(
                "No valid composer.json was found in any branch or tag of {}, could not load a package from it.",
                sanitize(&self.url)
            );
        }
        Ok(packages)
    }

    fn skipped(&self, branch: &str, e: &Error) {
        self.fetcher.warn(format!(
            "Skipped branch {branch} of {}, {}",
            sanitize(&self.url),
            sanitize(&format!("{e:#}"))
        ));
    }

    /// The driver's branches, the default one first when it has a composer.json, less the ones `only-branches` and
    /// `exclude-branches` leave out.
    fn branches<'d>(
        &self,
        driver: &'d dyn Driver,
        has_root: bool,
    ) -> Result<Vec<(&'d String, &'d String)>> {
        let filter = |key: &str| -> Result<Option<Regex>> {
            let Some(value) = self.config.get(key).filter(|v| !v.is_null()) else {
                return Ok(None);
            };
            let names: Option<Vec<&str>> =
                (value.as_array()).and_then(|a| a.iter().map(Value::as_str).collect());
            let Some(names) = names else {
                bail!(
                    "\"{key}\" key for repository {} should be an array of strings",
                    sanitize(&self.url)
                );
            };
            if names.is_empty() && key == "exclude-branches" {
                return Ok(None);
            }
            let names: Vec<String> = (names.iter())
                .map(|n| crate::php::preg_quote(n).replace("\\*", ".*"))
                .collect();
            Ok(Some(Regex::new(&format!("^(?:{})\\z", names.join("|")))?))
        };
        let (only, exclude) = (filter("only-branches")?, filter("exclude-branches")?);
        let root = driver.root();
        let mut out: Vec<(&String, &String)> = driver.branches().iter().collect();
        if has_root && let Some(at) = out.iter().position(|(b, _)| *b == root) {
            let first = out.remove(at);
            out.insert(0, first);
        }
        let is = |re: &Regex, b: &str| re.is_match(b.as_bytes()).unwrap_or(false);
        out.retain(|(branch, id)| {
            *branch == root
                || *id == root
                || only.as_ref().is_none_or(|re| is(re, branch))
                    && !exclude.as_ref().is_some_and(|re| is(re, branch))
        });
        Ok(out)
    }
}

/// The composer.json of a tag as the version `tag` (`parsed`) and its normalized version; none when it names another
/// version, or a dev one.
fn tagged(
    data: &Map<String, Value>,
    tag: &str,
    parsed: &str,
) -> Option<(Map<String, Value>, String)> {
    static DEV: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)[.-]?dev$").expect("valid pattern"));
    static ANY_DEV: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(^dev-|[.-]?dev$)").expect("valid pattern"));
    let mut data = data.clone();
    let (version, normalized) = match data.get("version").filter(|v| !v.is_null()) {
        Some(Value::String(v)) => (v.clone(), normalize(v).ok()?),
        Some(_) => return None,
        None => (tag.to_string(), parsed.to_string()),
    };
    let version = replace(&DEV, &version, &mut |_| String::new());
    let normalized = replace(&ANY_DEV, &normalized, &mut |_| String::new());
    if normalized != parsed {
        return None;
    }
    data.insert("version".into(), version.into());
    data.insert("version_normalized".into(), normalized.as_str().into());
    data.shift_remove("default-branch");
    Some((data, normalized))
}

/// The version and the normalized version a branch's name gives; none for a name that is no version.
fn branch_version(branch: &str) -> Option<(String, String)> {
    static NINES: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(\.9{7})+").expect("valid pattern"));
    let parsed = normalize_branch(branch);
    constraint::parse(&parsed).ok()?;
    if parsed.starts_with("dev-") || parsed == "9999999-dev" {
        let version = format!("dev-{}", branch.replace('#', "+"));
        return Some((version, parsed.replace('#', "+")));
    }
    let prefix = if branch.starts_with('v') { "v" } else { "" };
    let version = replace(&NINES, &parsed, &mut |_| ".x".into());
    Some((format!("{prefix}{version}"), parsed))
}

/// What each commit's composer.json says, read a few at a time.
fn read_all<'i>(driver: &dyn Driver, identifiers: HashSet<&'i str>) -> Result<Infos<'i>> {
    use rayon::prelude::*;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(8)
        .build()
        .map_err(Error::msg)?;
    pool.install(|| {
        (identifiers.into_par_iter())
            .map(|id| match driver.info(id) {
                Ok(info) => Ok((id, Ok(info))),
                Err(Failure::Missing) => Ok((id, Ok(None))),
                Err(Failure::Skip(e)) => Ok((id, Err(e))),
                Err(Failure::Refused(_, e) | Failure::Stop(e)) => Err(e),
            })
            .collect()
    })
}

impl Repository for VcsRepository<'_> {
    fn load(
        &mut self,
        index: usize,
        arena: &mut Vec<Package>,
        batch: &[(String, Constraint)],
        stabilities: &Stabilities,
        loaded: &Loaded,
    ) -> Result<Found> {
        (self.packages()?).load(index, arena, batch, stabilities, loaded)
    }

    fn advisories(&mut self, _names: &[String]) -> Result<Vec<Advisory>> {
        Ok(vec![])
    }

    fn list_entries(&mut self, _names: &[String]) -> Result<Vec<ListEntry>> {
        Ok(vec![])
    }

    fn default_branches(&mut self, names: &[String]) -> Result<Vec<Map<String, Value>>> {
        self.packages()?.default_branches(names)
    }

    fn all_packages(&mut self, index: usize, arena: &mut Vec<Package>) -> Result<Vec<usize>> {
        self.packages()?.all_packages(index, arena)
    }

    /// `VcsRepository` searches as an `ArrayRepository` of every version it reads.
    fn search(
        &mut self,
        index: usize,
        arena: &mut Vec<Package>,
        query: &crate::resolver::search::Query,
    ) -> Result<Vec<Value>> {
        self.packages()?.search(index, arena, query)
    }
}
