//! `pun composer reinstall`: Composer 2.11.2's `ReinstallCommand`: removes the installed packages a name pattern or
//! a type picks and installs them again as installed.json has them, from Pun's store (extracted again when a file in
//! it was edited) or the archive, then writes the autoloader. The report is Pun's own.

use crate::Exit;
use crate::composer::check_prefer_install;
use crate::composer::{Globals, color, pun_cache};
use crate::install::{InstallArgs, apcu, fetcher, project, scan};
use crate::render::{Look, Role};
use anyhow::{Result, bail};
use pun_packages::install::{Options, install};
use pun_packages::lock::{Lock, LockedPackage, content_hash};
use pun_packages::resolver::search::sanitize;
use pun_packages::store::LinkMode;
use pun_packages::version::{IgnorePlatform, name_matches};
use serde_json::Value;
use std::path::Path;

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct ReinstallArgs {
    /// The packages to reinstall; `*` matches any part of a name.
    packages: Vec<String>,
    /// Reinstall the installed packages of this type instead; repeatable.
    #[arg(long = "type", value_name = "TYPE")]
    types: Vec<String>,
    /// Composer installs from source; Pun installs the dist archive of a package that has one, so a package with both
    /// is an error.
    #[arg(long)]
    prefer_source: bool,
    /// Install from dist archives, as Pun does whenever a package has one.
    #[arg(long)]
    prefer_dist: bool,
    /// `dist`, `source` (as --prefer-source) or `auto`.
    #[arg(long, value_name = "TYPE")]
    prefer_install: Option<String>,
    /// Skip writing the autoloader.
    #[arg(long)]
    no_autoloader: bool,
    /// Accepted as Composer takes it: Pun shows no progress bars.
    #[arg(long)]
    no_progress: bool,
    /// Put the PSR-0 and PSR-4 classes in the class map too.
    #[arg(short = 'o', long)]
    optimize_autoloader: bool,
    /// Load classes from the class map only (implies --optimize-autoloader).
    #[arg(short = 'a', long)]
    classmap_authoritative: bool,
    /// Cache found and missing classes in APCu.
    #[arg(long)]
    apcu_autoloader: bool,
    /// The APCu cache prefix (implies --apcu-autoloader).
    #[arg(long, value_name = "PREFIX")]
    apcu_autoloader_prefix: Option<String>,
    /// Leave this platform requirement out of `platform_check.php`; repeatable.
    #[arg(long, value_name = "REQ")]
    ignore_platform_req: Vec<String>,
    /// Write no `platform_check.php`.
    #[arg(long)]
    ignore_platform_reqs: bool,
    /// Skip the Composer plugins.
    #[arg(long)]
    no_plugins: bool,
    /// Skip the `pre-install-cmd` and `post-install-cmd` scripts.
    #[arg(long)]
    no_scripts: bool,
}

impl ReinstallArgs {
    /// The options Composer's environment variables turn on (`BaseCommand::initialize`).
    pub(crate) fn apply_env(&mut self) {
        crate::composer::platform_env(
            &mut self.ignore_platform_reqs,
            &mut self.ignore_platform_req,
        );
    }
}

