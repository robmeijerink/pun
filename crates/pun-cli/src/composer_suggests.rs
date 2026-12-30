//! `pun composer suggests`: Composer 2.11.2's `SuggestsCommand` and `SuggestedPackagesReporter`. The suggestions of
//! the locked packages (or the installed ones without a lock) and the root, leaving out what the project already has
//! under any name, by suggesting package, by suggested package, or as a list.

use crate::Exit;
use crate::composer::Globals;
use crate::install::{php_binary, project};
use anyhow::Result;
use pun_packages::query::{Repo, View, root_package};
use pun_packages::resolver::package::Origin;
use pun_packages::resolver::platform;
use pun_packages::resolver::search::sanitize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct SuggestsArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// Only the suggestions of these packages.
    packages: Vec<String>,
    /// Group by suggesting package (the default).
    #[arg(long)]
    by_package: bool,
    /// Group by suggested package.
    #[arg(long)]
    by_suggestion: bool,
    /// Include the suggestions of transitive dependencies.
    #[arg(short = 'a', long)]
    all: bool,
    /// List only the suggested packages' names.
    #[arg(long)]
    list: bool,
    /// Leave out the require-dev packages' suggestions.
    #[arg(long)]
    no_dev: bool,
}

impl SuggestsArgs {
    /// The options Composer's environment variables turn on (`BaseCommand::initialize`).
    pub(crate) fn apply_env(&mut self) {
        self.no_dev |= crate::composer::env_on("COMPOSER_NO_DEV");
    }
}

/// A suggestion: the suggesting package's pretty name, the suggested package and why.
type Suggestion<'r> = (&'r str, &'r str, &'r str);

#[expect(
    clippy::too_many_lines,
    reason = "SuggestsCommand::execute and the reporter's output, in their order"
)]
pub(crate) fn run(a: &SuggestsArgs, globals: &Globals) -> Result<Exit> {
    let project = project(globals.working_dir.as_ref(), false)?;
    let env = |k: &str| pun_packages::env::var(k);
    let root = pun_packages::installed::root(&project.manifest, &project.root, &env);
    let (root_package, root_data) = root_package(&project.manifest, &root)?;
    let root_view = View {
        package: &root_package,
        data: &root_data,
    };
    // The lock's platform overrides, else composer.json's.
    let overrides = match &project.lock {
        Some(lock) => lock.settings.get("platform-overrides"),
        None => (project.manifest.get("config")).and_then(|c| c.get("platform")),
    };
    let platform = Repo::of(
        platform::detect(
            &php_binary(&project.root)?,
            overrides.and_then(Value::as_object),
            crate::composer::pun_cache().as_deref(),
        )?,
        Origin::Platform,
    )?;
    // Composer opens the local repository whatever the command reads (`Factory::createComposer`).
    let local = crate::composer::local_repository(&project, a.taken.no_plugins)?;
    let repo = if let Some(lock) = &project.lock {
        Repo::locked(lock, !a.no_dev)?
    } else {
        local
    };
    let installed: Vec<View> = std::iter::once(root_view)
        .chain(platform.packages())
        .chain(repo.packages())
        .collect();

    let filter: Vec<String> = a.packages.iter().map(|p| p.to_ascii_lowercase()).collect();
    let with_dev = match &project.lock {
        Some(lock) if a.no_dev => Some(Repo::locked(lock, true)?),
        _ => None,
    };
    let (mut missing, mut excluded) = (vec![], vec![]);
    for (name, given) in filter.iter().zip(&a.packages) {
        if installed.iter().any(|p| p.package.name == *name) {
            continue;
        }
        if (with_dev.as_ref()).is_some_and(|r| r.packages().any(|p| p.package.name == *name)) {
            excluded.push(given.as_str());
        } else {
            missing.push(given.as_str());
        }
    }
    let quoted = |names: &[&str]| names.join("\", \"");
    let mut failed = false;
    for (names, what) in [
        (&missing, "not installed"),
        (&excluded, "excluded by --no-dev"),
    ] {
        match names.len() {
            0 => {}
            1 => eprintln!("Package \"{}\" is {what}.", names[0]),
            _ => eprintln!("Packages \"{}\" are {what}.", quoted(names)),
        }
        failed |= !names.is_empty();
    }
    if failed {
        return Ok(Exit::Failure);
    }

    let mut suggestions: Vec<Suggestion> = vec![];
    for p in installed.iter().chain([&root_view]) {
        if !filter.is_empty() && !filter.contains(&p.package.name) {
            continue;
        }
        let source = p.package.pretty_name.as_str();
        suggestions.extend(
            p.suggests()
                .map(|(target, reason)| (source, target, reason)),
        );
    }
    // Every name an installed package has, with the packages that have it.
    let mut names: HashMap<&str, Vec<&str>> = HashMap::new();
    for p in &installed {
        for name in p.package.names(true) {
            names.entry(name).or_default().push(&p.package.name);
        }
    }
    let only_root = filter.is_empty() && !a.all;
    let sources: Vec<&str> = (root_package
        .requires
        .iter()
        .chain(&root_package.dev_requires))
    .map(|l| l.target.as_str())
    .chain([root_package.name.as_str()])
    .collect();
    let filtered = |only_root: bool| {
        (suggestions.iter().copied())
            .filter(|(source, target, _)| {
                let provided = (names.get(target).into_iter().flatten())
                    .any(|n| *n != source.to_ascii_lowercase());
                !provided && (!only_root || sources.contains(source))
            })
            .collect::<Vec<_>>()
    };
    let shown = filtered(only_root);

    let mut by_source: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    let mut by_target: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for (source, target, reason) in &shown {
        add(&mut by_source, source, (target, reason));
        add(&mut by_target, target, (source, reason));
    }
    let mut out = String::new();
    if a.list {
        for name in by_target.keys() {
            let _ = writeln!(out, "{name}");
        }
    } else {
        let mut groups = vec![];
        if a.by_package || !a.by_suggestion {
            groups.push((&by_source, "suggests"));
        }
        if a.by_suggestion {
            groups.push((&by_target, "is suggested by"));
        }
        for (map, verb) in groups {
            for (key, items) in map {
                let _ = writeln!(out, "{key} {verb}:");
                for (name, reason) in items {
                    let reason = clean(reason);
                    if reason.is_empty() {
                        let _ = writeln!(out, " - {name}");
                    } else {
                        let _ = writeln!(out, " - {name}: {reason}");
                    }
                }
                out.push('\n');
            }
        }
        if only_root {
            let more = filtered(false).len() - shown.len();
            if more > 0 {
                let _ = writeln!(
                    out,
                    "{more} additional suggestions by transitive dependencies can be shown with --all"
                );
            }
        }
    }
    print!("{}", sanitize(&out));
    Ok(Exit::Success)
}

/// Adds `item` under `key`, a later reason for the same name replacing the earlier one in its place.
fn add<'s>(
    map: &mut BTreeMap<&'s str, Vec<(&'s str, &'s str)>>,
    key: &'s str,
    item: (&'s str, &'s str),
) {
    let list = map.entry(key).or_default();
    match list.iter_mut().find(|i| i.0 == item.0) {
        Some(i) => i.1 = item.1,
        None => list.push(item),
    }
}

/// A reason on one line: a newline as a space, the other control characters left out.
fn clean(reason: &str) -> String {
    (reason.chars())
        .filter_map(|c| match c {
            '\n' => Some(' '),
            c if c.is_ascii_control() => None,
            c => Some(c),
        })
        .collect()
}
