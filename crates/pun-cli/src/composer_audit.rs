//! `pun composer audit`: Composer 2.11.2's `AuditCommand`: the security advisories, abandoned packages and
//! filter-list matches (malware, custom lists) of the installed or locked packages, with Composer's options, config
//! and exit codes. The report is Pun's own.

use crate::Exit;
use crate::composer::{Globals, color};
use crate::install::{InstallArgs, Project, fetcher, project};
use crate::render::{Look, Role, plural};
use anyhow::{Result, bail};
use pun_packages::audit::{Audited, Mode, Policy, Report, audit, names, repositories, required};
use pun_packages::composer_config::Config;
use pun_packages::lock::{Lock, LockedPackage};
use pun_packages::manifest_edit::Php;
use pun_packages::resolver::search::sanitize;
use serde_json::Value;
use std::fmt::Write as _;
use std::rc::Rc;

/// Composer's audit formats (`Auditor::FORMATS`).
pub(crate) const FORMATS: [&str; 4] = ["table", "plain", "json", "summary"];

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct AuditArgs {
    /// Leave out the require-dev packages.
    #[arg(long)]
    no_dev: bool,
    /// `table`, `plain`, `json` or `summary`.
    #[arg(short = 'f', long, value_name = "FORMAT", default_value = "table")]
    format: String,
    /// Audit the packages of composer.lock instead of the installed ones.
    #[arg(long)]
    locked: bool,
    /// What abandoned packages do: `ignore`, `report` or `fail` (default: `config.audit.abandoned`, else fail).
    #[arg(long, value_name = "MODE")]
    abandoned: Option<String>,
    /// Ignore the advisories of this severity (`low`, `medium`, `high`, `critical`); repeatable.
    #[arg(long, value_name = "SEVERITY")]
    ignore_severity: Vec<String>,
    /// Report a repository or policy source that can't be reached instead of failing.
    #[arg(long)]
    ignore_unreachable: bool,
    /// Audit only the packages the root requires directly.
    #[arg(short = 'D', long)]
    direct: bool,
    /// Accepted as Composer takes it: the audit runs no plugins.
    #[arg(long)]
    no_plugins: bool,
    /// Accepted as Composer takes it: the audit runs no scripts.
    #[arg(long)]
    no_scripts: bool,
}

impl AuditArgs {
    /// The options Composer's environment variables turn on (`BaseCommand::initialize`).
    pub(crate) fn apply_env(&mut self) {
        self.no_dev |= crate::composer::env_on("COMPOSER_NO_DEV");
    }
}

/// The project's merged config (defaults, the global config.json, composer.json): its `audit` and `policy`.
pub(crate) fn audit_policy(project: &Project) -> Result<Policy> {
    let env = |k: &str| pun_packages::env::var(k);
    let mut config = Config::new(
        Some(project.root.to_string_lossy().into_owned()),
        Rc::new(env),
    );
    if let Some(global) = crate::update::global_config()? {
        config.merge(&Php::assoc(&Value::Object(global)), "global");
    }
    config.merge(
        &Php::assoc(&Value::Object(project.manifest.clone())),
        "project",
    );
    let audit = config.get("audit", false)?.to_value();
    let policy = config.get("policy", false)?.to_value();
    Ok(Policy::from_config(&audit, &policy, &env)?)
}

/// Audits `packages` as `Auditor::audit` does, prints the report in `format`, and returns whether it failed;
/// `warning_only` (after an install or update) shows the advisories as warnings.
pub(crate) fn run_audit(
    project: &Project,
    policy: &Policy,
    packages: &[&LockedPackage],
    format: &str,
    warning_only: bool,
) -> Result<bool> {
    let global = crate::update::global_config()?.map(Value::Object);
    let repos = repositories(&project.manifest, global.as_ref())?;
    let fetcher = fetcher(&project.root, &project.manifest)?;
    let audited = Audited::all(packages);
    let report = audit(&fetcher, &repos, policy, &audited)?;
    print(&report, format, warning_only);
    Ok(report.failed)
}

