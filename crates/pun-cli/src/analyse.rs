use crate::cache::{self, Cache};
use crate::finder::{Command, Exclusions};
use crate::render::{Look, Renderer, Summary};
use crate::report::Abort;
use crate::{Exit, agent, analyse_report, baseline, console, github, render, root};
use anyhow::Result;
use clap::Args;
use pun_config::rule_of_identifier;
use pun_config::{Config, Options};
use pun_lint::problem::ignore::Ignores;
use pun_lint::problem::{Level, LineIndex, Problem, Span};
use pun_phpstan::php::normalize_path;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Args, Default, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "one per flag")]
pub(crate) struct AnalyseArgs {
    /// The files or directories to analyse (default: `[analyse] paths`, else `[files] paths`, else the project).
    paths: Vec<PathBuf>,
    /// The configuration that should be used.
    #[arg(long)]
    config: Option<PathBuf>,
    /// PHPStan's error formats: raw, json, checkstyle, junit, gitlab, github, teamcity.
    #[arg(long, alias = "error-format", value_name = "FORMAT")]
    format: Option<String>,
    /// Write every error to the baseline (`[analyse] baseline`, else pun-baseline.toml) and exit 0.
    #[arg(long, value_name = "FILE", num_args = 0..=1)]
    #[expect(
        clippy::option_option,
        reason = "clap: the flag is absent, bare, or given a file"
    )]
    generate_baseline: Option<Option<PathBuf>>,
    /// The number of threads (default: one per core).
    #[arg(long)]
    max_processes: Option<std::num::NonZeroUsize>,
    /// Analyse again, without reading or writing the result cache (also `PUN_NO_CACHE=1`).
    #[arg(long)]
    no_cache: bool,
    /// Print each finding on one line.
    #[arg(long)]
    concise: bool,
    /// `raw`: add each error's identifier, as PHPStan's `-v` does.
    #[arg(short, long, action = clap::ArgAction::Count)]
    verbose: u8,
    /// Print nothing; the exit code is the result.
    #[arg(short, long)]
    quiet: bool,
    /// Color the output: auto, always or never.
    #[arg(long, value_enum, value_name = "WHEN")]
    color: Option<render::ColorChoice>,
    /// `GITHUB_ACTIONS=true`: human output gets GitHub annotations after it.
    #[arg(skip)]
    pub(crate) github_actions: bool,
}

impl AnalyseArgs {
    pub(crate) fn max_processes(&self) -> Option<std::num::NonZeroUsize> {
        self.max_processes
    }

    pub(crate) fn failure(&self) -> crate::report::Failure {
        let human = self.format.is_none() && !self.quiet && !agent::enabled();
        crate::report::Failure {
            pint: false,
            machine: !human,
            github_format: self.format.as_deref() == Some("github"),
            annotate: human && self.github_actions,
            color: self.color.unwrap_or(render::ColorChoice::Auto),
        }
    }
}

/// One error, as PHPStan reports it, with the Pun rule its identifier belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Finding {
    /// Absolute, as PHPStan's `json` and `raw` print it.
    pub(crate) file: PathBuf,
    /// Relative to the project root (PHPStan's simple relative path, the cwd being the root).
    pub(crate) rel: String,
    /// PHPStan's line: -1 for a collected-data rule's error without a file (type-coverage's measure mode).
    pub(crate) line: i64,
    pub(crate) identifier: String,
    pub(crate) rule: String,
    pub(crate) message: String,
    pub(crate) tip: Option<String>,
    pub(crate) can_be_ignored: bool,
    /// PHPStan's `isFixable()`.
    pub(crate) fixable: bool,
    /// The file that holds the error: `file` without the ` (in context of class …)` of an error in a trait. Kept
    /// apart from the label because a file's own name may hold that text.
    pub(crate) source: PathBuf,
    /// `source` relative to the project root.
    pub(crate) source_rel: String,
}

impl Finding {
    /// PHPStan's `canBeIgnored()`, preserved from the rule that reported the error.
    pub(crate) fn ignorable(&self) -> bool {
        self.can_be_ignored
    }

    /// The tip as PHPStan's `json` prints it: its console tags (`<fg=cyan>`) are formatted away.
    pub(crate) fn plain_tip(&self) -> Option<String> {
        self.tip.as_deref().map(|tip| console::format(tip, false))
    }

    pub(crate) fn source(&self) -> &Path {
        &self.source
    }

    pub(crate) fn source_rel(&self) -> &str {
        &self.source_rel
    }

    /// PHPStan's `getLine()`: none (0 here) for an `ignoreErrors` entry nothing matched.
    pub(crate) fn line(&self) -> Option<i64> {
        (self.line != 0).then_some(self.line)
    }
}

