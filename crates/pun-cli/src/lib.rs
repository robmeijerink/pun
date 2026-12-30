#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool prints its reports"
)]

mod agent;
mod analyse;
mod analyse_report;
mod baseline;
mod cache;
mod composer;
mod composer_audit;
mod composer_browse;
mod composer_bump;
mod composer_check_platform_reqs;
mod composer_clear_cache;
mod composer_config;
mod composer_depends;
mod composer_fund;
mod composer_licenses;
mod composer_policy;
mod composer_reinstall;
mod composer_search;
mod composer_show;
mod composer_status;
mod composer_suggests;
mod console;
mod create_project;
mod exec;
mod extensions;
pub mod finder;
mod fix_report;
mod github;
mod init;
mod install;
mod lint_plan;
mod list_files;
mod migrate;
mod own_php;
mod php;
mod php_diff;
mod pint_error;
mod prettier;
mod render;
mod report;
mod run;
#[cfg(feature = "pprof")]
mod sampler;
mod self_update;
mod serve;
mod update;
mod validate;
mod watch;
mod workspace;
mod x;
mod x_manage;

use anyhow::{Result, bail};
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use pun_config::Options;
use run::{LintOpts, Stage};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "pun",
    bin_name = "pun",
    version,
    about = "Pun: format, lint and analyse PHP"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
    /// Use output for coding agents
    #[arg(long, global = true)]
    agent: bool,
    /// Use output for people
    #[arg(long, global = true, conflicts_with = "agent")]
    no_agent: bool,
}

/// `pun --help`'s commands, in groups.
const GROUPS: [(&str, &[&str]); 4] = [
    ("PHP", &["serve"]),
    ("Code", &["format", "lint", "analyse", "check"]),
    (
        "Packages",
        &["install", "update", "require", "remove", "x", "composer"],
    ),
    (
        "Project",
        &[
            "init",
            "migrate",
            "config",
            "list-files",
            "extension",
            "explain",
            "self-update",
        ],
    ),
];

/// `cmd` and its subcommands with "Show help" and "Show version" for clap's "Print help" and "Print version", and a
/// shorter summary for the `help` subcommand.
fn plain_flags(mut cmd: clap::Command) -> clap::Command {
    // `mut_args` keeps each argument in place: `mut_arg` moves it last, which breaks a built command's lookup of
    // its positionals (`pun self-update 1.x` gave `1.x` to `--check`). The action, not the id, names clap's own
    // flags: `self-update`'s `[VERSION]` has the id `version` too.
    cmd = cmd.mut_args(|a| match a.get_action() {
        clap::ArgAction::Help => a
            .help("Show help")
            .long_help("Show help (see a summary with '-h')"),
        clap::ArgAction::Version => a.help("Show version"),
        _ => a,
    });
    let names: Vec<String> = cmd
        .get_subcommands()
        .map(|c| c.get_name().to_owned())
        .collect();
    for name in names {
        cmd = if name == "help" {
            cmd.mut_subcommand(name, |c| c.about("Show help for a command"))
        } else {
            cmd.mut_subcommand(name, plain_flags)
        };
    }
    cmd
}

/// `pun` with a `--help` that lists the commands in [`GROUPS`], each with its one-line summary.
fn command() -> clap::Command {
    use std::fmt::Write as _;
    let mut cmd = Cli::command();
    cmd.build();
    let cmd = plain_flags(cmd);
    let (header, literal) = (
        *cmd.get_styles().get_header(),
        *cmd.get_styles().get_literal(),
    );
    let width = GROUPS
        .iter()
        .flat_map(|(_, names)| names.iter())
        .map(|n| n.len())
        .max()
        .unwrap_or(0);
    let mut list = String::new();
    for (group, names) in GROUPS {
        let _ = writeln!(list, "{header}{group}:{header:#}");
        if group == "PHP" {
            let _ = writeln!(
                list,
                "  {literal}{:width$}{literal:#}  Run a PHP file, as in `pun artisan migrate`",
                "<file>"
            );
        }
        for name in names {
            let about = cmd
                .find_subcommand(name)
                .and_then(clap::Command::get_about)
                .map_or_else(String::new, ToString::to_string);
            let _ = writeln!(list, "  {literal}{name:width$}{literal:#}  {about}");
        }
        list.push('\n');
    }
    debug_assert_eq!(
        GROUPS.iter().map(|(_, n)| n.len()).sum::<usize>(),
        cmd.get_subcommands()
            .filter(|c| c.get_name() != "help")
            .count(),
        "every command is in a group"
    );
    cmd.help_template(format!(
        "{{about-with-newline}}\n{{usage-heading}} {{usage}}\n\n{list}{header}Options:{header:#}\n{{options}}{{after-help}}"
    ))
}

