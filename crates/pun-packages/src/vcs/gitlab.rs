//! `GitLabDriver`: a repository on gitlab.com or a configured GitLab host, read through its API, or with git when the
//! API doesn't show it.

use super::git::{captures, sanitize};
use super::git_driver::GitDriver;
use super::{
    Driver, Failure, Info, InfoCache, Page, api, composer_json, describe, isset, json, label,
    name_of, stopped, support,
};
use crate::error::{Context, Error, Result, bail};
use crate::fetch::Fetcher;
use crate::resolver::locker::rfc3339;
use indexmap::IndexMap;
use pcre2::bytes::Regex;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;

/// What a URL says of a GitLab project.
struct Address {
    scheme: Option<String>,
    /// The configured domain, with the port and the path it may have.
    origin: String,
    namespace: String,
    name: String,
}

/// `GitLabDriver::URL_REGEX` and `determineOrigin`: `url` as a project on one of `domains`.
fn address(domains: &[String], url: &str) -> Option<Address> {
    static URL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:(https?)://(.+?)(?::([0-9]+))?/|git@([^:]+):)(.+)/([^/]+?)(?:\.git|/)?$")
            .expect("valid pattern")
    });
    let c = captures(&URL, url)?;
    let mut domain = (c[2].clone().or_else(|| c[4].clone())?).to_ascii_lowercase();
    let port = c[3].as_deref();
    let path = c[5].clone()?;
    let mut parts: Vec<&str> = path.split('/').collect();
    let known = |d: &str| domains.iter().any(|x| x == d);
    let bare = domain.clone();
    if let Some(port) = port {
        domain = format!("{domain}:{port}");
    }
    let mut origin = (known(&bare) || known(&domain)).then(|| domain.clone());
    while origin.is_none() && !parts.is_empty() {
        domain = format!("{domain}/{}", parts.remove(0));
        let without_port = port.map(|p| domain.replacen(&format!(":{p}"), "", 1));
        if known(&domain) || without_port.is_some_and(|d| known(&d)) {
            origin = Some(domain.clone());
        }
    }
    Some(Address {
        scheme: c[1].clone(),
        origin: origin?,
        namespace: parts.join("/"),
        name: c[6].clone()?,
    })
}

/// `GitLabDriver::supports`.
pub(super) fn supports(fetcher: &Fetcher, url: &str) -> bool {
    address(&fetcher.gitlab_domains(), url).is_some()
}

pub(super) struct GitLabDriver<'a> {
    fetcher: &'a Fetcher,
    api: String,
    /// The API's description of the project.
    project: Map<String, Value>,
    source: String,
    root: String,
    tags: IndexMap<String, String>,
    branches: IndexMap<String, String>,
    /// When each listed commit was made.
    dates: HashMap<String, String>,
    cache: InfoCache,
    /// What reads the repository when the API doesn't.
    git: Option<GitDriver>,
}