/// What an analysis found.
pub(crate) struct Analysed {
    pub(crate) findings: Vec<Finding>,
    /// PHPStan's not-file-specific errors: `[[analyse.ignore]]` entries without a file path nothing matched.
    pub(crate) general: Vec<String>,
    /// The files analysed.
    pub(crate) files: usize,
    /// Baseline entries (counts) no error matched any more.
    pub(crate) unmatched_baseline: usize,
    /// `@pun-ignore` comments without a rule ID, as problems (`ignore-comment`).
    pub(crate) malformed: Vec<Problem>,
    /// The files analysed when paths narrowed the run, else `None` (the whole project).
    pub(crate) scope: baseline::Scope,
}

/// The syntax errors the engine did not report. It translates few of them into PHPParser's wording, and would
/// otherwise analyse the recovered tree and pass the file. These carry PHP's own message, from the grammar
/// `pun format` lints with, under PHPStan's identifier.
fn syntax_errors(files: &[PathBuf], reported: &[pun_analyse::Error]) -> Vec<pun_analyse::Error> {
    let reported: std::collections::HashSet<&str> = (reported.iter())
        .filter(|e| e.identifier == "phpstan.parse")
        .map(|e| e.file.as_str())
        .collect();
    (files.par_iter())
        .filter(|file| !reported.contains(&*file.to_string_lossy()))
        .filter_map(|file| {
            let err = pun_format::lint(&std::fs::read(file).ok()?).err()?;
            let message = String::from_utf8_lossy(&err.message);
            let message = message.strip_prefix("Parse error: ")?.trim_end_matches('.');
            let message = match message.strip_prefix("syntax error") {
                Some(rest) => format!("Syntax error{rest}"),
                None => message.to_string(),
            };
            Some(pun_analyse::Error {
                file: file.to_string_lossy().into_owned(),
                line: i64::from(err.line),
                identifier: "phpstan.parse".into(),
                message,
                tip: None,
                can_be_ignored: false,
                fixable: false,
            })
        })
        .collect()
}

/// The rule of a type-coverage measure-mode error, which has no identifier (AbstractTypeCoverageRule): its message's
/// subject names it.
fn measure_rule(identifier: &str, message: &str) -> Option<&'static str> {
    let subject = message.split(" type coverage is ").next()?;
    [
        ("Return", "analyse/type-coverage/return"),
        ("Param", "analyse/type-coverage/param"),
        ("Property", "analyse/type-coverage/property"),
        ("Class constant", "analyse/type-coverage/constant"),
    ]
    .into_iter()
    .find(|(s, _)| identifier.is_empty() && *s == subject && message.ends_with(" possible"))
    .map(|(_, rule)| rule)
}

/// The engine's rule for PHPStan's errors about ignores (`ignore.unmatched`, `ignore.count`, ...), which no rule
/// reports.
const UNMATCHED_IGNORE: &str = "unmatched-ignore";

fn run_error(message: String, hint: Option<String>) -> anyhow::Error {
    Abort::plain(message, hint).into()
}

