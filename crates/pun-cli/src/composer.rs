//! `pun composer <command>`: Composer's commands that have no top-level verb.

use crate::Exit;
use crate::install::{InstallArgs, Project, apcu, project, scan};
use crate::render::{ColorChoice, Look, Role};
use anyhow::{Result, bail};
use clap::Parser;
use pun_packages::fetch::composer_dirs;
use pun_packages::install::{Options, dump_autoload};
use pun_packages::plugin_host::Dispatcher;
use pun_packages::resolver::search::sanitize;
use pun_packages::scripts::SCRIPT_EVENTS;
use pun_packages::version::IgnorePlatform;
use serde_json::Value;
use std::fmt::Write as _;
use std::path::PathBuf;

#[derive(clap::Args)]
pub(crate) struct ComposerArgs {
    #[command(flatten)]
    globals: Globals,
    #[command(subcommand)]
    cmd: ComposerCmd,
}

/// Composer's global options that Pun takes, before or after the command's name.
#[derive(clap::Args)]
pub(crate) struct Globals {
    /// Run in this directory instead of the current one.
    #[arg(short = 'd', long, value_name = "DIR", global = true)]
    pub(crate) working_dir: Option<PathBuf>,
    #[command(flatten)]
    pub(crate) common: Common,
}

/// The global options of Composer's `Application` that every Composer command takes, besides `-d`, `--no-plugins`
/// and `--no-scripts`.
#[derive(clap::Args, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct Common {
    /// Ask no questions (also without a terminal, under -q, or with `COMPOSER_NO_INTERACTION`).
    #[arg(short = 'n', long, global = true)]
    pub(crate) no_interaction: bool,
    /// Print only errors: no progress, and nothing the scripts print.
    #[arg(short = 'q', long, global = true)]
    pub(crate) quiet: bool,
    /// More detail (-v, -vv, -vvv); the scripts get it as `SHELL_VERBOSITY`.
    #[arg(short = 'v', long = "verbose", action = clap::ArgAction::Count, global = true)]
    pub(crate) verbose: u8,
    /// Colour the output.
    #[arg(long, global = true)]
    pub(crate) ansi: bool,
    /// Don't colour the output.
    #[arg(long, global = true)]
    pub(crate) no_ansi: bool,
    /// Use no cache: neither Composer's (the scripts get `COMPOSER_CACHE_DIR=/dev/null`, as Composer sets it) nor
    /// Pun's package caches.
    #[arg(long, global = true)]
    pub(crate) no_cache: bool,
    /// Accepted as Composer takes it; Pun always reports the time a command took.
    #[arg(long, global = true)]
    pub(crate) profile: bool,
}

/// `--no-plugins` and `--no-scripts`, which Composer's `Application` gives every command: for a command that has no
/// use of its own for them.
#[derive(clap::Args, Clone, Default)]
pub(crate) struct Taken {
    /// Load no Composer plugins.
    #[arg(long)]
    pub(crate) no_plugins: bool,
    /// Taken, as Composer takes it: this command runs no scripts.
    #[arg(long)]
    pub(crate) no_scripts: bool,
}

/// The local repository as Composer opens a project (`Factory::createComposer`), before any command's own work:
/// installed.json, after the plugin manager has read `allow-plugins` (which may read the lock) and loaded the plugins
/// it may (none with `--no-plugins`). Composer's warnings about the plugins it didn't load come first.
pub(crate) fn local_repository(
    project: &crate::install::Project,
    no_plugins: bool,
) -> Result<pun_packages::query::Repo<'static>> {
    let vendor =
        pun_packages::install::dirs(&project.root.to_string_lossy(), &project.manifest).vendor;
    let local = pun_packages::query::Local {
        manifest: &project.manifest,
        lock_file: &project.lock_path,
        no_plugins,
    };
    let repo = pun_packages::query::Repo::installed(std::path::Path::new(&vendor), &local)?;
    for warning in &repo.warnings {
        eprintln!(" ! {warning}");
    }
    Ok(repo)
}

/// The run's global options, set once by [`Common::apply`].
static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static VERBOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SILENCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static INTERACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static NO_CACHE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static COLOR: std::sync::Mutex<ColorChoice> = std::sync::Mutex::new(ColorChoice::Auto);
/// The real stderr and stdout while `-q` points them at /dev/null.
static SAVED: std::sync::Mutex<Option<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)>> =
    std::sync::Mutex::new(None);

impl Common {
    /// Applies the options to the whole run, as Composer's `Application` does before the command starts: `-q` (or
    /// `SHELL_VERBOSITY=-1`) makes the run quiet (see [`silence`]) and implies `-n`; `SHELL_VERBOSITY` is set for the
    /// scripts from `-q`/`-v`; `--no-cache` sets `COMPOSER_CACHE_DIR=/dev/null`.
    pub(crate) fn apply(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        // Symfony's `Application::configureIO`.
        let mut verbosity = shell_verbosity();
        if self.quiet {
            verbosity = -1;
        } else if self.verbose > 0 {
            verbosity = i32::from(self.verbose.min(3));
        }
        let quiet = verbosity <= -1;
        let no_tty = !std::io::IsTerminal::is_terminal(&std::io::stdin());
        let no_interaction =
            (std::env::var("COMPOSER_NO_INTERACTION")).is_ok_and(|v| !v.is_empty());
        if quiet || self.no_interaction || no_interaction || no_tty {
            INTERACTIVE.store(false, Relaxed);
        }
        if self.ansi {
            *COLOR.lock().expect("the colour") = ColorChoice::Always;
        } else if self.no_ansi {
            *COLOR.lock().expect("the colour") = ColorChoice::Never;
        }
        pun_packages::env::set("SHELL_VERBOSITY", Some(verbosity.to_string()));
        if self.no_cache {
            pun_packages::env::set("COMPOSER_CACHE_DIR", Some("/dev/null".into()));
        }
        if self.no_cache {
            NO_CACHE.store(true, Relaxed);
        }
        if quiet {
            QUIET.store(true, Relaxed);
        }
        if verbosity > 0 {
            VERBOSE.store(true, Relaxed);
        }
    }
}

/// Now, as a Unix timestamp, with whether PHP's now would have a fraction of a second.
pub(crate) fn now() -> (i64, bool) {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or((0, false), |d| {
            (
                i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
                d.subsec_nanos() > 0,
            )
        })
}

/// A JSON value as Composer's `JsonFile::encode` gets it from PHP's arrays: an object without keys, or with the keys
/// 0, 1, … in order, is a list.
pub(crate) fn php_json(value: &Value) -> Value {
    pun_packages::manifest_edit::Php::assoc(value).to_value()
}

/// `JsonFile::encode`, as Composer prints a command's JSON: PHP's arrays (see [`php_json`]) pretty printed with four
/// spaces, slashes and Unicode unescaped. The C1 controls are escaped, which Composer writes as they are: the value is
/// the same, and a terminal can't take U+009B for the start of a sequence.
pub(crate) fn encode_json(value: &Value) -> String {
    let json = pun_packages::php::json_pretty(&php_json(value));
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if matches!(c, '\u{80}'..='\u{9f}') {
            let _ = write!(out, "\\u{:04x}", u32::from(c));
        } else {
            out.push(c);
        }
    }
    out
}

/// `(bool) Platform::getEnv($name)`, as `BaseCommand::initialize` reads the variables that turn options on.
pub(crate) fn env_on(name: &str) -> bool {
    pun_packages::php::truthy(pun_packages::env::var(name).as_deref())
}

