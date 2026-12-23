//! Running git: Composer's `Util\Git`. Every command is an argument list, never a shell line. A credential reaches git
//! through the environment and a credential helper, so it is in no process's arguments and in no `.git/config`.

use super::is_local;
use crate::error::{Error, Result, bail};
use crate::fetch::Fetcher;
use pcre2::bytes::Regex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

/// What a git command left.
#[derive(Debug, Default)]
pub(super) struct Output {
    pub(super) ok: bool,
    pub(super) stdout: Vec<u8>,
    pub(super) stderr: String,
}

impl Output {
    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    /// `ProcessExecutor::splitLines`.
    pub(super) fn lines(&self) -> Vec<String> {
        self.text().trim().lines().map(String::from).collect()
    }
}

/// `git` in Composer's environment (`GitUtil::cleanEnv`): no terminal prompt, no repository from the caller's
/// environment and untranslated messages, with no input to read.
fn command(dir: Option<&Path>) -> Command {
    let mut command = Command::new("git");
    crate::env::apply(&mut command)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LANGUAGE", "C")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("DYLD_LIBRARY_PATH")
        .stdin(Stdio::null());
    if let Some(dir) = dir {
        command.current_dir(dir);
        // A bare repository is named to git, which `safe.bareRepository=explicit` asks for.
        if dir.join("objects").is_dir() && dir.join("HEAD").is_file() && !dir.join(".git").exists()
        {
            command.arg("--git-dir=.");
        }
    }
    command
}

fn output(command: &mut Command) -> Result<Output> {
    let out = command.output().map_err(|e| {
        Error::msg(format!(
            "can't run git, check that it is installed and in your PATH: {e}"
        ))
    })?;
    Ok(Output {
        ok: out.status.success(),
        stdout: out.stdout,
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Runs git in `dir`; an error only when git can't be run.
pub(super) fn run(dir: &Path, args: &[&str]) -> Result<Output> {
    output(command(Some(dir)).args(args))
}

/// The value of `key` in git's config as seen from `dir`.
pub(crate) fn git_config(dir: &Path, key: &str) -> Option<String> {
    let out = run(dir, &["config", key]).ok()?;
    let value = out.text().trim().to_string();
    (out.ok && !value.is_empty()).then_some(value)
}

/// `GitUtil::getVersion`, its first two parts.
pub(super) fn version() -> Option<(u32, u32)> {
    static VERSION: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    *VERSION.get_or_init(|| {
        let out = output(command(None).arg("--version")).ok()?.text();
        let mut parts = out.strip_prefix("git version ")?.split('.');
        Some((
            parts.next()?.parse().ok()?,
            parts.next()?.trim().parse().ok()?,
        ))
    })
}

/// Refuses what git could take for something other than a repository's address or a ref: an option, or a transport
/// that runs a command (`ext::sh -c …`, `fd::`). The callers pass `--` and turn those transports off as well.
pub(super) fn refuse(value: &str) -> Result<()> {
    static RUNS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:[a-z0-9][a-z0-9+.-]*::)*(?:ext|fd)::").expect("valid pattern")
    });
    let shown = || sanitize(value).replace(|c: char| c.is_control(), "?");
    if value.starts_with('-') {
        bail!(
            "{} starts with a -, which git would read as an option",
            shown()
        );
    }
    if value.contains(|c: char| c.is_control()) {
        bail!("{} has a control character", shown());
    }
    if RUNS.is_match(value.as_bytes())? {
        bail!("{} uses a git transport that runs a command", shown());
    }
    Ok(())
}

/// Text that may name URLs, without the user information in them: Composer's `Url::sanitize`, which leaves a short
/// user name in place; here the whole of it goes unless it is only a name, as in `ssh://git@host`.
pub(super) fn sanitize(text: &str) -> String {
    static LOGIN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)([a-z][a-z0-9+.-]*://)([^:/\s?#@]*)(:[^/\s?#]*)?@").expect("valid pattern")
    });
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"([&?][a-z_-]*(?:token|secret|password|key)=)[^&\s]+").expect("valid pattern")
    });
    let mut out = replace(&LOGIN, text, &mut |c| {
        let (scheme, user) = (group(c, 1), group(c, 2));
        let name = c.get(3).is_none() && user.len() < 12;
        format!("{scheme}{}@", if name { &user } else { "***" })
    });
    out = replace(&TOKEN, &out, &mut |c| format!("{}***", group(c, 1)));
    out
}

