//! `pun index.php`, `pun artisan` and `pun -S localhost:8000`: the arguments go to PHP as they are, and a script runs
//! with its compiled code cached on disk.
//!
//! The cache is opcache's file cache, set up so that a script behaves as it does under `php`:
//! - The optimiser stays off. It drops lines that pcov then reports as not run, and doesn't make a command start
//!   faster.
//! - opcache compares only a file's modification time. Phars keep one fixed time in every build, so a phar replaced
//!   by a newer one would run its old code. Each set of installed packages, and each phar, has its own folder.
//! - PHP stops when `opcache.file_cache` names a folder it can't write to, but skips an ini folder it can't read. The
//!   settings that child processes read therefore lie next to the cache, and vanish with it.
//!
//! `pun --jit script.php` has PHP compile the script's hot code to machine code instead. It speeds up long calculations
//! and slows down the start of an app, so it is never on by itself. The compiled code needs shared memory and the
//! optimiser, so such a run doesn't use the cache.

use crate::Exit;
use anyhow::Result;
use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

/// The tracing JIT, with PHP's own buffer size from 8.4 on; PHP 8.3 has none by default, which turns the JIT off.
const JIT: [&str; 3] = [
    "opcache.enable_cli=1",
    "opcache.jit=tracing",
    "opcache.jit_buffer_size=64M",
];

const DAY: Duration = Duration::from_hours(24);

/// Runs PHP when the arguments ask for it, and None when they are one of Pun's own commands.
pub(crate) fn dispatch(args: &[OsString]) -> Option<Result<Exit>> {
    let mut args = args.get(1..)?;
    let first = args.first()?;
    let jit = first == "--jit";
    if jit {
        args = &args[1..];
        if script(args).is_none() {
            return Some(Err(anyhow::anyhow!(
                "--jit needs a PHP file to run, such as `pun --jit script.php`"
            )));
        }
    } else if php_option(first).is_none() && !is_script(first) {
        return None;
    }
    // The project around the script, else around this folder.
    let near = script(args).and_then(|at| std::path::absolute(&args[at]).ok());
    let near = near.or_else(|| std::env::current_dir().ok());
    let php = match crate::install::php_binary(near.as_deref().unwrap_or(Path::new("."))) {
        Ok(php) => php,
        Err(e) => return Some(Err(e)),
    };
    let mut command = Command::new(&php);
    pun_packages::env::apply(&mut command);
    if jit {
        for setting in JIT {
            command.args(["-d", setting]);
        }
    } else if let Some(at) = script(args)
        && let Some(cache) = Cache::open(Path::new(&args[at]))
    {
        for setting in cache.settings() {
            command.arg("-d").arg(setting);
        }
        // This process reads the cache files as it goes. That starts faster than the shared memory its children
        // use, but a server would read them again on every request.
        command.arg("-d").arg("opcache.file_cache_only=1");
        // `artisan serve` hands PHP_INI_SCAN_DIR to the server it starts, which is faster on PHP's own settings.
        if args.get(at + 1).is_none_or(|a| a != "serve") {
            command.env("PHP_INI_SCAN_DIR", cache.scan_dir());
        }
    }
    command.args(args);
    Some(crate::x::replace(command).map_err(|e| {
        let missing = (e.downcast_ref::<std::io::Error>())
            .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        if missing {
            anyhow::anyhow!("can't find PHP ({php}): install it, or set PHP_BINARY to its path")
        } else {
            e
        }
    }))
}

/// The letter of one of PHP's own options. `-h` and `-V` are Pun's.
fn php_option(arg: &OsStr) -> Option<u8> {
    match arg.as_encoded_bytes() {
        [b'-', letter, ..] if b"Stdcnrflaim".contains(letter) => Some(*letter),
        _ => None,
    }
}

/// Whether `arg` names a PHP file. Pun's commands come before a file of the same name: `./check` names the file.
fn is_script(arg: &OsStr) -> bool {
    let path = Path::new(arg);
    if path.extension().is_some_and(|e| e == "php") {
        return true;
    }
    let mut start = Vec::new();
    path.is_file()
        && std::fs::File::open(path)
            .and_then(|f| f.take(256).read_to_end(&mut start))
            .is_ok()
        && opens_php(&start)
        && arg != "help"
        && <crate::Cli as clap::CommandFactory>::command()
            .find_subcommand(arg)
            .is_none()
}

/// Whether a file starts with PHP code, after a `#!` line if it has one: `artisan`, `bin/console`, a phar.
fn opens_php(start: &[u8]) -> bool {
    let code = if start.starts_with(b"#!") {
        (start.iter().position(|b| *b == b'\n')).map_or(&[][..], |end| &start[end + 1..])
    } else {
        start
    };
    code.trim_ascii_start().starts_with(b"<?")
}

/// The index of the script among PHP's arguments, or None when PHP serves, or runs no file.
fn script(args: &[OsString]) -> Option<usize> {
    let mut at = 0;
    loop {
        let arg = args.get(at)?.as_encoded_bytes();
        match arg {
            b"--" => return (at + 1 < args.len()).then_some(at + 1),
            [b'-', b'd' | b'c'] => at += 2,
            [b'-', b'd' | b'c' | b'n', ..] => at += 1,
            b"-f" => return (at + 1 < args.len()).then_some(at + 1),
            [b'-', _, ..] => return None,
            _ => return Some(at),
        }
    }
}