impl<'a> GitLabDriver<'a> {
    /// `GitLabDriver::initialize`: `insecure` is `secure-http: false` on the repository, `allow_git` off for
    /// `allow-git-fallback: false`.
    pub(super) fn open(
        fetcher: &'a Fetcher,
        url: &str,
        insecure: bool,
        allow_git: bool,
    ) -> Result<GitLabDriver<'a>> {
        let Some(at) = address(&fetcher.gitlab_domains(), url) else {
            bail!(
                "The GitLab repository URL {} is invalid. It must be the HTTP URL of a GitLab project.",
                sanitize(url)
            );
        };
        let scheme = (at.scheme.as_deref()).unwrap_or(if insecure { "http" } else { "https" });
        let api_url = format!(
            "{scheme}://{}/api/v4/projects/{}%2F{}",
            at.origin,
            url_encode(&at.namespace),
            url_encode(&at.name)
        );
        let path: Vec<&str> = (at.origin.split('/'))
            .chain(at.namespace.split('/').filter(|p| !p.is_empty()))
            .chain([at.name.as_str()])
            .collect();
        let mut driver = GitLabDriver {
            fetcher,
            api: api_url,
            project: Map::new(),
            source: String::new(),
            root: String::new(),
            tags: IndexMap::new(),
            branches: IndexMap::new(),
            dates: HashMap::new(),
            cache: InfoCache::new(&fetcher.vcs, &path),
            git: None,
        };
        let Some((refused, private)) = driver.describe(&at.origin)? else {
            driver.tags = driver.references("tags")?;
            driver.branches = driver.references("branches")?;
            return Ok(driver);
        };
        if !allow_git {
            bail!("{refused}, and allow-git-fallback is off");
        }
        // Without the API: a clone, over ssh unless the project is public.
        let path = format!("{}/{}.git", at.namespace, at.name);
        let clone = if !private {
            format!("{scheme}://{}/{path}", at.origin)
        } else if at.origin.contains([':', '/']) {
            format!("ssh://git@{}/{path}", at.origin)
        } else {
            format!("git@{}:{path}", at.origin)
        };
        let git = GitDriver::open(fetcher, &clone).map_err(|e| {
            Error::msg(format!(
                "can't read {}: {refused}; {e}\nFor a private repository, set a token with `pun composer config --global --auth gitlab-token.{} <token>`",
                sanitize(url),
                at.origin
            ))
        })?;
        driver.git = Some(git);
        Ok(driver)
    }

    /// `fetchProject`: takes the project's data; when the API doesn't show enough of it, why, and whether the project
    /// is private.
    fn describe(&mut self, origin: &str) -> Result<Option<(Error, bool)>> {
        let (page, again) = match describe(self.fetcher, origin, &self.api)? {
            Ok(described) => described,
            Err(refused) => return Ok(Some((refused, true))),
        };
        let object = |page: &Page| -> Result<Map<String, Value>> {
            let project = json(page, &self.api)?;
            Ok(project.as_object().cloned().unwrap_or_default())
        };
        let mut project = object(&page)?;
        if !again && !isset(&project, "default_branch") {
            let text = |key: &str| project.get(key).and_then(Value::as_str);
            if let Some(permissions) = project.get("permissions").and_then(Value::as_object) {
                let level = |p: &Value| p.get("access_level").and_then(Value::as_i64);
                if !permissions.values().filter_map(level).any(|l| l >= 20) {
                    let why = "the GitLab token has Guest or Planner access only";
                    return Ok(Some((
                        Error::msg(why),
                        text("visibility") != Some("public"),
                    )));
                }
            }
            if text("repository_access_level") == Some("disabled") {
                bail!("The GitLab repository is disabled in the project");
            }
            if !self.fetcher.authorize(origin) {
                let why = "GitLab's API named no default branch, as it does without a login";
                // What the API shows without a login is public.
                return Ok(Some((Error::msg(why), !isset(&project, "id"))));
            }
            let page = api(self.fetcher, &self.api).map_err(|f| stopped(f, &self.api))?;
            project = object(&page)?;
        }
        let text = |key: &str| project.get(key).and_then(Value::as_str);
        let visibility = text("visibility");
        let root = text("default_branch").context("GitLab's API named no default branch")?;
        let protocol = match self.fetcher.vcs.gitlab_protocol.as_deref() {
            Some("git") => "ssh",
            None if visibility.is_some_and(|v| v != "public") => "ssh",
            _ => "http",
        };
        self.source = text(&format!("{protocol}_url_to_repo"))
            .context("GitLab's answer has no address to clone from")?
            .into();
        self.root = root.into();
        self.project = project;
        Ok(None)
    }

    /// `getReferences`: every page of the tags or the branches, and the dates of their commits.
    fn references(&mut self, list: &str) -> Result<IndexMap<String, String>> {
        let mut out = IndexMap::new();
        let mut next = Some(format!("{}/repository/{list}?per_page=100", self.api));
        while let Some(url) = next {
            let page = api(self.fetcher, &url).map_err(|f| stopped(f, &url))?;
            let data = json(&page, &url)?;
            let items = data.as_array().map_or(&[][..], Vec::as_slice);
            let found = items.iter().filter_map(|item| {
                let commit = item.get("commit")?;
                let text = |v: &Value, key: &str| v.get(key)?.as_str().map(String::from);
                Some((
                    text(item, "name")?,
                    text(commit, "id")?,
                    text(commit, "committed_date"),
                ))
            });
            for (name, id, date) in found {
                self.dates.extend(date.map(|d| (id.clone(), d)));
                out.insert(name, id);
            }
            next = page.next.filter(|_| items.len() >= 100);
        }
        Ok(out)
    }

    fn read(&self, identifier: &str) -> Info {
        let at = self
            .branches
            .get(identifier)
            .map_or(identifier, String::as_str);
        let url = format!(
            "{}/repository/files/composer%2Ejson/raw?ref={}",
            self.api,
            url_encode(at)
        );
        let page = match api(self.fetcher, &url) {
            Err(Failure::Missing) => return Ok(None),
            page => page?,
        };
        composer_json(&page.body, identifier, || {
            let date = self.dates.get(identifier).map(|d| Value::from(d.as_str()));
            Ok(date.as_ref().and_then(rfc3339))
        })
    }

    fn page(&self, path: &str) -> Option<String> {
        Some(format!(
            "{}/-/{path}",
            self.project.get("web_url")?.as_str()?
        ))
    }
}

/// `urlEncodeAll`.
fn url_encode(s: &str) -> String {
    use std::fmt::Write as _;
    s.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

impl Driver for GitLabDriver<'_> {
    fn root(&self) -> &str {
        self.git.as_ref().map_or(&self.root, |g| g.root())
    }

    fn tags(&self) -> &IndexMap<String, String> {
        self.git.as_ref().map_or(&self.tags, |g| g.tags())
    }

    fn branches(&self) -> &IndexMap<String, String> {
        self.git.as_ref().map_or(&self.branches, |g| g.branches())
    }

    fn info(&self, identifier: &str) -> Info {
        if let Some(git) = &self.git {
            return git.info(identifier);
        }
        let info = self.cache.info(identifier, || self.read(identifier))?;
        let Some(mut composer) = info else {
            return Ok(None);
        };
        let is = |key: &str| self.project.get(key) == Some(&Value::Bool(true));
        let links = support(&mut composer);
        if !isset(links, "source")
            && let Some(page) = self.page(&format!("tree/{}", label(self, identifier)))
        {
            links.insert("source".into(), page.into());
        }
        if !isset(links, "issues")
            && is("issues_enabled")
            && let Some(page) = self.page("issues")
        {
            links.insert("issues".into(), page.into());
        }
        if !isset(&composer, "abandoned") && is("archived") {
            composer.insert("abandoned".into(), true.into());
        }
        Ok(Some(composer))
    }

    fn root_name(&self) -> Result<Option<String>> {
        match &self.git {
            Some(git) => git.root_name(),
            None => name_of(self.read(&self.root)),
        }
    }

    fn source(&self, identifier: &str) -> Value {
        match &self.git {
            Some(git) => git.source(identifier),
            None => json!({"type": "git", "url": self.source, "reference": identifier}),
        }
    }

    fn dist(&self, identifier: &str) -> Value {
        let url = format!("{}/repository/archive.zip?sha={identifier}", self.api);
        json!({"type": "zip", "url": url, "reference": identifier, "shasum": ""})
    }
}
