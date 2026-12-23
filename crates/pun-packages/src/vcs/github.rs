//! `GitHubDriver`: a repository on github.com or a GitHub Enterprise host, read through its API, or with git when the
//! API is off or doesn't show the repository.

use super::git::{captures, sanitize};
use super::git_driver::GitDriver;
use super::{
    Driver, Failure, Info, InfoCache, api, composer_json, describe, isset, json, label, name_of,
    stopped, support,
};
use crate::error::{Context, Error, Result, bail};
use crate::fetch::Fetcher;
use crate::php::parse_url;
use crate::resolver::locker::rfc3339;
use indexmap::IndexMap;
use pcre2::bytes::Regex;
use serde_json::{Map, Value, json};
use std::sync::{LazyLock, OnceLock};

static REPOSITORY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:https?|git)://([^/]+)/|git@([^:]+):/?)([^/]+)/([^/]+?)(?:\.git|/)?$")
        .expect("valid pattern")
});

/// The host, the owner and the name `url` spells.
fn parts(url: &str) -> Option<(String, String, String)> {
    let c = captures(&REPOSITORY, url)?;
    let host = c[1].clone().or_else(|| c[2].clone())?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    Some((host, c[3].clone()?, c[4].clone()?))
}

/// `GitHubDriver::supports`.
pub(super) fn supports(fetcher: &Fetcher, url: &str) -> bool {
    parts(url).is_some_and(|(host, ..)| fetcher.github_domains().contains(&host))
}

pub(super) struct GitHubDriver<'a> {
    fetcher: &'a Fetcher,
    host: String,
    owner: String,
    name: String,
    root: String,
    private: bool,
    has_issues: bool,
    archived: bool,
    tags: IndexMap<String, String>,
    branches: IndexMap<String, String>,
    cache: InfoCache,
    funding: OnceLock<Option<Value>>,
    /// What reads the repository when the API doesn't.
    git: Option<GitDriver>,
}

