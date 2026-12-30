//! `pun serve`: the project's web server for development. FrankenPHP serves it: the one on the PATH, else a pinned
//! release that Pun downloads once. A project that FrankenPHP's PHP can't run, or a machine without a build, gets
//! PHP's own server with several workers.
//!
//! `--worker` keeps the app in memory between requests. The app must be made for that: a Laravel app with Octane, or a
//! Symfony app whose runtime has a FrankenPHP worker. FrankenPHP restarts the workers when a file changes.

use crate::Exit;
use anyhow::{Context as _, Result, bail};
use pun_packages::constraint::{Constraint, parse};
use pun_packages::version::normalize;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The FrankenPHP release Pun downloads. A new one changes every value down to `EXTENSIONS`: the digests are in
/// `gh api repos/php/frankenphp/releases/tags/v<version>`, and `frankenphp php-cli -r` prints PHP's version and
/// extensions. FrankenPHP rebuilds a release's files in place, so the digests of one version can go stale too; until
/// they are updated, `pun serve` uses PHP's own server.
const FRANKENPHP: &str = "1.14.2";
const PHP: &str = "8.6.1";
const EXTENSIONS: &str = "Core date random lexbor pcre sqlite3 zlib amqp apcu ast bcmath brotli bz2 calendar ctype \
    curl dba Reflection uri session mbstring standard FFI fileinfo filter ftp gd gettext gmp hash iconv exif igbinary \
    json intl SPL ldap lz4 libxml imagick msgpack memcached mysqlnd mysqli zend-opcache parallel pcntl PDO pdo_mysql \
    pdo_pgsql pdo_sqlite pgsql openssl posix Phar readline redis deepclone shmop SimpleXML soap sockets sodium ssh2 \
    sysvmsg sysvsem sysvshm tidy tokenizer dom xlswriter xml xmlreader xmlwriter xsl xz yaml zip zstd";

struct Build {
    asset: &'static str,
    size: u64,
    sha256: &'static str,
}

const LINUX_X86_64: Build = Build {
    asset: "frankenphp-linux-x86_64",
    size: 182_313_328,
    sha256: "241f2c595e7fb1b449e2952632ea35250073ca47e2d8a7f286dca6efd94d16b7",
};
const LINUX_X86_64_GNU: Build = Build {
    asset: "frankenphp-linux-x86_64-gnu",
    size: 187_897_720,
    sha256: "cf4569143134a90e23a0c5603ec6d5b3971edbb818c5d3921137890bb21751d9",
};
const LINUX_ARM64: Build = Build {
    asset: "frankenphp-linux-aarch64",
    size: 178_352_704,
    sha256: "a2fd834344da9835a6f4820d7022e7c016801a5f37ae4bfea119cca9820243a6",
};
const LINUX_ARM64_GNU: Build = Build {
    asset: "frankenphp-linux-aarch64-gnu",
    size: 182_376_672,
    sha256: "3c954ff5bcbd279d92b85608c496a9634831899084eb535d96cbd4bbd31481a2",
};
const MACOS_ARM64: Build = Build {
    asset: "frankenphp-mac-arm64",
    size: 210_290_872,
    sha256: "15706a330ec1535ed7279a13e83e526baaccba13cb220d6c3b7a66648a3a3558",
};

/// The folders frameworks serve, in the order Pun looks for an index.php.
const FOLDERS: [&str; 5] = ["public", "web", "webroot", "pub", "."];

/// PHP's own server looks for no index.php when the path has a dot in it, such as `/livewire/livewire.js`.
const ROUTER: &str = "<?php
if (is_file($_SERVER['DOCUMENT_ROOT'].$_SERVER['SCRIPT_NAME']) || ! is_file($_SERVER['DOCUMENT_ROOT'].'/index.php')) {
    return false;
}
$_SERVER['SCRIPT_NAME'] = $_SERVER['PHP_SELF'] = '/index.php';
$_SERVER['SCRIPT_FILENAME'] = $_SERVER['DOCUMENT_ROOT'].'/index.php';
chdir($_SERVER['DOCUMENT_ROOT']);
require $_SERVER['SCRIPT_FILENAME'];
";

