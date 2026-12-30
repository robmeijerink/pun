use crate::install::{InstallArgs, project};
use crate::update::{Plan, update_and_install};
use crate::{Exit, x_manage};
use anyhow::{Context, Result, bail};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(clap::Args)]
pub(crate) struct XArgs {
    /// Install and run Pun's own copy, not the one the project has.
    #[arg(long)]
    skip_local: bool,
    /// The package that has the command, when the command isn't named after it: `punx -p vendor/name command`.
    #[arg(short, long, value_name = "PACKAGE")]
    package: Option<String>,
    /// The package (`vendor/name`, `vendor/name:^1.2`, an alias such as `laravel`, or a folder such as `../name`),
    /// then the command when the package has several, then the command's arguments. `list`, `update`, `clean`,
    /// `alias`, `aliases` and `unalias` manage the installs and aliases: `punx clean --help` describes one.
    #[arg(
        required = true,
        num_args = 1..,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        value_name = "PACKAGE [COMMAND] [ARGS]"
    )]
    args: Vec<String>,
}

/// Short names for packages people run often: (alias, package, command).
pub(crate) const ALIASES: [(&str, &str, &str); 12] = [
    ("laravel", "laravel/installer", "laravel"),
    ("pint", "laravel/pint", "pint"),
    ("envoy", "laravel/envoy", "envoy"),
    ("phpstan", "phpstan/phpstan", "phpstan"),
    ("psalm", "vimeo/psalm", "psalm"),
    ("rector", "rector/rector", "rector"),
    ("php-cs-fixer", "friendsofphp/php-cs-fixer", "php-cs-fixer"),
    ("phpcs", "squizlabs/php_codesniffer", "phpcs"),
    ("phpcbf", "squizlabs/php_codesniffer", "phpcbf"),
    ("phpunit", "phpunit/phpunit", "phpunit"),
    ("pest", "pestphp/pest", "pest"),
    ("phpmd", "phpmd/phpmd", "phpmd"),
];

/// How long a resolve stays current before a run looks for a newer release.
const FRESH: Duration = Duration::from_hours(24);

/// What a run asks for: the command, when `-p` or an alias names it, and the words after the package.
struct Call<'a> {
    /// `-p`'s command: no other one will do.
    exact: Option<&'a str>,
    alias: Option<String>,
    rest: &'a [String],
}

/// A package to run a command of.
pub(crate) struct Tool {
    pub(crate) name: String,
    /// `*` for the newest stable release.
    pub(crate) constraint: String,
}

pub(crate) enum Target {
    Package(Tool),
    /// A package's folder, as an absolute path.
    Folder(PathBuf),
}

pub(crate) fn run(a: &XArgs) -> Result<Exit> {
    let (first, rest) = a.args.split_first().expect("clap requires an argument");
    let (spec, exact) = match &a.package {
        Some(package) => (package, Some(first.as_str())),
        None if x_manage::COMMANDS.contains(&first.as_str()) => return x_manage::run(&a.args),
        None => (first, None),
    };
    let project = if a.skip_local { None } else { Project::find() };
    let bare = !spec.contains(['/', ':', '@']);
    // The project's own command of that name, whichever package it comes from.
    let project_bin = |spec: &str| {
        let path = project.as_ref().filter(|_| bare)?.bin.join(spec);
        path.is_file().then_some(path)
    };
    let (target, alias) = match resolve(spec) {
        Ok(found) => found,
        Err(e) => {
            return match project_bin(spec) {
                Some(path) if exact.is_none() => exec(&path, rest),
                _ => Err(e),
            };
        }
    };
    let call = Call { exact, alias, rest };
    let tool = match target {
        Target::Folder(dir) => return run_folder(&dir, &call),
        Target::Package(tool) => tool,
    };
    if let Some(project) = &project
        && let Some((path, args)) = project.command(&tool, &call)?
    {
        return exec(&path, args);
    }
    // Another package can provide the tool, as php-cs-fixer/shim does php-cs-fixer. An alias of the user's own means
    // its package.
    if exact.is_none()
        && ALIASES.iter().any(|(a, ..)| a == spec)
        && x_manage::user_alias(spec)?.is_none()
        && let Some(path) = project_bin(spec)
    {
        return exec(&path, rest);
    }
    run_installed(&tool, &call)
}

