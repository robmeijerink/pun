//! `pun composer depends` (alias `why`) and `pun composer prohibits` (alias `why-not`): Composer 2.11.2's
//! `BaseDependencyCommand`. Which installed (or locked) packages require a package, or keep a version of it out;
//! `prohibits` fetches the version asked for from the repositories, that name only, when the project doesn't have it.

use crate::Exit;
use crate::composer::Globals;
use crate::install::{Project, fetcher, php_binary, print_warnings, project};
use anyhow::{Result, bail};
use pun_packages::constraint::{self, Constraint};
use pun_packages::query::{Relation, Repo, dependents, load_remote, root_package};
use pun_packages::resolver::package::{Origin, Package};
use pun_packages::resolver::pool::Stabilities;
use pun_packages::resolver::search::sanitize;
use pun_packages::resolver::{platform, repos};
use pun_packages::version::{compare, is_platform};
use serde_json::Value;
use std::fmt::Write as _;

#[derive(clap::Args)]
pub(crate) struct DependsArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// The package to inspect.
    package: String,
    /// Follow the dependents up to the root.
    #[arg(short = 'r', long)]
    recursive: bool,
    /// Show the dependents as a tree (implies --recursive).
    #[arg(short = 't', long)]
    tree: bool,
    /// Read composer.lock instead of the installed packages.
    #[arg(long)]
    locked: bool,
}

#[derive(clap::Args)]
pub(crate) struct ProhibitsArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// The package to inspect.
    package: String,
    /// The version or constraint you expected to be installed.
    version: String,
    /// Follow the dependents up to the root.
    #[arg(short = 'r', long)]
    recursive: bool,
    /// Show the dependents as a tree (implies --recursive).
    #[arg(short = 't', long)]
    tree: bool,
    /// Read composer.lock instead of the installed packages.
    #[arg(long)]
    locked: bool,
}

pub(crate) fn depends(a: &DependsArgs, globals: &Globals) -> Result<Exit> {
    run(
        &a.package,
        None,
        a.recursive,
        a.tree,
        a.locked,
        &a.taken,
        globals,
    )
}

pub(crate) fn prohibits(a: &ProhibitsArgs, globals: &Globals) -> Result<Exit> {
    run(
        &a.package,
        Some(&a.version),
        a.recursive,
        a.tree,
        a.locked,
        &a.taken,
        globals,
    )
}