/// Octane's worker, started from outside the project: `octane:install` puts such a file in public.
const OCTANE: &str = "<?php
require $_SERVER['APP_BASE_PATH'].'/vendor/laravel/octane/bin/frankenphp-worker.php';
";

/// The folders of a project whose files change while it runs, or are too many to watch.
const UNWATCHED: [&str; 4] = ["node_modules", "storage", "var", "vendor"];

#[derive(clap::Args)]
pub(crate) struct ServeArgs {
    /// The folder to serve (default: public, web, webroot, pub or this folder, the first with an index.php)
    folder: Option<PathBuf>,
    /// The address to listen on; 0.0.0.0 lets other machines connect
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    /// The port to listen on (default: 8000, or the next free one)
    #[arg(short, long)]
    port: Option<u16>,
    /// Keep the app in memory between requests (Laravel Octane, or Symfony 7.4 and later)
    #[arg(long)]
    worker: bool,
}

pub(crate) fn run(a: &ServeArgs) -> Result<Exit> {
    let folder = folder(a.folder.as_deref())?;
    let port = port(&a.host, a.port)?;
    let files = pun_config::cache_dir()
        .context("can't find a cache folder: set PUN_CACHE_DIR or HOME")?
        .join("serve");
    std::fs::create_dir_all(&files)
        .with_context(|| format!("can't write to {}", files.display()))?;

    let host = if a.host.contains(':') {
        format!("[{}]", a.host)
    } else {
        a.host.clone()
    };
    let shown = folder.strip_prefix(std::env::current_dir()?).map_or_else(
        |_| folder.display().to_string(),
        |f| format!("./{}", f.display()),
    );
    let serving = format!("Serving {shown} at http://{host}:{port}");
    let project = Project::around(&folder)?;
    let worker = if a.worker {
        Some(Worker::of(project.as_ref(), &folder, &files)?)
    } else {
        None
    };
    let requirements = project.map_or_default(|p| p.requirements());
    match frankenphp(&requirements)? {
        Ok((binary, php)) => {
            let config = files.join(format!("{port}.caddyfile"));
            let server = worker.as_ref().map(|w| w.server.as_str());
            std::fs::write(&config, caddyfile(&a.host, port, &files, server))?;
            let mode = worker.map_or_default(|w| {
                format!(
                    " {} stays in memory and restarts when a file changes.",
                    w.app
                )
            });
            eprintln!("{serving}\nFrankenPHP, PHP {php}.{mode} Press Ctrl+C to stop.");
            let mut command = Command::new(binary);
            command
                .args(["run", "--adapter", "caddyfile", "--config"])
                .arg(config)
                .current_dir(&folder);
            crate::x::replace(command)
        }
        Err(reason) if a.worker => bail!("--worker needs FrankenPHP: {reason}"),
        Err(reason) => {
            let router = files.join("router.php");
            std::fs::write(&router, ROUTER)?;
            eprintln!("{serving}\nPHP's own server: {reason}. Press Ctrl+C to stop.");
            let mut command = Command::new(crate::install::php_binary(&folder)?);
            pun_packages::env::apply(&mut command);
            if std::env::var_os("PHP_CLI_SERVER_WORKERS").is_none() {
                command.env("PHP_CLI_SERVER_WORKERS", workers().to_string());
            }
            command
                .args(["-S", &format!("{host}:{port}"), "-t"])
                .arg(&folder)
                .arg(router);
            serve_with_php(command)
        }
    }
}

/// How many requests the project answers at once.
fn workers() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get().clamp(2, 8))
}

#[cfg(not(target_os = "macos"))]
fn serve_with_php(command: Command) -> Result<Exit> {
    crate::x::replace(command)
}

