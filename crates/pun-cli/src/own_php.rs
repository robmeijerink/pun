//! Pun's own PHP, for a machine that has none. scripts/build-php.sh makes the builds; Pun pins them in
//! `data/php-builds.txt` and downloads the newest one that the project allows, once.

use crate::serve::Project;
use anyhow::{Context as _, Result, bail};
use std::path::Path;

/// The tag of the release, then a line for each build: PHP's version, the target, the archive's size and its SHA-256.
/// The newest version comes first. `scripts/pin-php.sh <tag>` writes the file.
const BUILDS: &str = include_str!("../data/php-builds.txt");

struct Build<'t> {
    version: &'t str,
    target: &'t str,
    size: u64,
    sha256: &'t str,
}

/// Whether Pun has a PHP of its own for this machine.
pub(crate) fn offered() -> bool {
    read(BUILDS).is_ok_and(|(_, builds)| builds.iter().any(|b| Some(b.target) == target()))
}

/// The path of a PHP for the project around `project`. From then on, every process Pun starts finds it as `php` too.
pub(crate) fn php(project: &Path) -> Result<String> {
    let cache = pun_config::cache_dir()
        .context("can't find a cache folder: set PUN_CACHE_DIR or HOME")?
        .join("php-builds");
    let server = std::env::var("PUN_GITHUB_URL").ok();
    let dir = install(BUILDS, target(), project, &cache, server.as_deref())?;
    let php = format!("{dir}/php");
    let path = pun_packages::env::var("PATH").filter(|p| !p.is_empty());
    let path = path.map_or_else(|| dir.clone(), |path| format!("{path}:{dir}"));
    pun_packages::env::set("PATH", Some(path));
    pun_packages::env::set("PHP_BINARY", Some(php.clone()));
    Ok(php)
}