/// `pun composer reinstall`.
pub(crate) fn run(a: &ReinstallArgs, globals: &Globals) -> Result<Exit> {
    let project = project(globals.working_dir.as_ref(), false)?;
    let look = Look::stderr(color());
    let warn = look.paint(Role::Warning, look.glyph("⚠", "!"));
    let vendor =
        pun_packages::install::dirs(&project.root.to_string_lossy(), &project.manifest).vendor;
    let text = std::fs::read_to_string(Path::new(&vendor).join("composer/installed.json"))
        .unwrap_or_default();
    let repo: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let installed = pun_packages::installed::read_installed(Path::new(&vendor))?;

    let chosen = choose(a, &installed, &warn)?;
    if chosen.is_empty() {
        eprintln!(" {warn} Found no packages to reinstall, aborting.");
        return Ok(Exit::Failure);
    }
    check_prefer_install(a.prefer_source, a.prefer_dist, a.prefer_install.as_deref())?;

    // The install installs what installed.json holds, in the dev mode it was installed in.
    let dev_mode = repo.get("dev").and_then(Value::as_bool).unwrap_or(true);
    let dev_names: Vec<&str> = (repo.get("dev-package-names").and_then(Value::as_array))
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let (packages_dev, packages): (Vec<LockedPackage>, Vec<LockedPackage>) = (installed.iter())
        .cloned()
        .partition(|p| dev_names.contains(&p.name().as_str()));
    // The autoloader's suffix comes from the lock's content-hash, as Composer's `getLocker()` gives it.
    let hash = (Lock::read(&project.root).ok().flatten())
        .map_or_else(|| content_hash(&project.manifest), |l| l.content_hash);
    let lock = Lock {
        content_hash: hash,
        settings: serde_json::Map::new(),
        packages,
        packages_dev,
        dev_missing: false,
    };
    let config = |k: &str| {
        (project.manifest.get("config"))
            .and_then(|c| c.get(k))
            .and_then(Value::as_bool)
            == Some(true)
    };
    let options = Options {
        no_dev: !dev_mode,
        scan: scan(
            a.optimize_autoloader || config("optimize-autoloader"),
            a.classmap_authoritative || config("classmap-authoritative"),
        ),
        apcu: apcu(
            a.apcu_autoloader || config("apcu-autoloader"),
            a.apcu_autoloader_prefix.as_ref(),
        ),
        no_autoloader: a.no_autoloader,
        no_plugins: a.no_plugins,
        ignore_platform: IgnorePlatform::new(a.ignore_platform_req.clone(), a.ignore_platform_reqs),
        cache: pun_cache(),
        link: std::env::var("PUN_LINK_MODE")
            .ok()
            .filter(|v| !v.is_empty())
            .map_or(Ok(LinkMode::default()), |m| LinkMode::parse(&m))?,
        prefer_source: a.prefer_source || a.prefer_install.as_deref() == Some("source"),
        reinstall: chosen,
        ..Options::default()
    };
    let events = InstallArgs {
        no_dev: !dev_mode,
        no_scripts: a.no_scripts,
        no_plugins: a.no_plugins,
        ..InstallArgs::default()
    };
    pun_packages::env::set("COMPOSER_DEV_MODE", Some(u8::from(dev_mode).to_string()));
    crate::composer::finish(project.dispatch(&events, "pre-install-cmd"), false)?;
    let fetcher = fetcher(&project.root, &project.manifest)?;
    let env = events.env(false);
    let mut dispatch = |event: &str| project.dispatch(&events, event);
    let report = install(
        &project.root,
        &project.manifest,
        &lock,
        &fetcher,
        &options,
        &env,
        &mut dispatch,
    )?;
    crate::composer::finish(project.dispatch(&events, "post-install-cmd"), false)?;
    let ok = look.paint(Role::Ok, look.glyph("✔", "+"));
    let names = (report.reinstalled.iter())
        .chain(report.updated.iter().map(|u| &u.name))
        .chain(report.installed.iter().map(|i| &i.name))
        .cloned()
        .collect::<Vec<_>>();
    eprintln!(
        " {ok} reinstalled {}: {}",
        crate::agent::count(names.len(), "package"),
        names.join(", ")
    );
    if !a.no_autoloader {
        eprintln!(" {ok} autoloader: {} classes", report.classes);
    }
    for w in &report.warnings {
        eprintln!(" {warn} {}", sanitize(w));
    }
    Ok(Exit::Success)
}

/// `ReinstallCommand`'s choice: the installed packages of the `--type`s, or those the name patterns match, in the
/// installed order, each once; a pattern that matches nothing is warned about.
fn choose(a: &ReinstallArgs, installed: &[LockedPackage], warn: &str) -> Result<Vec<String>> {
    let mut chosen: Vec<String> = vec![];
    if a.types.is_empty() {
        if a.packages.is_empty() {
            bail!("You must pass one or more package names to be reinstalled.");
        }
        for pattern in &a.packages {
            let matched: Vec<String> = (installed.iter())
                .map(LockedPackage::name)
                .filter(|n| name_matches(pattern, n))
                .collect();
            if matched.is_empty() {
                eprintln!(
                    " {warn} Pattern \"{pattern}\" does not match any currently installed packages."
                );
            }
            for name in matched {
                if !chosen.contains(&name) {
                    chosen.push(name);
                }
            }
        }
    } else {
        if !a.packages.is_empty() {
            bail!("You cannot specify package names and filter by type at the same time.");
        }
        chosen = (installed.iter())
            .filter(|p| a.types.iter().any(|t| p.kind().unwrap_or("library") == t))
            .map(LockedPackage::name)
            .collect();
    }
    Ok(chosen)
}