/// `BaseCommand::initialize` for a command with --ignore-platform-reqs and --ignore-platform-req:
/// `COMPOSER_IGNORE_PLATFORM_REQS` turns the first on, else `COMPOSER_IGNORE_PLATFORM_REQ` (a comma list) gives the
/// second when none is given, each with Composer's warning.
pub(crate) fn platform_env(reqs: &mut bool, req: &mut Vec<String>) {
    if !*reqs && env_on("COMPOSER_IGNORE_PLATFORM_REQS") {
        *reqs = true;
        eprintln!(" ! COMPOSER_IGNORE_PLATFORM_REQS is set. You may experience unexpected errors.");
    }
    if let Some(list) =
        pun_packages::env::var("COMPOSER_IGNORE_PLATFORM_REQ").filter(|l| !l.is_empty())
        && !*reqs
        && req.is_empty()
    {
        *req = list.split(',').map(String::from).collect();
        eprintln!(
            " ! COMPOSER_IGNORE_PLATFORM_REQ is set to ignore {list}. You may experience unexpected errors."
        );
    }
}

/// Symfony's message for the words of a `pun composer` command that its definition refuses (`ArgvInput::parse`
/// and `Input::validate`), in place of clap's: an option it doesn't have, an argument too many, a missing one, an
/// option without its value or a flag given one. Composer names the command as it was typed. `None` for any other
/// error, and for a command other than `pun composer`'s.
pub(crate) fn input_error(args: &[std::ffi::OsString], e: &clap::Error) -> Option<String> {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    if args.get(1).is_none_or(|a| a != "composer") {
        return None;
    }
    // The command's name: the first word after the global options (`-d` takes the next word).
    let mut at = 2;
    while let Some(word) = args.get(at).map(|a| a.to_string_lossy()) {
        match word.as_ref() {
            "--" => return None,
            "-d" | "--working-dir" => at += 2,
            w if w.starts_with('-') => at += 1,
            _ => break,
        }
    }
    let name = args.get(at)?.to_string_lossy().into_owned();
    let command = crate::command();
    let sub = command
        .find_subcommand("composer")?
        .find_subcommand(&name)?;
    let strings = |kind: ContextKind| -> Vec<String> {
        match e.get(kind) {
            Some(ContextValue::String(s)) => vec![s.clone()],
            Some(ContextValue::Strings(v)) => v.clone(),
            _ => vec![],
        }
    };
    let arg = strings(ContextKind::InvalidArg)
        .into_iter()
        .next()
        .unwrap_or_default();
    // An option as clap names it (`--format <FORMAT>`, `--name-only`): its long name.
    let option = arg.split([' ', '=']).next().unwrap_or_default().to_string();
    match e.kind() {
        ErrorKind::UnknownArgument if arg.starts_with('-') && arg != "-" => {
            Some(format!("The \"{option}\" option does not exist."))
        }
        ErrorKind::UnknownArgument => {
            let expected: Vec<String> = (sub.get_positionals())
                .map(|p| p.get_id().as_str().replace('_', "-"))
                .collect();
            Some(if expected.is_empty() {
                format!("No arguments expected for \"{name}\" command, got \"{arg}\".")
            } else {
                format!(
                    "Too many arguments to \"{name}\" command, expected arguments \"{}\".",
                    expected.join("\" \"")
                )
            })
        }
        ErrorKind::MissingRequiredArgument => {
            let missing: Vec<String> = (strings(ContextKind::InvalidArg).iter())
                .map(|m| m.trim_matches(['<', '>']).to_ascii_lowercase())
                .collect();
            Some(format!(
                "Not enough arguments (missing: \"{}\").",
                missing.join(", ")
            ))
        }
        // `--format` or `-f` alone, also last in a cluster (`-nf`), which Symfony names by its long name;
        // `--format=` gives the command an empty value, which it judges itself.
        ErrorKind::InvalidValue
            if strings(ContextKind::InvalidValue)
                .iter()
                .all(String::is_empty) =>
        {
            let short = (sub.get_arguments())
                .find(|a| a.get_long().is_some_and(|l| option == format!("--{l}")))
                .and_then(clap::Arg::get_short);
            args.iter()
                .map(|a| a.to_string_lossy())
                .any(|a| {
                    a == option
                        || (!a.starts_with("--")
                            && a.starts_with('-')
                            && short.is_some_and(|s| a.ends_with(s)))
                })
                .then(|| format!("The \"{option}\" option requires a value."))
        }
        ErrorKind::TooManyValues if option.starts_with("--") => {
            Some(format!("The \"{option}\" option does not accept a value."))
        }
        _ => None,
    }
}

/// `BaseCommand::getPreferredInstallOptions`' checks, for a command with --prefer-source, --prefer-dist and
/// --prefer-install: a --prefer-install given (any value, `0` too) takes neither of the others, and only `dist`,
/// `source` or `auto`.
pub(crate) fn check_prefer_install(source: bool, dist: bool, install: Option<&str>) -> Result<()> {
    let Some(install) = install else {
        return Ok(());
    };
    if source {
        bail!("--prefer-source can not be used together with --prefer-install");
    }
    if dist {
        bail!("--prefer-dist can not be used together with --prefer-install");
    }
    if !["dist", "source", "auto"].contains(&install) {
        bail!("--prefer-install accepts one of \"dist\", \"source\" or \"auto\", got {install}");
    }
    Ok(())
}

/// `SHELL_VERBOSITY`, which Symfony's `Application::configureIO` starts from.
pub(crate) fn shell_verbosity() -> i32 {
    i32::from(pun_packages::scripts::shell_verbosity(
        pun_packages::env::var("SHELL_VERBOSITY").as_deref(),
    ))
}

/// `pun composer` with `-V` or `--version` before `--`, after the command's name too: Composer's `Application`
/// prints its long version on stdout and exits 0 before it looks at the command (Symfony's `doRun`), and prints
/// nothing under `-q` or `SHELL_VERBOSITY=-1`. A `-d` that names no directory stops it first
/// (`getNewWorkingDir`). `None` for any other run.
pub(crate) fn version(args: &[std::ffi::OsString]) -> Option<Result<Exit>> {
    if args.get(1).is_none_or(|a| a != "composer") {
        return None;
    }
    let words: Vec<String> = (args[2..].iter())
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if !has_option(&words, &["--version", "-V"]) {
        return None;
    }
    if let Some(dir) = option_value(&words, &["--working-dir", "-d"])
        && !std::path::Path::new(&dir).is_dir()
    {
        return Some(Err(anyhow::anyhow!(
            "Invalid working directory specified, {dir} does not exist."
        )));
    }
    if !has_option(&words, &["--quiet", "-q"]) && shell_verbosity() > -1 {
        use pun_packages::resolver::platform::{COMPOSER, COMPOSER_RELEASE_DATE};
        println!("Composer version {COMPOSER} {COMPOSER_RELEASE_DATE}");
    }
    Some(Ok(Exit::Success))
}

/// Symfony's `ArgvInput::hasParameterOption($values, true)`: a word before `--` that is one of `values`, or starts
/// with it (`-Vx`), or with `--name=` for a long one.
pub(crate) fn has_option(words: &[String], values: &[&str]) -> bool {
    (words.iter().take_while(|w| *w != "--"))
        .any(|w| values.iter().any(|v| w == v || w.starts_with(&leading(v))))
}