/// Runs the command from Pun's own install of the package, which it makes or refreshes first.
fn run_installed(tool: &Tool, call: &Call) -> Result<Exit> {
    let name = &tool.name;
    let dir = tool_dir(name, &tool.constraint)?;
    std::fs::create_dir_all(&dir).with_context(|| format!("can't create {}", dir.display()))?;
    let guard = std::fs::File::create(dir.join(".lock"))
        .with_context(|| format!("can't write in {}", dir.display()))?;
    guard.lock().context("can't lock the tool's directory")?;
    // When the install was last used, which `clean` reads.
    let _ = guard.set_modified(SystemTime::now());
    ensure_installed(&dir, name, &tool.constraint)?;
    drop(guard);
    let vendor = dir.join("vendor");
    let (commands, others) = read_installed(&vendor)?.commands(name, &vendor)?;
    let (command, args) = pick(name, &commands, call)?;
    // vendor/bin is shared: a dependency that declares the same name gets the proxy first (Composer installs
    // dependencies first), so running it would run the dependency's command, not the package's.
    if let Some(other) = others.iter().find(|(_, c)| c == command) {
        bail!(
            "{} also declares the command {command}, so vendor/bin/{command} may not be {name}'s; not running it",
            other.0
        );
    }
    exec(&vendor.join("bin").join(command), args)
}

/// The Composer project the current directory is in.
struct Project {
    vendor: PathBuf,
    bin: PathBuf,
}

impl Project {
    /// The nearest folder with a composer.json, from the current one up, or its workspace's root. A project that
    /// can't be read has no commands to offer, so the run goes on without it.
    fn find() -> Option<Project> {
        let file = pun_packages::paths::composer_file(&|k| pun_packages::env::var(k));
        let here = std::env::current_dir().ok()?;
        let dir = here.ancestors().find(|d| d.join(&file).is_file())?;
        let root =
            (crate::workspace::find(dir).ok()?).map_or_else(|| dir.to_path_buf(), |w| w.root);
        let text = std::fs::read_to_string(root.join(&file)).ok()?;
        let manifest: serde_json::Map<_, _> = serde_json::from_str(&text).ok()?;
        let dirs = pun_packages::install::dirs(&root.to_string_lossy(), &manifest);
        Some(Project {
            vendor: dirs.vendor.into(),
            bin: dirs.bin.into(),
        })
    }

    /// The project's file for the command `call` picks and the command's arguments, when the project has the package
    /// at a version the constraint allows. Nothing too when another package declares the command, since the file may
    /// then be that package's.
    fn command<'a>(&self, tool: &Tool, call: &Call<'a>) -> Result<Option<(PathBuf, &'a [String])>> {
        let Ok(installed) = read_installed(&self.vendor) else {
            return Ok(None);
        };
        let allowed = (installed.packages.iter())
            .find(|p| p.name.eq_ignore_ascii_case(&tool.name))
            .is_some_and(|p| p.satisfies(&tool.constraint));
        if !allowed {
            return Ok(None);
        }
        let (commands, others) = installed.commands(&tool.name, &self.vendor)?;
        let (command, args) = pick(&tool.name, &commands, call)?;
        let path = self.bin.join(command);
        let ours = path.is_file() && !others.iter().any(|(_, c)| c == command);
        Ok(ours.then_some((path, args)))
    }
}