#[derive(Subcommand)]
enum Cmd {
    /// Fix code style
    ///
    /// Formats the given paths, or the whole project. Use --test to check without changing files.
    Format(Box<FormatArgs>),
    /// Find code that could be written better
    ///
    /// Use --fix to apply the fixes.
    Lint(Box<LintCmd>),
    /// Run format, lint and analyse together
    ///
    /// Use --fix to apply the format and lint fixes.
    Check(Box<StageCmd>),
    /// Find bugs (never edits files)
    ///
    /// Also runs as `pun analyze`.
    #[command(visible_alias = "analyze")]
    Analyse(Box<analyse::AnalyseArgs>),
    /// Start a web server for development
    ///
    /// Serves the project with FrankenPHP, which Pun downloads on the first run.
    Serve(serve::ServeArgs),
    /// Create pun.toml from Pint, PHP CS Fixer, Rector or PHPStan
    ///
    /// Reads pint.json, .php-cs-fixer.php, rector.php and phpstan.neon, and rewrites
    /// @php-cs-fixer-ignore comments.
    Migrate(migrate::MigrateArgs),
    /// Install dependencies from composer.lock
    ///
    /// Without a lock file, resolves one first. Also runs as `pun i`.
    #[command(visible_alias = "i")]
    Install(install::InstallCmd),
    /// Update dependencies
    ///
    /// Updates every package, or only the ones named, then installs them. Also runs as `pun u` and `pun upgrade`.
    #[command(visible_aliases = ["u", "upgrade"])]
    Update(update::UpdateArgs),
    /// Add a package
    ///
    /// Use --dev to add it as a dev dependency. Also runs as `pun r`.
    #[command(visible_alias = "r")]
    Require(update::RequireArgs),
    /// Remove a package
    ///
    /// Also runs as `pun rm` and `pun uninstall`.
    #[command(visible_aliases = ["rm", "uninstall"])]
    Remove(update::RemoveArgs),
    /// Run a package's command without installing it
    ///
    /// Also runs as `punx`.
    X(x::XArgs),
    /// Run other Composer commands
    Composer(composer::ComposerArgs),
    /// Create pun.toml
    ///
    /// Asks for the code style, lint sets and analysis preset. Use --yes to take the defaults.
    Init(init::InitArgs),
    /// Update Pun
    ///
    /// Installs the latest release, or the version named.
    SelfUpdate(self_update::SelfUpdateArgs),
    /// Show the files Pun will check
    ListFiles(list_files::ListFilesArgs),
    /// Show the resolved config
    Config {
        /// Output format (default: toml).
        #[arg(long, value_enum)]
        format: Option<ConfigFormat>,
        /// The pun.toml to read (default: the one in the current directory).
        #[arg(long)]
        config: Option<PathBuf>,
        /// Resolve this built-in format preset without a pun.toml.
        #[arg(long)]
        preset: Option<String>,
    },
    /// List built-in extensions
    Extension {
        #[command(subcommand)]
        cmd: extensions::ExtensionCmd,
    },
    /// Explain a rule
    ///
    /// Shows its summary, group, sets, fix safety, upstream names and docs link.
    Explain {
        /// A rule ID (`format/arrays/syntax`), or an upstream or old name, which is answered with its Pun ID.
        rule: String,
    },
}

/// `pun lint` / `pun check`: `pun format`'s flags plus `--fix` and the lint levels.
#[derive(Args)]
struct StageCmd {
    #[command(flatten)]
    args: FormatArgs,
    /// Apply the fixes instead of reporting them.
    #[arg(long)]
    fix: bool,
    /// Turn a rule or group off (`-A lint/style`), after pun.toml; repeatable, applied in order with -W and -D.
    #[arg(short = 'A', long = "allow", value_name = "RULE")]
    allow: Vec<String>,
    /// Turn a rule or group on as a warning.
    #[arg(short = 'W', long = "warn", value_name = "RULE")]
    warn: Vec<String>,
    /// Turn a rule or group on as an error.
    #[arg(short = 'D', long = "deny", value_name = "RULE")]
    deny: Vec<String>,
    /// Exit 1 when there are warnings.
    #[arg(long)]
    deny_warnings: bool,
    /// Exit 1 when there are more than this many warnings.
    #[arg(long, value_name = "N")]
    max_warnings: Option<usize>,
    /// Print each problem on one line.
    #[arg(long)]
    concise: bool,
    /// `-A`, `-W` and `-D` in command-line order (filled in `main` from clap's indices).
    #[arg(skip)]
    levels: Vec<(lint_plan::CliLevel, String)>,
}