/// The project pun-analyse works on: the analysed files, Composer's autoloaded files for symbols (classmap
/// and `files` entries, excluded or not), the target PHP version, and `[analyse]` as PHPStan's parameters (the level, `stubFiles`,
/// `ignoreErrors`, Larastan, rule options). Only the enabled rules' identifiers are reported.
fn project(
    cfg: &Config,
    analysed: Vec<PathBuf>,
    analysed_paths: &[PathBuf],
) -> Result<pun_analyse::Project> {
    use pun_phpstan::ignore::IgnoredErrors;
    use pun_phpstan::{Array, Key, Value};
    // An identifier a lint rule owns (O5) is still reported here when a rule class that reports it runs: the lint
    // rules see no types, so they miss most of what PHPStan reports, and an error must show in lint or analyse.
    let lint_on: std::collections::HashSet<String> = (cfg.lint.rules.iter().map(|r| &r.id))
        .chain(
            (cfg.lint.overrides.iter().flat_map(|o| &o.rules))
                .filter(|s| s.level.is_some())
                .map(|s| &s.id),
        )
        .map(|id| format!("lint/{}", id.strip_prefix("lint/").unwrap_or(id)))
        .collect();
    let mut params = cfg
        .analyse
        .parameters_with_lint(&cfg.root, |r| lint_on.contains(r));
    pun_phpstan::config::validate_ignore_errors(&params)
        .map_err(|e| run_error(e.to_string(), None))?;
    let mut extensions = Array::new();
    extensions.push(Value::Str("php".into()));
    params.set(Key::Str("fileExtensions".into()), Value::Array(extensions));
    params.set(
        Key::Str("phpVersion".into()),
        Value::Int(i64::from(cfg.analyse_php_version.id())),
    );
    let scan_dirs = (params.remove(&Key::from("scanDirectories")))
        .and_then(|d| d.as_array().cloned())
        .unwrap_or_default();
    let mut project = pun_analyse::Project::from_config(&cfg.root, &params);
    // PHPStan's analysedPathsFromConfig: the configured paths. Their files that are not analysed still declare
    // symbols, as PHPStan's source locator finds them, and decide with the analysed paths which unmatched entries an
    // analysis of only some paths reports.
    let from_config: Vec<String> = (cfg.analyse.paths.iter())
        .map(|p| normalize_path(&cfg.root.join(p).to_string_lossy()))
        .collect();
    let analysed_paths: Vec<String> = analysed_paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    if !from_config.is_empty() && analysed_paths != from_config {
        let analysing: std::collections::HashSet<&PathBuf> = analysed.iter().collect();
        let configured = crate::finder::files(cfg, Some(Command::Analyse), &[])?;
        (project.scanned).extend(configured.into_iter().filter(|f| !analysing.contains(f)));
    }
    // PHPStan's excludePaths drop only the files its directory walks find (fileFinderScan): those of the paths, which
    // the finder already left out, and of scanDirectories, walked here with the excludes. Composer's autoloaded
    // classes and `files`, the bootstrap files and scanFiles still declare their symbols, as PHPStan loads them
    // through Composer's autoloader or by name, so an excluded `vendor/*` hides nothing.
    let excluded = Exclusions::new(cfg, Command::Analyse)?;
    for dir in scan_dirs.values().filter_map(Value::as_str) {
        let found = pun_analyse::php_files(Path::new(dir), &["php".into()]);
        (project.scanned).extend(found.into_iter().filter(|f| !excluded.is_excluded(f)));
    }
    // tomasvotruba/type-coverage's rules report nothing when the analysed paths are not the configured ones
    // (ScopeConfigurationResolver::areFullPathsAnalysed): the counts would cover only part of the project.
    let full_paths = analysed_paths == from_config
        || (from_config.is_empty() && analysed_paths == [cfg.root.to_string_lossy()]);
    if !full_paths {
        project.type_coverage = None;
    }
    project.analysed = analysed;
    project.only_files = analysed_paths.iter().all(|p| Path::new(p).is_file());
    project.relative_path = pun_analyse::RelativePath::of(&analysed_paths);
    let ignores = (params.get_str("ignoreErrors").and_then(Value::as_array)).cloned();
    let ignores = ignores.unwrap_or_default();
    let pun_toml = cfg.pun_toml();
    let analyse_excluded: pun_phpstan::ignore::Excluded =
        std::sync::Arc::new(move |f: &str| excluded.is_excluded(Path::new(f)));
    let mut ignore_errors = IgnoredErrors::new(&ignores, cfg.analyse.report_unmatched)
        .with_rules(rule_of_identifier)
        .with_analysed_paths(&analysed_paths, &from_config, Some(analyse_excluded));
    if let Some(file) = pun_toml {
        ignore_errors = ignore_errors.with_config_entries(
            &file.to_string_lossy(),
            &ignores,
            &cfg.root.to_string_lossy(),
        );
    }
    project.ignore_errors = ignore_errors;
    let on: std::collections::HashSet<String> =
        cfg.analyse.rules.iter().map(|r| r.id.clone()).collect();
    let method_rules = pun_analyse::MethodRules {
        call_methods: on.contains("analyse/undefined/method"),
        overriding_method: on.contains("analyse/classes/incompatible-override"),
        consistent_constructor: on.contains("analyse/classes/inconsistent-constructor"),
        renamed_named_arguments: on.contains("analyse/types/renamed-parameter-in-subtype"),
    };
    project.method_rules = method_rules;
    let routed = pun_config::identifiers_of_rules(|r| on.contains(r) || lint_on.contains(r));
    project.reported = Some(std::sync::Arc::new(move |id| {
        if method_rules.consistent_constructor
            && matches!(
                id,
                "method.childParameterType"
                    | "method.visibility"
                    | "parameter.byRef"
                    | "parameter.missing"
                    | "parameter.notByRef"
                    | "parameter.notOptional"
                    | "parameter.notVariadic"
                    | "parameter.variadic"
            )
        {
            return true;
        }
        rule_of_identifier(id).map_or_else(
            || id == "phpstan.parse" || id.starts_with("ignore."),
            |r| on.contains(r) || (r.starts_with("lint/") && routed.contains(id)),
        )
    }));
    Ok(project)
}

/// The engine's errors and PHPStan's not-file-specific ones: the last run's when nothing it read has changed since,
/// else a new analysis. `@pun-ignore` comments and the baseline apply afterwards, so the cache doesn't know them.
fn engine(
    cfg: &Config,
    project: &pun_analyse::Project,
    paths: &[PathBuf],
    no_cache: bool,
) -> Result<(Vec<pun_analyse::Error>, Vec<String>)> {
    let cache = if no_cache {
        None
    } else {
        open_cache(cfg, paths)
    };
    let before = cache.as_ref().map(|_| fingerprint(cfg, project));
    if let (Some(cache), Some(before)) = (&cache, &before)
        && let Some(found) = cache.hit("", before)
        && let Some(found) = decode(&found)
    {
        return Ok(found);
    }
    let analysis =
        pun_analyse::analyse_project(project).map_err(|e| run_error(e.to_string(), None))?;
    let mut errors = analysis.errors;
    errors.extend(syntax_errors(&project.analysed, &errors));
    // A file saved during the analysis may have been read before or after the save.
    if let (Some(cache), Some(before)) = (cache, before)
        && fingerprint(cfg, project) == before
    {
        cache.keep("", &before, false, encode(&errors, &analysis.general));
        cache.save(&std::collections::HashSet::from([""]));
    }
    Ok((errors, analysis.general))
}