/// Runs a command of the package in `dir` from its source, without installing or copying anything.
fn run_folder(dir: &Path, call: &Call) -> Result<Exit> {
    #[derive(serde::Deserialize)]
    struct Manifest {
        name: Option<String>,
        #[serde(default)]
        bin: Bins,
    }
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Bins {
        One(String),
        Many(Vec<String>),
    }
    impl Default for Bins {
        fn default() -> Bins {
            Bins::Many(vec![])
        }
    }
    let path = dir.join("composer.json");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("can't read {}", path.display()))?;
    let manifest: Manifest =
        serde_json::from_str(&text).with_context(|| format!("invalid {}", path.display()))?;
    let bins = match manifest.bin {
        Bins::One(bin) => vec![bin],
        Bins::Many(bins) => bins,
    };
    let folder = || {
        dir.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let name = manifest.name.unwrap_or_else(folder);
    let commands: Vec<String> = bins.iter().filter_map(|b| file_name(b)).collect();
    let (command, args) = pick(&name, &commands, call)?;
    if !dir.join("vendor/autoload.php").is_file() {
        bail!(
            "{name}'s dependencies are not installed: run `pun install` in {}",
            dir.display()
        );
    }
    let bin = (bins.iter())
        .find(|b| file_name(b).as_deref() == Some(command))
        .expect("the commands are the bins' names");
    exec(&dir.join(bin), args)
}

fn file_name(bin: &str) -> Option<String> {
    Some(Path::new(bin).file_name()?.to_string_lossy().into_owned())
}

/// What `spec` names, and the command when it is an alias: a folder, an alias (the user's own before the built-in
/// ones) or a package.
pub(crate) fn resolve(spec: &str) -> Result<(Target, Option<String>)> {
    if matches!(spec, "." | "..") || ["/", "./", "../"].iter().any(|p| spec.starts_with(p)) {
        let dir = (Path::new(spec).canonicalize()).with_context(|| format!("can't open {spec}"))?;
        return Ok((Target::Folder(dir), None));
    }
    let (name, constraint) = match spec.split_once(':').or_else(|| spec.split_once('@')) {
        Some((n, c)) => (n, Some(c.trim()).filter(|c| !c.is_empty())),
        None => (spec, None),
    };
    let name = name.to_ascii_lowercase();
    let tool = |name: String, constraint: Option<&str>| {
        Target::Package(Tool {
            name,
            constraint: constraint.unwrap_or("*").to_string(),
        })
    };
    if let Some(alias) = x_manage::user_alias(&name)? {
        let target = match alias.package.split_once(':') {
            _ if alias.package.starts_with('/') => Target::Folder(alias.package.into()),
            Some((package, c)) => tool(package.to_string(), constraint.or(Some(c))),
            None => tool(alias.package, constraint),
        };
        return Ok((target, alias.command));
    }
    if let Some((_, package, command)) = ALIASES.iter().find(|(a, ..)| *a == name) {
        let target = tool((*package).to_string(), constraint);
        return Ok((target, Some((*command).to_string())));
    }
    let valid = name.split_once('/').is_some_and(|(vendor, package)| {
        // As Composer's name pattern, each part starts with a letter or digit, so `.` and `..` can't lead the
        // tool's directory out of the cache.
        let part = |s: &str| {
            s.bytes().next().is_some_and(|c| c.is_ascii_alphanumeric())
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        };
        part(vendor) && part(package)
    });
    if !valid {
        bail!(
            "`{name}` is not a package name: use vendor/name (such as laravel/installer) or an alias ({})",
            ALIASES.map(|a| a.0).join(", ")
        );
    }
    Ok((tool(name, constraint), None))
}

/// Pun's cache directory (`pun_config::cache_dir`).
pub(crate) fn cache_dir() -> Result<PathBuf> {
    pun_config::cache_dir().context("HOME is not set; set PUN_CACHE_DIR")
}

/// The directory a package installs into for one constraint, which is percent-encoded into the name. A leading `.`
/// is encoded too, so a constraint of `.` or `..` names a directory of its own, not this one or its parent.
fn tool_dir(name: &str, constraint: &str) -> Result<PathBuf> {
    let mut version = String::new();
    for (i, b) in (if constraint == "*" {
        "latest"
    } else {
        constraint
    })
    .bytes()
    .enumerate()
    {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') || (b == b'.' && i > 0) {
            version.push(char::from(b));
        } else {
            let _ = write!(version, "%{b:02X}");
        }
    }
    Ok(cache_dir()?.join("x").join(name).join(version))
}