/// Symfony's `ArgvInput::getParameterOption($values, null, true)`: the value of the first of `values` before `--`,
/// the next word after the option alone, else what follows `-d` or `--working-dir=` in the same word.
pub(crate) fn option_value(words: &[String], values: &[&str]) -> Option<String> {
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        if word == "--" {
            return None;
        }
        for v in values {
            if word == v {
                return rest.next().cloned();
            }
            if let Some(value) = word.strip_prefix(&leading(v)) {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// What an option's word starts with when it carries its value: `--name=`, or the short option itself.
fn leading(option: &str) -> String {
    if option.starts_with("--") {
        format!("{option}=")
    } else {
        option.to_string()
    }
}

/// Under -q, points stdout and stderr at /dev/null for the rest of the run (until [`unquiet`]): Pun's own report,
/// and what the scripts print, as Composer prints neither under -q.
pub(crate) fn silence() {
    use std::sync::atomic::Ordering::Relaxed;
    if !QUIET.load(Relaxed) || SILENCED.swap(true, Relaxed) {
        return;
    }
    // A failed `open` or `dup` leaves the streams as they are.
    let null = std::fs::OpenOptions::new().write(true).open("/dev/null");
    let out = rustix::io::dup(rustix::stdio::stdout());
    let err = rustix::io::dup(rustix::stdio::stderr());
    if let (Ok(null), Ok(out), Ok(err)) = (null, out, err) {
        let _ = rustix::stdio::dup2_stdout(&null);
        let _ = rustix::stdio::dup2_stderr(&null);
        *SAVED.lock().expect("the streams") = Some((out, err));
    }
}

/// Puts stdout and stderr back after `-q`, for the error a failed run still prints, as Composer prints it under -q.
pub(crate) fn unquiet() {
    if let Some((out, err)) = SAVED.lock().expect("the streams").take() {
        let _ = rustix::stdio::dup2_stdout(&out);
        let _ = rustix::stdio::dup2_stderr(&err);
    }
}

/// `-q`: Composer prints only errors, and the scripts' warnings it prints at that level.
pub(crate) fn quiet() -> bool {
    QUIET.load(std::sync::atomic::Ordering::Relaxed)
}

/// `-v` and up: a script's command is printed with its event's name.
pub(crate) fn verbose() -> bool {
    VERBOSE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether Composer would ask questions: not under -n or -q, nor without a terminal.
pub(crate) fn interactive() -> bool {
    INTERACTIVE.load(std::sync::atomic::Ordering::Relaxed)
}

/// `--ansi` or `--no-ansi`, else the terminal decides.
pub(crate) fn color() -> ColorChoice {
    *COLOR.lock().expect("the colour")
}

/// Pun's own cache directory, unless `--no-cache`.
pub(crate) fn pun_cache() -> Option<PathBuf> {
    if NO_CACHE.load(std::sync::atomic::Ordering::Relaxed) {
        None
    } else {
        pun_config::cache_dir()
    }
}

/// Composer's cache directory, unless `--no-cache`.
pub(crate) fn composer_cache() -> Option<PathBuf> {
    if NO_CACHE.load(std::sync::atomic::Ordering::Relaxed) {
        None
    } else {
        composer_dirs().map(|(_, cache)| cache)
    }
}

/// `global`'s words: the command to run in Composer's home, and its own.
#[derive(clap::Args)]
pub(crate) struct GlobalArgs {
    /// The command, and its arguments and options.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    command: Vec<String>,
}

#[derive(clap::Subcommand)]
enum ComposerCmd {
    /// Write the autoloader again from vendor/composer/installed.json, as `composer dump-autoload` does.
    #[command(visible_alias = "dumpautoload")]
    DumpAutoload(DumpArgs),
    /// Create a project from a package, as `composer create-project` does.
    CreateProject(crate::create_project::CreateProjectArgs),
    /// Empty Composer's cache (or with --gc, garbage-collect it), as `composer clear-cache` does.
    #[command(visible_aliases = ["clearcache", "cc"])]
    ClearCache(crate::composer_clear_cache::ClearCacheArgs),
    /// Run a command in Composer's home (`COMPOSER_HOME`), as `composer global <command>` does.
    Global(GlobalArgs),
    /// Run a script from composer.json, as `composer run-script` does; a script also runs as `pun composer <script>`.
    #[command(visible_alias = "run")]
    RunScript(RunArgs),
    /// Run a binary of the bin dir or of composer.json's `bin`, as `composer exec` does.
    Exec(crate::exec::ExecArgs),
    /// Check composer.json and composer.lock, as `composer validate` does.
    Validate(crate::validate::ValidateArgs),
    /// Read or write a setting of composer.json, or of the global config.json, as `composer config` does.
    Config(crate::composer_config::ConfigArgs),
    /// Show the license of each dependency, as `composer licenses` does.
    Licenses(crate::composer_licenses::LicensesArgs),
    /// Check the platform requirements against the PHP Pun runs, as `composer check-platform-reqs` does.
    CheckPlatformReqs(crate::composer_check_platform_reqs::CheckPlatformReqsArgs),
    /// Show the packages the dependencies suggest, as `composer suggests` does.
    #[command(visible_alias = "suggest")]
    Suggests(crate::composer_suggests::SuggestsArgs),
    /// Show the funding links of the dependencies, as `composer fund` does.
    Fund(crate::composer_fund::FundArgs),
    /// Show the installed, locked or platform packages, or one package, as `composer show` does.
    #[command(visible_alias = "info")]
    Show(crate::composer_show::ShowArgs),
    /// Show the packages that have newer versions, as `composer outdated` does.
    Outdated(crate::composer_show::OutdatedArgs),
    /// Show which packages require a package, as `composer depends` does.
    #[command(visible_alias = "why")]
    Depends(crate::composer_depends::DependsArgs),
    /// Show which packages keep a version of a package out, as `composer prohibits` does.
    #[command(visible_alias = "why-not")]
    Prohibits(crate::composer_depends::ProhibitsArgs),
    /// Check the installed packages for security advisories, abandoned packages and policy matches, as
    /// `composer audit` does.
    Audit(crate::composer_audit::AuditArgs),
    /// List the installed packages changed locally, as `composer status` does.
    Status(crate::composer_status::StatusArgs),
    /// Remove the installed packages a name or type picks and install them again, as `composer reinstall` does.
    Reinstall(crate::composer_reinstall::ReinstallArgs),
    /// Raise the lower bound of composer.json's requirements to the locked versions, as `composer bump` does.
    Bump(crate::composer_bump::BumpArgs),
    /// Add a source to a custom dependency policy in composer.json (or the global config.json), as `composer policy`
    /// does.
    Policy(crate::composer_policy::PolicyArgs),
    /// Show what Pun is and which Composer it follows, as `composer about` does for Composer.
    About(Taken),
    /// Open a package's repository URL or homepage in the browser (or with --show print it), as `composer browse`
    /// does.
    #[command(visible_alias = "home")]
    Browse(crate::composer_browse::BrowseArgs),
    /// Search the installed packages, the platform's and the repositories', as `composer search` does.
    Search(crate::composer_search::SearchArgs),
    #[command(external_subcommand)]
    Other(Vec<String>),
}

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
struct DumpArgs {
    /// Put the PSR-0 and PSR-4 classes in the class map too.
    #[arg(short = 'o', long)]
    optimize: bool,
    /// Load classes from the class map only (implies --optimize).
    #[arg(short = 'a', long)]
    classmap_authoritative: bool,
    /// Cache found and missing classes in APCu.
    #[arg(long)]
    apcu: bool,
    /// The APCu cache prefix (implies --apcu); without it each dump picks a random one.
    #[arg(long, value_name = "PREFIX")]
    apcu_prefix: Option<String>,
    /// Use the autoload-dev rules (default: as the last install did).
    #[arg(long, conflicts_with = "no_dev")]
    dev: bool,
    /// Leave out the autoload-dev rules and the dev packages (default: as the last install did).
    #[arg(long)]
    no_dev: bool,
    /// Skip the root package's scripts.
    #[arg(long)]
    no_scripts: bool,
    /// Skip the Composer plugins.
    #[arg(long)]
    no_plugins: bool,
    /// Leave this platform requirement out of `platform_check.php`; repeatable.
    #[arg(long, value_name = "REQ")]
    ignore_platform_req: Vec<String>,
    /// Write no `platform_check.php`.
    #[arg(long)]
    ignore_platform_reqs: bool,
    /// Build the autoloader and report it, but write nothing.
    #[arg(long)]
    dry_run: bool,
    /// Exit 1 when a class breaks the PSR-0 or PSR-4 rules; needs -o or -a.
    #[arg(long)]
    strict_psr: bool,
    /// Exit 2 when a class is found in more than one file, or two paths differ only in case; needs -o or -a.
    #[arg(long)]
    strict_ambiguous: bool,
}

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
struct RunArgs {
    /// The script to run.
    script: Option<String>,
    /// Arguments passed on to the script; put them after `--` when they start with `-`.
    args: Vec<String>,
    /// Stop each command after this many seconds, or 0 for never (default: `config.process-timeout`, else 300).
    #[arg(long, value_name = "SECONDS")]
    timeout: Option<String>,
    /// Run in dev mode (the default; `COMPOSER_DEV_MODE=1`).
    #[arg(long)]
    dev: bool,
    /// Run without dev mode (`COMPOSER_DEV_MODE=0`).
    #[arg(long)]
    no_dev: bool,
    /// List the scripts.
    #[arg(short = 'l', long)]
    list: bool,
    /// Skip the Composer plugins.
    #[arg(long)]
    no_plugins: bool,
    /// Load no scripts, so none is defined to run.
    #[arg(long)]
    no_scripts: bool,
}

/// `pun composer <script>`: a script's own command, with the options Composer's `ScriptAliasCommand` and its global
/// options give it.
#[derive(clap::Parser)]
#[command(name = "pun composer")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
struct ScriptCommand {
    #[command(flatten)]
    globals: Globals,
    /// The script, by its name or an alias.
    script: String,
    /// Arguments passed on to the script.
    args: Vec<String>,
    /// Run in dev mode (the default).
    #[arg(long)]
    dev: bool,
    /// Run without dev mode.
    #[arg(long)]
    no_dev: bool,
    /// Skip the Composer plugins.
    #[arg(long)]
    no_plugins: bool,
    /// Load no scripts, so none is defined to run.
    #[arg(long)]
    no_scripts: bool,
}

impl ScriptCommand {
    /// `args` (the script's name first) as Composer reads them, which ignores the command's validation errors: the
    /// options up to the first one it doesn't know, which drops that one and every word after it, unless they follow
    /// `--`.
    fn read(args: &[String]) -> clap::error::Result<ScriptCommand> {
        use clap::error::{ContextKind, ContextValue, ErrorKind};
        let mut words: Vec<&str> = std::iter::once("pun composer")
            .chain(args.iter().map(String::as_str))
            .collect();
        loop {
            let error = match ScriptCommand::try_parse_from(&words) {
                Err(e) if e.kind() == ErrorKind::UnknownArgument => e,
                parsed => return parsed,
            };
            let Some(ContextValue::String(unknown)) = error.get(ContextKind::InvalidArg) else {
                return Err(error);
            };
            let end = words.iter().position(|w| *w == "--").unwrap_or(words.len());
            let at = words[..end].iter().position(|w| {
                *w == unknown.as_str()
                    || w.strip_prefix(unknown.as_str())
                        .is_some_and(|r| r.starts_with('='))
            });
            match at {
                Some(at) => words.truncate(at),
                None => return Err(error),
            }
        }
    }
}

impl ComposerArgs {
    pub(crate) fn common(&self) -> &Common {
        &self.globals.common
    }
}

/// `pun composer about`, after `tryComposer` as every Composer command runs it (JSON it can't read, or a refused
/// environment, stops it). Composer's text names Composer and its version; Pun's own (plan/packages.md §3) says what
/// Pun is and which Composer's commands it runs.
fn about(globals: &Globals) -> Result<Exit> {
    crate::install::try_composer(globals.working_dir.as_ref())?;
    println!(
        "Pun {} - runs the commands of Composer {} natively",
        env!("CARGO_PKG_VERSION"),
        pun_packages::resolver::platform::COMPOSER
    );
    println!("See https://punphp.com/docs/commands/composer for more information.");
    Ok(Exit::Success)
}

/// The options Composer's environment variables turn on for the commands that have them (`BaseCommand::initialize`),
/// before the command looks at its options.
fn apply_env(cmd: &mut ComposerCmd) {
    match cmd {
        ComposerCmd::DumpAutoload(d) => {
            d.no_dev |= env_on("COMPOSER_NO_DEV");
            platform_env(&mut d.ignore_platform_reqs, &mut d.ignore_platform_req);
        }
        ComposerCmd::RunScript(r) => r.no_dev |= env_on("COMPOSER_NO_DEV"),
        ComposerCmd::Licenses(l) => l.apply_env(),
        ComposerCmd::CheckPlatformReqs(c) => c.apply_env(),
        ComposerCmd::Suggests(s) => s.apply_env(),
        ComposerCmd::Show(s) => s.apply_env(),
        ComposerCmd::Outdated(o) => o.apply_env(),
        ComposerCmd::Audit(a) => a.apply_env(),
        ComposerCmd::Reinstall(r) => r.apply_env(),
        _ => {}
    }
}

pub(crate) fn run(mut a: ComposerArgs) -> Result<Exit> {
    let globals = a.globals;
    // Under -q Composer prints only errors. `run-script`, `exec` and a script's own command keep the scripts'
    // warnings and the failed binary's line, and silence the rest themselves; `config` prints a setting's value
    // under -q too, as Composer writes it at its quiet verbosity.
    if !matches!(
        a.cmd,
        ComposerCmd::RunScript(_)
            | ComposerCmd::Exec(_)
            | ComposerCmd::Other(_)
            | ComposerCmd::Config(_)
    ) {
        silence();
    }
    apply_env(&mut a.cmd);
    match a.cmd {
        ComposerCmd::DumpAutoload(d) => dump(&d, &globals),
        ComposerCmd::RunScript(r) => {
            let project = project(globals.working_dir.as_ref(), false)?;
            run_script(&project, &r, false)
        }
        ComposerCmd::Exec(e) => crate::exec::run(&e, &globals),
        ComposerCmd::Validate(v) => crate::validate::run(&v, &globals),
        ComposerCmd::Config(c) => crate::composer_config::run_config(&c, &globals),
        ComposerCmd::Licenses(l) => crate::composer_licenses::run(&l, &globals),
        ComposerCmd::CheckPlatformReqs(c) => crate::composer_check_platform_reqs::run(&c, &globals),
        ComposerCmd::Suggests(s) => crate::composer_suggests::run(&s, &globals),
        ComposerCmd::Fund(f) => crate::composer_fund::run(&f, &globals),
        ComposerCmd::Show(s) => crate::composer_show::run(&s, &globals),
        ComposerCmd::Outdated(o) => crate::composer_show::outdated(o, &globals),
        ComposerCmd::Depends(d) => crate::composer_depends::depends(&d, &globals),
        ComposerCmd::Prohibits(p) => crate::composer_depends::prohibits(&p, &globals),
        ComposerCmd::Audit(a) => crate::composer_audit::run(&a, &globals),
        ComposerCmd::Status(s) => crate::composer_status::run(&s, &globals),
        ComposerCmd::Reinstall(r) => crate::composer_reinstall::run(&r, &globals),
        ComposerCmd::Bump(b) => crate::composer_bump::run(&b, &globals),
        ComposerCmd::Browse(b) => crate::composer_browse::run(&b, &globals),
        ComposerCmd::Search(s) => crate::composer_search::run(&s, &globals),
        ComposerCmd::CreateProject(c) => crate::create_project::run(&c, &globals),
        ComposerCmd::ClearCache(c) => crate::composer_clear_cache::run(&c, &globals),
        ComposerCmd::Policy(p) => crate::composer_policy::run(&p, &globals),
        ComposerCmd::About(_) => about(&globals),
        // `pun composer` runs the command `global` names; here there is none.
        ComposerCmd::Global(_) => bail!("Not enough arguments (missing: \"command-name\")."),
        ComposerCmd::Other(args) => {
            let name = args.first().map_or("", String::as_str);
            let parsed = ScriptCommand::read(&args);
            let dir = (parsed.as_ref().ok())
                .and_then(|c| c.globals.working_dir.clone())
                .or_else(|| globals.working_dir.clone());
            // `Application::doRun` makes a command of each script composer.json's JSON has, before it loads the
            // project: JSON it can't read stops every command (but under --no-plugins, when Composer loads no
            // plugin commands, it just has no scripts); a project it refuses to load stops the script.
            let no_plugins = parsed.as_ref().is_ok_and(|c| c.no_plugins);
            let (found, scripts) = match project(dir.as_ref(), false) {
                Ok(p) => {
                    let scripts = p.manifest.clone();
                    (
                        command_script(&p.manifest, name).map(|script| (p, script)),
                        scripts,
                    )
                }
                Err(e) => match crate::install::Unloaded::of(&e) {
                    Some(crate::install::Unloaded::Json | crate::install::Unloaded::Env)
                        if !no_plugins =>
                    {
                        return Err(e);
                    }
                    Some(crate::install::Unloaded::Refused) => {
                        let raw = raw_manifest(dir.as_ref());
                        if command_script(&raw, name).is_some() {
                            return Err(e);
                        }
                        (None, raw)
                    }
                    _ => (None, serde_json::Map::new()),
                },
            };
            if let Some((project, script)) = found {
                let c = parsed.unwrap_or_else(|e| e.exit());
                c.globals.common.apply();
                let run = RunArgs {
                    script: Some(script),
                    args: c.args,
                    timeout: None,
                    dev: c.dev,
                    no_dev: c.no_dev,
                    list: false,
                    no_plugins: c.no_plugins,
                    no_scripts: c.no_scripts,
                };
                return run_script(&project, &run, true);
            }
            if composer_command(name).is_some() {
                bail!("`pun composer {name}` is not built yet; Pun does not run the Composer CLI");
            }
            match find(name, &known_commands(&scripts)) {
                // A Composer command (by its name or the start of it) that Pun hasn't built.
                Ok(command) => bail!(
                    "`pun composer {}` is not built yet; Pun does not run the Composer CLI",
                    command.command
                ),
                // Composer's `renderException` says why a command may be missing.
                Err(message) if no_plugins => bail!(
                    "Plugins have been disabled, which may be why some commands are missing, unless you made a typo\n{message}"
                ),
                Err(message) => bail!("{message}"),
            }
        }
    }
}

/// Composer 2.11.2's commands, by each name and alias (`Application::all()`), with their descriptions. A script with one
/// of these names is skipped (`A script named show would override a Composer command and has been skipped`), and
/// `run-script --list` shows the command's description beside it.
const COMPOSER_COMMANDS: [(&str, &str); 53] = [
    (
        "_complete",
        "Internal command to provide shell completion suggestions",
    ),
    ("about", "Shows a short information about Composer"),
    ("archive", "Creates an archive of this composer package"),
    (
        "audit",
        "Checks for security vulnerability advisories for installed packages",
    ),
    (
        "browse",
        "Opens the package's repository URL or homepage in your browser",
    ),
    (
        "bump",
        "Increases the lower limit of your composer.json requirements to the currently installed versions",
    ),
    ("cc", "Clears composer's internal package cache"),
    (
        "check-platform-reqs",
        "Check that platform requirements are satisfied",
    ),
    ("clear-cache", "Clears composer's internal package cache"),
    ("clearcache", "Clears composer's internal package cache"),
    ("completion", "Dump the shell completion script"),
    ("config", "Sets config options"),
    (
        "create-project",
        "Creates new project from a package into given directory",
    ),
    (
        "depends",
        "Shows which packages cause the given package to be installed",
    ),
    ("diagnose", "Diagnoses the system to identify common errors"),
    ("dump-autoload", "Dumps the autoloader"),
    ("dumpautoload", "Dumps the autoloader"),
    ("exec", "Executes a vendored binary/script"),
    (
        "fund",
        "Discover how to help fund the maintenance of your dependencies",
    ),
    (
        "global",
        "Allows running commands in the global composer dir ($COMPOSER_HOME)",
    ),
    ("help", "Display help for a command"),
    (
        "home",
        "Opens the package's repository URL or homepage in your browser",
    ),
    (
        "i",
        "Installs the project dependencies from the composer.lock file if present, or falls back on the composer.json",
    ),
    ("info", "Shows information about packages"),
    (
        "init",
        "Creates a basic composer.json file in current directory",
    ),
    (
        "install",
        "Installs the project dependencies from the composer.lock file if present, or falls back on the composer.json",
    ),
    (
        "licenses",
        "Shows information about licenses of dependencies",
    ),
    ("list", "List commands"),
    (
        "outdated",
        "Shows a list of installed packages that have updates available, including their latest version",
    ),
    (
        "policy",
        "Manages custom dependency policies and their sources",
    ),
    (
        "prohibits",
        "Shows which packages prevent the given package from being installed",
    ),
    (
        "r",
        "Adds required packages to your composer.json and installs them",
    ),
    (
        "reinstall",
        "Uninstalls and reinstalls the given package names",
    ),
    (
        "remove",
        "Removes a package from the require or require-dev",
    ),
    ("repo", "Manages repositories"),
    ("repository", "Manages repositories"),
    (
        "require",
        "Adds required packages to your composer.json and installs them",
    ),
    ("rm", "Removes a package from the require or require-dev"),
    ("run", "Runs the scripts defined in composer.json"),
    ("run-script", "Runs the scripts defined in composer.json"),
    ("search", "Searches for packages"),
    ("self-update", "Updates composer.phar to the latest version"),
    ("selfupdate", "Updates composer.phar to the latest version"),
    ("show", "Shows information about packages"),
    ("status", "Shows a list of locally modified packages"),
    ("suggests", "Shows package suggestions"),
    (
        "u",
        "Updates your dependencies to the latest version according to composer.json, and updates the composer.lock file",
    ),
    (
        "uninstall",
        "Removes a package from the require or require-dev",
    ),
    (
        "update",
        "Updates your dependencies to the latest version according to composer.json, and updates the composer.lock file",
    ),
    (
        "upgrade",
        "Updates your dependencies to the latest version according to composer.json, and updates the composer.lock file",
    ),
    ("validate", "Validates a composer.json and composer.lock"),
    (
        "why",
        "Shows which packages cause the given package to be installed",
    ),
    (
        "why-not",
        "Shows which packages prevent the given package from being installed",
    ),
];

/// The Composer command `name` names, by its name or an alias, as `Application::find` gives it for a script.
pub(crate) fn composer_command(name: &str) -> Option<&'static str> {
    (COMPOSER_COMMANDS.iter())
        .find(|(command, _)| *command == name)
        .map(|(_, description)| *description)
}

/// The script `name` runs as a command, by its own name or one of its `scripts-aliases`; Composer makes no command of
/// a script named after an event, and a Composer command or alias of that name wins over the script and its aliases.
fn command_script(manifest: &serde_json::Map<String, Value>, name: &str) -> Option<String> {
    if composer_command(name).is_some() {
        return None;
    }
    let scripts = manifest.get("scripts")?.as_object()?;
    let aliases = manifest.get("scripts-aliases");
    scripts
        .keys()
        .filter(|s| !SCRIPT_EVENTS.contains(&s.as_str()))
        .find(|s| {
            *s == name
                || (aliases
                    .and_then(|a| a.get(s.as_str()))
                    .and_then(Value::as_array))
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(name)))
        })
        .cloned()
}

/// composer.json as `Application::doRun` reads it for its scripts: whatever `json_decode` makes of it, the
/// project's validation aside.
pub(crate) fn raw_manifest(
    working_dir: Option<&std::path::PathBuf>,
) -> serde_json::Map<String, Value> {
    let file = pun_packages::paths::composer_file(&|k| pun_packages::env::var(k));
    let path = working_dir.map_or_else(|| std::path::PathBuf::from(&file), |d| d.join(&file));
    (std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// Composer 2.11.2's commands in the order its `Application` registers them (Symfony's own, then
/// `getDefaultCommands`), each with its aliases.
const REGISTERED: [(&str, &[&str]); 37] = [
    ("help", &[]),
    ("list", &[]),
    ("_complete", &[]),
    ("completion", &[]),
    ("about", &[]),
    ("config", &[]),
    ("depends", &["why"]),
    ("prohibits", &["why-not"]),
    ("init", &[]),
    ("install", &["i"]),
    ("create-project", &[]),
    ("update", &["u", "upgrade"]),
    ("search", &[]),
    ("validate", &[]),
    ("audit", &[]),
    ("show", &["info"]),
    ("suggests", &[]),
    ("require", &["r"]),
    ("dump-autoload", &["dumpautoload"]),
    ("status", &[]),
    ("archive", &[]),
    ("diagnose", &[]),
    ("run-script", &["run"]),
    ("licenses", &[]),
    ("global", &[]),
    ("clear-cache", &["clearcache", "cc"]),
    ("remove", &["rm", "uninstall"]),
    ("browse", &["home"]),
    ("exec", &[]),
    ("outdated", &[]),
    ("check-platform-reqs", &[]),
    ("fund", &[]),
    ("reinstall", &[]),
    ("bump", &[]),
    ("repository", &["repo"]),
    ("policy", &[]),
    ("self-update", &["selfupdate"]),
];

/// A name Symfony's `Application` knows (a key of `$this->commands`): a command's name or one of its aliases, with the
/// command's name and description, and whether it is hidden.
pub(crate) struct Known {
    key: String,
    pub(crate) command: String,
    description: String,
    hidden: bool,
}

/// The names Composer knows when it looks up a name that isn't exactly one of its commands: its commands, then those
/// composer.json's scripts make (`ScriptAliasCommand`: each script that is no event and no Composer command, with its
/// `scripts-descriptions` and `scripts-aliases`), in the order they are added; an alias takes the place of a name it
/// repeats.
pub(crate) fn known_commands(manifest: &serde_json::Map<String, Value>) -> Vec<Known> {
    let mut known: Vec<Known> = vec![];
    let mut add = |key: &str, command: &str, description: &str, hidden: bool| {
        let entry = Known {
            key: key.to_string(),
            command: command.to_string(),
            description: description.to_string(),
            hidden,
        };
        match known.iter_mut().find(|k| k.key == key) {
            Some(existing) => *existing = entry,
            None => known.push(entry),
        }
    };
    for (name, aliases) in REGISTERED {
        let description = composer_command(name).unwrap_or_default();
        for key in std::iter::once(name).chain(aliases.iter().copied()) {
            add(key, name, description, name == "_complete");
        }
    }
    let scripts = manifest.get("scripts").and_then(Value::as_object);
    for script in scripts.into_iter().flat_map(|s| s.keys()) {
        if SCRIPT_EVENTS.contains(&script.as_str()) || composer_command(script).is_some() {
            continue;
        }
        let described = (manifest.get("scripts-descriptions"))
            .and_then(|d| d.get(script))
            .and_then(Value::as_str);
        let description = described.map_or_else(
            || format!("Runs the {script} script as defined in composer.json"),
            String::from,
        );
        let aliases = (manifest.get("scripts-aliases"))
            .and_then(|a| a.get(script))
            .and_then(Value::as_array);
        let aliases = aliases.into_iter().flatten().filter_map(Value::as_str);
        for key in std::iter::once(script.as_str()).chain(aliases) {
            add(key, script, &description, false);
        }
    }
    known
}

/// The regex `Application::find` makes of `name`: each of its parts the start of the matching part (`preg_quote`d).
fn abbreviation(name: &str) -> String {
    let quote = |part: &str| -> String {
        (part.chars())
            .map(|c| {
                if ".\\+*?[^]$(){}=!<>|:-#/".contains(c) {
                    format!("\\{c}")
                } else {
                    c.to_string()
                }
            })
            .collect()
    };
    let parts: Vec<String> = name.split(':').map(quote).collect();
    format!("{}[^:]*", parts.join("[^:]*:"))
}

/// `preg_grep('{^expr}', names)` (`exact`: `{^expr$}`; `caseless`: with `i`).
fn matching<'a>(names: &[&'a str], expr: &str, exact: bool, caseless: bool) -> Vec<&'a str> {
    let pattern = format!(
        "{}^{expr}{}",
        if caseless { "(?i)" } else { "" },
        if exact { "$" } else { "" }
    );
    let re = pcre2::bytes::RegexBuilder::new()
        .utf(true)
        .build(&pattern)
        .expect("a quoted name");
    (names.iter().copied())
        .filter(|n| re.is_match(n.as_bytes()).unwrap_or(false))
        .collect()
}

