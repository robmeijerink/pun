//! Composer plugins, run on Composer's own classes. A plugin is PHP written against Composer's API, so pun runs it
//! in a host process (`assets/plugin-host.php`) on the system PHP and the pinned `composer.phar`, which builds the
//! same `Composer` object `composer install` builds and lets Composer's `PluginManager` activate the allowed plugins.
//! The [`Dispatcher`] sends each event to the host around the project's scripts, in Composer's order.

use crate::Env;
use crate::composer_config::Config;
use crate::error::{Context, Error, Result, bail};
use crate::fetch::{Auth, Fetcher, composer_dirs, store};
use crate::install::dirs;
use crate::php::sha256;
use crate::plugins::{NATIVE, allowed};
use crate::scripts::{Heard, Helper, Runner};
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// The Composer the host runs: the version pun's behaviour is checked against.
const COMPOSER: &str = "2.11.2";
const COMPOSER_SHA256: &str = "dd158c0afd41d15fac89e1b4e47b5d42911fe316c3687cd5edac98319b25d028";

/// The pinned composer.phar in Composer's cache (`cache`), downloaded and checked the first time, right after
/// `announce`. Without a cache, or with one that is `read_only`, it goes in the host's own directory (`private`), not a
/// shared one where another account could swap it after the check.
fn phar(
    cache: Option<&Path>,
    read_only: bool,
    private: &Path,
    announce: impl FnOnce(),
) -> Result<PathBuf> {
    let name = format!("composer-{COMPOSER}.phar");
    let cached = cache.map(|c| c.join("pun").join(&name));
    if let Some(path) = &cached
        && std::fs::read(path).is_ok_and(|b| sha256(&b) == COMPOSER_SHA256)
    {
        return Ok(path.clone());
    }
    announce();
    let url = format!("https://getcomposer.org/download/{COMPOSER}/composer.phar");
    let fetched = Fetcher::new(None, Auth::default(), true).get(&url);
    let bytes = fetched.context(format!(
        "can't download Composer {COMPOSER}, which runs the project's Composer plugins, from {url}"
    ))?;
    let got = sha256(&bytes);
    if got != COMPOSER_SHA256 {
        bail!("{url} has sha256 {got}, but Composer {COMPOSER}'s is {COMPOSER_SHA256}");
    }
    let path = (cached.filter(|_| !read_only)).unwrap_or_else(|| private.join(&name));
    store(&path, &bytes).with_context(|| format!("can't write {}", path.display()))?;
    Ok(path)
}

/// The line pun prints before it downloads Composer, naming the plugins that need it.
fn downloading(plugins: &[String]) -> String {
    let names = match plugins {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => plugins.join(", "),
    };
    format!("Downloading Composer {COMPOSER} to run {names}")
}

/// A running plugin host.
struct Host {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    token: String,
    /// The host script's directory, kept while PHP runs (and reads the phar when it has no cache).
    _helper: Helper,
}