/// PHP's workers stop with the server on Linux. On macOS they keep running and hold the port, so Pun waits for the
/// server and stops them all.
#[cfg(target_os = "macos")]
fn serve_with_php(mut command: Command) -> Result<Exit> {
    let mut server = (command.spawn())
        .with_context(|| format!("can't run {}", command.get_program().display()))?;
    let pid = server.id().to_string();
    ctrlc::set_handler(move || {
        // The workers are found by their parent, so they go first.
        let _ = Command::new("pkill").args(["-TERM", "-P", &pid]).status();
        let _ = Command::new("kill").arg(&pid).status();
    })?;
    Ok(if server.wait()?.success() {
        Exit::Success
    } else {
        Exit::Failure
    })
}

fn folder(given: Option<&Path>) -> Result<PathBuf> {
    let found = match given {
        Some(folder) => folder,
        None => FOLDERS
            .iter()
            .map(Path::new)
            .find(|f| f.join("index.php").is_file())
            .context("found no index.php in public, web, webroot, pub or this folder; name the folder to serve")?,
    };
    let folder = found
        .canonicalize()
        .with_context(|| format!("can't serve {}", found.display()))?;
    if !folder.is_dir() {
        bail!("{} is not a folder", found.display());
    }
    Ok(folder)
}

/// The port asked for, or the first free one from 8000.
fn port(host: &str, asked: Option<u16>) -> Result<u16> {
    let bind = |port| TcpListener::bind((host, port));
    if let Some(port) = asked {
        bind(port).with_context(|| format!("can't listen on {host}:{port}"))?;
        return Ok(port);
    }
    for port in 8000..8100 {
        match bind(port) {
            Ok(_) => return Ok(port),
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {}
            Err(e) => return Err(e).with_context(|| format!("can't listen on {host}:{port}")),
        }
    }
    bail!("ports 8000 to 8099 are all in use; choose one with --port")
}

/// A `php` or `ext-*` requirement and the package that has it.
pub(crate) struct Requirement {
    pub(crate) package: String,
    pub(crate) name: String,
    pub(crate) constraint: String,
}

impl Requirement {
    /// Whether a requirement of PHP itself allows the version `php`. One that Pun can't read allows every version.
    pub(crate) fn allows(&self, php: &str) -> bool {
        let version = normalize(php).ok().map(|v| Constraint::exact(&v));
        (parse(&self.constraint).ok().zip(version)).is_none_or(|(c, v)| c.matches(&v))
    }
}

/// A Composer project: its folder, composer.json and composer.lock.
pub(crate) struct Project {
    root: PathBuf,
    manifest: Value,
    lock: Value,
}

impl Project {
    /// The project around `folder`, if there is one.
    pub(crate) fn around(folder: &Path) -> Result<Option<Self>> {
        let Some(root) = (folder.ancestors()).find(|d| d.join("composer.json").is_file()) else {
            return Ok(None);
        };
        let read = |file: &str| -> Result<Value> {
            let path = root.join(file);
            if !path.is_file() {
                return Ok(Value::Null);
            }
            serde_json::from_slice(&std::fs::read(&path)?)
                .with_context(|| format!("can't read {}", path.display()))
        };
        Ok(Some(Self {
            root: root.into(),
            manifest: read("composer.json")?,
            lock: read("composer.lock")?,
        }))
    }

    fn locked(&self) -> impl Iterator<Item = &Value> {
        ["packages", "packages-dev"]
            .into_iter()
            .filter_map(|k| self.lock[k].as_array())
            .flatten()
    }

    /// The version of a locked package.
    fn version(&self, name: &str) -> Option<&str> {
        self.locked().find(|p| p["name"] == name)?["version"].as_str()
    }