/// The constraint a directory name from `tool_dir` stands for.
fn constraint_of(dir_name: &str) -> String {
    if dir_name == "latest" {
        return "*".into();
    }
    let (mut out, mut rest) = (Vec::new(), dir_name.as_bytes());
    while let Some((&b, tail)) = rest.split_first() {
        let hex = tail.get(..2).and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) if b == b'%' => {
                out.push(byte);
                rest = &tail[2..];
            }
            _ => {
                out.push(b);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Every install in the cache: (package, constraint, directory), sorted by package, then constraint.
pub(crate) fn installs() -> Result<Vec<(String, String, PathBuf)>> {
    let entries = |dir: &Path| -> Vec<(String, PathBuf)> {
        (std::fs::read_dir(dir).into_iter().flatten().flatten())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
            .collect()
    };
    let mut all = Vec::new();
    for (vendor, vendor_dir) in entries(&cache_dir()?.join("x")) {
        for (package, package_dir) in entries(&vendor_dir) {
            for (version, dir) in entries(&package_dir) {
                all.push((format!("{vendor}/{package}"), constraint_of(&version), dir));
            }
        }
    }
    all.sort();
    Ok(all)
}

/// vendor/composer/installed.json, as far as `punx` reads it.
#[derive(serde::Deserialize)]
struct Installed {
    #[serde(default)]
    packages: Vec<InstalledPackage>,
}

#[derive(serde::Deserialize)]
struct InstalledPackage {
    name: String,
    version: Option<String>,
    version_normalized: Option<String>,
    #[serde(default)]
    bin: Vec<String>,
}

impl InstalledPackage {
    fn commands(&self) -> Vec<String> {
        self.bin.iter().filter_map(|b| file_name(b)).collect()
    }

    /// Whether the installed version is one `constraint` allows. An invalid constraint allows none: the install that
    /// follows then reports it.
    fn satisfies(&self, constraint: &str) -> bool {
        use pun_packages::constraint::{Constraint, parse};
        constraint == "*"
            || (self.version_normalized.as_ref())
                .is_some_and(|v| parse(constraint).is_ok_and(|c| c.matches(&Constraint::exact(v))))
    }
}

impl Installed {
    /// The commands `name` declares (its `bin` entries, by file name), and the (package, command) pairs the other
    /// packages declare.
    #[expect(
        clippy::type_complexity,
        reason = "the package's commands and the others'"
    )]
    fn commands(&self, name: &str, vendor: &Path) -> Result<(Vec<String>, Vec<(String, String)>)> {
        let (own, others): (Vec<_>, Vec<_>) =
            (self.packages.iter()).partition(|p| p.name.eq_ignore_ascii_case(name));
        let package = own
            .first()
            .with_context(|| format!("{name} is not in {}", vendor.join(INSTALLED).display()))?;
        let others = (others.iter())
            .flat_map(|p| p.commands().into_iter().map(|c| (p.name.clone(), c)))
            .collect();
        Ok((package.commands(), others))
    }
}

/// Composer's record of what a vendor directory has.
const INSTALLED: &str = "composer/installed.json";

fn read_installed(vendor: &Path) -> Result<Installed> {
    let path = vendor.join(INSTALLED);
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("can't read {}", path.display()))?;
    serde_json::from_str(&text).context("invalid installed.json")
}

/// The version of `name` that `dir` has installed.
pub(crate) fn installed_version(dir: &Path, name: &str) -> Option<String> {
    let installed = read_installed(&dir.join("vendor")).ok()?;
    installed
        .packages
        .into_iter()
        .find(|p| p.name == name)?
        .version
}

