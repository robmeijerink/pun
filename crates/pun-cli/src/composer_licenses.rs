//! `pun composer licenses`: Composer 2.11.2's `LicensesCommand`: the root's license and each dependency's, from
//! vendor/composer/installed.json, or composer.lock under `--locked`. The output is Pun's own; `--format=json` keeps
//! Composer's fields.

use crate::Exit;
use crate::composer::Globals;
use crate::install::project;
use anyhow::{Result, bail};
use pun_packages::query::{Repo, View, root_package};
use pun_packages::resolver::search::sanitize;
use serde_json::{Map, json};
use std::fmt::Write as _;

#[derive(clap::Args)]
pub(crate) struct LicensesArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// The output: `text`, `json` or `summary` (the number of dependencies under each license).
    #[arg(short = 'f', long, default_value = "text")]
    format: String,
    /// Leave out the require-dev packages.
    #[arg(long)]
    no_dev: bool,
    /// Read composer.lock instead of the installed packages.
    #[arg(long)]
    locked: bool,
}

impl LicensesArgs {
    /// The options Composer's environment variables turn on (`BaseCommand::initialize`).
    pub(crate) fn apply_env(&mut self) {
        self.no_dev |= crate::composer::env_on("COMPOSER_NO_DEV");
    }
}

pub(crate) fn run(a: &LicensesArgs, globals: &Globals) -> Result<Exit> {
    let project = project(globals.working_dir.as_ref(), false)?;
    let env = |k: &str| pun_packages::env::var(k);
    let root = pun_packages::installed::root(&project.manifest, &project.root, &env);
    let (root_package, root_data) = root_package(&project.manifest, &root)?;
    let root = View {
        package: &root_package,
        data: &root_data,
    };
    // Composer opens the local repository whatever the command reads (`Factory::createComposer`).
    let installed = crate::composer::local_repository(&project, a.taken.no_plugins)?;
    let repo = if a.locked {
        let Some(lock) = &project.lock else {
            bail!(
                "Valid composer.json and composer.lock files are required to run this command with --locked"
            );
        };
        Repo::locked(lock, !a.no_dev)?
    } else {
        installed
    };
    let mut packages: Vec<View> = if !a.locked && a.no_dev {
        (repo.required_by(&root_package, false).into_iter())
            .map(|i| repo.view(i))
            .collect()
    } else {
        repo.packages().collect()
    };
    // `PackageSorter::sortPackagesAlphabetically`, a stable sort.
    packages.sort_by(|x, y| x.package.name.cmp(&y.package.name));

    let mut out = String::new();
    match a.format.as_str() {
        "text" => {
            let licenses = |v: &View| match v.licenses() {
                l if l.is_empty() => "none".to_string(),
                l => l.join(", "),
            };
            let rows: Vec<(&str, String, String)> = (packages.iter())
                .map(|p| {
                    (
                        p.package.pretty_name.as_str(),
                        p.full_pretty_version().into_owned(),
                        licenses(p),
                    )
                })
                .collect();
            let _ = writeln!(
                out,
                "{} {} {}",
                root.package.pretty_name,
                root.full_pretty_version(),
                licenses(&root)
            );
            let name = rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
            let version = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
            for (n, v, l) in &rows {
                let _ = writeln!(out, "  {n:name$}  {v:version$}  {l}");
            }
        }
        "json" => {
            let mut dependencies = Map::new();
            for p in &packages {
                dependencies.insert(
                    p.package.pretty_name.clone(),
                    json!({"version": p.full_pretty_version(), "license": p.licenses()}),
                );
            }
            let report = json!({
                "name": root.package.pretty_name,
                "version": root.full_pretty_version(),
                "license": root.licenses(),
                "dependencies": dependencies,
            });
            let _ = writeln!(out, "{}", crate::composer::encode_json(&report));
        }
        "summary" => {
            let mut used: Vec<(&str, usize)> = vec![];
            for p in &packages {
                let mut licenses = p.licenses();
                if licenses.is_empty() {
                    licenses.push("none");
                }
                for license in licenses {
                    match used.iter_mut().find(|(l, _)| *l == license) {
                        Some(u) => u.1 += 1,
                        None => used.push((license, 1)),
                    }
                }
            }
            // `arsort`, stable for equal counts.
            used.sort_by_key(|x| std::cmp::Reverse(x.1));
            let width = used.iter().map(|u| u.0.len()).max().unwrap_or(0);
            for (license, count) in used {
                let _ = writeln!(out, "{license:width$}  {count}");
            }
        }
        format => bail!("Unsupported format \"{format}\".  See help for supported formats."),
    }
    print!("{}", sanitize(&out));
    Ok(Exit::Success)
}