impl<'a> GitHubDriver<'a> {
    /// `GitHubDriver::initialize`: `use_api` is off for `no-api` and `use-github-api: false`, `allow_git` for
    /// `allow-git-fallback: false`.
    pub(super) fn open(
        fetcher: &'a Fetcher,
        url: &str,
        use_api: bool,
        allow_git: bool,
    ) -> Result<GitHubDriver<'a>> {
        let Some((host, owner, name)) = parts(url) else {
            bail!("The GitHub repository URL {} is invalid.", sanitize(url));
        };
        let mut driver = GitHubDriver {
            cache: InfoCache::new(&fetcher.vcs, &[&host, &owner, &name]),
            fetcher,
            host,
            owner,
            name,
            root: "master".into(),
            private: false,
            has_issues: false,
            archived: false,
            tags: IndexMap::new(),
            branches: IndexMap::new(),
            funding: OnceLock::new(),
            git: None,
        };
        if !use_api {
            if !allow_git {
                bail!("Fallback to git driver disabled");
            }
            driver.git = Some(GitDriver::open(fetcher, url)?);
            return Ok(driver);
        }
        let repository = driver.repository();
        let refused = match describe(fetcher, &driver.host, &repository)? {
            Err(refused) => refused,
            Ok((page, _)) => {
                driver.describe(&json(&page, &repository)?)?;
                driver.tags = driver.references("tags", |v| {
                    Some((
                        v.get("name")?.as_str()?,
                        v.get("commit")?.get("sha")?.as_str()?,
                    ))
                })?;
                driver.branches = driver.references("git/refs/heads", |v| {
                    let name = v.get("ref")?.as_str()?.get(11..)?;
                    Some((name, v.get("object")?.get("sha")?.as_str()?))
                })?;
                driver.branches.shift_remove("gh-pages");
                return Ok(driver);
            }
        };
        if !allow_git {
            bail!("{refused}, and allow-git-fallback is off");
        }
        // Without the API: a clone over ssh, which the user's key may open.
        let ssh = driver.ssh_url();
        let git = GitDriver::open(fetcher, &ssh).map_err(|e| {
            Error::msg(format!(
                "can't read {}: {refused}; {e}\nFor a private repository, or past the API's limit without a token, set one with `pun composer config --global --auth github-oauth.{} <token>`",
                sanitize(url),
                driver.host
            ))
        })?;
        driver.git = Some(git);
        Ok(driver)
    }

    fn api_url(&self) -> String {
        if self.host == "github.com" {
            "https://api.github.com".into()
        } else {
            format!("https://{}/api/v3", self.host)
        }
    }

    fn repository(&self) -> String {
        format!("{}/repos/{}/{}", self.api_url(), self.owner, self.name)
    }

    fn ssh_url(&self) -> String {
        let (host, owner, name) = (&self.host, &self.owner, &self.name);
        if host.contains(':') {
            format!("ssh://git@{host}/{owner}/{name}.git")
        } else {
            format!("git@{host}:{owner}/{name}.git")
        }
    }

    /// `fetchRootIdentifier`: takes the repository's own data, its name as GitHub spells it above all.
    fn describe(&mut self, data: &Value) -> Result<()> {
        let text = |v: Option<&Value>| v.and_then(Value::as_str).map(String::from);
        let set = |key: &str| data.get(key) == Some(&Value::Bool(true));
        self.owner = text(data.get("owner").and_then(|o| o.get("login")))
            .context("GitHub's answer names no owner")?;
        self.name = text(data.get("name")).context("GitHub's answer names no repository")?;
        self.private = set("private");
        self.has_issues = set("has_issues");
        self.archived = set("archived");
        if let Some(root) =
            text(data.get("default_branch")).or_else(|| text(data.get("master_branch")))
        {
            self.root = root;
        }
        Ok(())
    }

    /// Every page of a list of names and commits.
    fn references(
        &self,
        list: &str,
        read: fn(&Value) -> Option<(&str, &str)>,
    ) -> Result<IndexMap<String, String>> {
        let mut out = IndexMap::new();
        let mut next = Some(format!("{}/{list}?per_page=100", self.repository()));
        while let Some(url) = next {
            let page = api(self.fetcher, &url).map_err(|f| stopped(f, &url))?;
            let items = json(&page, &url)?;
            let found = items.as_array().into_iter().flatten().filter_map(read);
            out.extend(found.map(|(name, commit)| (name.to_string(), commit.to_string())));
            next = page.next;
        }
        Ok(out)
    }

    fn get(&self, url: &str) -> std::result::Result<Value, Failure> {
        Ok(json(&api(self.fetcher, url)?, url)?)
    }

    /// `getFileContent` of composer.json.
    fn content(&self, identifier: &str) -> std::result::Result<Vec<u8>, Failure> {
        let at = url_encode(identifier);
        let mut file = self.get(&format!(
            "{}/contents/composer.json?ref={at}",
            self.repository()
        ))?;
        let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(String::from);
        // The contents API leaves out a file over 1 MB and names its blob.
        if text(&file, "content").is_none_or(|c| c.is_empty())
            && text(&file, "encoding").as_deref() == Some("none")
            && let Some(blob) = text(&file, "git_url")
        {
            file = self.get(&blob)?;
        }
        match (text(&file, "content"), text(&file, "encoding").as_deref()) {
            (Some(content), Some("base64")) => Ok(base64_decode(&content)),
            _ => Err(Failure::Skip(Error::msg(format!(
                "Could not retrieve composer.json for {identifier}"
            )))),
        }
    }

    fn read(&self, identifier: &str) -> Info {
        let text = self.content(identifier)?;
        composer_json(&text, identifier, || {
            let at = url_encode(identifier);
            let commit = self.get(&format!("{}/commits/{at}", self.repository()))?;
            let date = commit
                .get("commit")
                .and_then(|c| c.get("committer")?.get("date"));
            Ok(date.and_then(rfc3339))
        })
    }

    /// `getFundingInfo`: the repository's FUNDING.yml, else its owner's.
    fn funding(&self) -> Option<Value> {
        let read = || {
            if self.host != "github.com" {
                return None;
            }
            let api = format!("{}/repos/{}", self.api_url(), self.owner);
            [
                format!("{api}/{}/contents/.github/FUNDING.yml", self.name),
                format!("{api}/.github/contents/FUNDING.yml"),
            ]
            .iter()
            .find_map(|url| {
                let file = self.get(url).ok()?;
                let text = |key: &str| file.get(key).and_then(Value::as_str);
                let content = (text("encoding") == Some("base64")).then(|| text("content"))??;
                Some(base64_decode(content)).filter(|c| !c.is_empty() && c != b"0")
            })
            .and_then(|yml| funding(&String::from_utf8_lossy(&yml)))
        };
        self.funding.get_or_init(read).clone()
    }
}