/// The folder with the newest of `builds` that the project allows, downloaded if needed.
fn install(
    builds: &str,
    target: Option<&str>,
    project: &Path,
    cache: &Path,
    server: Option<&str>,
) -> Result<String> {
    let (release, builds) = read(builds)?;
    // A composer.json that can't be read is for the command to report.
    let needs = (Project::around(project).ok().flatten()).map_or_default(|p| p.requirements());
    let mut refused = None;
    let build = builds
        .iter()
        .filter(|b| Some(b.target) == target)
        .find(|b| {
            let by = (needs.iter()).find(|r| r.name == "php" && !r.allows(b.version));
            refused = refused.or(by);
            by.is_none()
        });
    let Some(build) = build else {
        let why = refused.map_or_default(|r| {
            format!(
                ", and Pun has no build of its own that fits: {} needs PHP {}",
                r.package, r.constraint
            )
        });
        bail!("can't find PHP{why}. Install PHP, or set PHP_BINARY to its path");
    };
    let dir = cache.join(build.version);
    let shown = (dir
        .to_str()
        .context("the cache folder's name isn't UTF-8")?)
    .to_owned();
    if !dir.join("php").is_file() {
        eprintln!(
            "Downloading PHP {} ({} MB), once: this machine has no PHP",
            build.version,
            build.size / 1_000_000
        );
        let name = format!("php-{}-{}", build.version, build.target);
        let url = format!(
            "{}/shipfastlabs/pun/releases/download/{release}/{name}.tar.gz",
            server.unwrap_or("https://github.com")
        );
        let part = cache.join(format!(".{}", std::process::id()));
        let result = unpack(&url, server.is_none(), build, &part)
            .and_then(|()| Ok(std::fs::rename(part.join(name), &dir)?));
        let _ = std::fs::remove_dir_all(&part);
        // Another run may have finished first.
        if !dir.join("php").is_file() {
            result?;
        }
        // The builds of older versions of Pun.
        for old in std::fs::read_dir(cache)?.flatten() {
            let name = old.file_name();
            if !name.as_encoded_bytes().starts_with(b".")
                && builds.iter().all(|b| name != b.version)
            {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
    }
    Ok(shown)
}

/// Downloads the archive of `build` and unpacks it into `dir`.
fn unpack(url: &str, https_only: bool, build: &Build, dir: &Path) -> Result<()> {
    let archive = dir.join("php.tar.gz");
    let agent = crate::self_update::agent(https_only);
    if !crate::serve::download(&agent, url, build.size, build.sha256, &archive)? {
        bail!("{url} is not the build this version of Pun was made with");
    }
    let file = std::io::BufReader::new(std::fs::File::open(&archive)?);
    tar::Archive::new(flate2::read::GzDecoder::new(file))
        .unpack(dir)
        .with_context(|| format!("can't write to {}", dir.display()))
}

/// The release's tag and its builds.
fn read(text: &str) -> Result<(&str, Vec<Build<'_>>)> {
    let mut lines = text.lines();
    let release = lines.next().unwrap_or_default();
    let builds = lines.map(|line| {
        let mut words = line.split(' ');
        let mut next = || words.next().context("a missing field");
        Ok(Build {
            version: next()?,
            target: next()?,
            size: next()?.parse()?,
            sha256: next()?,
        })
    });
    Ok((release, builds.collect::<Result<_>>()?))
}

/// The builds this machine can run. The ones for Linux need glibc.
fn target() -> Option<&'static str> {
    let glibc = |loader: &str| Path::new(loader).exists();
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") if glibc("/lib64/ld-linux-x86-64.so.2") => {
            Some("x86_64-unknown-linux-gnu")
        }
        ("linux", "aarch64") if glibc("/lib/ld-linux-aarch64.so.1") => {
            Some("aarch64-unknown-linux-gnu")
        }
        ("macos", "x86_64") => Some("x86_64-apple-darwin"),
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest as _;
    use std::io::{Read as _, Write as _};
    use std::path::PathBuf;

    const TARGET: &str = "x86_64-unknown-linux-gnu";

    /// An archive as scripts/build-php.sh writes it, whose `php` prints its version.
    fn archive(version: &str) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
            vec![],
            flate2::Compression::fast(),
        ));
        for (file, text) in [("php", version), ("licenses/php-src_LICENSE.txt", "PHP")] {
            let mut header = tar::Header::new_gnu();
            header.set_size(text.len() as u64);
            header.set_mode(0o755);
            let path = format!("php-{version}-{TARGET}/{file}");
            tar.append_data(&mut header, path, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    /// The URL of a server that answers one download and gives the path asked for.
    fn serve(body: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut request = [0; 4096];
            let n = stream.read(&mut request).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body).unwrap();
            let request = String::from_utf8_lossy(&request[..n]).into_owned();
            request.split(' ').nth(1).unwrap().to_owned()
        });
        (url, asked)
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pun-own-php-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The newest build that composer.json and the lock allow is downloaded once, and replaces the builds of an older
    /// Pun.
    #[test]
    fn downloads_the_newest_php_the_project_allows() {
        let dir = folder("newest");
        let lock = r#"{"packages": [{"name": "acme/lib", "require": {"php": "<8.6"}}]}"#;
        std::fs::write(dir.join("composer.json"), r#"{"require": {"php": "^8.3"}}"#).unwrap();
        std::fs::write(dir.join("composer.lock"), lock).unwrap();
        let body = archive("8.5.2");
        let sha256 = crate::self_update::hex(&sha2::Sha256::digest(&body));
        let builds = format!(
            "php-1\n8.6.1 {TARGET} 1 0\n8.5.2 aarch64-apple-darwin 1 0\n8.5.2 {TARGET} {} {sha256}\n8.4.9 {TARGET} 1 0\n",
            body.len()
        );
        let cache = dir.join("cache");
        std::fs::create_dir_all(cache.join("8.5.1")).unwrap();
        std::fs::create_dir_all(cache.join("8.4.9")).unwrap();
        let (url, asked) = serve(body);
        let get = |url: &str| install(&builds, Some(TARGET), &dir.join("app"), &cache, Some(url));
        let php = PathBuf::from(get(&url).unwrap());
        assert_eq!(
            asked.join().unwrap(),
            format!("/shipfastlabs/pun/releases/download/php-1/php-8.5.2-{TARGET}.tar.gz")
        );
        assert_eq!(php, cache.join("8.5.2"));
        assert_eq!(std::fs::read(php.join("php")).unwrap(), b"8.5.2");
        assert!(php.join("licenses/php-src_LICENSE.txt").is_file());
        let mut kept: Vec<_> = (std::fs::read_dir(&cache).unwrap())
            .map(|e| e.unwrap().file_name())
            .collect();
        kept.sort();
        assert_eq!(kept, ["8.4.9", "8.5.2"]);
        // The server is gone.
        assert_eq!(PathBuf::from(get(&url).unwrap()), php);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn says_why_it_has_no_php() {
        let dir = folder("none");
        let builds = format!("php-1\n8.6.1 {TARGET} 3 0\n8.3.9 {TARGET} 3 0\n");
        let cache = dir.join("cache");
        let error = |target: Option<&str>, url: &str| {
            format!(
                "{:#}",
                install(&builds, target, &dir, &cache, Some(url)).unwrap_err()
            )
        };
        assert_eq!(
            error(None, ""),
            "can't find PHP. Install PHP, or set PHP_BINARY to its path"
        );
        // Another file in the release's place.
        let (url, asked) = serve(b"abc".to_vec());
        let refused = error(Some(TARGET), &url);
        asked.join().unwrap();
        assert!(
            refused.ends_with("is not the build this version of Pun was made with"),
            "{refused}"
        );
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 0);
        let json = r#"{"name": "acme/app", "require": {"php": "~8.2.0"}}"#;
        std::fs::write(dir.join("composer.json"), json).unwrap();
        assert_eq!(
            error(Some(TARGET), ""),
            "can't find PHP, and Pun has no build of its own that fits: acme/app needs PHP ~8.2.0. Install PHP, or set PHP_BINARY to its path"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