    /// What the project and its locked packages need of PHP.
    pub(crate) fn requirements(&self) -> Vec<Requirement> {
        let mut found = vec![];
        for package in std::iter::once(&self.manifest).chain(self.locked()) {
            for (name, constraint) in package["require"].as_object().into_iter().flatten() {
                let name = name.to_ascii_lowercase();
                if (name == "php" || name.starts_with("ext-"))
                    && let Some(constraint) = constraint.as_str()
                {
                    found.push(Requirement {
                        package: package["name"].as_str().unwrap_or("the project").into(),
                        name,
                        constraint: constraint.into(),
                    });
                }
            }
        }
        found
    }

    /// What a change in restarts the workers: the project's own folders, its environment and its installed packages.
    fn watched(&self) -> Result<Vec<PathBuf>> {
        let mut folders = vec![];
        for entry in std::fs::read_dir(&self.root)? {
            let entry = entry?;
            let name = entry.file_name();
            if entry.path().is_dir()
                && !name.as_encoded_bytes().starts_with(b".")
                && !UNWATCHED.iter().any(|u| name == *u)
            {
                folders.push(entry.path().join("**/*.{php,json,twig,yaml,yml}"));
            }
        }
        folders.sort();
        folders.push(self.root.join(".env*"));
        folders.push(self.root.join("vendor/composer/*.php"));
        Ok(folders)
    }
}

/// An app that stays in memory between requests.
struct Worker {
    app: &'static str,
    /// The part of the Caddyfile that serves it.
    server: String,
}