pub(super) fn group(c: &pcre2::bytes::Captures, i: usize) -> String {
    c.get(i).map_or_else(String::new, |m| {
        String::from_utf8_lossy(m.as_bytes()).into_owned()
    })
}

pub(super) fn captures(re: &Regex, text: &str) -> Option<Vec<Option<String>>> {
    let c = re.captures(text.as_bytes()).ok()??;
    Some(
        (0..c.len())
            .map(|i| {
                c.get(i)
                    .map(|m| String::from_utf8_lossy(m.as_bytes()).into_owned())
            })
            .collect(),
    )
}

/// `Preg::replaceCallback`.
pub(super) fn replace(
    re: &Regex,
    text: &str,
    with: &mut dyn FnMut(&pcre2::bytes::Captures) -> String,
) -> String {
    let mut out = String::new();
    let mut at = 0;
    for c in re.captures_iter(text.as_bytes()).flatten() {
        let whole = c.get(0).expect("the match");
        out.push_str(&text[at..whole.start()]);
        out.push_str(&with(&c));
        at = whole.end();
    }
    out + &text[at..]
}

/// `Url::stripCredentials`: `url` as a `.git/config` may hold it.
pub(super) fn strip_credentials(url: &str) -> String {
    static LOGIN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)([a-z0-9][a-z0-9+.-]*://)([^:/\s?#]*)(?::([^\s/?#]*))?@")
            .expect("valid pattern")
    });
    replace(&LOGIN, url, &mut |c| {
        let (scheme, user) = (group(c, 1), group(c, 2));
        let web = ["http://", "https://"].contains(&scheme.to_ascii_lowercase().as_str());
        if group(c, 3).is_empty() && !web {
            format!("{scheme}{user}@")
        } else {
            scheme
        }
    })
}

/// PHP's `rawurldecode`.
pub(super) fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| s.get(i + 1..i + 3))
            .flatten()
            .filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A user name and a password.
type Login = (String, String);

/// An http(s) `url` without its user information, and that as a login. A name alone stays in the URL, for a
/// credential helper to complete, unless it looks like a token.
fn split_login(url: &str) -> (String, Option<Login>) {
    static LOGIN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(https?://)([^:/?#]*)(?::([^/?#]*))?@(.*)$").expect("valid pattern")
    });
    let Some(c) = captures(&LOGIN, url) else {
        return (url.into(), None);
    };
    let part = |i: usize| c[i].clone().unwrap_or_default();
    if c[3].is_none() && part(2).len() < 12 {
        return (url.into(), None);
    }
    let login = (url_decode(&part(2)), url_decode(&part(3)));
    (format!("{}{}", part(1), part(4)), Some(login))
}

/// The arguments and the environment that log git in at the host of `url`, and nowhere else: a credential helper for
/// that host alone, in place of the user's helpers. The helper is one fixed line that prints two variables; git asks
/// it only for that host, so a redirect elsewhere doesn't get the login.
fn log_in(command: &mut Command, url: &str, login: &Login) -> Result<()> {
    static HOST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(https?://)([a-z0-9._-]+(?::[0-9]+)?|\[[0-9a-f:.]+\](?::[0-9]+)?)(?:/|$)")
            .expect("valid pattern")
    });
    const HELPER: &str = r#"!f() { test "$1" = get && printf 'username=%s\npassword=%s\n' "$PUN_GIT_USERNAME" "$PUN_GIT_PASSWORD"; }; f"#;
    let Some(c) = captures(&HOST, url) else {
        bail!("{} has no host to log in to", sanitize(url));
    };
    if [&login.0, &login.1]
        .iter()
        .any(|s| s.contains(['\n', '\r', '\0']))
    {
        bail!("the login for {} has a line break", sanitize(url));
    }
    let host = c[0].as_deref().unwrap_or_default().trim_end_matches('/');
    command
        .args(["-c", "credential.helper="])
        .args(["-c", &format!("credential.{host}.helper={HELPER}")])
        .env("PUN_GIT_USERNAME", &login.0)
        .env("PUN_GIT_PASSWORD", &login.1);
    Ok(())
}