/// The audit `Installer::run` ends with, when `a.audit` asks for it: of the lock's packages after `--no-install`
/// (`locked` says whether with the dev ones; `label` names them as Composer does), else of the installed ones (in a
/// dry run, the ones installed before it). A repository that can't be reached is reported and the run
/// goes on; a failed audit exits 5 under `install --audit` only.
pub(crate) fn after_install(
    project: &Project,
    lock: &Lock,
    a: &InstallArgs,
    locked: Option<bool>,
    label: &str,
) -> Result<Exit> {
    if !a.audit {
        return Ok(Exit::Success);
    }
    let installed;
    let (packages, target): (Vec<&LockedPackage>, &str) = match locked {
        Some(true) => (lock.all().collect(), label),
        Some(false) => (lock.packages.iter().collect(), label),
        None => {
            let vendor =
                pun_packages::install::dirs(&project.root.to_string_lossy(), &project.manifest)
                    .vendor;
            installed = pun_packages::installed::read_installed(std::path::Path::new(&vendor))?;
            (
                present(&installed, std::path::Path::new(&vendor)),
                "installed",
            )
        }
    };
    if packages.is_empty() {
        eprintln!("No {target} packages - skipping audit.");
        return Ok(Exit::Success);
    }
    let policy = audit_policy(project)?;
    let format = a.audit_format.as_deref().unwrap_or("summary");
    match run_audit(project, &policy, &packages, format, true) {
        Ok(true) if a.error_on_audit => Ok(Exit::AuditFailed),
        Ok(_) => Ok(Exit::Success),
        Err(e) => {
            let look = Look::stderr(color());
            eprintln!(
                " {} Failed to audit {target} packages: {e:#}",
                look.paint(Role::Error, look.glyph("✖", "x"))
            );
            Ok(Exit::Success)
        }
    }
}

/// `pun composer audit`.
pub(crate) fn run(a: &AuditArgs, globals: &Globals) -> Result<Exit> {
    let project = project(globals.working_dir.as_ref(), false)?;
    // Composer opens the local repository whatever the command reads (`Factory::createComposer`).
    crate::composer::local_repository(&project, a.no_plugins)?;
    let installed;
    let packages: Vec<&LockedPackage> = if a.locked {
        let Some(lock) = &project.lock else {
            bail!(
                "Valid composer.json and composer.lock files are required to run this command with --locked"
            );
        };
        if a.no_dev {
            lock.packages.iter().collect()
        } else {
            lock.all().collect()
        }
    } else {
        let vendor =
            pun_packages::install::dirs(&project.root.to_string_lossy(), &project.manifest).vendor;
        installed = pun_packages::installed::read_installed(std::path::Path::new(&vendor))?;
        let all = present(&installed, std::path::Path::new(&vendor));
        if a.no_dev {
            required(&all, &requires(&project, false))
        } else {
            all
        }
    };
    if packages.is_empty() {
        let has = |k: &str| {
            (project.manifest.get(k).and_then(Value::as_object)).is_some_and(|m| !m.is_empty())
        };
        if has("require") || (!a.no_dev && has("require-dev")) {
            eprintln!(
                "No installed packages found. Please run \"pun install\" before running \"audit\" or pass \"--locked\" to audit the lock file."
            );
            return Ok(Exit::Failure);
        }
        eprintln!("No packages - skipping audit.");
        return Ok(Exit::Success);
    }
    let packages: Vec<&LockedPackage> = if a.direct {
        let wanted = requires(&project, !a.no_dev);
        let direct: Vec<&LockedPackage> = (packages.into_iter())
            .filter(|p| names(p).iter().any(|n| wanted.contains(n)))
            .collect();
        if direct.is_empty() {
            eprintln!("No direct dependencies - skipping audit.");
            return Ok(Exit::Success);
        }
        direct
    } else {
        packages
    };
    let abandoned = match &a.abandoned {
        Some(word) => match Mode::parse(word) {
            Some(mode) => Some(mode),
            None => bail!("--abandoned must be one of ignore, report, fail."),
        },
        None => None,
    };
    let mut policy = audit_policy(&project)?;
    if let Some(mode) = abandoned {
        policy.abandoned = mode;
    }
    policy.ignore_severities(&a.ignore_severity);
    if a.ignore_unreachable {
        policy.ignore_unreachable = true;
    }
    // `getAuditFormat`, as the audit starts.
    if !FORMATS.contains(&a.format.as_str()) {
        bail!("--format must be one of {}.", FORMATS.join(", "));
    }
    let failed = run_audit(&project, &policy, &packages, &a.format, false)?;
    Ok(if failed { Exit::Failure } else { Exit::Success })
}