/// The analysis cache, in its own file beside the other commands' cache. The key covers everything besides the files:
/// the binary, the config and the paths. None when a cache is off or can't be sound: a setting names a path outside
/// the project, which the fingerprint does not walk.
fn open_cache(cfg: &Config, paths: &[PathBuf]) -> Option<Cache> {
    if cache::disabled() || names_outside_path(cfg) {
        return None;
    }
    let file = Cache::default_file(&cfg.root)?.with_extension("analyse.bin");
    let exe = std::env::current_exe().ok()?;
    let mut key = cache::Key::default();
    key.add("pun", env!("CARGO_PKG_VERSION"))
        .add("exe", cache::stat(&exe))
        .add("config", format!("{cfg:?}"))
        .add("paths", format!("{paths:?}"));
    Some(Cache::open(file, &cfg.root, key.digest(), None))
}

/// Whether an analyse setting (a migrations or view folder, a stub file) names an existing path outside the project.
fn names_outside_path(cfg: &Config) -> bool {
    use pun_phpstan::Value;
    fn outside(value: &Value, root: &Path) -> bool {
        match value {
            Value::Str(s) => {
                let path = PathBuf::from(normalize_path(s));
                path.is_absolute() && !path.starts_with(root) && path.exists()
            }
            Value::Array(a) => a.values().any(|v| outside(v, root)),
            _ => false,
        }
    }
    let params = cfg.analyse.parameters_with_lint(&cfg.root, |_| false);
    params.values().any(|v| outside(v, &cfg.root))
}

/// The size and modification time of every file an analysis can read: the project's own (rules read views,
/// migrations, translations, .env and more, and look whether an included file exists), the ones that declare symbols,
/// wherever they are, and Composer's record of the installed packages.
fn fingerprint(cfg: &Config, project: &pun_analyse::Project) -> cache::Digest {
    let cache = pun_config::cache_dir().map(|d| cfg.root.join(d));
    let mut files = own_files(&cfg.root, cache.as_deref());
    files.extend(crate::run::linked_packages(&cfg.root));
    files.extend((project.analysed.iter()).chain(&project.scanned).cloned());
    files.extend(project.autoloaded.iter().map(|a| a.path.clone()));
    files.extend(project.stubs.iter().cloned());
    files.extend(crate::run::COMPOSER_FILES.map(|f| cfg.root.join(f)));
    files.par_sort_unstable();
    files.dedup();
    let stats: Vec<_> = files.par_iter().map(|f| cache::stat(f)).collect();
    let mut key = cache::Key::default();
    for (file, stat) in files.iter().zip(stats) {
        key.add(&file.to_string_lossy(), stat);
    }
    key.digest()
}

/// The files below `dir` but for Pun's cache, the installed packages, git's files, and those that running the app or
/// its tests writes.
fn own_files(dir: &Path, cache: Option<&Path>) -> Vec<PathBuf> {
    const SKIPPED: [&str; 10] = [
        "vendor",
        "node_modules",
        ".git",
        ".idea",
        ".phpunit.cache",
        ".phpunit.result.cache",
        "storage/app",
        "storage/framework",
        "storage/logs",
        "storage/debugbar",
    ];
    let entries: Vec<_> = (std::fs::read_dir(dir).into_iter().flatten())
        .flatten()
        .collect();
    (entries.into_par_iter())
        .flat_map_iter(|e| {
            let path = e.path();
            if cache == Some(&path) || SKIPPED.iter().any(|s| path.ends_with(s)) {
                vec![]
            } else if e.file_type().is_ok_and(|t| t.is_dir()) {
                own_files(&path, cache)
            } else {
                vec![path]
            }
        })
        .collect()
}

type Row = (String, i64, String, String, Option<String>, bool, bool);

fn encode(errors: &[pun_analyse::Error], general: &[String]) -> Vec<u8> {
    let rows: Vec<_> = (errors.iter())
        .map(|e| {
            let (file, id, message) = (&e.file, &e.identifier, &e.message);
            (
                file,
                e.line,
                id,
                message,
                &e.tip,
                e.can_be_ignored,
                e.fixable,
            )
        })
        .collect();
    serde_json::to_vec(&(rows, general)).expect("strings, numbers and bools are JSON")
}

fn decode(found: &[u8]) -> Option<(Vec<pun_analyse::Error>, Vec<String>)> {
    let (rows, general): (Vec<Row>, _) = serde_json::from_slice(found).ok()?;
    let errors = rows.into_iter().map(
        |(file, line, identifier, message, tip, can_be_ignored, fixable)| pun_analyse::Error {
            file,
            line,
            identifier,
            message,
            tip,
            can_be_ignored,
            fixable,
        },
    );
    Some((errors.collect(), general))
}