/// Installs the package into `dir` unless its install there is less than a day old.
fn ensure_installed(dir: &Path, name: &str, constraint: &str) -> Result<()> {
    let installed = dir.join("vendor").join(INSTALLED).is_file();
    let age = (std::fs::metadata(dir.join("composer.lock")).and_then(|m| m.modified()))
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok());
    if installed && age.is_some_and(|a| a < FRESH) {
        return Ok(());
    }
    if !installed {
        eprintln!("Installing {name} into {}", dir.display());
    }
    match install(dir, name, constraint) {
        Ok(Exit::Success) => Ok(()),
        // Only a refresh that couldn't run (no network, a repository gone) falls back on the install. One the
        // solver refused may have refused the installed version too, such as a release on a malware list, so the
        // install isn't run.
        Err(_) if installed => {
            eprintln!(" ! couldn't look for a newer {name}, so this run uses the one installed");
            Ok(())
        }
        Ok(code) if installed => {
            bail!(
                "{name} can't be refreshed (exit {}), so the one installed isn't run",
                code as u8
            )
        }
        result => {
            let _ = std::fs::remove_dir_all(dir);
            let _ = dir.parent().map(std::fs::remove_dir);
            match result {
                Ok(code) => bail!("{name} didn't install (exit {})", code as u8),
                Err(e) => Err(e),
            }
        }
    }
}

/// Installs the newest release the constraint allows into `dir`, or updates the install there to it.
pub(crate) fn install(dir: &Path, name: &str, constraint: &str) -> Result<Exit> {
    let manifest = format!(
        "{}\n",
        serde_json::json!({ "require": { name: constraint } })
    );
    std::fs::write(dir.join("composer.json"), manifest)
        .with_context(|| format!("can't write {}", dir.display()))?;
    let args = InstallArgs {
        working_dir: Some(dir.to_path_buf()),
        no_dev: true,
        no_scripts: true,
        ..InstallArgs::default()
    };
    let mut p = project(args.working_dir.as_ref(), false)?;
    let code = update_and_install(&mut p, &Plan::default(), &args, Instant::now())?;
    if code == Exit::Success {
        let _ = std::fs::File::options()
            .append(true)
            .open(dir.join("composer.lock"))
            .and_then(|f| f.set_modified(SystemTime::now()));
    }
    Ok(code)
}

/// The command to run and its arguments, as cpx picks it: a first argument naming one of the commands, the
/// alias's command, the only command, or the command named after the package. `-p` names the command itself.
fn pick<'c, 'a>(
    name: &str,
    commands: &'c [String],
    call: &Call<'a>,
) -> Result<(&'c str, &'a [String])> {
    let named = |n: &str| commands.iter().find(|c| *c == n);
    if commands.is_empty() {
        bail!("{name} has no commands to run: its composer.json lists no bin");
    }
    if let Some(exact) = call.exact {
        let command = named(exact).with_context(|| {
            format!(
                "{name} has no command {exact}; it has {}",
                commands.join(", ")
            )
        })?;
        return Ok((command, call.rest));
    }
    if let Some((first, args)) = call.rest.split_first()
        && let Some(c) = named(first)
    {
        return Ok((c, args));
    }
    let short = name.rsplit('/').next().unwrap_or(name);
    let chosen = match commands {
        [only] => Some(only),
        _ => (call.alias.as_deref().and_then(named)).or_else(|| named(short)),
    };
    match chosen {
        Some(c) => Ok((c, call.rest)),
        None => bail!(
            "{name} has {} commands ({}): name one after the package, as in `punx {name} {}`",
            commands.len(),
            commands.join(", "),
            commands[0]
        ),
    }
}

/// Runs the command in the current directory with the terminal, and exits with its status.
fn exec(command: &Path, args: &[String]) -> Result<Exit> {
    crate::install::provide_php(&std::env::current_dir()?)?;
    let mut cmd = std::process::Command::new(command);
    pun_packages::env::apply(cmd.args(args));
    replace(cmd)
}

/// Replaces this process with `cmd`, which gets the terminal, the signals and the exit code.
pub(crate) fn replace(mut cmd: std::process::Command) -> Result<Exit> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let error = cmd.exec();
        Err(error).with_context(|| format!("can't run {}", cmd.get_program().display()))
    }
    #[cfg(not(unix))]
    {
        let status = cmd
            .status()
            .with_context(|| format!("can't run {}", cmd.get_program().display()))?;
        std::process::exit(
            status
                .code()
                .map_or(1, |c| u8::try_from(c).map_or(1, i32::from)),
        )
    }
}