/// `BaseDependencyCommand::doExecute`; `version` is `prohibits`' constraint, which also inverts the question.
#[expect(clippy::too_many_lines, reason = "doExecute's steps, in its order")]
fn run(
    needle: &str,
    version: Option<&str>,
    recursive: bool,
    tree: bool,
    locked: bool,
    taken: &crate::composer::Taken,
    globals: &Globals,
) -> Result<Exit> {
    let inverted = version.is_some();
    let text_constraint = version.unwrap_or("*");
    let project = project(globals.working_dir.as_ref(), false)?;
    let env = |k: &str| pun_packages::env::var(k);
    let root = pun_packages::installed::root(&project.manifest, &project.root, &env);
    let (root, _) = root_package(&project.manifest, &root)?;

    // Composer opens the local repository whatever the command reads (`Factory::createComposer`).
    let local = crate::composer::local_repository(&project, taken.no_plugins)?;
    let (repo, overrides) = if locked {
        let Some(lock) = &project.lock else {
            bail!("A valid composer.lock file is required to run this command with --locked");
        };
        (
            Repo::locked(lock, true)?,
            lock.settings.get("platform-overrides").cloned(),
        )
    } else {
        let repo = local;
        if repo.is_empty() && (!root.requires.is_empty() || !root.dev_requires.is_empty()) {
            println!(
                "No dependencies installed. Try running composer install or update, or use --locked."
            );
            return Ok(Exit::Failure);
        }
        let overrides = (project.manifest.get("config"))
            .and_then(|c| c.get("platform"))
            .cloned();
        (repo, overrides)
    };
    let platform = Repo::of(
        platform::detect(
            &php_binary(&project.root)?,
            overrides.as_ref().and_then(Value::as_object),
            crate::composer::pun_cache().as_deref(),
        )?,
        Origin::Platform,
    )?;
    let mut packages: Vec<&Package> = std::iter::once(&root)
        .chain(repo.packages().map(|v| v.package))
        .chain(platform.packages().map(|v| v.package))
        .collect();

    let needle_lower = needle.to_ascii_lowercase();
    // `findPackagesWithReplacersAndProviders`.
    let candidates: Vec<&Package> = (packages.iter().copied())
        .filter(|p| {
            p.name == needle_lower
                || (p.provides.iter().chain(&p.replaces)).any(|l| l.target == needle_lower)
        })
        .collect();
    if candidates.is_empty() {
        bail!("Could not find package \"{needle}\" in your project");
    }
    let constraint = constraint::parse(text_constraint)?;
    let matched = (packages.iter().copied())
        .find(|p| p.name == needle_lower && constraint.matches(&Constraint::exact(&p.version)));
    let extra: Option<Package>;
    match matched {
        None => {
            extra = if inverted && !is_platform(&needle_lower) {
                remote(&project, &needle_lower, &constraint)?
            } else if is_platform(&needle_lower) {
                let lower = constraint.lower_bound();
                (!lower.is_zero())
                    .then(|| {
                        let data =
                            serde_json::json!({"name": needle_lower, "version": lower.version});
                        Repo::of(
                            vec![data.as_object().cloned().unwrap_or_default()],
                            Origin::Platform,
                        )
                    })
                    .transpose()?
                    .map(|r| r.arena[r.list[0]].clone())
            } else {
                None
            };
            if extra.is_none() && !is_platform(&needle_lower) {
                eprintln!(
                    "Package \"{needle}\" could not be found with constraint \"{text_constraint}\", results below will most likely be incomplete."
                );
            }
        }
        Some(m) if is_platform(&needle_lower) => {
            extra = None;
            let from_config =
                if m.origin == Origin::Platform && overrides_has(overrides.as_ref(), &m.name) {
                    " (version provided by config.platform)"
                } else {
                    ""
                };
            eprintln!(
                "Package \"{needle} {text_constraint}\" found in version \"{}\"{from_config}.",
                m.pretty_version
            );
        }
        Some(m) if inverted => {
            println!(
                "Package \"{needle}\" {} is already installed! To find out why, run `pun composer why {needle}`",
                m.pretty_version
            );
            return Ok(Exit::Success);
        }
        Some(_) => extra = None,
    }
    if let Some(p) = &extra {
        packages.push(p);
    }

    let mut needles = vec![needle_lower.clone()];
    if inverted {
        for p in &candidates {
            needles.extend(p.replaces.iter().map(|l| l.target.clone()));
        }
    }
    let constraint = (text_constraint != "*").then_some(constraint);
    let results = dependents(
        &packages,
        &needles,
        constraint.as_ref(),
        inverted,
        tree || recursive,
        None,
    );
    let mut exit = if inverted {
        Exit::Failure
    } else {
        Exit::Success
    };
    if results.is_empty() {
        let extra = match &constraint {
            Some(_) => format!(
                " in versions {}matching {text_constraint}",
                if inverted { "not " } else { "" }
            ),
            None => String::new(),
        };
        eprintln!("There is no installed package depending on \"{needle}\"{extra}");
        exit = if inverted {
            Exit::Success
        } else {
            Exit::Failure
        };
    } else if tree {
        let top = candidates[0];
        let mut out = format!("{} {}\n", top.pretty_name, top.pretty_version);
        print_tree(&mut out, &results, "");
        print!("{}", sanitize(&out));
    } else {
        print!("{}", sanitize(table(&results)));
    }
    if inverted && !is_platform(&needle_lower) {
        let command = if root.requires.iter().any(|l| l.target == needle_lower) {
            "require"
        } else if root.dev_requires.iter().any(|l| l.target == needle_lower) {
            "require --dev"
        } else {
            "update"
        };
        eprintln!(
            "Not finding what you were looking for? Try calling `pun {command} \"{needle}:{text_constraint}\" --dry-run` to get another view on the problem."
        );
    }
    Ok(exit)
}