/// `pun lint`: the stage flags plus `--generate-baseline`.
#[derive(Args)]
struct LintCmd {
    #[command(flatten)]
    stage: StageCmd,
    /// Write every lint problem to the baseline (`[lint] baseline`, else pun-lint-baseline.toml) and exit 0.
    #[arg(long, value_name = "FILE", num_args = 0..=1, conflicts_with = "fix")]
    #[expect(
        clippy::option_option,
        reason = "clap: the flag is absent, bare, or given a file"
    )]
    generate_baseline: Option<Option<PathBuf>>,
}

#[derive(Clone, Copy, PartialEq, clap::ValueEnum)]
enum ConfigFormat {
    Toml,
    Json,
}

/// Pint's `DefaultCommand` flags, plus Pun's own.
#[derive(Args, Default, Clone)]
#[command(about = "Fix the coding style of the given path")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct FormatArgs {
    /// The paths to run on (`-` reads stdin).
    paths: Vec<PathBuf>,
    /// The configuration that should be used.
    #[arg(long)]
    config: Option<PathBuf>,
    /// Disable loading any configuration file.
    #[arg(long)]
    no_config: bool,
    /// The preset that should be used.
    #[arg(long)]
    preset: Option<String>,
    /// Test for code style errors without fixing them.
    #[arg(long, alias = "check")]
    test: bool,
    /// Fix code style errors but exit with status 1 if there were any changes made.
    #[arg(long)]
    repair: bool,
    /// Only fix files that have changed since branching off from the given branch.
    #[arg(long, value_name = "BRANCH")]
    diff: Option<String>,
    /// Only fix files that have uncommitted changes.
    #[arg(long)]
    dirty: bool,
    /// The output format that should be used (json, agent, checkstyle, junit, gitlab, github).
    #[arg(long)]
    format: Option<String>,
    /// Output the test results to a file at this path.
    #[arg(long)]
    output_to_file: Option<PathBuf>,
    /// The format that should be used when outputting the test results to a file.
    #[arg(long)]
    output_format: Option<String>,
    /// File path context for stdin input.
    #[arg(long)]
    stdin_filename: Option<PathBuf>,
    /// The number of threads (default: one per core).
    #[arg(long)]
    max_processes: Option<NonZeroUsize>,
    /// Print more detail: every finding under a coding agent, and the error class of a run error.
    #[arg(short, long, action = clap::ArgAction::Count)]
    verbose: u8,
    /// Print nothing; the exit code is the result.
    #[arg(short, long)]
    quiet: bool,
    #[expect(
        clippy::doc_markdown,
        reason = "this doc comment is the --help text, printed as written"
    )]
    /// Color the output: auto (on for a terminal, off when piped or with NO_COLOR), always or never.
    #[arg(long, value_enum, value_name = "WHEN")]
    color: Option<render::ColorChoice>,
    #[command(flatten)]
    pun: PunArgs,
    /// `GITHUB_ACTIONS=true`, read once in `main`: human output gets GitHub annotations after it.
    #[arg(skip)]
    github_actions: bool,
}

impl FormatArgs {
    fn color(&self) -> render::ColorChoice {
        self.color.unwrap_or(render::ColorChoice::Auto)
    }

    /// How a failed run of `pun format`, `lint` or `check` shows its error.
    fn failure(&self) -> report::Failure {
        let human = self.format.is_none() && !self.quiet && !agent::enabled();
        report::Failure {
            pint: true,
            machine: !human,
            github_format: self.format.as_deref().and_then(|f| f.parse().ok())
                == Some(report::ReportFormat::Github),
            annotate: human && self.github_actions,
            color: self.color(),
        }
    }
}