/// `in_array`'s domains as a pattern.
fn any_of(domains: &[String]) -> String {
    let quoted: Vec<String> = domains.iter().map(|d| crate::php::preg_quote(d)).collect();
    format!("({})", quoted.join("|"))
}

/// Git over the network, with the project's credentials.
pub(super) struct Remote<'a> {
    pub(super) fetcher: &'a Fetcher,
}

/// The place of the URL in a [`Remote::run`] command.
pub(super) const URL: &str = "%url%";

impl Remote<'_> {
    /// `runCommand`: the commands, each with [`URL`] replaced, against `url` and then against what else can reach the
    /// same repository (GitHub over ssh, the login auth.json has for the host) until one address works; the last
    /// command's output. The commands run in `dir`, but with `clone`, which makes `dir`, the first runs outside it and
    /// a failure removes it.
    #[expect(
        clippy::too_many_lines,
        reason = "a port of runCommand, kept as one function as upstream has it"
    )]
    pub(super) fn run(
        &self,
        commands: &[&[&str]],
        url: &str,
        dir: &Path,
        clone: bool,
    ) -> Result<Output> {
        static BAD_SSH: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^ssh://[^@]+@[^:]+:[^0-9]+").expect("valid pattern"));
        refuse(url)?;
        self.fetcher.prohibited(url)?;
        if BAD_SSH.is_match(url.as_bytes())? {
            bail!(
                "The source URL {} is invalid, ssh URLs should have a port number after \":\".\nUse ssh://git@example.com:22/path or just git@example.com:path if you do not want to provide a password or custom port.",
                sanitize(url)
            );
        }
        // Why the last address didn't work.
        let failure = RefCell::new(String::new());
        let mut tried: Vec<String> = vec![];
        let mut attempt = |url: &str, login: Option<&Login>| -> Result<Option<Output>> {
            if login.is_none() {
                if tried.iter().any(|t| t == url) {
                    return Ok(None);
                }
                tried.push(url.into());
            }
            let (url, embedded) = split_login(url);
            let login = login.or(embedded.as_ref());
            let mut last = Output::default();
            for (i, args) in commands.iter().enumerate() {
                let mut command = command((!clone || i > 0).then_some(dir));
                command.args([
                    "-c",
                    "protocol.ext.allow=never",
                    "-c",
                    "protocol.fd.allow=never",
                ]);
                if let Some(login) = login {
                    log_in(&mut command, &url, login)?;
                }
                let args = args.iter().map(|a| if *a == URL { &url } else { *a });
                last = output(command.args(args.clone()))?;
                if !last.ok {
                    let shown: Vec<&str> = args.collect();
                    let mut error = format!("git {}: {}", shown.join(" "), last.stderr.trim());
                    // Neither is in the arguments, but a server or a helper could echo one.
                    for secret in login.into_iter().flat_map(|l| [&l.1, &l.0]) {
                        if secret.len() > 3 && secret != "x-oauth-basic" {
                            error = error.replace(secret.as_str(), "***");
                        }
                    }
                    failure.replace(sanitize(&error));
                    if clone {
                        crate::fetch::remove(dir)?;
                    }
                    return Ok(None);
                }
            }
            Ok(Some(last))
        };
        let pattern = |p: &str| Regex::new(p).expect("valid pattern");
        let (hub, lab) = (
            any_of(&self.fetcher.github_domains()),
            any_of(&self.fetcher.gitlab_domains()),
        );
        let protocols = self
            .fetcher
            .vcs
            .github_protocols(self.fetcher.secure_http());
        if let Some(c) = captures(&pattern(&format!("^(?:https?|git)://{hub}/(.*)")), url) {
            let (host, path) = (part(&c, 1), part(&c, 2));
            for protocol in &protocols {
                let url = if protocol == "ssh" {
                    format!("git@{host}:{path}")
                } else {
                    format!("{protocol}://{host}/{path}")
                };
                if let Some(out) = attempt(&url, None)? {
                    return Ok(out);
                }
            }
            if self.fetcher.login(&host).is_none() {
                bail!(
                    "Failed to clone {} via {} protocols, aborting.\n{}",
                    sanitize(url),
                    protocols.join(", "),
                    failure.borrow()
                );
            }
        }
        let ssh_hub = pattern(&format!(r"(?i)^git@{hub}:(.+?)\.git$"));
        let skip = captures(&ssh_hub, url).is_some() && !protocols.iter().any(|p| p == "ssh");
        if !skip && let Some(out) = attempt(url, None)? {
            return Ok(out);
        }
        let login = |host: &str| {
            (self.fetcher.login(host)).or_else(|| {
                (self
                    .fetcher
                    .authorize(host)
                    .then(|| self.fetcher.login(host)))
                .flatten()
            })
        };
        let web_hub = pattern(&format!(r"(?i)^https?://{hub}/(.*?)(?:\.git)?$"));
        let bucket = pattern(
            r"(?i)^(?:https?://|git@(?:ssh\.)?|ssh://git@(?:ssh\.)?)(bitbucket\.org)[/:](.+?)(?:\.git)?$",
        );
        let labs = pattern(&format!(r"(?i)^(https?)://{lab}/(.*)"));
        let ssh_lab = pattern(&format!(r"(?i)^git@{lab}:(.+?\.git)$"));
        let web = pattern(r"(?i)^(https?://)([^/]+)(.*)$");
        if let Some(c) = captures(&ssh_hub, url).or_else(|| captures(&web_hub, url)) {
            let (host, path) = (part(&c, 1), part(&c, 2));
            if let Some(login) = login(&host)
                && let Some(out) = attempt(&format!("https://{host}/{path}.git"), Some(&login))?
            {
                return Ok(out);
            }
        } else if let Some(c) = captures(&bucket, url) {
            let (host, path) = (part(&c, 1), part(&c, 2));
            if let Some((mut user, password)) = self.fetcher.login(&host) {
                if password.starts_with("ATAT") {
                    user = "x-bitbucket-api-token-auth".into();
                }
                let web = format!("https://{host}/{path}.git");
                if let Some(out) = attempt(&web, Some(&(user, password)))? {
                    return Ok(out);
                }
            }
            let ssh = format!("git@ssh.bitbucket.org:{path}.git");
            if ssh != url
                && let Some(out) = attempt(&ssh, None)?
            {
                return Ok(out);
            }
        } else if let Some((scheme, host, path)) = (captures(&labs, url))
            .map(|c| (part(&c, 1), part(&c, 2), part(&c, 3)))
            .or_else(|| {
                let c = captures(&ssh_lab, url)?;
                Some(("https".into(), part(&c, 1), part(&c, 2)))
            })
        {
            if let Some((user, password)) = login(&host) {
                // The token kinds are named where the password is; to git they are the user.
                let login = if ["private-token", "oauth2", "gitlab-ci-token"]
                    .contains(&password.as_str())
                {
                    (password, user)
                } else {
                    (user, password)
                };
                let web = format!("{scheme}://{host}/{path}");
                if let Some(out) = attempt(&web, Some(&login))? {
                    return Ok(out);
                }
            }
        } else if asked_to_log_in(&failure.borrow())
            && let Some(c) = captures(&web, url)
        {
            let host = part(&c, 2);
            let host = host.rsplit_once('@').map_or(host.as_str(), |h| h.1);
            if let Some(login) = self.fetcher.login(host) {
                let web = format!("{}{host}{}", part(&c, 1), part(&c, 3));
                if let Some(out) = attempt(&web, Some(&login))? {
                    return Ok(out);
                }
            }
        }
        bail!("Failed to execute {}", failure.borrow())
    }

    /// Where Composer's cache keeps the mirror of `url`.
    pub(super) fn mirror(&self, url: &str) -> Result<PathBuf> {
        let Some(cache) = &self.fetcher.vcs.vcs_cache else {
            bail!(
                "reading {} needs a cache directory, and there is none (COMPOSER_CACHE_DIR)",
                sanitize(url)
            );
        };
        let name = super::cache_name(url);
        // `.` and `..` would be the cache directory and the one above it, which a sync clears.
        if name.trim_matches('.').is_empty() {
            bail!("{} is not a repository's address", sanitize(url));
        }
        Ok(cache.join(name))
    }

    /// `syncMirror`: brings the mirror of `url` in `dir` up to date, or clones it; false when an existing one could
    /// not be updated (it stays as it was).
    pub(super) fn sync(&self, url: &str, dir: &Path) -> Result<bool> {
        if !matches!(super::network_off().as_str(), "" | "0" | "prime") {
            return Ok(false);
        }
        let clean = strip_credentials(url);
        let set_url = ["remote", "set-url", "origin", "--", URL];
        if is_mirror(dir) {
            let done = self.run(
                &[
                    &set_url,
                    &[
                        "-c",
                        "remote.origin.followRemoteHEAD=always",
                        "remote",
                        "update",
                        "--prune",
                        "origin",
                    ],
                    &["gc", "--auto"],
                ],
                url,
                dir,
                false,
            );
            run(dir, &["remote", "set-url", "origin", "--", &clean])?;
            if let Err(e) = done {
                self.fetcher.warn(format!(
                    "Failed to update {}, package information from this repository may be outdated: {e}",
                    sanitize(url)
                ));
                return Ok(false);
            }
            return Ok(true);
        }
        crate::fetch::remove(dir)?;
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let at = dir.to_string_lossy();
        let clone: &[&[&str]] = &[&["clone", "--mirror", "--", URL, &at]];
        self.run(clone, url, dir, true)?;
        run(dir, &["remote", "set-url", "origin", "--", &clean])?;
        Ok(true)
    }

    /// `fetchRefOrSyncMirror`: whether the mirror of `url` in `dir` has `reference`, after a sync when it doesn't, or
    /// when no branch or tag is named after `version`, which was then force-pushed or tagged since.
    pub(super) fn has(
        &self,
        url: &str,
        dir: &Path,
        reference: &str,
        version: &str,
    ) -> Result<bool> {
        let present = || -> Result<bool> {
            let commit = format!("{reference}^{{commit}}");
            Ok(is_mirror(dir) && run(dir, &["rev-parse", "--quiet", "--verify", &commit])?.ok)
        };
        if present()? {
            let branch = branch_of(version);
            let named =
                |command: &str, prefix: &str| -> Result<bool> {
                    let out = run(dir, &[command])?;
                    let names = out.lines();
                    let mut names = names.iter().map(|l| l.trim_start_matches([' ', '*']));
                    Ok(!out.ok
                        || names.any(|n| n == branch || n.strip_prefix(prefix) == Some(&branch)))
                };
            if !named("branch", "v")? && !named("tag", "")? {
                self.sync(url, dir)?;
            }
            return Ok(true);
        }
        Ok(self.sync(url, dir)? && present()?)
    }
}