/// Analyse `paths` (or the configured paths) under `cfg`: enabled rules only, `@pun-ignore` comments and the
/// baseline applied (unless `baseline` is false, for `--generate-baseline`).
pub(crate) fn analyse(
    cfg: &Config,
    paths: &[PathBuf],
    use_baseline: bool,
    no_cache: bool,
) -> Result<Analysed> {
    // mimalloc returns freed pages to the OS after 100 ms instead of 1 s: the parse trees and scratch of one phase
    // are gone before the next one peaks, which takes 5-7% off the peak RSS of laravel-pint and larastan. A purge
    // already scheduled keeps its 1 s deadline, so the collection runs those now.
    #[expect(
        unsafe_code,
        reason = "mimalloc has no safe setter for its purge delay, and without it the peak RSS rises 4-8%"
    )]
    // SAFETY: mi_option_set only stores the value, and mi_collect is safe to call at any time. 15 is
    // mi_option_purge_delay in mimalloc 3's mi_option_e, which libmimalloc-sys has no constant for.
    unsafe {
        libmimalloc_sys::mi_option_set(15, 100);
        libmimalloc_sys::mi_collect(true);
    }
    let configured_by_cli = paths.is_empty();
    let files = crate::finder::files(cfg, Some(Command::Analyse), paths)?;
    let count = files.len();
    let configured: Vec<PathBuf> = if paths.is_empty() {
        cfg.analyse.paths.iter().map(PathBuf::from).collect()
    } else {
        paths.to_vec()
    };
    let mut paths: Vec<PathBuf> = (configured.iter())
        .map(|p| PathBuf::from(normalize_path(&cfg.root.join(p).to_string_lossy())))
        .collect();
    if paths.is_empty() {
        paths.push(cfg.root.clone());
    }
    let project = project(cfg, files, &paths)?;
    let (mut errors, mut general) = engine(cfg, &project, &paths, no_cache)?;
    let severe = errors.iter().any(|e| e.identifier == "phpstan.parse");
    if severe {
        let mut seen = std::collections::HashSet::new();
        errors.retain(|e| e.identifier == "phpstan.parse" && seen.insert(e.message.clone()));
        general.clear();
    }
    let analysed_files: std::collections::HashSet<String> = (project.analysed.iter())
        .map(|p| normalize_path(&p.to_string_lossy()))
        .collect();
    // Paths given: the run speaks only for the files it analysed (a baseline's other entries aren't stale).
    let scope: baseline::Scope = (!configured_by_cli).then(|| {
        (analysed_files.iter())
            .map(|f| relative(&cfg.root, Path::new(f)).replace('\\', "/"))
            .collect()
    });
    let mut findings: Vec<Finding> = (errors.into_iter())
        .map(|e| {
            let rule = rule_of_identifier(&e.identifier)
                .or_else(|| measure_rule(&e.identifier, &e.message))
                .unwrap_or(if e.identifier == "phpstan.parse" {
                    "parser-error"
                } else {
                    UNMATCHED_IGNORE
                });
            // An analysed file's name may itself hold ` (in context of `: only another label gets split.
            let whole = normalize_path(&e.file);
            let (source, file) = match e.file.rsplit_once(" (in context of ") {
                Some((path, class)) if !analysed_files.contains(&whole) => {
                    let path = normalize_path(path);
                    let file = format!("{path} (in context of {class}");
                    (PathBuf::from(path), file)
                }
                _ => (PathBuf::from(&whole), whole),
            };
            let file = PathBuf::from(file);
            Finding {
                rel: relative(&cfg.root, &file).replace('\\', "/"),
                source_rel: relative(&cfg.root, &source).replace('\\', "/"),
                source,
                file,
                line: e.line,
                identifier: e.identifier,
                rule: rule.to_string(),
                message: e.message,
                tip: e.tip,
                can_be_ignored: e.can_be_ignored,
                fixable: e.fixable,
            }
        })
        .collect();
    let malformed = if severe {
        Vec::new()
    } else {
        apply_ignores(&mut findings, &cfg.root)
    };
    let mut unmatched_baseline = 0;
    if !severe
        && use_baseline
        && let Some(path) = &cfg.analyse.baseline
    {
        let b = baseline::Baseline::read(&cfg.root.join(path), baseline::Kind::Analyse)?;
        unmatched_baseline = b.filter(&mut findings, scope.as_ref());
    }
    Ok(Analysed {
        findings,
        general,
        files: count,
        unmatched_baseline,
        malformed,
        scope,
    })
}