/// `pun format`'s flags that Pint doesn't have.
#[derive(Args, Default, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct PunArgs {
    /// Only fix files with staged changes (Pun).
    #[arg(long)]
    staged: bool,
    /// Print the fixers the run applies, in priority order (to stderr).
    #[arg(long)]
    explain: bool,
    /// Keep running and re-format files as they change (Pun).
    #[arg(long, conflicts_with = "stdin_filename")]
    watch: bool,
    /// Check every file, without reading or writing the result cache (Pun; also `PUN_NO_CACHE=1`).
    #[arg(long)]
    no_cache: bool,
}

/// What a run tells the shell. Pint's 0 and 1, and 2 when Pun couldn't run, where Pint exits 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum Exit {
    Success = 0,
    /// Problems found, or files changed under `--test` or `--repair`.
    Failure = 1,
    RunError = 2,
    /// `pun composer validate`: the composer.json is missing or unreadable (Composer's exit 3).
    Unreadable = 3,
    /// The lock doesn't meet composer.json's requirements (Composer's `Installer::ERROR_LOCK_FILE_INVALID`).
    LockInvalid = 4,
    /// `install --audit` and the audit failed (Composer's `Installer::ERROR_AUDIT_FAILED`).
    AuditFailed = 5,
    /// `--strict-psr-autoloader` and the autoloader has PSR violations (Composer's
    /// `Installer::ERROR_PSR_AUTOLOAD_VIOLATION`).
    PsrViolation = 6,
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> ExitCode {
        ExitCode::from(exit as u8)
    }
}

/// The stack of every thread that parses, lints or analyses: they recurse as deep as the syntax tree, and a long
/// chain of concatenations or `&&` overflows the 8 MiB of a main thread and Rust's 2 MiB default.
pub(crate) const STACK: usize = 36 * 1024 * 1024;

/// Runs `pun` on the process's arguments, on a thread with a stack deep enough for the parser, and returns its exit
/// code. A panic in the run (rayon and the other worker threads hand theirs on to it) is a crash: the panic hook
/// has printed it, and Pun exits 2 like any run error, not Rust's 101.
///
/// # Panics
///
/// When the thread can't start.
pub fn main() -> ExitCode {
    let run = std::thread::Builder::new()
        .name("main".into())
        .stack_size(STACK)
        .spawn(run)
        .expect("the main thread starts");
    run.join().unwrap_or_else(|_| Exit::RunError.into())
}