/// Symfony's `Application::find`: the command `name` names, whole or by the start of each part (an alias of a command
/// found already counting as that command), else Symfony's error: no such command (with the ones close to it), no such
/// namespace, several commands, or a hidden one.
pub(crate) fn find<'a>(name: &str, known: &'a [Known]) -> Result<&'a Known, String> {
    let by_key = |key: &str| known.iter().find(|k| k.key == key);
    if let Some(command) = by_key(name) {
        return Ok(command);
    }
    let keys: Vec<&str> = known.iter().map(|k| k.key.as_str()).collect();
    let expr = abbreviation(name);
    let mut commands = matching(&keys, &expr, false, false);
    if commands.is_empty() {
        commands = matching(&keys, &expr, false, true);
    }
    if commands.is_empty() || matching(&commands, &expr, true, true).is_empty() {
        if let Some(at) = name.rfind(':') {
            find_namespace(&name[..at], known)?;
        }
        let mut message = format!("Command \"{name}\" is not defined.");
        let alternatives: Vec<String> = (find_alternatives(name, &keys).into_iter())
            .filter(|a| by_key(a).is_some_and(|k| !k.hidden))
            .collect();
        suggest(&mut message, &alternatives);
        return Err(message);
    }
    let command_of = |key: &str| by_key(key).expect("a known name");
    if commands.len() > 1 {
        // The aliases of commands on the list already.
        let listed = commands.clone();
        commands.retain(|key| {
            let command = command_of(key).command.as_str();
            command == *key || !listed.contains(&command)
        });
    }
    if commands.len() > 1 {
        let usable = crate::console::width().saturating_sub(10);
        let longest = commands
            .iter()
            .map(|c| c.chars().count())
            .max()
            .unwrap_or(0);
        let mut lines = vec![];
        commands.retain(|key| {
            let command = command_of(key);
            if command.hidden {
                return false;
            }
            let line = format!("{key:longest$} {}", command.description);
            lines.push(if line.chars().count() > usable {
                let kept: String = line.chars().take(usable.saturating_sub(3)).collect();
                format!("{kept}...")
            } else {
                line
            });
            true
        });
        if commands.len() > 1 {
            return Err(format!(
                "Command \"{name}\" is ambiguous.\nDid you mean one of these?\n    {}.",
                lines.join("\n    ")
            ));
        }
    }
    let command = command_of(commands[0]);
    if command.hidden {
        return Err(format!("The command \"{name}\" does not exist."));
    }
    Ok(command)
}