/// The packages of installed.json that are on disk: Composer drops the others before a command runs
/// (`Factory::purgePackages`). A metapackage has no directory; another package is at its `install-path` (from
/// vendor/composer), else at `vendor/<name>`.
pub(crate) fn present<'a>(
    installed: &'a [LockedPackage],
    vendor: &std::path::Path,
) -> Vec<&'a LockedPackage> {
    (installed.iter())
        .filter(|p| {
            p.kind() == Some("metapackage")
                || match p.get("install-path").and_then(Value::as_str) {
                    Some(path) => vendor.join("composer").join(path).exists(),
                    None => vendor.join(p.pretty_name()).exists(),
                }
        })
        .collect()
}

/// The root's requirements, lowercase: `require`, and `require-dev` with `dev`.
fn requires(project: &Project, dev: bool) -> Vec<String> {
    let keys = |k: &str| {
        (project
            .manifest
            .get(k)
            .and_then(Value::as_object)
            .into_iter())
        .flat_map(|m| m.keys().map(|k| k.to_ascii_lowercase()))
        .collect::<Vec<_>>()
    };
    let mut out = keys("require");
    if dev {
        out.extend(keys("require-dev"));
    }
    out
}

/// Prints `report` in `format`: JSON on stdout, or Pun's report (the advisories on stdout, the unreachable
/// repositories on stderr). `summary` gives the counts alone.
#[expect(clippy::too_many_lines, reason = "one report, section by section")]
pub(crate) fn print(report: &Report, format: &str, warning_only: bool) {
    if format == "json" {
        let report = serde_json::to_value(report).expect("a report serializes");
        println!("{}", crate::composer::encode_json(&report));
        return;
    }
    let look = if format == "plain" {
        Look::stdout(crate::render::ColorChoice::Never)
    } else {
        Look::stdout(color())
    };
    let err = Look::stderr(color());
    let summary = format == "summary";
    let count = |map: &std::collections::BTreeMap<String, Vec<pun_packages::audit::Advisory>>| {
        (map.values().map(Vec::len).sum::<usize>(), map.len())
    };
    let mut out = String::new();
    let (bad, bad_packages) = count(&report.advisories);
    let (ignored, ignored_packages) = count(&report.ignored);
    if bad + ignored == 0 {
        _ = writeln!(
            out,
            " {} No security vulnerability advisories found",
            look.paint(Role::Ok, look.glyph("✔", "ok"))
        );
    }
    for (map, n, packages, ignored) in [
        (&report.ignored, ignored, ignored_packages, true),
        (&report.advisories, bad, bad_packages, false),
    ] {
        if n == 0 {
            continue;
        }
        let (role, glyph) = if ignored {
            (Role::Dim, look.glyph("·", "-"))
        } else if warning_only {
            (Role::Warning, look.glyph("⚠", "!"))
        } else {
            (Role::Error, look.glyph("✖", "x"))
        };
        let what = if ignored {
            "ignored security vulnerability advisor"
        } else {
            "security vulnerability advisor"
        };
        let advisories = if n == 1 {
            format!("1 {what}y")
        } else {
            format!("{n} {what}ies")
        };
        _ = writeln!(
            out,
            " {} {advisories} affecting {}",
            look.paint(role, glyph),
            plural(packages, "package", "packages")
        );
        if summary {
            continue;
        }
        for advisories in map.values() {
            for a in advisories {
                let id = sanitize(&a.advisory_id);
                let id = if id.starts_with("PKSA-") {
                    look.link(
                        &format!("https://packagist.org/security-advisories/{id}"),
                        &id,
                    )
                } else {
                    id
                };
                let Some(d) = &a.details else {
                    _ = writeln!(
                        out,
                        "   {}  {id}  affects {}",
                        sanitize(&a.package_name),
                        sanitize(&a.affected_versions)
                    );
                    continue;
                };
                let severity = sanitize(d.severity.as_deref().unwrap_or("unknown severity"));
                let cve = d.cve.as_ref().map(sanitize).map_or_else(
                    || "no CVE".to_string(),
                    |c| look.link(&format!("https://www.cve.org/CVERecord?id={c}"), &c),
                );
                _ = write!(
                    out,
                    "   {}  {id}  {}  {cve}\n     {}\n     affects {} · reported {}",
                    sanitize(&a.package_name),
                    look.paint(if ignored { Role::Dim } else { role }, &severity),
                    sanitize(&d.title),
                    sanitize(&a.affected_versions),
                    sanitize(&d.reported_at),
                );
                if let Some(link) = d.link.as_ref().map(sanitize) {
                    _ = write!(out, " · {}", look.link(&link, &link));
                }
                out.push('\n');
                if ignored {
                    let reason = a.ignore_reason.as_deref().unwrap_or("none given");
                    _ = writeln!(out, "     ignored: {reason}");
                }
            }
        }
    }
    if summary && bad + ignored > 0 {
        out.push_str("   run `pun composer audit` for the full list\n");
    }
    if !report.abandoned.is_empty() && !summary {
        let role = if report.abandoned_fail {
            Role::Error
        } else {
            Role::Warning
        };
        let glyph = if report.abandoned_fail {
            look.glyph("✖", "x")
        } else {
            look.glyph("⚠", "!")
        };
        _ = writeln!(
            out,
            " {} {} abandoned",
            look.paint(role, glyph),
            plural(report.abandoned.len(), "package is", "packages are")
        );
        for (name, replacement) in &report.abandoned {
            let name = sanitize(name);
            match replacement {
                Some(r) => _ = writeln!(out, "   {name}  use {} instead", sanitize(r)),
                None => _ = writeln!(out, "   {name}  no replacement suggested"),
            }
        }
    }
    if !report.filter.is_empty() {
        let failing = report.filtered_failing > 0;
        let (role, glyph) = if failing {
            (Role::Error, look.glyph("✖", "x"))
        } else {
            (Role::Warning, look.glyph("⚠", "!"))
        };
        _ = writeln!(
            out,
            " {} {} matching dependency policies",
            look.paint(role, glyph),
            plural(report.filter.len(), "package", "packages")
        );
        if !summary {
            for (name, entries) in &report.filter {
                let name = sanitize(name);
                for e in entries {
                    _ = write!(
                        out,
                        "   {name}  {}  {}",
                        sanitize(&e.list_name),
                        sanitize(&e.constraint)
                    );
                    for (label, v) in [
                        ("reason", &e.reason),
                        ("id", &e.id),
                        ("url", &e.url),
                        ("source", &e.source),
                    ] {
                        if let Some(v) = v {
                            _ = write!(out, " · {label}: {}", sanitize(v));
                        }
                    }
                    out.push('\n');
                }
            }
        }
    }
    if !report.cooldown.is_empty() {
        let (role, glyph) = if report.cooldown_fail {
            (Role::Error, look.glyph("✖", "x"))
        } else {
            (Role::Warning, look.glyph("⚠", "!"))
        };
        _ = writeln!(
            out,
            " {} {} still in the cooldown period of policy.cooldown",
            look.paint(role, glyph),
            plural(report.cooldown.len(), "package", "packages")
        );
        if !summary {
            for (name, e) in &report.cooldown {
                _ = writeln!(
                    out,
                    "   {}  {}  published {} · available in {}",
                    sanitize(name),
                    sanitize(&e.pretty_version),
                    e.release_date,
                    e.available_in
                );
                if e.source == "time" {
                    _ = writeln!(
                        out,
                        "     the date is the package's own `time`: the repository gives no published-time"
                    );
                }
            }
        }
    }
    print!("{out}");
    if !report.unreachable.is_empty() {
        eprintln!(
            " {} unreachable repositories:",
            err.paint(Role::Warning, err.glyph("⚠", "!"))
        );
        for r in &report.unreachable {
            eprintln!("   {}", sanitize(r));
        }
    }
}