#[expect(
    clippy::too_many_lines,
    reason = "long; to be split (code audit: functions over 100 lines)"
)]
fn run() -> ExitCode {
    #[cfg(feature = "pprof")]
    let sampler = sampler::start();
    let mut args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if (args.first().map(std::path::Path::new))
        .and_then(std::path::Path::file_stem)
        .is_some_and(|n| n == "punx")
    {
        args.insert(1, "x".into());
    }
    let other = report::Failure {
        pint: false,
        machine: false,
        github_format: false,
        annotate: false,
        color: render::ColorChoice::Auto,
    };
    if let Some(result) = php::dispatch(&args) {
        return result.unwrap_or_else(|e| report::fail(e, &other)).into();
    }
    if let Some(result) = composer::version(&args) {
        return result.unwrap_or_else(|e| report::fail(e, &other)).into();
    }
    if let Err(e) = composer_verb(&mut args) {
        return report::fail(e, &other).into();
    }
    let matches = match command().try_get_matches_from(&args) {
        Ok(matches) => matches,
        Err(e) => match composer::input_error(&args, &e) {
            Some(message) => return report::fail(anyhow::anyhow!(message), &other).into(),
            None => e.exit(),
        },
    };
    let mut cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    if let Some((_, sub)) = matches.subcommand() {
        match &mut cli.cmd {
            Cmd::Lint(cmd) => cmd.stage.levels = levels(sub),
            Cmd::Check(cmd) => cmd.levels = levels(sub),
            _ => {}
        }
    }
    let name = matches.subcommand_name().unwrap_or_default();
    let flag = (cli.agent || cli.no_agent).then_some(cli.agent);
    agent::init(flag, name);
    let github_actions = std::env::var_os("GITHUB_ACTIONS").is_some_and(|v| v == "true");
    let mut cmd = cli.cmd;
    let (threads, failure) = match &mut cmd {
        Cmd::Format(a) => {
            a.github_actions = github_actions;
            (a.max_processes, a.failure())
        }
        Cmd::Lint(cmd) => {
            cmd.stage.args.github_actions = github_actions;
            (cmd.stage.args.max_processes, cmd.stage.args.failure())
        }
        Cmd::Check(cmd) => {
            cmd.args.github_actions = github_actions;
            (cmd.args.max_processes, cmd.args.failure())
        }
        Cmd::Analyse(a) => {
            a.github_actions = github_actions;
            (a.max_processes(), a.failure())
        }
        _ => (None, other),
    };
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.map_or(0, NonZeroUsize::get))
        .stack_size(STACK)
        .build_global();
    let common = match &cmd {
        Cmd::Install(c) => Some(&c.install.common),
        Cmd::Update(a) => Some(a.common()),
        Cmd::Require(a) => Some(a.common()),
        Cmd::Remove(a) => Some(a.common()),
        Cmd::Composer(a) => Some(a.common()),
        _ => None,
    };
    if let Some(common) = common {
        common.apply();
        // `pun composer` silences itself, so the scripts' warnings still reach the terminal under -q.
        if !matches!(cmd, Cmd::Composer(_)) {
            composer::silence();
        }
    }
    let result = match cmd {
        Cmd::Format(a) if a.pun.watch => watch::run(*a),
        Cmd::Format(a) => run::stage(&a, Stage::Format, &LintOpts::default()),
        Cmd::Lint(cmd) => {
            lint_or_check(cmd.stage, cmd.generate_baseline, |fix| Stage::Lint { fix })
        }
        Cmd::Check(cmd) => lint_or_check(*cmd, None, |fix| Stage::Check { fix }),
        Cmd::Analyse(a) => analyse::run(&a),
        Cmd::Migrate(a) => migrate::run(&a),
        Cmd::Init(a) => init::run(a),
        Cmd::Install(a) => install::run(a),
        Cmd::Update(a) => update::run(a),
        Cmd::Require(a) => update::require(a),
        Cmd::Remove(a) => update::remove(a),
        Cmd::X(a) => x::run(&a),
        Cmd::Serve(a) => serve::run(&a),
        Cmd::Composer(a) => composer::run(a),
        Cmd::SelfUpdate(a) => self_update::run(&a),
        Cmd::ListFiles(a) => list_files::run(a),
        Cmd::Config {
            format,
            config,
            preset,
            ..
        } => show_config(format, config, preset),
        Cmd::Extension { cmd } => extensions::run(cmd),
        Cmd::Explain { rule } => pun_config::explain(&rule).map(|t| {
            print!("{t}");
            Exit::Success
        }),
    };
    #[cfg(feature = "pprof")]
    if let Some(s) = sampler {
        s.report();
    }
    result
        .unwrap_or_else(|e| {
            // Composer prints a run's error under -q too.
            composer::unquiet();
            report::fail(e, &failure)
        })
        .into()
}

/// Where the command's name is in `pun composer`'s `args`, past the options before it, and the directory a `-d` among
/// them names. Composer's `Application` takes `--no-plugins` and `--no-scripts` before the name too, and each Pun
/// command takes them after it, so they move right after the name (without one, they change nothing).
fn command_word(args: &mut Vec<std::ffi::OsString>) -> (usize, Option<PathBuf>) {
    let mut at = 2;
    let mut dir = None;
    let mut moved = vec![];
    while let Some(word) = args.get(at).and_then(|a| a.to_str()) {
        if word == "-d" || word == "--working-dir" {
            dir = args.get(at + 1).map(PathBuf::from);
            at += 2;
        } else if word == "--no-plugins" || word == "--no-scripts" {
            moved.push(args.remove(at));
        } else if word.starts_with('-') && word != "-" && word != "--" {
            let attached = word
                .strip_prefix("--working-dir=")
                .or_else(|| word.strip_prefix("-d"));
            dir = attached
                .filter(|d| !d.is_empty())
                .map(PathBuf::from)
                .or(dir);
            at += 1;
        } else {
            break;
        }
    }
    if at < args.len() {
        let rest = args.split_off(at + 1);
        args.extend(moved);
        args.extend(rest);
    }
    (at, dir)
}