/// `Application::findNamespace`: `namespace` must start a namespace of the commands that aren't hidden, and only one
/// unless it is one itself.
fn find_namespace(namespace: &str, known: &[Known]) -> Result<(), String> {
    // `getNamespaces`: each command's, by its name and its aliases (`extractAllNamespaces`, the outermost first).
    let mut all: Vec<String> = vec![];
    for command in known.iter().filter(|k| !k.hidden && k.key == k.command) {
        for name in (known.iter().filter(|k| k.command == command.command)).map(|k| k.key.as_str())
        {
            let parts: Vec<&str> = name.split(':').collect();
            for end in 1..parts.len() {
                let namespace = parts[..end].join(":");
                if !all.contains(&namespace) {
                    all.push(namespace);
                }
            }
        }
    }
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let found = matching(&all, &abbreviation(namespace), false, false);
    if found.is_empty() {
        let mut message =
            format!("There are no commands defined in the \"{namespace}\" namespace.");
        suggest(&mut message, &find_alternatives(namespace, &all));
        return Err(message);
    }
    if found.len() > 1 && !found.contains(&namespace) {
        return Err(format!(
            "The namespace \"{namespace}\" is ambiguous.\nDid you mean one of these?\n    {}.",
            found.join("\n    ")
        ));
    }
    Ok(())
}