/// The links of a FUNDING.yml, read line by line as Composer does: a list as Composer's array, whose keys show where
/// an unusable entry was left out.
fn funding(yml: &str) -> Option<Value> {
    let re = |p: &str| Regex::new(p).expect("valid pattern");
    let entry = re(r"^(\w+)\s*:\s*(.+)$");
    let inline = re(r"^\[(.*?)\](?:\s*#.*)?$");
    let single = re(r"^([^#].*?)(?:\s+#.*)?$");
    let item = re(r"^-\s*(.+)(?:\s+#.*)?$");
    let listed = re(r"^(.+),(?:\s*#.*)?$");
    let bare = re(r"^[a-z0-9-]++\.[a-z]{2,3}$");
    let clean = |s: &str| s.trim_matches(['"', '\'', ' ']).to_string();
    let mut found: Vec<(String, String)> = vec![];
    // Composer also means to open a list at `kind: #`, but takes that line for an entry first.
    let mut key: Option<String> = None;
    for line in yml.split('\n') {
        let line = line.trim_matches([' ', '\t', '\r', '\0', '\x0b']);
        let first = |re: &Regex, s: &str| captures(re, s).and_then(|c| c[1].clone());
        if let Some(c) = captures(&entry, line) {
            let (kind, value) = (c[1].clone()?, c[2].clone()?);
            if value == "[" {
                key = Some(kind);
                continue;
            }
            if let Some(list) = first(&inline, &value) {
                found.extend(list.split(',').map(|i| (kind.clone(), clean(i.trim()))));
            } else if let Some(one) = first(&single, &value) {
                found.push((kind, clean(&one)));
            }
            key = None;
        } else if let Some(kind) = &key {
            if let Some(url) = first(&item, line).or_else(|| first(&listed, line)) {
                found.push((kind.clone(), clean(&url)));
            } else if line == "]" {
                key = None;
            }
        }
    }
    let mut kept: Vec<(usize, Value)> = vec![];
    for (at, (kind, url)) in found.into_iter().enumerate() {
        let base = url
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default();
        let url = match kind.as_str() {
            "community_bridge" => format!("https://funding.communitybridge.org/projects/{base}"),
            "github" => format!("https://github.com/{base}"),
            "issuehunt" => format!("https://issuehunt.io/r/{url}"),
            "ko_fi" => format!("https://ko-fi.com/{base}"),
            "liberapay" => format!("https://liberapay.com/{base}"),
            "open_collective" => format!("https://opencollective.com/{base}"),
            "patreon" => format!("https://www.patreon.com/{base}"),
            "tidelift" => format!("https://tidelift.com/funding/github/{url}"),
            "polar" => format!("https://polar.sh/{base}"),
            "buy_me_a_coffee" => format!("https://www.buymeacoffee.com/{base}"),
            "thanks_dev" => format!("https://thanks.dev/{url}"),
            "otechie" => format!("https://otechie.com/{base}"),
            "custom" => match parse_url(&url) {
                None => continue,
                Some(p) if p.scheme.is_none() && p.host.is_none() => {
                    if !bare.is_match(url.as_bytes()).unwrap_or(false) {
                        continue;
                    }
                    format!("https://{url}")
                }
                Some(_) => url,
            },
            _ => url,
        };
        kept.push((at, json!({"type": kind, "url": url})));
    }
    if kept.is_empty() {
        return None;
    }
    // Entries left out of the middle leave a PHP array that is no list, which JSON writes as an object.
    if kept.iter().enumerate().all(|(i, (at, _))| i == *at) {
        return Some(Value::Array(kept.into_iter().map(|(_, v)| v).collect()));
    }
    let entries: Map<String, Value> = (kept.into_iter())
        .map(|(at, v)| (at.to_string(), v))
        .collect();
    Some(Value::Object(entries))
}

/// PHP's `urlencode`, for a commit or a branch, which has no space.
fn url_encode(s: &str) -> String {
    use std::fmt::Write as _;
    s.bytes().fold(String::new(), |mut out, b| {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
        out
    })
}

/// PHP's `base64_decode`, which passes over what is not of the alphabet: GitHub breaks the lines.
fn base64_decode(s: &str) -> Vec<u8> {
    let (mut out, mut bits, mut held) = (vec![], 0u32, 0);
    for b in s.bytes() {
        let value = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = bits << 6 | u32::from(value);
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held & 0xff) as u8);
        }
    }
    out
}

impl Driver for GitHubDriver<'_> {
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
        let page = format!("https://{}/{}/{}", self.host, self.owner, self.name);
        if composer.contains_key("support") && !isset(&composer, "support") {
            composer.shift_remove("support");
        }
        let links = support(&mut composer);
        if !isset(links, "source") {
            let at = label(self, identifier);
            links.insert("source".into(), format!("{page}/tree/{at}").into());
        }
        if !isset(links, "issues") && self.has_issues {
            links.insert("issues".into(), format!("{page}/issues").into());
        }
        if !isset(&composer, "abandoned") && self.archived {
            composer.insert("abandoned".into(), true.into());
        }
        if !isset(&composer, "funding")
            && let Some(funding) = self.funding()
        {
            composer.insert("funding".into(), funding);
        }
        Ok(Some(composer))
    }

    fn root_name(&self) -> Result<Option<String>> {
        if let Some(git) = &self.git {
            return git.root_name();
        }
        name_of((|| {
            composer_json(&self.content(&self.root)?, &self.root, || Ok(None))
        })())
    }

    fn source(&self, identifier: &str) -> Value {
        if let Some(git) = &self.git {
            return git.source(identifier);
        }
        // A private repository's source is cloned with the user's key.
        let url = if self.private {
            self.ssh_url()
        } else {
            format!("https://{}/{}/{}.git", self.host, self.owner, self.name)
        };
        json!({"type": "git", "url": url, "reference": identifier})
    }

    fn dist(&self, identifier: &str) -> Value {
        let url = format!("{}/zipball/{identifier}", self.repository());
        json!({"type": "zip", "url": url, "reference": identifier, "shasum": ""})
    }
}