/// `pun composer install` (and `update`, `require`, `remove` and their aliases) is the top-level command: the
/// command's name moves to the front, so the options given before it are the command's own.
fn composer_verb(args: &mut Vec<std::ffi::OsString>) -> Result<()> {
    const VERBS: [&str; 10] = [
        "install",
        "i",
        "update",
        "u",
        "upgrade",
        "require",
        "r",
        "remove",
        "rm",
        "uninstall",
    ];
    if args.get(1).is_none_or(|a| a != "composer") {
        return Ok(());
    }
    let (at, dir) = command_word(args);
    // Symfony's `Application::find`: a name that isn't exactly a command's is the command (or script) it starts.
    if let Some(word) = args.get(at).and_then(|a| a.to_str()).map(String::from) {
        let known = composer::known_commands(&composer::raw_manifest(dir.as_ref()));
        // The command Pun runs for `name`: one of its own, a script, or `help` and `list`; another (one Pun hasn't
        // built, or none) stays as it is, for `pun composer` to name.
        let resolve = |name: &str| -> Option<String> {
            let command = composer::find(name, &known).ok()?.command.clone();
            let runs = composer::composer_command(&command).is_none()
                || VERBS.contains(&command.as_str())
                || ["help", "list", "global"].contains(&command.as_str())
                || (<Cli as clap::CommandFactory>::command().find_subcommand("composer"))
                    .is_some_and(|c| c.find_subcommand(&command).is_some());
            runs.then_some(command)
        };
        // `help` and `list` load the plugins' commands, and with them the project: JSON it can't read, or an
        // environment it refuses, stops them first (not under --no-plugins).
        let stops = || {
            !args.iter().any(|a| a == "--no-plugins")
                && crate::install::project_without_lock(dir.as_ref()).is_err_and(|e| {
                    matches!(
                        crate::install::Unloaded::of(&e),
                        Some(crate::install::Unloaded::Json | crate::install::Unloaded::Env)
                    )
                })
        };
        // A Composer command's own name is that command: Composer adds the scripts only to look up another.
        let exact = composer::composer_command(&word).map(|_| word.clone());
        match exact.or_else(|| resolve(&word)).as_deref() {
            Some("help" | "list") if stops() => args[at] = "list".into(),
            // `global <command>`: the command, run in Composer's home.
            Some("global") if (at + 1..args.len()).any(|i| positional(&args[i])) => {
                global(args, at)?;
                return composer_verb(args);
            }
            // `help <command>`: the command's own help; without one, `pun composer`'s.
            Some("help") => {
                let target = (at + 1..args.len()).find(|&i| {
                    args[i]
                        .to_str()
                        .is_some_and(|a| !a.starts_with('-') || a == "-")
                });
                if let Some(target) = target {
                    let name = args[target].to_string_lossy().into_owned();
                    let command = resolve(&name).filter(|c| c != "help" && c != "list");
                    args.remove(target);
                    match command {
                        Some(command) => {
                            args[at] = command.into();
                            args.insert(at + 1, "--help".into());
                        }
                        None => args[at] = name.into(),
                    }
                } else {
                    args[at] = "--help".into();
                }
            }
            // `list`: the commands.
            Some("list") => args[at] = "--help".into(),
            Some(command) if command != word => args[at] = command.into(),
            _ => {}
        }
    }
    if args
        .get(at)
        .and_then(|a| a.to_str())
        .is_some_and(|w| VERBS.contains(&w))
    {
        let verb = args.remove(at);
        args[1] = verb;
    }
    Ok(())
}

/// A word that isn't an option.
fn positional(arg: &std::ffi::OsStr) -> bool {
    arg.to_str()
        .is_some_and(|a| !a.starts_with('-') || a == "-")
}