/// The suggestions Symfony adds to a lookup's error: "Did you mean this?" for one, "Did you mean one of these?" for
/// more.
fn suggest(message: &mut String, alternatives: &[String]) {
    match alternatives.len() {
        0 => return,
        1 => message.push_str("\n\nDid you mean this?\n    "),
        _ => message.push_str("\n\nDid you mean one of these?\n    "),
    }
    message.push_str(&alternatives.join("\n    "));
}

/// `Application::findAlternatives`: the names of `collection` close to `name`, part by part (within a third of the
/// part's length in edits, or containing it) or whole, in natural order.
fn find_alternatives(name: &str, collection: &[&str]) -> Vec<String> {
    const THRESHOLD: usize = 1000;
    // `$lev <= strlen($subname) / 3`.
    let close = |part: &str, item: &str| levenshtein(part, item) * 3 <= part.len();
    let mut alternatives: Vec<(&str, usize)> = vec![];
    for (i, subname) in name.split(':').enumerate() {
        for item in collection {
            let exists = alternatives.iter().position(|(a, _)| a == item);
            let Some(part) = item.split(':').nth(i) else {
                if let Some(e) = exists {
                    alternatives[e].1 += THRESHOLD;
                }
                continue;
            };
            if close(subname, part) || (!subname.is_empty() && part.contains(subname)) {
                let distance = levenshtein(subname, part);
                match exists {
                    Some(e) => alternatives[e].1 += distance,
                    None => alternatives.push((item, distance)),
                }
            } else if let Some(e) = exists {
                alternatives[e].1 += THRESHOLD;
            }
        }
    }
    for item in collection {
        if close(name, item) || item.contains(name) {
            let distance = levenshtein(name, item);
            match alternatives.iter().position(|(a, _)| a == item) {
                Some(e) => alternatives[e].1 = alternatives[e].1.saturating_sub(distance),
                None => alternatives.push((item, distance)),
            }
        }
    }
    alternatives.retain(|(_, distance)| *distance < 2 * THRESHOLD);
    alternatives.sort_by(|(a, _), (b, _)| natural(a, b));
    alternatives
        .into_iter()
        .map(|(a, _)| a.to_string())
        .collect()
}