impl Worker {
    fn of(project: Option<&Project>, folder: &Path, files: &Path) -> Result<Self> {
        let new_enough = |version: &str| {
            let (from, version) = (parse(">=7.4").ok(), normalize(version).ok());
            from.zip(version)
                .is_some_and(|(from, v)| from.matches(&Constraint::exact(&v)))
        };
        let Some(project) = project else {
            bail!(
                "--worker needs a Composer project around {}",
                folder.display()
            );
        };
        let mut env = vec![];
        let (app, script) = if project.version("laravel/octane").is_some() {
            env = vec![
                ("APP_BASE_PATH", quoted(&project.root)),
                ("APP_PUBLIC_PATH", quoted(folder)),
                ("LARAVEL_OCTANE", "1".into()),
                // What `artisan octane:start` gives it.
                ("MAX_REQUESTS", "500".into()),
            ];
            let own = folder.join("frankenphp-worker.php");
            let script = if own.is_file() {
                own
            } else {
                let script = files.join("octane.php");
                std::fs::write(&script, OCTANE)?;
                script
            };
            ("Laravel", script)
        } else if project.version("symfony/runtime").is_some_and(new_enough) {
            ("Symfony", folder.join("index.php"))
        } else if project.version("laravel/framework").is_some() {
            bail!("--worker needs Laravel Octane: run `pun require laravel/octane` first");
        } else {
            bail!(
                "--worker needs an app that can stay in memory: a Laravel app with laravel/octane, or a Symfony app with symfony/runtime 7.4 or later"
            );
        };

        // A PHP file in the folder runs by itself, as it does without a worker.
        let mut server = format!(
            "	route {{
		@script {{
			path *.php
			not path /index.php
			file
		}}
		php @script
		php_server {{
			worker {{
				file {}
				num {}
				match *
				max_consecutive_failures -1
",
            quoted(&script),
            workers()
        );
        for (name, value) in env {
            let _ = writeln!(server, "\t\t\t\tenv {name} {value}");
        }
        for path in project.watched()? {
            let _ = writeln!(server, "\t\t\t\twatch {}", quoted(&path));
        }
        server.push_str("\t\t\t}\n\t\t}\n\t}\n");
        Ok(Self { app, server })
    }
}

/// `path` as a value in a Caddyfile.
fn quoted(path: &Path) -> String {
    let path = path.display().to_string();
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The first requirement a PHP does not meet, as the reason Pun gives.
fn unmet<'e>(
    requirements: &[Requirement],
    php: &str,
    extensions: impl Iterator<Item = &'e str>,
) -> Option<String> {
    let extensions: Vec<String> = extensions
        .map(|e| format!("ext-{}", e.to_ascii_lowercase().replace(' ', "-")))
        .collect();
    requirements.iter().find_map(|r| {
        let met = if r.name == "php" {
            r.allows(php)
        } else {
            extensions.contains(&r.name)
        };
        (!met).then(|| match r.name.strip_prefix("ext-") {
            Some(ext) => format!(
                "{} needs the {ext} extension, which FrankenPHP lacks",
                r.package
            ),
            None => format!(
                "{} needs PHP {}, and FrankenPHP has {php}",
                r.package, r.constraint
            ),
        })
    })
}

/// A FrankenPHP that can run the project and its PHP version, or why there is none.
fn frankenphp(
    requirements: &[Requirement],
) -> Result<std::result::Result<(PathBuf, String), String>> {
    let own = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("frankenphp"))
        .find(|p| p.is_file());
    if let Some(binary) = own
        && let Some((php, extensions)) = ask(&binary)
        && unmet(requirements, &php, extensions.iter().map(String::as_str)).is_none()
    {
        return Ok(Ok((binary, php)));
    }
    let Some(build) = build() else {
        return Ok(Err("FrankenPHP has no build for this machine".into()));
    };
    if let Some(reason) = unmet(requirements, PHP, EXTENSIONS.split_whitespace()) {
        return Ok(Err(reason));
    }
    let releases = pun_config::cache_dir()
        .context("can't find a cache folder: set PUN_CACHE_DIR or HOME")?
        .join("frankenphp");
    let binary = releases.join(FRANKENPHP).join("frankenphp");
    if !binary.is_file() {
        eprintln!(
            "Downloading FrankenPHP {FRANKENPHP} ({} MB), once",
            build.size / 1_000_000
        );
        let url = format!(
            "https://github.com/php/frankenphp/releases/download/v{FRANKENPHP}/{}",
            build.asset
        );
        if !download(
            &crate::self_update::agent(true),
            &url,
            build.size,
            build.sha256,
            &binary,
        )? {
            return Ok(Err(format!(
                "FrankenPHP {FRANKENPHP}'s download is not the build this version of Pun checked"
            )));
        }
        // The releases of older versions of Pun.
        for old in std::fs::read_dir(&releases)?.flatten() {
            if old.file_name() != FRANKENPHP {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
    }
    Ok(Ok((binary, PHP.into())))
}

/// The PHP version and extensions of a FrankenPHP on this machine.
fn ask(binary: &Path) -> Option<(String, Vec<String>)> {
    let out = Command::new(binary)
        .args([
            "php-cli",
            "-r",
            "echo json_encode([PHP_VERSION, get_loaded_extensions()]);",
        ])
        .output()
        .ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

/// The build for this machine. The `gnu` ones need glibc; the others run on any Linux.
fn build() -> Option<&'static Build> {
    let glibc = |loader: &str| Path::new(loader).exists();
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") if glibc("/lib64/ld-linux-x86-64.so.2") => Some(&LINUX_X86_64_GNU),
        ("linux", "x86_64") => Some(&LINUX_X86_64),
        ("linux", "aarch64") if glibc("/lib/ld-linux-aarch64.so.1") => Some(&LINUX_ARM64_GNU),
        ("linux", "aarch64") => Some(&LINUX_ARM64),
        ("macos", "aarch64") => Some(&MACOS_ARM64),
        _ => None,
    }
}

/// Downloads an executable to `target`, which exists only when it is the pinned build. False when it is another one,
/// which the size mostly tells before the download.
pub(crate) fn download(
    agent: &ureq::Agent,
    url: &str,
    size: u64,
    sha256: &str,
    target: &Path,
) -> Result<bool> {
    let dir = target.parent().context("a file in a folder")?;
    std::fs::create_dir_all(dir).with_context(|| format!("can't write to {}", dir.display()))?;
    let part = dir.join(format!(".{}.part", std::process::id()));
    let result = (|| {
        let body = agent
            .get(url)
            .call()
            .with_context(|| format!("download failed: {url}"))?
            .into_body();
        if body.content_length().is_some_and(|n| n != size) {
            return Ok(false);
        }
        let mut body = body.into_reader();
        let mut file = std::fs::File::options()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o755)
            .open(&part)?;
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 1 << 16];
        loop {
            let n = body
                .read(&mut buffer)
                .with_context(|| format!("download failed: {url}"))?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
            file.write_all(&buffer[..n])
                .with_context(|| format!("can't write to {}", dir.display()))?;
        }
        drop(file);
        if crate::self_update::hex(&hash.finalize()) != sha256 {
            return Ok(false);
        }
        std::fs::rename(&part, target)?;
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// FrankenPHP's configuration: plain HTTP, no admin port, and PHP's messages as the only log. `server` replaces the
/// plain PHP server.
fn caddyfile(host: &str, port: u16, files: &Path, server: Option<&str>) -> String {
    let storage = quoted(files);
    let server = server.unwrap_or("\tphp_server\n");
    format!(
        "{{
	admin off
	persist_config off
	auto_https off
	storage file_system {storage}
	servers {{
		protocols h1
	}}
	log default {{
		level ERROR
		format console
		exclude http.handlers.php
	}}
	log php {{
		level INFO
		include http.handlers.php
		format console {{
			time_format \"15:04:05\"
			level_key \"\"
			name_key \"\"
			stacktrace_key \"\"
		}}
	}}
	frankenphp
}}
http://:{port} {{
	bind {host}
	root \".\"
	encode zstd br gzip
{server}}}
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    /// The URL of a server that answers `requests` downloads with `body`.
    fn release(body: &'static str, requests: usize) -> String {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/frankenphp", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in server.incoming().take(requests) {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 4096]).unwrap();
                let length = body.len();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
                )
                .unwrap();
            }
        });
        url
    }

    #[test]
    fn keeps_a_download_only_when_it_is_the_pinned_build() {
        let dir = std::env::temp_dir().join(format!("pun-serve-{}", std::process::id()));
        let target = dir.join("1.0/frankenphp");
        let url = release("abc", 3);
        // `printf abc | sha256sum`
        let pinned = Build {
            asset: "frankenphp",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let agent = crate::self_update::agent(false);
        // A rebuilt file has another size, or the same size and another digest.
        for other in [
            Build { size: 4, ..pinned },
            Build {
                sha256: "0000",
                ..pinned
            },
        ] {
            assert!(!download(&agent, &url, other.size, other.sha256, &target).unwrap());
            assert_eq!(std::fs::read_dir(dir.join("1.0")).unwrap().count(), 0);
        }
        assert!(download(&agent, &url, pinned.size, pinned.sha256, &target).unwrap());
        assert_eq!(std::fs::read(&target).unwrap(), b"abc");
        assert_eq!(
            target.metadata().unwrap().permissions().mode() & 0o777,
            0o755
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_what_the_project_needs() {
        let need = |name: &str, constraint: &str| {
            let requirement = Requirement {
                package: "acme/app".into(),
                name: name.into(),
                constraint: constraint.into(),
            };
            unmet(&[requirement], PHP, EXTENSIONS.split_whitespace())
        };
        for (name, constraint) in [
            ("php", "^8.3"),
            ("php", "~8.5.0 || ~8.6.0"),
            ("ext-pdo_pgsql", "*"),
            ("ext-zend-opcache", "*"),
            ("ext-simplexml", "*"),
        ] {
            assert_eq!(need(name, constraint), None, "{name} {constraint}");
        }
        assert_eq!(
            need("php", "~8.4.0 || ~8.5.0").unwrap(),
            "acme/app needs PHP ~8.4.0 || ~8.5.0, and FrankenPHP has 8.6.1"
        );
        assert_eq!(
            need("ext-imap", "*").unwrap(),
            "acme/app needs the imap extension, which FrankenPHP lacks"
        );
    }
}