/// `getAuthenticationFailure`: whether git's error says the host wants a login.
fn asked_to_log_in(failure: &str) -> bool {
    [
        "fatal: Authentication failed",
        "remote error: Invalid username or password.",
        "error: 401 Unauthorized",
        "fatal: unable to access",
        "fatal: could not read Username",
    ]
    .iter()
    .any(|f| failure.contains(f))
}

fn part(c: &[Option<String>], i: usize) -> String {
    c.get(i).cloned().flatten().unwrap_or_default()
}

/// Whether `dir` is the top of a bare repository.
fn is_mirror(dir: &Path) -> bool {
    dir.is_dir()
        && run(dir, &["rev-parse", "--git-dir"]).is_ok_and(|o| o.ok && o.text().trim() == ".")
}

/// The branch a pretty version names: without `dev-` before it or `.x-dev` after it.
pub(super) fn branch_of(version: &str) -> String {
    static DEV: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(?:^dev-|(?:\.x)?-dev$)").expect("valid pattern"));
    replace(&DEV, version, &mut |_| String::new())
}

/// Held while a mirror is synced and read, so two packages from one repository don't sync it at once.
pub(super) fn lock(dir: &Path) -> Arc<Mutex<()>> {
    static LOCKS: LazyLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = LazyLock::new(Mutex::default);
    let mut locks = LOCKS.lock().expect("the mirrors");
    Arc::clone(locks.entry(dir.to_path_buf()).or_default())
}

/// `checkForRepoOwnershipError`: git's refusal to read a repository another user owns, which is not "no repository".
pub(super) fn check_owner(out: &Output, path: &Path) -> Result<()> {
    if out.stderr.contains("fatal: detected dubious ownership") {
        bail!(
            "The repository at \"{}\" does not have the correct ownership and git refuses to use it:\n\n{}",
            path.display(),
            out.stderr.trim()
        );
    }
    Ok(())
}

/// The path of a local `url` (`Filesystem::getPlatformPath`), from `base`; none for a remote one.
pub(super) fn local_path(url: &str, base: &Path) -> Option<PathBuf> {
    is_local(url).then(|| base.join(super::platform_path(url)))
}