/// `GlobalCommand::prepareSubcommandInput`: the command after `global` (at `at`) runs in Composer's home, made when
/// missing, on its composer.json whatever `COMPOSER` says. Composer then runs the rest again, so a `-d` still names
/// the directory the command runs in; only the word `global` goes (Composer's regex also takes a later `g…` word,
/// such as a directory `gl` in a path, which Pun doesn't).
fn global(args: &mut Vec<std::ffi::OsString>, at: usize) -> Result<()> {
    pun_packages::env::set("COMPOSER", None);
    // `GlobalCommand` reads the config (`Factory::createConfig`) before it changes directory: that needs a home,
    // protects the home, cache and data directories, then refuses a malformed COMPOSER_AUTH.
    let Some((home, _)) = pun_packages::fetch::composer_dirs() else {
        bail!(
            "The HOME or COMPOSER_HOME environment variable must be set for composer to run correctly"
        );
    };
    let env = |k: &str| pun_packages::env::var(k);
    crate::install::protect_dirs(&env);
    crate::install::check_auth_env(&env)?;
    // `Filesystem::ensureDirectoryExists`, whose own message is empty under Composer's error handler.
    if home.exists() && !home.is_dir() {
        bail!("{} exists and is not a directory.", home.display());
    }
    if std::fs::create_dir_all(&home).is_err() {
        bail!(
            "{} does not exist and could not be created:",
            home.display()
        );
    }
    std::env::set_current_dir(&home).map_err(|_| {
        anyhow::anyhow!("Could not switch to home directory \"{}\"", home.display())
    })?;
    let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
    if !args[..end].iter().any(|a| a == "-q" || a == "--quiet") {
        eprintln!("Changed current directory to {}", home.display());
    }
    args.remove(at);
    Ok(())
}

/// `pun lint` / `pun check`: a `pun format` run over other rules; without `--fix` nothing is written.
#[expect(
    clippy::option_option,
    reason = "clap: `--generate-baseline` is absent, bare, or given a file"
)]
fn lint_or_check(
    cmd: StageCmd,
    generate_baseline: Option<Option<PathBuf>>,
    stage: fn(bool) -> Stage,
) -> Result<Exit> {
    let mut a = cmd.args;
    a.test |= !cmd.fix;
    let lint = LintOpts {
        levels: cmd.levels,
        deny_warnings: cmd.deny_warnings,
        max_warnings: cmd.max_warnings,
        concise: cmd.concise,
        generate_baseline,
    };
    run::stage(&a, stage(cmd.fix), &lint)
}

/// `-A`, `-W` and `-D` in the order they were given: later ones win.
fn levels(m: &clap::ArgMatches) -> Vec<(lint_plan::CliLevel, String)> {
    use lint_plan::CliLevel;
    let mut out: Vec<(usize, CliLevel, String)> = vec![];
    for (id, level) in [
        ("allow", CliLevel::Allow),
        ("warn", CliLevel::Warn),
        ("deny", CliLevel::Deny),
    ] {
        if let (Some(values), Some(indices)) = (m.get_many::<String>(id), m.indices_of(id)) {
            out.extend(values.zip(indices).map(|(v, i)| (i, level, v.clone())));
        }
    }
    out.sort_by_key(|l| l.0);
    out.into_iter().map(|(_, l, v)| (l, v)).collect()
}

/// `PUN_IGNORE_PHP_CONSTRAINT`: the harness runs corpora whose composer.json allows PHP below Pun's floor (8.3).
fn ignore_php_constraint() -> bool {
    std::env::var_os("PUN_IGNORE_PHP_CONSTRAINT").is_some()
}

fn root() -> Result<PathBuf> {
    Ok(std::env::current_dir()?.canonicalize()?)
}

fn show_config(
    fmt: Option<ConfigFormat>,
    config: Option<PathBuf>,
    preset: Option<String>,
) -> Result<Exit> {
    let root = root()?;
    let cfg = pun_config::load(
        &root,
        &Options {
            config,
            preset,
            ignore_php_constraint: ignore_php_constraint(),
            ..Default::default()
        },
    )?;
    let v = cfg.show();
    let sources: Vec<String> = (cfg.sources.iter())
        .map(|s| s.strip_prefix(&root).unwrap_or(s).display().to_string())
        .collect();
    let toml = if sources.is_empty() {
        toml::to_string(&v)?
    } else {
        format!(
            "# Resolved from {}.\n\n{}",
            sources.join(", "),
            toml::to_string(&v)?
        )
    };
    if fmt.is_none() && agent::enabled() {
        let detail = [
            format!("preset {}", cfg.preset),
            format!("PHP {}", cfg.php),
            agent::count(cfg.rules.len(), "format rule"),
            agent::count(cfg.lint.rules.len(), "lint rule"),
        ];
        let from = format!("from {}", sources.join(", "));
        eprint!("{}", agent::render("ok", &detail, &from, &[], false));
        print!("{toml}");
    } else if fmt == Some(ConfigFormat::Json) {
        println!("{}", serde_json::to_string_pretty(&v)?);
    } else {
        print!("{toml}");
    }
    Ok(Exit::Success)
}