/// The rules of the errors that the `@phpstan-ignore-line` and `@phpstan-ignore-next-line` comments of `files` hide,
/// by (normalized path, line), for `pun migrate` to name in `@pun-ignore`. PHPStan's `reportIgnoresWithoutComments`
/// stops those comments ignoring: each line they cover gets `ignore.allLineErrors` beside the errors it had hidden.
pub(crate) fn hidden_by_line_ignores(
    cfg: &Config,
    files: Vec<PathBuf>,
) -> Result<std::collections::HashMap<(String, i64), Vec<&'static str>>> {
    let paths = files.clone();
    let mut project = project(cfg, files, &paths)?;
    project.options.set(
        pun_analyse::ProjectOptions::REPORT_IGNORES_WITHOUT_COMMENTS,
        true,
    );
    let errors = pun_analyse::analyse_project(&project)
        .map_err(|e| run_error(e.to_string(), None))?
        .errors;
    let at = |e: &pun_analyse::Error| (normalize_path(&e.file), e.line);
    let mut out: std::collections::HashMap<_, Vec<&str>> = (errors.iter())
        .filter(|e| e.identifier == "ignore.allLineErrors")
        .map(|e| (at(e), Vec::new()))
        .collect();
    for e in &errors {
        if let (Some(rules), Some(rule)) = (out.get_mut(&at(e)), rule_of_identifier(&e.identifier))
            && !rules.contains(&rule)
        {
            rules.push(rule);
        }
    }
    Ok(out)
}

fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .into_owned()
}

/// Drop the findings `@pun-ignore` comments cover; the malformed comments come back as problems.
fn apply_ignores(findings: &mut Vec<Finding>, root: &Path) -> Vec<Problem> {
    let mut by_file: BTreeMap<PathBuf, Vec<Finding>> = BTreeMap::new();
    for f in findings.drain(..) {
        by_file.entry(f.source().to_path_buf()).or_default().push(f);
    }
    let mut malformed = vec![];
    for (file, mut list) in by_file {
        let source = std::fs::read(&file).unwrap_or_default();
        let source = String::from_utf8_lossy(&source);
        let mut ignores = Ignores::parse(&source);
        if !ignores.is_empty() {
            list.retain(|f| {
                !f.ignorable() || !ignores.ignores(&f.rule, usize::try_from(f.line).unwrap_or(0))
            });
            let rel = relative(root, &file);
            malformed.extend(ignores.malformed.iter().map(|m| ignore_problem(&rel, m)));
        }
        findings.extend(list);
    }
    findings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    malformed
}

/// A malformed `@pun-ignore` comment, as an error.
/// The engine's rule for an `@pun-ignore` comment without a rule ID (rules.md §4).
const INVALID_IGNORE: &str = "invalid-ignore-comment";

pub(crate) fn ignore_problem(rel: &str, m: &pun_lint::problem::ignore::Malformed) -> Problem {
    Problem {
        rule: INVALID_IGNORE.into(),
        path: rel.into(),
        span: m.span,
        message: m.message.clone(),
        help: Some("name the rule IDs it ignores: `@pun-ignore lint/group/rule`".into()),
        level: Level::Error,
        fix: None,
    }
}

/// A finding as a problem: at the first non-blank column of its line (PHPStan reports lines only), the tip as help.
pub(crate) fn problem(f: &Finding, source: &str, index: &LineIndex) -> Problem {
    let at = (index.line_range(usize::try_from(f.line.max(1)).unwrap_or(1))).map_or(0, |r| {
        r.start + source[r.clone()].len() - source[r].trim_start().len()
    });
    Problem {
        rule: f.rule.clone(),
        path: f.source_rel().into(),
        span: Span::new(at, at),
        message: f.message.clone(),
        help: f.plain_tip(),
        level: Level::Error,
        fix: None,
    }
}

pub(crate) fn run(a: &AnalyseArgs) -> Result<Exit> {
    let started = Instant::now();
    let root = root()?;
    let opts = Options {
        config: a.config.clone(),
        ignore_php_constraint: crate::ignore_php_constraint(),
        ..Default::default()
    };
    let cfg = crate::run::load(&root, &opts)?;
    if cfg.analyse.rules.is_empty() {
        let hint = "set [analyse] preset, or turn rules on under [analyse.rules]";
        return Err(run_error("No rules detected".into(), Some(hint.into())));
    }
    if let Some(path) = &a.generate_baseline {
        return generate_baseline(a, &cfg, path.as_deref(), started);
    }
    let analysed = analyse(&cfg, &a.paths, true, a.no_cache)?;
    present(a, &cfg, &analysed, started)
}

fn present(a: &AnalyseArgs, cfg: &Config, analysed: &Analysed, started: Instant) -> Result<Exit> {
    let root = &cfg.root;
    let errors = analysed.findings.len() + analysed.malformed.len() + analysed.general.len();
    match a.format.as_deref() {
        // `-q` prints nothing, as PHPStan's `--quiet` (with any error format, under a coding agent too).
        _ if a.quiet => {}
        Some(format) => {
            let cx = analyse_report::Context {
                verbose: a.verbose > 0 || agent::enabled(),
                general: &analysed.general,
                config: cfg.pun_toml().map(|s| relative(root, s)),
            };
            let findings = with_malformed(analysed, root);
            print!(
                "{}",
                analyse_report::render(format, &findings, &cx)
                    .map_err(|e| unsupported_format(&e))?
            );
        }
        None if agent::enabled() => print!("{}", agent_report(analysed, a.verbose > 0)),
        None => {
            let look = Look::stdout(a.color.unwrap_or(render::ColorChoice::Auto));
            print!(
                "{}",
                human(analysed, root, look, a.concise, started.elapsed())
            );
            if a.github_actions {
                print!("{}", annotations(analysed));
            }
        }
    }
    Ok(if errors > 0 {
        Exit::Failure
    } else {
        Exit::Success
    })
}