/// A folder of compiled code, with the ini file that gives it to child processes.
struct Cache {
    dir: PathBuf,
}

impl Cache {
    /// The cache folder for `script`, made if needed. None when it can't be used: the script then runs without it.
    fn open(script: &Path) -> Option<Self> {
        let script = std::path::absolute(script).ok()?;
        let (owner, state) = owner(&script)?;
        let owner = pun_config::cache_dir()?.join("opcache").join(owner);
        let cache = Self {
            dir: owner.join(state),
        };
        // The path goes into an ini file and a list separated by colons.
        if cache.dir.to_str()?.contains(['"', '$', '\\', ':', '\n']) {
            return None;
        }
        let ini = cache.dir.join("pun.ini");
        // Opened for writing, so a folder another user made or a read-only disk counts as unusable.
        let open = || std::fs::File::options().append(true).open(&ini);
        let file = match open() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                cache.create(&ini).ok()?;
                sweep(&owner, &cache.dir);
                open().ok()?
            }
            file => file.ok()?,
        };
        if age(&file.metadata().ok()?).is_some_and(|a| a > DAY) {
            let _ = file.set_modified(SystemTime::now());
        }
        cache.dir.join("files").is_dir().then_some(cache)
    }

    fn create(&self, ini: &Path) -> std::io::Result<()> {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(self.dir.join("files"))?;
        let mut text = self.settings().join("\n");
        text.push('\n');
        let new = self.dir.join(format!(".{}.tmp", std::process::id()));
        std::fs::write(&new, text)?;
        std::fs::rename(&new, ini)
    }

    fn settings(&self) -> [String; 9] {
        [
            "opcache.enable_cli=1".into(),
            format!("opcache.file_cache=\"{}/files\"", self.dir.display()),
            "opcache.optimization_level=0".into(),
            // An edited file runs at once, whatever the php.ini of a production server says.
            "opcache.validate_timestamps=1".into(),
            "opcache.revalidate_freq=0".into(),
            "opcache.file_update_protection=2".into(),
            "opcache.save_comments=1".into(),
            // Off for commands under `php`, so off here.
            "opcache.preload=".into(),
            "opcache.jit_buffer_size=0".into(),
        ]
    }

    /// `PHP_INI_SCAN_DIR` with this folder last. An empty entry is the folder PHP was built with.
    fn scan_dir(&self) -> OsString {
        let mut dirs = match std::env::var_os("PHP_INI_SCAN_DIR") {
            Some(dirs) if dirs.is_empty() => dirs,
            Some(mut dirs) => {
                dirs.push(":");
                dirs
            }
            None => ":".into(),
        };
        dirs.push(&self.dir);
        dirs
    }
}

/// What the cache of `script` belongs to and the state it is valid for: a phar and its build, else the project
/// around the script and its installed packages, else nothing.
fn owner(script: &Path) -> Option<(String, String)> {
    let hash = |bytes: &[u8]| blake3::hash(bytes).to_hex()[..16].to_owned();
    let mut start = Vec::new();
    std::fs::File::open(script)
        .and_then(|f| f.take(1 << 20).read_to_end(&mut start))
        .ok()?;
    if memchr::memmem::find(&start, b"__HALT_COMPILER").is_some() {
        let m = script.metadata().ok()?;
        let build = format!("{} {} {}", m.mtime(), m.mtime_nsec(), m.len());
        return Some((
            hash(script.as_os_str().as_encoded_bytes()),
            hash(build.as_bytes()),
        ));
    }
    let installed = script.ancestors().skip(1).find_map(|dir| {
        // The second is for a script in the vendor folder, whatever its name.
        ["vendor/composer/installed.json", "composer/installed.json"]
            .iter()
            .map(|f| dir.join(f))
            .find_map(|f| std::fs::read(&f).ok().map(|json| (f, json)))
    });
    let project =
        installed.map(|(file, json)| (hash(file.as_os_str().as_encoded_bytes()), hash(&json)));
    Some(project.unwrap_or_else(|| ("shared".into(), "shared".into())))
}

fn age(m: &std::fs::Metadata) -> Option<Duration> {
    m.modified().ok()?.elapsed().ok()
}

/// Deletes the owner's other folders, and every folder no run has used for 30 days.
fn sweep(owner: &Path, current: &Path) {
    let dirs = |of: &Path| {
        (std::fs::read_dir(of).into_iter().flatten().flatten())
            .map(|e| e.path())
            .collect::<Vec<_>>()
    };
    for other in owner.parent().map_or_default(dirs) {
        for state in dirs(&other) {
            let ini = state.join("pun.ini");
            let old =
                || (ini.metadata().ok()).is_none_or(|m| age(&m).is_some_and(|a| a > 30 * DAY));
            if state != current && (other == owner || old()) {
                // First, so that a process starting now doesn't read it and look for the folder.
                let _ = std::fs::remove_file(&ini);
                let _ = std::fs::remove_dir_all(&state);
            }
        }
        // Only when nothing is left in it.
        let _ = std::fs::remove_dir(&other);
    }
}