/// PHP's `levenshtein`: the edits, byte by byte, from `a` to `b`.
fn levenshtein(a: &str, b: &str) -> usize {
    let b = b.as_bytes();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.bytes().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substituted = previous + usize::from(ca != *cb);
            previous = row[j + 1];
            row[j + 1] = substituted.min(row[j] + 1).min(previous + 1);
        }
    }
    row[b.len()]
}

/// `ksort`'s `SORT_NATURAL | SORT_FLAG_CASE`: case aside, runs of digits by their value.
fn natural(left: &str, right: &str) -> std::cmp::Ordering {
    let (left, right) = (left.to_ascii_lowercase(), right.to_ascii_lowercase());
    let (mut left, mut right) = (left.as_bytes(), right.as_bytes());
    let digits = |s: &[u8]| s.iter().take_while(|c| c.is_ascii_digit()).count();
    let value = |s: &[u8]| s.iter().fold(0u128, |v, d| v * 10 + u128::from(d - b'0'));
    loop {
        match (left.first(), right.first()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(l), Some(r)) if l.is_ascii_digit() && r.is_ascii_digit() => {
                let (l, r) = (digits(left), digits(right));
                match value(&left[..l]).cmp(&value(&right[..r])) {
                    std::cmp::Ordering::Equal => (left, right) = (&left[l..], &right[r..]),
                    other => return other,
                }
            }
            (Some(l), Some(r)) if l != r => return l.cmp(r),
            _ => (left, right) = (&left[1..], &right[1..]),
        }
    }
}

/// Runs `r.script`; `echo` prints each command first, as `run-script` does and a script's own command doesn't.
/// `run-script`, or with `alias` a script's own command (`ScriptAliasCommand`, which prints no command it runs).
fn run_script(project: &Project, r: &RunArgs, alias: bool) -> Result<Exit> {
    if r.list {
        list_scripts(project);
        return Ok(Exit::Success);
    }
    let script = match &r.script {
        Some(s) => s.clone(),
        None if !interactive() => bail!("Missing required argument \"script\""),
        None => match pick(project)? {
            Some(s) => s,
            None => bail!("Missing required argument \"script\""),
        },
    };
    // Composer loads no scripts under --no-scripts: `run-script` then finds none by the name, while a script's own
    // command still dispatches its event, to the plugins alone.
    let defined = (alias || !r.no_scripts)
        && (project.manifest.get("scripts").and_then(Value::as_object))
            .is_some_and(|s| s.contains_key(&script));
    if !defined {
        bail!("Script \"{script}\" is not defined in this package");
    }
    let timeout = match &r.timeout {
        // PHP's `ctype_digit`, then `(int)`, which stops at PHP_INT_MAX.
        Some(t) if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) => {
            Some(t.parse::<u64>().unwrap_or(i64::MAX.unsigned_abs()))
        }
        Some(_) => bail!("Timeout value must be numeric and positive if defined, or 0 for forever"),
        None => None,
    };
    crate::install::provide_php(&project.root)?;
    let mut events = Dispatcher::new(
        &project.root,
        &project.manifest,
        r.dev || !r.no_dev,
        !r.no_scripts,
        !r.no_plugins,
        composer_cache().as_deref(),
        &|k| pun_packages::env::var(k),
    );
    events.echo(!alias);
    events.verbosity(quiet(), verbose());
    if let Some(seconds) = timeout {
        events.timeout(seconds);
    }
    finish(events.dispatch_script(&script, &r.args), false)
}