/// The findings, and the malformed `@pun-ignore` comments as errors that can't be ignored: they fail the run, so
/// every format reports them (PHPStan has no such comment, so its formats are unchanged without one).
fn with_malformed(analysed: &Analysed, root: &Path) -> Vec<Finding> {
    if analysed.malformed.is_empty() {
        return analysed.findings.clone();
    }
    let sources = sources(analysed);
    let mut findings = analysed.findings.clone();
    for m in &analysed.malformed {
        let source = root_join(analysed, &m.path);
        let source = if source.is_absolute() {
            source
        } else {
            root.join(source)
        };
        let line = sources
            .get(&root_join(analysed, &m.path))
            .map_or(0, |(_, index)| index.line_col(m.span.start).line);
        let rel = m.path.to_string_lossy().replace('\\', "/");
        findings.push(Finding {
            file: source.clone(),
            rel: rel.clone(),
            line: i64::try_from(line).unwrap_or(0),
            identifier: INVALID_IGNORE.into(),
            rule: INVALID_IGNORE.into(),
            message: m.message.clone(),
            tip: m.help.clone(),
            can_be_ignored: false,
            fixable: false,
            source,
            source_rel: rel,
        });
    }
    findings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    findings
}

fn unsupported_format(e: &anyhow::Error) -> anyhow::Error {
    run_error(e.to_string(), None)
}

/// `--generate-baseline [file]`: every error into the baseline; nothing is reported, the exit code is 0.
fn generate_baseline(
    a: &AnalyseArgs,
    cfg: &Config,
    path: Option<&Path>,
    started: Instant,
) -> Result<Exit> {
    let path = match path {
        Some(path) => path.to_path_buf(),
        None => PathBuf::from(
            (cfg.analyse.baseline.as_deref()).unwrap_or(baseline::Kind::Analyse.default_file()),
        ),
    };
    let mut analysed = analyse(cfg, &a.paths, false, a.no_cache)?;
    if analysed
        .findings
        .iter()
        .any(|e| e.identifier == "phpstan.parse")
    {
        return present(a, cfg, &analysed, started);
    }
    analysed.findings.retain(Finding::ignorable);
    let b = baseline::Baseline::of(
        (analysed.findings.iter()).map(|f| (f.rel.as_str(), f.rule.as_str(), f.message.as_str())),
    );
    let file = cfg.root.join(&path);
    let old = baseline::previous(&file, baseline::Kind::Analyse, analysed.scope.as_ref())?;
    b.keeping(old, analysed.scope.as_ref())
        .write(&file, baseline::Kind::Analyse)?;
    let n = analysed.findings.len();
    let errors = agent::count(n, "error");
    let shown = path.display();
    if a.quiet {
        return Ok(Exit::Success);
    }
    if agent::enabled() {
        let detail = [format!("baseline {shown} written with {errors}")];
        print!("{}", agent::render("ok", &detail, "", &[], false));
        return Ok(Exit::Success);
    }
    let look = Look::stdout(a.color.unwrap_or(render::ColorChoice::Auto));
    let r = Renderer::new(look, &cfg.root);
    let mut message = format!("Baseline generated with {errors} in {shown}");
    if cfg.analyse.baseline.as_deref() != Some(path.to_string_lossy().as_ref()) {
        let _ = write!(
            message,
            "; add `baseline = \"{shown}\"` under [analyse] in pun.toml to use it"
        );
    }
    print!(
        "{}",
        r.done(&format!(
            "{message} ({:.2}s)",
            started.elapsed().as_secs_f64()
        ))
    );
    Ok(Exit::Success)
}

/// Problem blocks, sorted by file and line, then the summary; a note when baseline entries no longer match.
pub(crate) fn human(
    analysed: &Analysed,
    root: &Path,
    look: Look,
    concise: bool,
    elapsed: Duration,
) -> String {
    let mut r = Renderer::new(look, root);
    r.concise = concise;
    let mut out = problem_blocks(&r, analysed);
    let glyph = r.look.paint(render::Role::Error, r.look.glyph("✖", "x"));
    for g in &analysed.general {
        let _ = writeln!(out, "{glyph} {g}");
    }
    if !out.is_empty() {
        out.push('\n');
    }
    if analysed.unmatched_baseline > 0 {
        out.push_str(&baseline_note(&r, 0, analysed.unmatched_baseline));
    }
    out.push_str(&r.summary(&Summary {
        errors: analysed.findings.len() + analysed.malformed.len() + analysed.general.len(),
        warnings: 0,
        fixable: 0,
        fix_command: "",
        need_formatting: 0,
        files: analysed.files,
        elapsed,
    }));
    out
}