impl Host {
    /// Starts the host for `plugins`; `late` when this command installed them (see the host's header). Says so when it
    /// downloads Composer first, unless `quiet`.
    #[expect(
        clippy::print_stderr,
        reason = "the line before Composer's download goes to stderr, beside the scripts' echo"
    )]
    #[expect(
        clippy::too_many_arguments,
        reason = "the host's inputs, each from another part of the command"
    )]
    fn start(
        root: &Path,
        php: &str,
        cache: Option<&Path>,
        read_only: bool,
        late: bool,
        plugins: &[String],
        quiet: bool,
        options: &Value,
    ) -> Result<Host> {
        let helper = Helper::new("plugin-host.php", include_str!("../assets/plugin-host.php"))?;
        let phar = phar(cache, read_only, helper.dir(), || {
            if !quiet {
                eprintln!("{}", downloading(plugins));
            }
        })?;
        let nanos = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
            .map_or(0, |d| d.as_nanos());
        let token = format!("\u{1e}pun-plugin-host-{}-{nanos}:", std::process::id());
        let child = crate::env::apply(&mut Command::new(php))
            .arg(&helper.path)
            .arg(&phar)
            .arg(if late { "late" } else { "init" })
            .args(NATIVE)
            .current_dir(root)
            .env("PUN_PLUGIN_HOST_TOKEN", &token)
            .env("PUN_PLUGIN_HOST_OPTIONS", options.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn();
        let mut child =
            child.with_context(|| format!("can't run {php} for the Composer plugins"))?;
        let pipes = child.stdin.take().zip(child.stdout.take());
        let (stdin, stdout) = pipes.context("can't talk to the Composer plugin host")?;
        let mut host = Host {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            token,
            _helper: helper,
        };
        (host.answer()).context("Composer couldn't load the project's plugins")?;
        Ok(host)
    }

    fn request(&mut self, request: &Value) -> Result<Map<String, Value>> {
        writeln!(self.stdin, "{request}")?;
        self.stdin.flush()?;
        self.answer()
    }

    /// Passes the plugins' output on until the host's answer.
    fn answer(&mut self) -> Result<Map<String, Value>> {
        let mut out = std::io::stdout().lock();
        let mut line = vec![];
        loop {
            line.clear();
            if self.stdout.read_until(b'\n', &mut line)? == 0 {
                bail!("the Composer plugin host stopped");
            }
            let text = String::from_utf8_lossy(&line);
            let Some((before, reply)) = text.split_once(&self.token) else {
                out.write_all(&line)?;
                continue;
            };
            out.write_all(before.as_bytes())?;
            let reply: Map<String, Value> = serde_json::from_str(reply.trim_end())?;
            return match reply.get("error").and_then(Value::as_str) {
                Some(e) => Err(Error::msg(e)),
                None => Ok(reply),
            };
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The plugins the host has to run, by name: allowed `composer-plugin` packages in installed.json that pun doesn't run
/// itself.
/// installed.json is read for the two fields it needs, not into maps: it runs before every command's first event.
fn hosted_plugins(vendor: &Path, config: &Map<String, Value>) -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct Entry {
        name: String,
        #[serde(rename = "type")]
        kind: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct Repository {
        packages: Vec<Entry>,
    }
    let Ok(bytes) = std::fs::read(vendor.join("composer/installed.json")) else {
        return vec![];
    };
    let entries = (serde_json::from_slice::<Repository>(&bytes).map(|r| r.packages))
        .or_else(|_| serde_json::from_slice::<Vec<Entry>>(&bytes))
        .unwrap_or_default();
    (entries.into_iter())
        .filter(|e| hosted(&e.name, e.kind.as_deref(), config))
        .map(|e| e.name)
        .collect()
}

/// Whether the package is an allowed plugin that only the host can run.
pub(crate) fn hosted(name: &str, kind: Option<&str>, config: &Map<String, Value>) -> bool {
    let name = name.to_ascii_lowercase();
    kind == Some("composer-plugin") && !NATIVE.contains(&name.as_str()) && allowed(config, &name)
}

/// Dispatches a command's events: each one's plugin listeners at priority 0 and up, then the project's scripts,
/// then its negative-priority listeners, as Composer's `EventDispatcher` orders them. `--no-scripts` drops only the
/// scripts, as in Composer; `--no-plugins` drops the plugins.
pub struct Dispatcher {
    scripts: Runner,
    run_scripts: bool,
    plugins: Option<Plugins>,
}

/// What Composer's install, update, require and create-project commands set on the `Installer` that runs the
/// events. Symfony Flex finds that installer in the backtrace and clones it to run an install of its own.
#[derive(Clone, Debug, Default, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per option of Composer's command"
)]
pub struct InstallerOptions {
    pub ignore_platform_reqs: bool,
    pub ignore_platform_req: Vec<String>,
    pub prefer_source: bool,
    pub prefer_dist: bool,
    pub no_autoloader: bool,
    pub optimize_autoloader: bool,
    pub classmap_authoritative: bool,
    pub apcu_autoloader: bool,
    pub apcu_autoloader_prefix: Option<String>,
}

/// The name of Composer's event between writing the lock and changing `vendor/`: only plugins listen to it.
pub const PRE_OPERATIONS_EXEC: &str = "pre-operations-exec";

struct Plugins {
    root: PathBuf,
    vendor: PathBuf,
    config: Map<String, Value>,
    cache: Option<PathBuf>,
    /// The host's `PUN_PLUGIN_HOST_OPTIONS`.
    options: Value,
    host: Option<Host>,
    /// installed.json's modification time and size when the command started, and when the host was last checked
    /// against it.
    initial: Option<(std::time::SystemTime, u64)>,
    seen: Option<(std::time::SystemTime, u64)>,
}

fn installed_state(vendor: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(vendor.join("composer/installed.json")).ok()?;
    Some((m.modified().ok()?, m.len()))
}

impl Plugins {
    /// The host for the plugins installed now: started when the first one is installed, told when they change.
    fn host(&mut self, php: &str, quiet: bool) -> Result<Option<&mut Host>> {
        let state = installed_state(&self.vendor);
        if state != self.seen {
            self.seen = state;
            if let Some(host) = &mut self.host {
                host.request(&json!({"op": "sync"}))?;
            } else {
                let plugins = hosted_plugins(&self.vendor, &self.config);
                if !plugins.is_empty() {
                    let late = state != self.initial;
                    let cache = self.cache.as_deref();
                    let manifest = json!({"config": self.config});
                    let home = composer_dirs().map(|(home, _)| home);
                    let env = std::rc::Rc::new(crate::env::var);
                    let read_only = Config::of_project(
                        &self.root,
                        manifest.as_object(),
                        home.as_deref(),
                        None,
                        None,
                        env,
                    )
                    .flag("cache-read-only")?;
                    self.host = Some(Host::start(
                        &self.root,
                        php,
                        cache,
                        read_only,
                        late,
                        &plugins,
                        quiet,
                        &self.options,
                    )?);
                }
            }
        }
        Ok(self.host.as_mut())
    }
}

impl Dispatcher {
    pub fn new(
        root: &Path,
        manifest: &Map<String, Value>,
        dev_mode: bool,
        run_scripts: bool,
        run_plugins: bool,
        cache: Option<&Path>,
        env: Env,
    ) -> Dispatcher {
        let d = dirs(&root.to_string_lossy(), manifest);
        let plugins = run_plugins.then(|| Plugins {
            root: root.to_path_buf(),
            vendor: PathBuf::from(&d.vendor),
            initial: installed_state(Path::new(&d.vendor)),
            config: (manifest.get("config").and_then(Value::as_object))
                .cloned()
                .unwrap_or_default(),
            cache: cache.map(Path::to_path_buf),
            options: json!({"scripts": run_scripts, "installer": null}),
            host: None,
            seen: None,
        });
        Dispatcher {
            scripts: Runner::new(root, &d.vendor, &d.bin, manifest, dev_mode, env),
            run_scripts,
            plugins,
        }
    }

    pub fn dispatch(&mut self, event: &str) -> Result<()> {
        if event == PRE_OPERATIONS_EXEC {
            return self.operations();
        }
        self.dispatch_script(event, &[])
    }

    /// Runs the events in Composer's `Installer`, set up with `options`, as an install or update does. Before the host
    /// starts.
    pub fn installer(&mut self, options: &InstallerOptions) {
        if let Some(p) = &mut self.plugins {
            p.options["installer"] = json!(options);
        }
    }

    /// `pre-operations-exec`, with the operations from vendor/ to the lock.
    fn operations(&mut self) -> Result<()> {
        let dev = self.scripts.dev_mode;
        if let Some(p) = &mut self.plugins
            && let Some(host) = p.host(&self.scripts.php, self.scripts.quiet)?
        {
            (host.request(&json!({"op": "operations", "dev": dev}))).with_context(|| {
                format!("a Composer plugin failed on the {PRE_OPERATIONS_EXEC} event")
            })?;
        }
        Ok(())
    }

    /// Whether the scripts print each command before it runs (the default).
    pub fn echo(&mut self, on: bool) {
        self.scripts.echo = on;
    }

    /// `-q` (print nothing but the warnings Composer prints anyway) and `-v` (name each command's event).
    pub fn verbosity(&mut self, quiet: bool, verbose: bool) {
        self.scripts.quiet = quiet;
        self.scripts.verbose = verbose;
    }

    /// Sets the scripts' timeout in seconds (0 for none), as `run-script --timeout` does.
    pub fn timeout(&mut self, seconds: u64) {
        self.scripts.timeout = seconds;
    }

    /// Dispatches `event` with the arguments `composer run-script` passes on to its scripts.
    pub fn dispatch_script(&mut self, event: &str, args: &[String]) -> Result<()> {
        let host = match &mut self.plugins {
            Some(p) => p.host(&self.scripts.php, self.scripts.quiet)?,
            None => None,
        };
        let mut hosted = Hosted {
            host,
            dev: self.scripts.dev_mode,
        };
        (self.scripts)
            .dispatch_to(event, args, self.run_scripts, &mut hosted)
            .map(drop)
    }
}

/// The host's plugins, for the events of one dispatch: the event's own, and those its scripts name with `@`.
struct Hosted<'a> {
    host: Option<&'a mut Host>,
    dev: bool,
}