fn overrides_has(overrides: Option<&Value>, name: &str) -> bool {
    (overrides.and_then(Value::as_object))
        .is_some_and(|o| o.keys().any(|k| k.eq_ignore_ascii_case(name)))
}

/// The newest version of `name` matching `constraint` that the project's repositories have, at any stability, as
/// `findPackage` on Composer's default repositories finds it; only that name's metadata is fetched.
fn remote(project: &Project, name: &str, constraint: &Constraint) -> Result<Option<Package>> {
    let fetcher = fetcher(&project.root, &project.manifest)?;
    let global = crate::update::global_config()?;
    let env = |k: &str| pun_packages::env::var(k);
    let mut repos = repos::open_keeping(
        &project.root,
        &project.manifest,
        global.as_ref().and_then(|g| g.get("repositories")),
        &fetcher,
        &env,
        project.lock.as_ref(),
    )?;
    let any = Stabilities {
        minimum: 20,
        flags: std::collections::HashMap::new(),
    };
    let loaded = load_remote(&mut repos, &[(name.to_string(), constraint.clone())], &any);
    print_warnings(&fetcher);
    let (arena, found) = loaded?;
    let best = (found.into_iter())
        .filter(|i| {
            arena[*i].name == name && constraint.matches(&Constraint::exact(&arena[*i].version))
        })
        .max_by(|x, y| compare(&arena[*x].version, &arena[*y].version).cmp(&0));
    Ok(best.map(|i| arena[i].clone()))
}

/// A row's package and version: `-` for a root without a version.
fn version(p: &Package) -> &str {
    if p.pretty_version == "1.0.0+no-version-set" {
        "-"
    } else {
        &p.pretty_version
    }
}

/// `printTable`: each row once, the rows of each level above the level that led to them.
fn table(results: &[Relation]) -> String {
    let mut levels: Vec<Vec<[String; 4]>> = vec![];
    let mut seen: Vec<String> = vec![];
    let mut level: Vec<&Relation> = results.iter().collect();
    while !level.is_empty() {
        let mut rows = vec![];
        let mut next = vec![];
        for r in level {
            let key = r.key();
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            rows.push([
                r.package.pretty_name.clone(),
                version(r.package).to_string(),
                r.kind.to_string(),
                format!("{} ({})", r.target, r.pretty),
            ]);
            next.extend(r.children.iter().flatten());
        }
        levels.push(rows);
        level = next;
    }
    let rows: Vec<[String; 4]> = levels.into_iter().rev().flatten().collect();
    let width = |c: usize| rows.iter().map(|r| r[c].chars().count()).max().unwrap_or(0);
    let (w0, w1, w2) = (width(0), width(1), width(2));
    let mut out = String::new();
    for [name, v, kind, target] in &rows {
        let _ = writeln!(out, "{name:w0$}  {v:w1$}  {kind:w2$}  {target}");
    }
    out
}

/// `printTree`: each row under the one it leads to, a row where Composer stops marked as circular.
fn print_tree(out: &mut String, results: &[Relation], prefix: &str) {
    for (i, r) in results.iter().enumerate() {
        let last = i + 1 == results.len();
        let shown = match version(r.package) {
            "-" => String::new(),
            v => format!(" {v}"),
        };
        let circular = if r.children.is_none() {
            " (circular dependency aborted here)"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "{prefix}{}{}{shown} ({} {} {}){circular}",
            if last { "└──" } else { "├──" },
            r.package.pretty_name,
            r.kind,
            r.target,
            r.pretty
        );
        if let Some(children) = &r.children {
            print_tree(
                out,
                children,
                &format!("{prefix}{}", if last { "   " } else { "│  " }),
            );
        }
    }
}