/// How a run of scripts ends: a script that failed prints its line, then each reference that led to it, and exits
/// with its code, as Composer does (with `color`, in its error style); any other error is a run error.
pub(crate) fn finish(result: pun_packages::error::Result<()>, color: bool) -> Result<Exit> {
    match result {
        Ok(()) => Ok(Exit::Success),
        Err(e) => match e.script_code() {
            Some(code) => {
                unquiet();
                let mut lines = vec![e.to_string()];
                let mut cause = std::error::Error::source(&e);
                while let Some(c) = cause {
                    lines.push(c.to_string());
                    cause = c.source();
                }
                for line in lines.iter().rev() {
                    if color {
                        eprintln!("\x1b[37;41m{line}\x1b[39;49m");
                    } else {
                        eprintln!("{line}");
                    }
                }
                std::process::exit(code)
            }
            None => Err(e.into()),
        },
    }
}

/// Composer asks which script to run when none is named, in a terminal and with scripts to choose from; `None` when
/// it can't ask, or the question was cancelled.
fn pick(project: &Project) -> Result<Option<String>> {
    let rows = script_rows(project);
    let width = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
    let items: Vec<String> = (rows.iter())
        .map(|(name, description)| {
            format!("{name:width$}  {description}")
                .trim_end()
                .to_string()
        })
        .collect();
    Ok(select("Script to run", &items)?.map(|i| rows[i].0.clone()))
}

/// Asks which of `items` to take, in a terminal and with items to choose from; `None` when it can't ask, or the
/// question was cancelled.
pub(crate) fn select(prompt: &str, items: &[String]) -> Result<Option<usize>> {
    use std::io::IsTerminal;
    if items.is_empty()
        || !std::io::stdin().is_terminal()
        || !std::io::stderr().is_terminal()
        || crate::agent::enabled()
    {
        return Ok(None);
    }
    Ok(dialoguer::Select::with_theme(&crate::init::theme())
        .with_prompt(prompt)
        .items(items)
        .default(0)
        .interact_on_opt(&dialoguer::console::Term::stderr())?)
}

/// Each script with the description Composer gives it: its `scripts-descriptions` entry, else the default one; a
/// script named after an event has none.
fn script_rows(project: &Project) -> Vec<(String, String)> {
    let Some(scripts) = project.manifest.get("scripts").and_then(Value::as_object) else {
        return vec![];
    };
    let descriptions = project.manifest.get("scripts-descriptions");
    (scripts.keys())
        .map(|name| {
            let description = if SCRIPT_EVENTS.contains(&name.as_str()) {
                String::new()
            } else if let Some(command) = composer_command(name) {
                command.to_string()
            } else if let Some(d) = (descriptions.and_then(|d| d.get(name))).and_then(Value::as_str)
            {
                d.to_string()
            } else {
                format!("Runs the {name} script as defined in composer.json")
            };
            (name.clone(), description)
        })
        .collect()
}

/// Composer's `run-script --list`: `scripts:` on stderr, then each script and its description in a table on stdout.
fn list_scripts(project: &Project) {
    let rows: Vec<(String, String)> = (script_rows(project).into_iter())
        .map(|(name, description)| (format!("  {name}"), description))
        .collect();
    if rows.is_empty() {
        return;
    }
    let width = |f: fn(&(String, String)) -> &String| {
        rows.iter().map(|r| f(r).chars().count()).max().unwrap_or(0)
    };
    let (names, descriptions) = (width(|r| &r.0), width(|r| &r.1));
    eprintln!("scripts:");
    for (name, description) in &rows {
        println!(
            "{}",
            sanitize(format!("{name:names$} {description:descriptions$} "))
        );
    }
}

fn dump(d: &DumpArgs, globals: &Globals) -> Result<Exit> {
    silence();
    let project = project(globals.working_dir.as_ref(), false)?;
    // `DumpAutoloadCommand::execute`.
    let config = |k: &str| {
        (project.manifest.get("config"))
            .and_then(|c| c.get(k))
            .and_then(Value::as_bool)
            == Some(true)
    };
    let optimized = d.optimize
        || d.classmap_authoritative
        || config("optimize-autoloader")
        || config("classmap-authoritative");
    let strict_psr = d.strict_psr || config("strict-psr-autoloader");
    if strict_psr && !optimized {
        bail!(
            "--strict-psr mode only works with optimized autoloader, use --optimize or --classmap-authoritative if you want a strict return value."
        );
    }
    if d.strict_ambiguous && !optimized {
        bail!(
            "--strict-ambiguous mode only works with optimized autoloader, use --optimize or --classmap-authoritative if you want a strict return value."
        );
    }
    if d.dev && d.no_dev {
        bail!("You can not use both --no-dev and --dev as they conflict with each other.");
    }
    let options = Options {
        dry_run: d.dry_run,
        strict_ambiguous: d.strict_ambiguous,
        scan: scan(d.optimize, d.classmap_authoritative),
        apcu: apcu(d.apcu, d.apcu_prefix.as_ref()),
        no_plugins: d.no_plugins,
        ignore_platform: IgnorePlatform::new(d.ignore_platform_req.clone(), d.ignore_platform_reqs),
        cache: pun_cache(),
        ..Options::default()
    };
    let dev = if d.dev {
        Some(true)
    } else if d.no_dev {
        Some(false)
    } else {
        None
    };
    let mut events = |event: &str, dev_mode: bool| {
        let a = InstallArgs {
            no_dev: !dev_mode,
            no_scripts: d.no_scripts,
            no_plugins: d.no_plugins,
            ..InstallArgs::default()
        };
        project.dispatch_bare(&a, event)
    };
    let report = dump_autoload(
        &project.root,
        &project.manifest,
        project.lock.as_ref(),
        &options,
        dev,
        &mut events,
    )?;
    let look = Look::stderr(color());
    let ok = look.paint(Role::Ok, look.glyph("✔", "+"));
    let warn = look.paint(Role::Warning, look.glyph("⚠", "!"));
    let noun = if report.classes == 1 {
        "class"
    } else {
        "classes"
    };
    eprintln!(" {ok} autoloader: {} {noun}", report.classes);
    for w in &report.warnings {
        eprintln!(" {warn} {}", sanitize(w));
    }
    let violations = (report.warnings.iter())
        .filter(|w| w.contains(" does not comply with "))
        .count();
    if report.missing {
        eprintln!(
            " {warn} Not all dependencies are installed: run `pun install` to install the missing ones"
        );
        return Ok(Exit::Failure);
    }
    if strict_psr && violations > 0 {
        return Ok(Exit::Failure);
    }
    if d.strict_ambiguous && report.ambiguous > 0 {
        return Ok(Exit::RunError);
    }
    Ok(Exit::Success)
}