/// The problem blocks of an analysis (also `pun check`'s analyse part).
pub(crate) fn problem_blocks(r: &Renderer, analysed: &Analysed) -> String {
    let sources = sources(analysed);
    let mut problems: Vec<(Problem, &str, &LineIndex)> = vec![];
    for f in &analysed.findings {
        let (source, index) = &sources[f.source()];
        problems.push((problem(f, source, index), source, index));
    }
    for m in &analysed.malformed {
        let (source, index) = &sources[&root_join(analysed, &m.path)];
        problems.push((m.clone(), source, index));
    }
    problems.sort_by(|a, b| (&a.0.path, a.0.span.start).cmp(&(&b.0.path, b.0.span.start)));
    r.problems(problems.iter().map(|(p, s, i)| (p, *s, *i)))
}

/// The absolute path of a malformed comment's file: the findings carry absolute paths, malformed ones relative.
fn root_join(analysed: &Analysed, rel: &Path) -> PathBuf {
    (analysed.findings.iter())
        .find(|f| Path::new(f.source_rel()) == rel)
        .map_or_else(|| rel.to_path_buf(), |f| f.source().to_path_buf())
}

/// Each file with a finding or a malformed comment, read once: its source and line index.
fn sources(analysed: &Analysed) -> BTreeMap<PathBuf, (String, LineIndex)> {
    let mut out = BTreeMap::new();
    let files = (analysed.findings.iter().map(|f| f.source().to_path_buf())).chain(
        analysed
            .malformed
            .iter()
            .map(|m| root_join(analysed, &m.path)),
    );
    for file in files {
        out.entry(file.clone()).or_insert_with(|| {
            let source =
                String::from_utf8_lossy(&std::fs::read(&file).unwrap_or_default()).into_owned();
            let index = LineIndex::new(&source);
            (source, index)
        });
    }
    out
}

/// The note for baseline entries no problem matched any more: `lint` of the lint baseline, `analyse` of the analyse
/// one, with the command(s) that regenerate them.
pub(crate) fn baseline_note(r: &Renderer, lint: usize, analyse: usize) -> String {
    let unmatched = lint + analyse;
    let run = match (lint, analyse) {
        (0, _) => "`pun analyse --generate-baseline`",
        (_, 0) => "`pun lint --generate-baseline`",
        _ => "`pun lint --generate-baseline` and `pun analyse --generate-baseline`",
    };
    let (entries, verb, them) = match unmatched {
        1 => ("entry", "matches", "it"),
        _ => ("entries", "match", "them"),
    };
    let glyph = r.look.paint(render::Role::Warning, r.look.glyph("⚠", "!"));
    format!("{glyph} {unmatched} baseline {entries} no longer {verb}: run {run} to drop {them}\n")
}

/// GitHub annotations after the human output (`GITHUB_ACTIONS=true`): one per finding, at its line.
pub(crate) fn annotations(analysed: &Analysed) -> String {
    let sources = sources(analysed);
    let mut out = String::new();
    for f in &analysed.findings {
        let (source, index) = &sources[f.source()];
        out.push_str(&github::problem(&problem(f, source, index), index));
    }
    for m in &analysed.malformed {
        let (_, index) = &sources[&root_join(analysed, &m.path)];
        out.push_str(&github::problem(m, index));
    }
    out
}

/// Agent mode: the summary line, then `path:line rule message` per finding, all of them with `-v`.
fn agent_report(analysed: &Analysed, all: bool) -> String {
    let items = agent_items(analysed);
    let errors = items.len();
    let (result, detail) = match errors {
        0 => ("pass", vec![]),
        n => {
            let files: std::collections::BTreeSet<&str> =
                analysed.findings.iter().map(|f| f.rel.as_str()).collect();
            let what = format!(
                "{} in {}",
                agent::count(n, "error"),
                agent::count(files.len(), "file")
            );
            ("fail", vec![what])
        }
    };
    let mut detail = detail;
    if analysed.unmatched_baseline > 0 {
        detail.push(format!(
            "{} no longer matched",
            agent::count(analysed.unmatched_baseline, "baseline entry")
                .replace("entrys", "entries")
        ));
    }
    let checked = format!("{} checked", analysed.files);
    agent::render(result, &detail, &checked, &items, all)
}

/// One agent line per finding: `path:line rule message`.
pub(crate) fn agent_items(analysed: &Analysed) -> Vec<String> {
    let mut items: Vec<String> = (analysed.findings.iter())
        .map(|f| format!("{}:{} {} {}", f.rel, f.line, f.rule, f.message))
        .collect();
    items.extend(
        (analysed.malformed.iter())
            .map(|m| format!("{} {} {}", m.path.display(), m.rule, m.message)),
    );
    items.extend(
        analysed
            .general
            .iter()
            .map(|g| format!("{UNMATCHED_IGNORE} {g}")),
    );
    items
}
