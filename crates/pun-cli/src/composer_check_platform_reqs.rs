//! `pun composer check-platform-reqs`: Composer 2.11.2's `CheckPlatformReqsCommand`. Each platform requirement of
//! the installed packages (or the locked ones) and the root, checked against the real platform of the PHP Composer
//! runs on, `config.platform` ignored. Exits 0 when all are met, 1 when one fails, 2 when one is missing.

use crate::Exit;
use crate::composer::Globals;
use crate::install::{php_binary, project_without_lock};
use anyhow::{Result, bail};
use pun_packages::constraint::Constraint;
use pun_packages::query::{Repo, View, root_package};
use pun_packages::resolver::package::{Link, Origin, Package};
use pun_packages::resolver::platform;
use pun_packages::resolver::search::sanitize;
use pun_packages::version::is_platform;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(clap::Args)]
pub(crate) struct CheckPlatformReqsArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// Leave out the requirements of the require-dev packages.
    #[arg(long)]
    no_dev: bool,
    /// Check the packages of composer.lock, not the installed ones.
    #[arg(long)]
    lock: bool,
    /// The output: `json`, else text.
    #[arg(short = 'f', long, default_value = "text")]
    format: String,
}

impl CheckPlatformReqsArgs {
    /// The options Composer's environment variables turn on (`BaseCommand::initialize`).
    pub(crate) fn apply_env(&mut self) {
        self.no_dev |= crate::composer::env_on("COMPOSER_NO_DEV");
    }
}

/// A requirement and the package that has it: `requires`, or `requires (for development)` for the root's dev.
struct Requirement<'r> {
    source: &'r str,
    dev: bool,
    link: &'r Link,
}

/// One line of the report.
struct Line<'r> {
    name: String,
    version: String,
    status: &'static str,
    failed: Option<&'r Requirement<'r>>,
    provider: Option<String>,
}