impl crate::scripts::Plugins for Hosted<'_> {
    fn listen(&mut self, event: &str, args: &[String], before: bool) -> Result<Heard> {
        let Some(host) = &mut self.host else {
            return Ok(Heard::default());
        };
        let phase = if before { "before" } else { "after" };
        let request = json!({"op": "dispatch", "event": event, "args": args, "dev": self.dev, "phase": phase});
        let reply = (host.request(&request))
            .with_context(|| format!("a Composer plugin failed on the {event} event"))?;
        let flag = |k: &str| reply.get(k) == Some(&Value::Bool(true));
        Ok(Heard {
            listened: flag("listened"),
            stopped: flag("stopped"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both shapes of installed.json Composer reads (2's `{"packages": [...]}` and 1's list), and none at all: the
    /// allowed plugins, without a library or a plugin `allow-plugins` doesn't allow.
    #[test]
    fn hosts_the_allowed_plugins_in_either_shape() {
        let vendor = std::env::temp_dir().join(format!("pun-needs-host-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&vendor);
        let config = serde_json::json!({"allow-plugins": {"acme/*": true}});
        let config = config.as_object().unwrap();
        assert!(hosted_plugins(&vendor, config).is_empty());
        std::fs::create_dir_all(vendor.join("composer")).unwrap();
        let entries = [
            r#"{"name": "acme/plugin", "type": "composer-plugin"}"#,
            r#"{"name": "acme/library", "type": "library"}"#,
            r#"{"name": "other/plugin", "type": "composer-plugin"}"#,
        ]
        .join(", ");
        for json in [
            format!(r#"{{"packages": [{entries}]}}"#),
            format!("[{entries}]"),
        ] {
            std::fs::write(vendor.join("composer/installed.json"), json).unwrap();
            assert_eq!(hosted_plugins(&vendor, config), ["acme/plugin"]);
            assert!(hosted_plugins(&vendor, &Map::new()).is_empty());
        }
        std::fs::remove_dir_all(&vendor).unwrap();
    }

    /// The line before Composer's download names two plugins with "and", and more with commas before it.
    #[test]
    fn names_the_plugins_it_downloads_composer_for() {
        let line = |names: &[&str]| {
            downloading(&names.iter().map(ToString::to_string).collect::<Vec<_>>())
        };
        assert_eq!(
            line(&["acme/a", "acme/b"]),
            "Downloading Composer 2.11.2 to run acme/a and acme/b"
        );
        assert_eq!(
            line(&["acme/a", "acme/b", "acme/c"]),
            "Downloading Composer 2.11.2 to run acme/a, acme/b and acme/c"
        );
    }
}