#[expect(
    clippy::too_many_lines,
    reason = "CheckPlatformReqsCommand::execute's steps, in its order"
)]
pub(crate) fn run(a: &CheckPlatformReqsArgs, globals: &Globals) -> Result<Exit> {
    let project = project_without_lock(globals.working_dir.as_ref())?;
    let env = |k: &str| pun_packages::env::var(k);
    let root = pun_packages::installed::root(&project.manifest, &project.root, &env);
    let (root_package, root_data) = root_package(&project.manifest, &root)?;
    let non_dev = if a.no_dev { "non-dev " } else { "" };
    let installed = crate::composer::local_repository(&project, a.taken.no_plugins)?;
    let (lock, lock_repo);
    let (repo, skipped): (&Repo, &[String]) = if a.lock || installed.is_empty() {
        if a.lock {
            eprintln!("Checking {non_dev}platform requirements using the lock file");
        } else {
            eprintln!(
                "No vendor dir present, checking {non_dev}platform requirements from the lock file"
            );
        }
        lock = required_lock(&project)?;
        lock_repo = Repo::locked(&lock, !a.no_dev)?;
        (&lock_repo, &[])
    } else {
        eprintln!("Checking {non_dev}platform requirements for packages in the vendor dir");
        let dev: &[String] = if a.no_dev { &installed.dev_names } else { &[] };
        (&installed, dev)
    };

    // Each requirement by its name: the root's dev ones first, then the packages' and the root's.
    let mut requires: BTreeMap<&str, Vec<Requirement>> = BTreeMap::new();
    if !a.no_dev {
        for link in &root_package.dev_requires {
            requires.entry(&link.target).or_default().push(Requirement {
                source: &root_package.name,
                dev: true,
                link,
            });
        }
    }
    let root_view = View {
        package: &root_package,
        data: &root_data,
    };
    let packages: Vec<View> = (repo.packages())
        .filter(|p| {
            !skipped
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&p.package.name))
        })
        .chain([root_view])
        .collect();
    for p in &packages {
        for link in &p.package.requires {
            requires.entry(&link.target).or_default().push(Requirement {
                source: &p.package.name,
                dev: false,
                link,
            });
        }
    }

    // The real platform: `config.platform` doesn't apply here.
    let platform = Repo::of(
        platform::detect(
            &php_binary(&project.root)?,
            None,
            crate::composer::pun_cache().as_deref(),
        )?,
        Origin::Platform,
    )?;
    // Every installed package can meet a requirement, a dev one under --no-dev too.
    let candidates: Vec<&Package> = (repo.packages().map(|p| p.package))
        .chain([&root_package])
        .chain(platform.packages().map(|p| p.package))
        .collect();

    let mut lines: Vec<Line> = vec![];
    let mut exit = 0;
    for (name, links) in &requires {
        if !is_platform(name) {
            continue;
        }
        // `InstalledRepository::findPackagesWithReplacersAndProviders`.
        let mut found = false;
        let mut failed = vec![];
        let mut met = None;
        for candidate in &candidates {
            let own = candidate.name == *name;
            let (constraint, pretty) = if own {
                (
                    Constraint::exact(&candidate.version),
                    candidate.pretty_version.as_str(),
                )
            } else {
                match (candidate.provides.iter().chain(&candidate.replaces))
                    .find(|l| l.target == *name)
                {
                    Some(l) => (l.constraint.clone(), l.pretty.as_str()),
                    None => continue,
                }
            };
            found = true;
            let (shown, provider) = if own {
                (candidate.pretty_name.clone(), None)
            } else {
                (
                    (*name).to_string(),
                    Some(format!("provided by {}", candidate.pretty_name)),
                )
            };
            let failing = links
                .iter()
                .find(|r| !r.link.constraint.matches(&constraint));
            let line = Line {
                name: shown,
                version: pretty.to_string(),
                status: if failing.is_some() {
                    "failed"
                } else {
                    "success"
                },
                failed: failing,
                provider,
            };
            if failing.is_some() {
                failed.push(line);
            } else {
                met = Some(line);
                break;
            }
        }
        if let Some(line) = met {
            lines.push(line);
        } else if found {
            lines.extend(failed);
            exit = exit.max(1);
        } else {
            lines.push(Line {
                name: (*name).to_string(),
                version: "n/a".into(),
                status: "missing",
                failed: links.first(),
                provider: None,
            });
            exit = 2;
        }
    }

    let describe = |r: &Requirement| {
        if r.dev {
            "requires (for development)"
        } else {
            "requires"
        }
    };
    let mut out = String::new();
    if a.format == "json" {
        let rows: Vec<Value> = (lines.iter())
            .map(|l| {
                json!({
                    "name": l.name,
                    "version": l.version,
                    "status": l.status,
                    "failed_requirement": l.failed.map(|r| json!({
                        "source": r.source,
                        "type": describe(r),
                        "target": r.link.target,
                        "constraint": r.link.pretty,
                    })),
                    "provider": l.provider,
                })
            })
            .collect();
        let _ = writeln!(out, "{}", crate::composer::encode_json(&Value::Array(rows)));
    } else {
        let name = lines.iter().map(|l| l.name.len()).max().unwrap_or(0);
        let version = lines.iter().map(|l| l.version.len()).max().unwrap_or(0);
        for l in &lines {
            let mut line = format!("{:name$}  {:version$}  {}", l.name, l.version, l.status);
            if let Some(r) = l.failed {
                let _ = write!(
                    line,
                    "  {} {} {} ({})",
                    r.source,
                    describe(r),
                    r.link.target,
                    r.link.pretty
                );
            }
            if let Some(p) = &l.provider {
                let _ = write!(line, "  {p}");
            }
            let _ = writeln!(out, "{}", line.trim_end());
        }
    }
    print!("{}", sanitize(&out));
    Ok(match exit {
        0 => Exit::Success,
        1 => Exit::Failure,
        _ => Exit::RunError,
    })
}

/// The lock, which the locked repository needs: read only now, as Composer's `Locker` reads it when it is asked for.
fn required_lock(project: &crate::install::Project) -> Result<pun_packages::lock::Lock> {
    match project.read_lock()? {
        Some(lock) => Ok(lock),
        None => bail!("No lockfile found. Unable to read locked packages"),
    }
}
