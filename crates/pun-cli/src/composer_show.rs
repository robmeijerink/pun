//! `pun composer show` (alias `info`) and `pun composer outdated`: Composer 2.11.2's `ShowCommand` and
//! `OutdatedCommand`, without `--all` and `--available` (which list every package of the repositories). The packages
//! come from vendor/composer/installed.json, composer.lock (`--locked`), the platform (`--platform`) or the root
//! (`--self`); `--latest` asks the repositories for those packages' versions only, all in one batch. The output is
//! Pun's own; `--format=json` keeps Composer's fields.

use crate::Exit;
use crate::composer::Globals;
use crate::install::{Project, fetcher, php_binary, print_warnings, project};
use anyhow::{Context as _, Result, bail};
use pcre2::bytes::{Regex, RegexBuilder};
use pun_packages::constraint::{self, Constraint, Op};
use pun_packages::query::{
    Repo, View, load_remote, root_package, root_stabilities, sort_candidates,
};
use pun_packages::resolver::filters::{Filters, available_in, duration, merge_config, timestamp};
use pun_packages::resolver::package::{Origin, Package};
use pun_packages::resolver::policy::Policy;
use pun_packages::resolver::pool::Stabilities;
use pun_packages::resolver::search::sanitize;
use pun_packages::resolver::version_selector::{
    best_candidate, cooldown_candidates, platform_constraints,
};
use pun_packages::resolver::{platform, repos};
use pun_packages::version::{IgnorePlatform, compare, is_platform};
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;

#[derive(clap::Args, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct ShowArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// The package to show, or a name with `*` wildcards to filter the list.
    package: Option<String>,
    /// The version or constraint of the package to show.
    version: Option<String>,
    /// List every package of the repositories (not built).
    #[arg(long)]
    all: bool,
    /// List the packages of composer.lock.
    #[arg(long)]
    locked: bool,
    /// List the installed packages (the default).
    #[arg(short = 'i', long)]
    installed: bool,
    /// List the platform packages.
    #[arg(short = 'p', long)]
    platform: bool,
    /// List the packages the repositories have (not built).
    #[arg(short = 'a', long)]
    available: bool,
    /// Show the root package.
    #[arg(short = 's', long = "self")]
    root: bool,
    /// List the names only.
    #[arg(short = 'N', long)]
    name_only: bool,
    /// Show each package's path.
    #[arg(short = 'P', long)]
    path: bool,
    /// Show the dependencies as a tree.
    #[arg(short = 't', long)]
    tree: bool,
    /// Show the latest version.
    #[arg(short = 'l', long)]
    latest: bool,
    /// Show the latest version, and only the packages that are outdated.
    #[arg(short = 'o', long)]
    outdated: bool,
    /// With --outdated, leave out these packages (`*` wildcards allowed); repeatable.
    #[arg(long, value_name = "PACKAGE")]
    ignore: Vec<String>,
    /// With --latest, only packages with a new major version.
    #[arg(short = 'M', long)]
    major_only: bool,
    /// With --latest, only packages with a new minor version.
    #[arg(short = 'm', long)]
    minor_only: bool,
    /// With --latest, only packages with a new patch version.
    #[arg(long)]
    patch_only: bool,
    /// With --latest, show the installed version's release date and sort the oldest first.
    #[arg(short = 'A', long)]
    sort_by_age: bool,
    /// Accepted as Composer takes it; Pun applies no cooldown to the latest versions.
    #[arg(long, value_name = "PERIOD")]
    cooldown_period: Option<String>,
    /// Only the packages the root requires.
    #[arg(short = 'D', long)]
    direct: bool,
    /// Exit 1 when a package is outdated.
    #[arg(long)]
    strict: bool,
    /// The output: `text` or `json`.
    #[arg(short = 'f', long, default_value = "text")]
    format: String,
    /// Leave out the require-dev packages.
    #[arg(long)]
    no_dev: bool,
    /// With --latest, ignore this platform requirement of the newer versions; repeatable.
    #[arg(long, value_name = "REQ")]
    ignore_platform_req: Vec<String>,
    /// With --latest, ignore every platform requirement of the newer versions.
    #[arg(long)]
    ignore_platform_reqs: bool,
}

impl ShowArgs {
    /// The options Composer's environment variables turn on (`BaseCommand::initialize`).
    pub(crate) fn apply_env(&mut self) {
        self.no_dev |= crate::composer::env_on("COMPOSER_NO_DEV");
        crate::composer::platform_env(
            &mut self.ignore_platform_reqs,
            &mut self.ignore_platform_req,
        );
    }
}

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct OutdatedArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// The package to show, or a name with `*` wildcards.
    package: Option<String>,
    /// Only the outdated packages (the default).
    #[arg(short = 'o', long)]
    outdated: bool,
    /// Every installed package with its latest version.
    #[arg(short = 'a', long)]
    all: bool,
    /// The packages of composer.lock, not the installed ones.
    #[arg(long)]
    locked: bool,
    /// Only the packages the root requires.
    #[arg(short = 'D', long)]
    direct: bool,
    /// Exit 1 when a package is outdated.
    #[arg(long)]
    strict: bool,
    /// Only packages with a new major version.
    #[arg(short = 'M', long)]
    major_only: bool,
    /// Only packages with a new minor version.
    #[arg(short = 'm', long)]
    minor_only: bool,
    /// Only packages with a new patch version.
    #[arg(short = 'p', long)]
    patch_only: bool,
    /// Show the installed version's release date and sort the oldest first.
    #[arg(short = 'A', long)]
    sort_by_age: bool,
    /// Accepted as Composer takes it; Pun applies no cooldown to the latest versions.
    #[arg(long, value_name = "PERIOD")]
    cooldown_period: Option<String>,
    /// The output: `text` or `json`.
    #[arg(short = 'f', long, default_value = "text")]
    format: String,
    /// Leave out these packages (`*` wildcards allowed); repeatable.
    #[arg(long, value_name = "PACKAGE")]
    ignore: Vec<String>,
    /// Leave out the require-dev packages.
    #[arg(long)]
    no_dev: bool,
    /// Ignore this platform requirement of the newer versions; repeatable.
    #[arg(long, value_name = "REQ")]
    ignore_platform_req: Vec<String>,
    /// Ignore every platform requirement of the newer versions.
    #[arg(long)]
    ignore_platform_reqs: bool,
}

impl OutdatedArgs {
    /// The options Composer's environment variables turn on (`BaseCommand::initialize`).
    pub(crate) fn apply_env(&mut self) {
        self.no_dev |= crate::composer::env_on("COMPOSER_NO_DEV");
        crate::composer::platform_env(
            &mut self.ignore_platform_reqs,
            &mut self.ignore_platform_req,
        );
    }
}

/// `OutdatedCommand`: `show --latest`, with `--outdated` unless `--all`.
pub(crate) fn outdated(a: OutdatedArgs, globals: &Globals) -> Result<Exit> {
    let show = ShowArgs {
        package: a.package,
        latest: true,
        outdated: !a.all,
        locked: a.locked,
        direct: a.direct,
        strict: a.strict,
        major_only: a.major_only,
        minor_only: a.minor_only,
        patch_only: a.patch_only,
        sort_by_age: a.sort_by_age,
        cooldown_period: a.cooldown_period,
        format: a.format,
        taken: a.taken,
        ignore: a.ignore,
        no_dev: a.no_dev,
        ignore_platform_req: a.ignore_platform_req,
        ignore_platform_reqs: a.ignore_platform_reqs,
        ..ShowArgs::default()
    };
    run(&show, globals)
}

/// Which packages are listed: Composer's repository types.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Installed,
    Locked,
    Platform,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Installed => "installed",
            Kind::Locked => "locked",
            Kind::Platform => "platform",
        }
    }
}

/// A newer version found for a package: the package, its JSON, and whether the platform rejected every newer one.
struct Latest {
    package: Package,
    data: Map<String, Value>,
}

impl Latest {
    fn view(&self) -> View<'_> {
        View {
            package: &self.package,
            data: &self.data,
        }
    }
}

/// A newer version the cooldown policy holds back (`findLatestPackage`'s `withheld`): the package, its JSON, and how
/// long until the period ends, in full and short.
struct Cooling {
    package: Package,
    data: Map<String, Value>,
    available_in: String,
    short: String,
}

impl Cooling {
    fn view(&self) -> View<'_> {
        View {
            package: &self.package,
            data: &self.data,
        }
    }
}

/// What `findLatestPackage` finds for a package: its latest version, and a newer one the cooldown holds back.
#[derive(Default)]
struct Found {
    latest: Option<Latest>,
    withheld: Option<Cooling>,
}

/// What the command reads: the project, its root, the packages it lists, and where they are installed.
struct Context {
    project: Project,
    root: Package,
    root_data: Map<String, Value>,
    vendor: PathBuf,
    /// The root's requirements, lower-cased: the direct dependencies.
    direct: Vec<String>,
}

#[expect(
    clippy::too_many_lines,
    reason = "ShowCommand::execute's branches, in its order"
)]
pub(crate) fn run(a: &ShowArgs, globals: &Globals) -> Result<Exit> {
    let fail = |message: &str| {
        eprintln!("{message}");
        Ok(Exit::Failure)
    };
    if a.installed && !a.root {
        eprintln!(
            "You are using the deprecated option \"installed\". Only installed packages are shown by default now. The --all option can be used to show all packages."
        );
    }
    let latest = a.latest || a.outdated;
    if !a.outdated && !a.ignore.is_empty() {
        eprintln!(
            "You are using the option \"ignore\" for action other than \"outdated\", it will be ignored."
        );
    }
    if a.direct && (a.all || a.available || a.platform) {
        return fail(
            "The --direct (-D) option is not usable in combination with --all, --platform (-p) or --available (-a)",
        );
    }
    if a.tree && (a.all || a.available) {
        return fail(
            "The --tree (-t) option is not usable in combination with --all or --available (-a)",
        );
    }
    if [a.patch_only, a.minor_only, a.major_only]
        .iter()
        .filter(|o| **o)
        .count()
        > 1
    {
        return fail("Only one of --major-only, --minor-only or --patch-only can be used at once");
    }
    if a.tree && latest {
        return fail("The --tree (-t) option is not usable in combination with --latest (-l)");
    }
    if a.tree && a.path {
        return fail("The --tree (-t) option is not usable in combination with --path (-P)");
    }
    let json = match a.format.as_str() {
        "json" => true,
        "text" => false,
        format => {
            return fail(&format!(
                "Unsupported format \"{format}\". See help for supported formats."
            ));
        }
    };
    // `--all` and `--available` with a package name show that package from the repositories too.
    let from_repositories = (a.all || a.available)
        && !a.platform
        && !(a.root && !a.installed && !a.locked)
        && a.package.as_deref().is_some_and(|f| !f.contains('*'));
    if (a.all || a.available) && !a.platform && !from_repositories {
        bail!(
            "`pun composer show --all` and `--available` without a package name are not built yet: they list every package of the repositories"
        );
    }

    // `tryComposer`: `--platform`, `--all` and `--available` go on without a project when there is none, or one
    // Composer refuses to load (JSON it can't read stops it as it stops every command).
    let (project, tried) = match project(globals.working_dir.as_ref(), false) {
        Ok(p) => (p, false),
        Err(e)
            if (a.platform || from_repositories)
                && matches!(
                    crate::install::Unloaded::of(&e),
                    Some(crate::install::Unloaded::Missing | crate::install::Unloaded::Refused)
                ) =>
        {
            (
                crate::install::bare_project(globals.working_dir.as_ref())?,
                true,
            )
        }
        Err(e) => return Err(e),
    };
    if tried && from_repositories {
        eprintln!(
            "No composer.json found in the current directory, showing available packages from {}",
            default_repository_names(&project).join(", ")
        );
    }
    // Without a project there is nothing to compare with the latest versions.
    if latest && tried {
        eprintln!("No composer.json found in the current directory, disabling \"latest\" option");
    }
    let latest = latest && !tried;
    let env = |k: &str| pun_packages::env::var(k);
    let root = pun_packages::installed::root(&project.manifest, &project.root, &env);
    let (root, root_data) = root_package(&project.manifest, &root)?;
    let vendor = PathBuf::from(
        pun_packages::install::dirs(&project.root.to_string_lossy(), &project.manifest).vendor,
    );
    let direct: Vec<String> = (root.requires.iter().chain(&root.dev_requires))
        .map(|l| l.target.clone())
        .collect();
    let cx = Context {
        project,
        root,
        root_data,
        vendor,
        direct,
    };
    let root_view = View {
        package: &cx.root,
        data: &cx.root_data,
    };
    let overrides = (cx.project.manifest.get("config"))
        .and_then(|c| c.get("platform"))
        .and_then(Value::as_object);
    let platform_repo = || -> Result<Repo<'static>> {
        let detected = platform::detect(
            &php_binary(&cx.project.root)?,
            overrides,
            crate::composer::pun_cache().as_deref(),
        )?;
        Ok(Repo::of(detected, Origin::Platform)?)
    };

    // Composer opens the local repository whatever the command reads (`Factory::createComposer`).
    // Without the project there is none to open.
    let local = if tried {
        Repo::of(vec![], Origin::Locked)?
    } else {
        crate::composer::local_repository(&cx.project, a.taken.no_plugins)?
    };
    // `ShowCommand::getCooldownPolicyConfig`, with --latest only.
    let cooldown = if latest {
        cooldown_policy(&cx.project, a.cooldown_period.as_deref())?
    } else {
        None
    };
    // The packages listed, and their kind.
    let mut owned: Option<Repo> = None;
    let (mut locked_repo, mut platform_held): (Option<Repo>, Option<Repo>) = (None, None);
    let self_only = a.root && !a.installed && !a.locked;
    let (kind, mut views): (Kind, Vec<View>) = if self_only {
        if a.name_only {
            println!("{}", cx.root.name);
            return Ok(Exit::Success);
        }
        if a.package.is_some() {
            bail!("You cannot use --self together with a package name");
        }
        (Kind::Installed, vec![root_view])
    } else if a.platform && a.package.is_some() {
        let repo = owned.insert(platform_repo()?);
        (Kind::Platform, repo.packages().collect())
    } else if a.platform {
        // The list holds the packages config.platform disables too; a package asked for by name is never one.
        let detected = platform::detect_with_disabled(
            &php_binary(&cx.project.root)?,
            overrides,
            crate::composer::pun_cache().as_deref(),
        )?;
        let repo = owned.insert(Repo::of(detected, Origin::Platform)?);
        (Kind::Platform, repo.packages().collect())
    } else if from_repositories {
        // `--all`: the locked packages (with a lock), the installed ones and the platform, which the repositories
        // come after; `--available`: the installed ones, whose versions count as installed but aren't offered.
        let mut views: Vec<View> = vec![];
        if a.all {
            if let Some(lock) = &cx.project.lock {
                views.extend(locked_repo.insert(Repo::locked(lock, true)?).packages());
            }
            views.extend(local.packages());
            views.extend(platform_held.insert(platform_repo()?).packages());
        } else {
            views.extend(local.packages());
        }
        (Kind::Installed, views)
    } else if a.locked {
        let Some(lock) = &cx.project.lock else {
            bail!(
                "A valid composer.json and composer.lock files is required to run this command with --locked"
            );
        };
        let repo = owned.insert(Repo::locked(lock, !a.no_dev)?);
        let mut views: Vec<View> = repo.packages().collect();
        if a.root {
            views.push(root_view);
        }
        (Kind::Locked, views)
    } else {
        let repo = owned.insert(local);
        let mut views: Vec<View> = if a.root { vec![root_view] } else { vec![] };
        if a.no_dev {
            views.extend(
                repo.required_by(&cx.root, false)
                    .into_iter()
                    .map(|i| repo.view(i)),
            );
        } else {
            views.extend(repo.packages());
        }
        let non_platform = |links: &[pun_packages::resolver::package::Link]| {
            links.iter().any(|l| !is_platform(&l.target))
        };
        if views.is_empty()
            && (non_platform(&cx.root.requires) || non_platform(&cx.root.dev_requires))
        {
            eprintln!("No dependencies installed. Try running composer install or update.");
        }
        (Kind::Installed, views)
    };

    let ignore_platform =
        IgnorePlatform::new(a.ignore_platform_req.clone(), a.ignore_platform_reqs);
    let target = Targets {
        major: a.major_only,
        minor: a.minor_only,
        patch: a.patch_only,
    };

    // One package: the root under --self, else by its name, with --all and --available from the repositories too.
    let mut fetched: Option<(Package, Map<String, Value>)> = None;
    let mut counts_installed: Option<bool> = None;
    let single = if self_only {
        let versions = vec![(cx.root.pretty_version.clone(), cx.root.version.clone())];
        Some((root_view, versions))
    } else if let Some(filter) = a.package.as_deref().filter(|f| !f.contains('*')) {
        let found = if from_repositories {
            find_in_repositories(&cx, &views, a.all, filter, a.version.as_deref())?.map(
                |(shown, versions, counts)| {
                    counts_installed = Some(counts);
                    let view = match shown {
                        Shown::Installed(v) => v,
                        Shown::Remote(remote) => {
                            let (package, data) = &*fetched.insert(*remote);
                            View { package, data }
                        }
                    };
                    (view, versions)
                },
            )
        } else {
            find(&views, filter, a.version.as_deref())?
        };
        let Some((package, versions)) = found else {
            let mut hint = String::new();
            if a.locked {
                hint.push_str(" in lock file");
            }
            if let Some(dir) = &globals.working_dir {
                let _ = write!(hint, " in {}/composer.json", dir.display());
            }
            if is_platform(filter) && !a.platform {
                hint.push_str(", try using --platform (-p) to show platform packages");
            }
            if !a.all && !a.available {
                hint.push_str(", try using --available (-a) to show all available packages");
            }
            bail!("Package \"{filter}\" not found{hint}.");
        };
        if a.direct && !cx.direct.contains(&package.package.name) {
            bail!(
                "Package \"{}\" is installed but not a direct dependent of the root package.",
                package.package.name
            );
        }
        Some((package, versions))
    } else {
        None
    };
    if let Some((package, versions)) = single {
        if a.tree {
            let tree = tree(&package, &TreeIndex::new(&views));
            print_trees(&[tree], json);
            return Ok(Exit::Success);
        }
        let Found {
            latest: newest,
            withheld,
        } = if latest {
            let platform = platform_repo()?;
            let mut found = latests(
                &cx,
                &[package],
                &platform,
                &target,
                &ignore_platform,
                cooldown.as_ref(),
            )?;
            found.pop().unwrap_or_default()
        } else {
            Found::default()
        };
        let mut exit = Exit::Success;
        if a.outdated
            && a.strict
            && let Some(l) = &newest
            && l.view().full_pretty_version() != package.full_pretty_version()
            && !l.package.abandoned
        {
            exit = Exit::Failure;
        }
        if a.path {
            let path = install_path(&cx, &package);
            println!(
                "{} {}",
                package.package.name,
                path.as_deref().unwrap_or("null")
            );
            return Ok(exit);
        }
        let installed = counts_installed.unwrap_or_else(|| {
            !is_platform(&package.package.name)
                && views
                    .iter()
                    .any(|v| std::ptr::eq(v.package, package.package))
        });
        let details = details(
            &cx,
            &package,
            &versions,
            installed,
            newest.as_ref(),
            withheld.as_ref(),
        );
        if json {
            println!("{}", crate::composer::encode_json(&Value::Object(details)));
        } else {
            print_details(&details);
        }
        return Ok(exit);
    }

    // The dependencies of the root, as trees.
    if a.tree {
        let mut roots: Vec<&View> = (views.iter())
            .filter(|v| cx.direct.contains(&v.package.name))
            .collect();
        roots.sort_by_key(|x| unique_name(x.package));
        let index = TreeIndex::new(&views);
        let trees: Vec<Value> = roots.iter().map(|p| tree(p, &index)).collect();
        print_trees(&trees, json);
        return Ok(Exit::Success);
    }

    // The list: the newest of each name, aliases unwrapped, filtered and sorted by name.
    let regex = match a.package.as_deref() {
        Some(f) => Some(wildcard(&format!(
            "^{}$",
            pun_packages::php::preg_quote(f).replace(r"\*", ".*?")
        ))?),
        None => None,
    };
    let mut by_name: Vec<View> = vec![];
    for v in views.drain(..) {
        let v = match v.package.alias_of {
            Some(_) => continue,
            None => v,
        };
        if regex
            .as_ref()
            .is_some_and(|r| !r.is_match(v.package.name.as_bytes()).unwrap_or(false))
            || (a.direct && !cx.direct.contains(&v.package.name))
        {
            continue;
        }
        match by_name
            .iter_mut()
            .find(|w| w.package.name == v.package.name)
        {
            Some(w) if compare(&w.package.version, &v.package.version) < 0 => *w = v,
            Some(_) => {}
            None => by_name.push(v),
        }
    }
    by_name.sort_by(|x, y| x.package.name.cmp(&y.package.name));

    let ignored = names_regex(&a.ignore)?;
    let is_ignored = |v: &View| {
        ignored.as_ref().is_some_and(|r| {
            r.is_match(v.package.pretty_name.as_bytes())
                .unwrap_or(false)
        })
    };
    let newest: Vec<Found> = if latest && !by_name.is_empty() {
        let platform = platform_repo()?;
        let looked: Vec<View> = by_name.iter().copied().filter(|v| !is_ignored(v)).collect();
        let mut found = latests(
            &cx,
            &looked,
            &platform,
            &target,
            &ignore_platform,
            cooldown.as_ref(),
        )?
        .into_iter();
        (by_name.iter())
            .map(|v| {
                if is_ignored(v) {
                    Found::default()
                } else {
                    found.next().unwrap_or_default()
                }
            })
            .collect()
    } else {
        by_name.iter().map(|_| Found::default()).collect()
    };
    // `getReleaseDate() <=> getReleaseDate()`, after the lookups: by the time, a package without a date first.
    let (by_name, newest): (Vec<View>, Vec<Found>) = if a.sort_by_age {
        let mut pairs: Vec<(View, Found)> = by_name.into_iter().zip(newest).collect();
        pairs.sort_by_key(|(v, _)| released(v).and_then(|d| timestamp(&d)));
        pairs.into_iter().unzip()
    } else {
        (by_name, newest)
    };

    let write_version = !a.name_only && !a.path;
    let write_latest = write_version && latest;
    let write_description = !a.name_only && !a.path;
    let write_release_date = write_latest && (a.sort_by_age || json);
    let mut outdated_found = false;
    let mut rows: Vec<Map<String, Value>> = vec![];
    let now = crate::composer::now().0;
    for (p, found) in by_name.iter().zip(&newest) {
        let newest = found.latest.as_ref().map(Latest::view);
        let withheld = found.withheld.as_ref();
        let up_to_date = newest.as_ref().is_some_and(|l| {
            l.full_pretty_version() == p.full_pretty_version() && !l.package.abandoned
        }) || (newest.is_none() && a.major_only);
        if a.outdated && (is_ignored(p) || (up_to_date && withheld.is_none())) {
            continue;
        }
        if (a.outdated || a.strict) && !up_to_date {
            outdated_found = true;
        }
        let mut row = Map::new();
        row.insert("name".into(), p.package.pretty_name.clone().into());
        row.insert(
            "direct-dependency".into(),
            cx.direct.contains(&p.package.name).into(),
        );
        if !json || !a.name_only {
            row.insert("homepage".into(), p.homepage().into());
            row.insert("source".into(), p.source_url().into());
        }
        if write_version {
            let mut version = p.full_pretty_version().into_owned();
            if !json {
                version = version.trim_start_matches('v').to_string();
            }
            row.insert("version".into(), version.into());
        }
        if write_release_date {
            let date = released(p);
            let age = date.as_deref().and_then(|d| release_age(d, now));
            row.insert("release-age".into(), age.unwrap_or_default().into());
            row.insert("release-date".into(), date.unwrap_or_default().into());
        }
        if write_latest {
            latest_cells(&mut row, p, newest.as_ref(), withheld, json);
        }
        if write_description {
            row.insert("description".into(), p.description().into());
        }
        if a.path && !a.name_only {
            row.insert("path".into(), install_path(&cx, p).into());
        }
        let mut abandoned = Value::Bool(false);
        if let Some(l) = newest.as_ref().filter(|l| l.package.abandoned) {
            let replacement = l.data.get("abandoned").and_then(Value::as_str);
            let suggestion = replacement.map_or_else(
                || "No replacement was suggested".to_string(),
                |r| format!("Use {r} instead"),
            );
            row.insert(
                "warning".into(),
                format!(
                    "Package {} is abandoned, you should avoid using it. {suggestion}.",
                    p.package.pretty_name
                )
                .into(),
            );
            abandoned = replacement.map_or(Value::Bool(true), Value::from);
        }
        row.insert("abandoned".into(), abandoned);
        rows.push(row);
    }
    let exit = if a.strict && outdated_found {
        Exit::Failure
    } else {
        Exit::Success
    };

    if json {
        let mut out = Map::new();
        if !by_name.is_empty() {
            out.insert(
                kind.name().into(),
                rows.into_iter().map(Value::Object).collect(),
            );
        }
        println!("{}", crate::composer::encode_json(&Value::Object(out)));
    } else {
        print_rows(&rows, write_latest, a.outdated, a.direct);
    }
    Ok(exit)
}

/// `ShowCommand::getPackage` among the listed packages: those [`in_pool`] for `name` and `version`, and the one to
/// show: the last when no version is given, else the newest.
fn find<'v>(
    views: &[View<'v>],
    name: &str,
    version: Option<&str>,
) -> Result<Option<(View<'v>, Versions)>> {
    let name = name.to_ascii_lowercase();
    let constraint = version.map(constraint::parse).transpose()?;
    let mut matches: Vec<View> = vec![];
    for v in views {
        let p = v.package;
        if !in_pool(p, &name, constraint.as_ref()) {
            continue;
        }
        // A default branch's alias stands for the branch.
        let v = match p.alias_of {
            Some(_) if p.version == "9999999-dev" => {
                match views
                    .iter()
                    .find(|w| w.package.alias_of.is_none() && std::ptr::eq(w.data, v.data))
                {
                    Some(w) => *w,
                    None => *v,
                }
            }
            _ => *v,
        };
        matches.push(v);
    }
    let mut versions: Vec<(String, String)> = vec![];
    for m in &matches {
        if !versions
            .iter()
            .any(|(pretty, _)| *pretty == m.package.pretty_version)
        {
            versions.push((m.package.pretty_version.clone(), m.package.version.clone()));
        }
    }
    versions.sort_by(|x, y| compare(&y.1, &x.1).cmp(&0));
    let chosen = if version.is_none() {
        matches.last().copied()
    } else {
        matches
            .iter()
            .copied()
            .max_by(|x, y| compare(&x.package.version, &y.package.version).cmp(&0))
    };
    Ok(chosen.map(|c| (c, versions)))
}

/// A package's versions: each pretty version with its normalized one, the newest first.
type Versions = Vec<(String, String)>;

/// Whether `whatProvides(name, constraint)` returns `p` in the pool `getPackage` builds. For a package name the pool
/// holds only the packages of that name (`createPoolForPackage`); for a platform name it holds every package
/// (`createPoolWithAllPackages`), so one that provides or replaces the name counts too, when the asked constraint
/// meets the link's (`Pool::match`).
fn in_pool(p: &Package, name: &str, constraint: Option<&Constraint>) -> bool {
    if p.name == name {
        return constraint.is_none_or(|c| c.matches(&Constraint::exact(&p.version)));
    }
    is_platform(name)
        && (p.provides.iter().chain(&p.replaces))
            .any(|l| l.target == name && constraint.is_none_or(|c| c.matches(&l.constraint)))
}

/// The package `--all` or `--available` shows: one of the installed side's, or one a repository has.
enum Shown<'v> {
    Installed(View<'v>),
    Remote(Box<(Package, Map<String, Value>)>),
}

/// `ShowCommand::getPackage` with `--all` or `--available`, in the pool Composer builds for `name`: the installed
/// side's packages of that name first with `--all`, then the versions of the first repository that has it (for a
/// platform name, every package of every repository, see [`in_pool`]), each default branch's alias as its branch. Of those that match `version`, the one shown
/// is the last that is installed when no version is given, else the newest (an alias before its branch, else the
/// first). Also whether it counts as installed: the installed side has that name and version.
fn find_in_repositories<'v>(
    cx: &Context,
    installed: &[View<'v>],
    pooled: bool,
    name: &str,
    version: Option<&str>,
) -> Result<Option<(Shown<'v>, Versions, bool)>> {
    let name = name.to_ascii_lowercase();
    let constraint = version.map(constraint::parse).transpose()?;
    let (arena, found) = {
        let fetcher = fetcher(&cx.project.root, &cx.project.manifest)?;
        let global = crate::update::global_config()?;
        let env = |k: &str| pun_packages::env::var(k);
        let mut repos = repos::open_keeping(
            &cx.project.root,
            &cx.project.manifest,
            global.as_ref().and_then(|g| g.get("repositories")),
            &fetcher,
            &env,
            cx.project.lock.as_ref(),
        )?;
        let stabilities = Stabilities {
            minimum: pun_packages::resolver::package::stability_value("dev"),
            flags: HashMap::new(),
        };
        if is_platform(&name) {
            // `createPoolWithAllPackages`: every package of every repository.
            let (mut arena, mut found) = (vec![], vec![]);
            for (index, repo) in repos.iter_mut().enumerate() {
                let all = repo.all_packages(index, &mut arena);
                print_warnings(&fetcher);
                found.extend(all?);
            }
            (arena, found)
        } else {
            let loaded = load_remote(&mut repos, &[(name.clone(), Constraint::Any)], &stabilities);
            print_warnings(&fetcher);
            loaded?
        }
    };
    // The pool's packages of that name, in its order: a view of the installed side, or a package of the arena.
    let pool: Vec<(&Package, Option<View>, usize)> = (installed.iter().filter(|_| pooled))
        .map(|v| (v.package, Some(*v), 0))
        .chain(found.iter().map(|i| (&arena[*i], None, *i)))
        .filter(|(p, _, _)| in_pool(p, &name, constraint.as_ref()))
        .map(|(p, view, i)| match (p.alias_of, view) {
            // A default branch's alias stands for the branch.
            (Some(_), Some(v)) if p.version == "9999999-dev" => {
                let branch = (installed.iter())
                    .find(|w| w.package.alias_of.is_none() && std::ptr::eq(w.data, v.data));
                (
                    branch.map_or(p, |w| w.package),
                    Some(*branch.unwrap_or(&v)),
                    i,
                )
            }
            (Some(_), None) if p.version == "9999999-dev" => {
                let b = base(&arena, i);
                (&arena[b], None, b)
            }
            _ => (p, view, i),
        })
        .collect();
    let has = |p: &Package| {
        (installed.iter()).any(|v| v.package.name == p.name && v.package.version == p.version)
    };
    let mut versions: Versions = vec![];
    let mut chosen: Option<usize> = None;
    for (at, (p, _, _)) in pool.iter().enumerate() {
        if version.is_none() && has(p) {
            chosen = Some(at);
        }
        if !versions
            .iter()
            .any(|(pretty, _)| *pretty == p.pretty_version)
        {
            versions.push((p.pretty_version.clone(), p.version.clone()));
        }
    }
    // `DefaultPolicy::selectPreferredPackages`: the newest, an alias before its branch, else the first.
    if chosen.is_none() && !pool.is_empty() {
        let mut order: Vec<usize> = (0..pool.len()).collect();
        order.sort_by_key(|at| (pool[*at].0.alias_of.is_none(), *at));
        let policy = Policy::default();
        let mut best = order[0];
        for at in order.into_iter().skip(1) {
            if policy.version_compare(pool[at].0, pool[best].0, Op::Gt) {
                best = at;
            }
        }
        chosen = Some(best);
    }
    versions.sort_by(|x, y| compare(&y.1, &x.1).cmp(&0));
    Ok(chosen.map(|at| {
        let (p, view, i) = &pool[at];
        let counts = !is_platform(&p.name) && has(p);
        let shown = match view {
            Some(v) => Shown::Installed(*v),
            None => Shown::Remote(Box::new((arena[*i].clone(), arena[*i].data()))),
        };
        (shown, versions, counts)
    }))
}

/// The names `RepositoryFactory::defaultRepos` gives the repositories Composer reads without a project (the global
/// config's, and packagist.org unless that turns it off): a listed repository's URL without its scheme, else its key
/// (a `name` doesn't count); `2` is added while another has the name.
fn default_repository_names(project: &Project) -> Vec<String> {
    use pun_packages::manifest_edit::Php;
    let home = pun_packages::fetch::composer_dirs().map(|(home, _)| home);
    let config = pun_packages::composer_config::Config::of_project(
        &project.root,
        None,
        home.as_deref(),
        None,
        None,
        std::rc::Rc::new(pun_packages::env::var),
    );
    let (Php::Array(repos) | Php::Object(repos)) = config.repositories() else {
        return vec![];
    };
    let listed = |key: &str| key.parse::<u64>().is_ok_and(|n| n.to_string() == key);
    let mut names: Vec<String> = vec![];
    for (key, repo) in repos {
        let mut name = match repo.get("url") {
            Some(Php::Scalar(Value::String(url))) if listed(key) => {
                let scheme = RegexBuilder::new()
                    .caseless(true)
                    .build("^https?://")
                    .expect("valid pattern");
                match scheme.find(url.as_bytes()) {
                    Ok(Some(m)) => url[m.end()..].to_string(),
                    _ => url.clone(),
                }
            }
            _ => key.clone(),
        };
        while names.contains(&name) {
            name.push('2');
        }
        names.push(name);
    }
    names
}

/// `--major-only`, `--minor-only` and `--patch-only`.
struct Targets {
    major: bool,
    minor: bool,
    patch: bool,
}

/// `ShowCommand::findLatestPackage` for each package: the repositories asked once for all of them.
#[expect(
    clippy::too_many_lines,
    reason = "findLatestPackage's steps, for every package at once"
)]
fn latests(
    cx: &Context,
    packages: &[View],
    platform: &Repo,
    target: &Targets,
    ignore: &IgnorePlatform,
    cooldown: Option<&Filters>,
) -> Result<Vec<Found>> {
    static ZERO_MAJOR: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r"^((?:0\.)+)?(\d+)\.").expect("valid pattern"));
    static TRAILING_ZEROS: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r"(\.0)+$").expect("valid pattern"));
    let (minimum, flags) = root_stabilities(&cx.project.manifest)?;
    let detected: Vec<Map<String, Value>> = platform.packages().map(|v| v.data.clone()).collect();
    let platform = platform_constraints(&detected);
    let prefer_stable = cx.project.manifest.get("prefer-stable") == Some(&Value::Bool(true));
    let mut batch: Vec<(String, Constraint)> = vec![];
    // Each package's target constraint, or `None` when it has no candidate to look for.
    let mut targets: Vec<Option<Option<Constraint>>> = vec![];
    for p in packages {
        let version = p.package.version.as_str();
        let text: Option<String> = if version.starts_with("dev-") {
            if target.major {
                targets.push(None);
                continue;
            }
            Some(version.to_string())
        } else if target.minor {
            Some(format!("^{version}"))
        } else if target.patch {
            let mut trimmed = match TRAILING_ZEROS.find(version.as_bytes())? {
                Some(m) => version[..m.start()].to_string(),
                None => version.to_string(),
            };
            let needed = if trimmed.starts_with('0') { 4 } else { 3 };
            while trimmed.matches('.').count() + 1 < needed {
                trimmed.push_str(".0");
            }
            Some(format!("~{trimmed}"))
        } else if target.major {
            ZERO_MAJOR.captures(version.as_bytes())?.map(|c| {
                let zeros = c
                    .get(1)
                    .map_or("", |m| std::str::from_utf8(m.as_bytes()).unwrap_or(""));
                let first: u64 = std::str::from_utf8(&c[2])
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0);
                format!(">={zeros}{},<9999999-dev", first + 1)
            })
        } else {
            None
        };
        let constraint = text.as_deref().map(constraint::parse).transpose()?;
        // Only the versions that can be the answer are loaded: the target's, else those from the installed one up
        // (when the installed version meets the platform, no older one is ever picked).
        let loaded = match &constraint {
            Some(c) => c.clone(),
            // Without a target Composer looks at every version: only an older one can be the answer when the
            // installed one doesn't meet the platform (installed for another PHP), so only then are they loaded.
            None if best_candidate(
                std::slice::from_ref(p.package),
                &[0],
                &platform,
                ignore,
                &|_| false,
            )
            .chosen
            .is_none() =>
            {
                Constraint::Any
            }
            None => constraint::parse(&format!(">={version}"))?,
        };
        if !batch.iter().any(|(n, _)| *n == p.package.name) {
            batch.push((p.package.name.clone(), loaded));
        }
        targets.push(Some(constraint));
    }

    let fetcher = fetcher(&cx.project.root, &cx.project.manifest)?;
    let global = crate::update::global_config()?;
    let env = |k: &str| pun_packages::env::var(k);
    let mut repos = repos::open_keeping(
        &cx.project.root,
        &cx.project.manifest,
        global.as_ref().and_then(|g| g.get("repositories")),
        &fetcher,
        &env,
        cx.project.lock.as_ref(),
    )?;
    let stabilities = Stabilities {
        minimum,
        flags: flags.clone(),
    };
    let loaded = load_remote(&mut repos, &batch, &stabilities);
    print_warnings(&fetcher);
    let (arena, found) = loaded?;
    let required: Vec<Option<String>> = (repos.iter())
        .map(|r| r.published_time_required())
        .collect();
    let now = crate::composer::now();

    let mut out = vec![];
    for (p, t) in packages.iter().zip(targets) {
        let Some(t) = t else {
            out.push(Found::default());
            continue;
        };
        let name = &p.package.name;
        let mut candidates: Vec<usize> = (found.iter().copied())
            .filter(|i| {
                let c = &arena[*i];
                c.name == *name
                    && t.as_ref()
                        .is_none_or(|t| t.matches(&Constraint::exact(&c.version)))
            })
            .collect();
        let preferred = if prefer_stable {
            p.package.stability
        } else {
            flags.get(name).copied().unwrap_or(minimum)
        };
        // `findBestCandidate`: sorted, past the cooldown, then the platform.
        sort_candidates(&arena, &mut candidates, preferred);
        // `findLatestPackage`'s `showWarnings`: all with -v, else those about a version no newer than the installed
        // one, neither a branch.
        let installed = p.package.version.as_str();
        let verbose = crate::composer::verbose();
        let shown = |c: &Package| {
            verbose
                || (!c.version.starts_with("dev-")
                    && !installed.starts_with("dev-")
                    && compare(&c.version, installed) <= 0)
        };
        let (kept, withheld, cooled) = match cooldown {
            Some(c) => cooldown_candidates(&arena, &candidates, c, &required, now, &shown)?,
            None => (candidates, vec![], vec![]),
        };
        let best = best_candidate(&arena, &kept, &platform, ignore, &shown);
        for w in cooled.iter().chain(&best.warnings) {
            if w.first || verbose {
                eprintln!(" ! {}", sanitize(&w.text));
            }
        }
        let mut latest = best.chosen.map(|b| Pick::Found(base(&arena, b)));
        // Every newer version needs another platform: the installed one is the latest.
        if latest.is_none() && best.rejected {
            latest = Some(Pick::Installed);
        }
        let version_of = |pick: Pick| match pick {
            Pick::Found(i) => arena[i].version.as_str(),
            Pick::Installed => installed,
        };
        // The version the cooldown holds back: of those newer than the latest (or the installed one), the earliest
        // published.
        let mut held: Option<(usize, i64)> = None;
        if cooldown.is_some() && !installed.starts_with("dev-") {
            let baseline = match latest {
                Some(l) if compare(version_of(l), installed) > 0 => version_of(l),
                _ => installed,
            };
            let mut installed_held = false;
            for w in &withheld {
                let b = base(&arena, w.candidate);
                if arena[b].version == installed {
                    installed_held = true;
                }
                if compare(&arena[b].version, baseline) <= 0 {
                    continue;
                }
                if held.is_none_or(|(_, published)| w.published < published) {
                    held = Some((b, w.published));
                }
            }
            if installed_held && latest.is_none_or(|l| compare(version_of(l), installed) < 0) {
                latest = Some(Pick::Installed);
            }
        }
        let period = cooldown
            .and_then(Filters::cooldown_period)
            .unwrap_or_default();
        out.push(Found {
            latest: latest.map(|pick| match pick {
                Pick::Found(i) => Latest {
                    package: arena[i].clone(),
                    data: arena[i].data(),
                },
                Pick::Installed => Latest {
                    package: p.package.clone(),
                    data: p.data.clone(),
                },
            }),
            withheld: held.map(|(b, published)| Cooling {
                package: arena[b].clone(),
                data: arena[b].data(),
                available_in: available_in(published + period, now.0, now.1, false),
                short: available_in(published + period, now.0, now.1, true),
            }),
        });
    }
    Ok(out)
}

/// The latest version `findLatestPackage` settles on: one the repositories have, or the installed one.
#[derive(Clone, Copy)]
enum Pick {
    Found(usize),
    Installed,
}

/// The package an alias stands for.
fn base(arena: &[Package], mut i: usize) -> usize {
    while let Some(of) = arena[i].alias_of {
        i = of;
    }
    i
}

/// `ShowCommand::getUpdateStatus`.
fn update_status(latest: &View, package: &View) -> &'static str {
    if latest.full_pretty_version() == package.full_pretty_version() {
        return "up-to-date";
    }
    let version = &package.package.version;
    let constraint = if version.starts_with("dev-") {
        version.clone()
    } else {
        format!("^{version}")
    };
    let safe = constraint::parse(&constraint)
        .is_ok_and(|c| c.matches(&Constraint::exact(&latest.package.version)));
    if safe {
        "semver-safe-update"
    } else {
        "update-possible"
    }
}

/// `BasePackage::packageNamesToRegexp` for `--ignore`: any of the names, `*` matching anything; `None` for none.
fn names_regex(names: &[String]) -> Result<Option<Regex>> {
    if names.is_empty() {
        return Ok(None);
    }
    let alternatives: Vec<String> = (names.iter())
        .map(|n| pun_packages::php::preg_quote(&n.to_ascii_lowercase()).replace(r"\*", ".*"))
        .collect();
    Ok(Some(wildcard(&format!(
        "^(?:{})$",
        alternatives.join("|")
    ))?))
}

fn wildcard(pattern: &str) -> Result<Regex> {
    Ok(RegexBuilder::new().caseless(true).build(pattern)?)
}

/// A package's install path, as Composer resolves it (`null` for a metapackage, which has none).
fn install_path(cx: &Context, p: &View) -> Option<String> {
    if p.package.kind == "metapackage" {
        return None;
    }
    let path = match p.data.get("install-path").and_then(Value::as_str) {
        Some(relative) => cx.vendor.join("composer").join(relative),
        None => cx.vendor.join(&p.package.pretty_name),
    };
    Some(
        std::fs::canonicalize(&path)
            .map_or_else(|_| String::new(), |p| p.to_string_lossy().into_owned()),
    )
}

/// The release date of a package's `time`, in ISO 8601 with its offset, as `DateTimeInterface::ATOM` writes it.
fn released(p: &View) -> Option<String> {
    pun_packages::resolver::filters::atom(p.data.get("time")?)
}

/// `ShowCommand::getCooldownPolicyConfig`: `--cooldown-period`'s period in place of the policy's, blocking even when
/// the policy is off or doesn't block (0 turns it off), else the policy's when it blocks updates. The global config's
/// policy applies under the project's, as Composer merges the two.
fn cooldown_policy(project: &Project, period: Option<&str>) -> Result<Option<Filters>> {
    let global = crate::update::global_config()?;
    let config = project.manifest.get("config").and_then(Value::as_object);
    let merged = match global
        .as_ref()
        .and_then(|g| g.get("config"))
        .and_then(Value::as_object)
    {
        Some(g) => merge_config(g, config),
        None => config.cloned().unwrap_or_default(),
    };
    let env = |k: &str| pun_packages::env::var(k);
    let mut filters = Filters::from_config(Some(&merged), &env)?;
    if let Some(text) = period {
        // The duration's own error is the cause, as Composer chains it.
        let period = duration(Some(&Value::String(text.into()))).with_context(|| {
            format!(
                "Invalid --cooldown-period value \"{text}\", use an integer number of seconds or a duration like \"7 days\"."
            )
        })?;
        filters = filters.with_cooldown_period(period);
    }
    Ok(filters.cooldown_period().is_some().then_some(filters))
}

/// A row's latest version, as `ShowCommand` writes it: a version the cooldown holds back is shown when no other
/// update can be installed (`latest-status` `cooldown`), else said beside the latest one (`cooldown-latest`); the
/// text says how long is left.
fn latest_cells(
    row: &mut Map<String, Value>,
    p: &View,
    newest: Option<&View>,
    withheld: Option<&Cooling>,
    json: bool,
) {
    let installable = newest.is_some_and(|l| l.full_pretty_version() != p.full_pretty_version());
    let held = withheld.map(Cooling::view);
    let shown = match (withheld, installable) {
        (Some(_), false) => held,
        _ => newest.copied(),
    };
    let Some(shown) = shown else {
        row.insert("latest".into(), "[none matched]".into());
        row.insert("latest-status".into(), "up-to-date".into());
        return;
    };
    // Its place among the keys; the value, with the text's note, comes last.
    row.insert("latest".into(), Value::Null);
    let trimmed = |v: Cow<str>| {
        if json {
            v.into_owned()
        } else {
            v.trim_start_matches('v').to_string()
        }
    };
    let mut latest = trimmed(shown.full_pretty_version());
    row.insert(
        "latest-release-date".into(),
        released(&shown).unwrap_or_default().into(),
    );
    match withheld {
        Some(w) if !installable => {
            row.insert("latest-status".into(), "cooldown".into());
            row.insert(
                "cooldown-available-in".into(),
                w.available_in.clone().into(),
            );
            if !json {
                let _ = write!(latest, " ({} left)", w.short);
            }
        }
        _ => {
            row.insert("latest-status".into(), update_status(&shown, p).into());
            if let Some(w) = withheld {
                let held = trimmed(w.view().full_pretty_version());
                row.insert(
                    "cooldown-latest".into(),
                    w.view().full_pretty_version().into_owned().into(),
                );
                row.insert(
                    "cooldown-available-in".into(),
                    w.available_in.clone().into(),
                );
                if !json {
                    let _ = write!(latest, " ({held} in {})", w.short);
                }
            }
        }
    }
    row.insert("latest".into(), latest.into());
}

/// `ShowCommand`'s `release-age` of a release date (as [`released`] writes it) at `now`: `getRelativeTime`, an "ago"
/// read as "old", else "from" before it. `getRelativeTime` says "today" when the date in its own offset is today's
/// date (PHP's default timezone, UTC), else measures `DateTime::diff`.
fn release_age(released: &str, now: i64) -> Option<String> {
    let at = pun_packages::resolver::filters::timestamp(released)?;
    let (y, m, d, ..) = pun_packages::php::civil(now);
    let relative = if released.get(..10) == Some(format!("{y:04}-{m:02}-{d:02}").as_str()) {
        "today".to_string()
    } else {
        let diff = pun_packages::php::date_diff(at, now);
        let plural = |n: i64| if n > 1 { "s" } else { "" };
        if diff.days < 7 {
            "this week".into()
        } else if diff.days < 14 {
            "last week".into()
        } else if diff.m < 1 && diff.days < 31 {
            format!("{} weeks ago", diff.days / 7)
        } else if diff.y < 1 {
            format!("{} month{} ago", diff.m, plural(diff.m))
        } else {
            format!("{} year{} ago", diff.y, plural(diff.y))
        }
    };
    Some(match relative.strip_suffix(" ago") {
        Some(age) => format!("{age} old"),
        None => format!("from {relative}"),
    })
}

/// `(string) $package`: the name and the normalized version.
fn unique_name(p: &Package) -> String {
    format!("{}-{}", p.name, p.version)
}

/// `ShowCommand::generatePackageTree`: the package and each requirement, with the installed version and the
/// requirements of the installed package that meets it, down to a requirement already in the branch.
fn tree(package: &View, index: &TreeIndex) -> Value {
    let children = requirements(package.package, index, &[package.package.name.as_str()]);
    let mut tree = json!({
        "name": package.package.pretty_name,
        "version": package.package.pretty_version,
        "description": package.description(),
    });
    if !children.is_empty() {
        tree["requires"] = Value::Array(children);
    }
    tree
}

/// The listed packages by each name they have, worked out once for a tree.
struct TreeIndex<'v> {
    /// `getInstalledVersion`: the first package that is, provides or replaces a name, an alias as its package.
    installed: HashMap<&'v str, &'v str>,
    /// The packages of each name, and those providing or replacing a platform name.
    named: HashMap<&'v str, Vec<&'v Package>>,
}

impl<'v> TreeIndex<'v> {
    fn new(views: &[View<'v>]) -> TreeIndex<'v> {
        let mut index = TreeIndex {
            installed: HashMap::new(),
            named: HashMap::new(),
        };
        for v in views {
            let shown = match v.package.alias_of {
                Some(_) => (views.iter())
                    .find(|w| std::ptr::eq(w.data, v.data) && w.package.alias_of.is_none())
                    .map_or(v.package, |w| w.package),
                None => v.package,
            };
            for name in v.package.names(true) {
                index.installed.entry(name).or_insert(&shown.pretty_version);
                if name == v.package.name || is_platform(name) {
                    index.named.entry(name).or_default().push(v.package);
                }
            }
        }
        index
    }
}

fn requirements(package: &Package, index: &TreeIndex, branch: &[&str]) -> Vec<Value> {
    let mut links: Vec<&pun_packages::resolver::package::Link> = package.requires.iter().collect();
    links.sort_by(|x, y| x.target.cmp(&y.target));
    let mut out = vec![];
    for link in links {
        let target = link.target.as_str();
        let mut child = json!({"name": target, "version": link.pretty});
        if let Some(version) = index.installed.get(target) {
            child["installed"] = (*version).into();
        }
        if !branch.contains(&target) {
            let mut branch = branch.to_vec();
            branch.push(target);
            // For a platform name, Composer's pool holds every package, so a package providing it meets it too.
            let meets = (index.named.get(target).into_iter().flatten()).find(|p| {
                (p.name == target && link.constraint.matches(&Constraint::exact(&p.version)))
                    || (p.provides.iter().chain(&p.replaces))
                        .any(|l| l.target == target && link.constraint.matches(&l.constraint))
            });
            if let Some(m) = meets {
                let deeper = requirements(m, index, &branch);
                if !deeper.is_empty() {
                    child["requires"] = Value::Array(deeper);
                }
            }
        }
        out.push(child);
    }
    out
}

fn print_trees(trees: &[Value], json: bool) {
    if json {
        println!(
            "{}",
            crate::composer::encode_json(&json!({ "installed": trees }))
        );
        return;
    }
    let mut out = String::new();
    for t in trees {
        let _ = writeln!(
            out,
            "{} {} {}",
            t["name"].as_str().unwrap_or_default(),
            t["version"].as_str().unwrap_or_default(),
            t["description"]
                .as_str()
                .unwrap_or_default()
                .lines()
                .next()
                .unwrap_or_default()
        );
        branch(&mut out, t, "", &[t["name"].as_str().unwrap_or_default()]);
    }
    print!("{}", sanitize(&out));
}

fn branch(out: &mut String, node: &Value, prefix: &str, seen: &[&str]) {
    let children = node["requires"].as_array().map_or(&[][..], Vec::as_slice);
    for (i, child) in children.iter().enumerate() {
        let last = i + 1 == children.len();
        let name = child["name"].as_str().unwrap_or_default();
        let circular = if seen.contains(&name) {
            " (circular dependency aborted here)"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "{prefix}{}{name} {}{circular}",
            if last { "└──" } else { "├──" },
            child["version"].as_str().unwrap_or_default()
        );
        let mut seen = seen.to_vec();
        seen.push(name);
        branch(
            out,
            child,
            &format!("{prefix}{}", if last { "   " } else { "│  " }),
            &seen,
        );
    }
}

/// `printPackageInfoAsJson`'s fields for one package.
#[expect(
    clippy::too_many_lines,
    reason = "printPackageInfoAsJson's fields, in its order"
)]
fn details(
    cx: &Context,
    p: &View,
    versions: &[(String, String)],
    installed: bool,
    latest: Option<&Latest>,
    withheld: Option<&Cooling>,
) -> Map<String, Value> {
    let d = p.data;
    let mut out = Map::new();
    out.insert("name".into(), p.package.pretty_name.clone().into());
    out.insert("description".into(), p.description().into());
    out.insert(
        "keywords".into(),
        d.get("keywords")
            .filter(|k| k.is_array())
            .cloned()
            .unwrap_or(json!([])),
    );
    out.insert("type".into(), p.package.kind.clone().into());
    out.insert("homepage".into(), p.homepage().into());
    out.insert("names".into(), p.package.names(true).into());
    out.insert(
        "versions".into(),
        versions.iter().map(|v| v.0.clone()).collect(),
    );
    // `appendLicenses`: a license the SPDX list knows with its name and link.
    let licenses: Vec<Value> = (p.licenses().into_iter())
        .map(|id| match pun_packages::validate::spdx_license(id) {
            Some((name, spdx)) => json!({
                "name": name,
                "osi": id,
                "url": format!("https://spdx.org/licenses/{spdx}.html#licenseText"),
            }),
            None => id.into(),
        })
        .collect();
    if !licenses.is_empty() {
        out.insert("licenses".into(), licenses.into());
    }
    // `printPackageInfoAsJson`: a version the cooldown holds back is the latest when no update can be installed.
    let installable =
        latest.is_some_and(|l| l.view().full_pretty_version() != p.full_pretty_version());
    match (withheld, latest) {
        (Some(w), _) if !installable => {
            out.insert("latest".into(), w.package.pretty_version.clone().into());
            out.insert("latest-status".into(), "cooldown".into());
            out.insert(
                "cooldown-available-in".into(),
                w.available_in.clone().into(),
            );
        }
        (_, Some(l)) => {
            out.insert("latest".into(), l.package.pretty_version.clone().into());
            if let Some(w) = withheld {
                out.insert(
                    "cooldown-latest".into(),
                    w.package.pretty_version.clone().into(),
                );
                out.insert(
                    "cooldown-available-in".into(),
                    w.available_in.clone().into(),
                );
            }
        }
        _ => {}
    }
    for kind in ["source", "dist"] {
        if let Some(Value::Object(s)) = d.get(kind)
            && s.get("type").is_some_and(|t| !t.is_null())
        {
            out.insert(
                kind.into(),
                json!({"type": s.get("type"), "url": s.get("url"), "reference": s.get("reference")}),
            );
        }
    }
    if installed && p.package.origin != Origin::Root {
        match install_path(cx, p) {
            Some(path) if !path.is_empty() => {
                out.insert("path".into(), path.into());
            }
            Some(_) => {}
            None => {
                out.insert("path".into(), Value::Null);
            }
        }
        if let Some(date) = released(p) {
            out.insert("released".into(), date.into());
        }
    }
    let shown = latest.map_or(*p, Latest::view);
    if shown.package.abandoned {
        out.insert(
            "replacement".into(),
            shown.data.get("abandoned").and_then(Value::as_str).into(),
        );
    }
    for (key, field) in [("suggests", "suggest"), ("support", "support")] {
        if let Some(Value::Object(m)) = d.get(field)
            && !m.is_empty()
        {
            out.insert(key.into(), Value::Object(m.clone()));
        }
    }
    if let Some(Value::Object(autoload)) = d.get("autoload")
        && !autoload.is_empty()
    {
        let mut shown = Map::new();
        for (kind, rules) in autoload {
            match (kind.as_str(), rules) {
                ("psr-0" | "psr-4", Value::Object(rules)) => {
                    let psr: Map<String, Value> = (rules.iter())
                        .map(|(prefix, path)| {
                            let path = match path {
                                Value::String(s) if s.is_empty() => ".".into(),
                                Value::Null | Value::Bool(false) => ".".into(),
                                other => other.clone(),
                            };
                            let prefix = if prefix.is_empty() {
                                "*".to_string()
                            } else {
                                prefix.clone()
                            };
                            (prefix, path)
                        })
                        .collect();
                    shown.insert(kind.clone(), Value::Object(psr));
                }
                ("classmap", rules) => {
                    shown.insert("classmap".into(), rules.clone());
                }
                _ => {}
            }
        }
        out.insert("autoload".into(), Value::Object(shown));
    }
    if let Some(Value::Array(paths)) = d.get("include-path")
        && !paths.is_empty()
    {
        out.insert("include_path".into(), Value::Array(paths.clone()));
    }
    for (key, links) in [
        ("requires", &p.package.requires),
        ("devRequires", &p.package.dev_requires),
        ("provides", &p.package.provides),
        ("conflicts", &p.package.conflicts),
        ("replaces", &p.package.replaces),
    ] {
        if !links.is_empty() {
            let m: Map<String, Value> = (links.iter())
                .map(|l| (l.target.clone(), l.pretty.clone().into()))
                .collect();
            out.insert(key.into(), Value::Object(m));
        }
    }
    out
}

fn print_details(details: &Map<String, Value>) {
    let mut out = String::new();
    for (key, value) in details {
        match value {
            Value::Object(m) => {
                let _ = writeln!(out, "{key}");
                for (k, v) in m {
                    let v = v.as_str().map_or_else(|| v.to_string(), str::to_string);
                    let _ = writeln!(out, "  {k}  {v}");
                }
            }
            Value::Array(list) => {
                let items: Vec<Cow<str>> = (list.iter())
                    .map(|v| {
                        v.as_str()
                            .map_or_else(|| Cow::Owned(v.to_string()), Cow::Borrowed)
                    })
                    .collect();
                let _ = writeln!(out, "{key}: {}", items.join(", "));
            }
            Value::String(s) => {
                let _ = writeln!(out, "{key}: {s}");
            }
            // Composer prints `null` for a path only.
            Value::Null => {
                let _ = writeln!(out, "{key}: {}", if key == "path" { "null" } else { "" });
            }
            other => {
                let _ = writeln!(out, "{key}: {other}");
            }
        }
    }
    print!("{}", sanitize(&out));
}

/// The list in text: name, version, latest version with its status (`=` up to date, `!` semver-compatible update,
/// `~` breaking update), description, path; under `--latest`, the direct dependencies first.
fn print_rows(rows: &[Map<String, Value>], latest: bool, outdated: bool, direct: bool) {
    let cell = |r: &Map<String, Value>, k: &str| -> String {
        match r.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) if k == "path" => "null".into(),
            _ => String::new(),
        }
    };
    let width = |k: &str| {
        rows.iter()
            .map(|r| cell(r, k).chars().count())
            .max()
            .unwrap_or(0)
    };
    let (name, version, newest) = (width("name"), width("version"), width("latest") + 2);
    let age = width("release-age");
    let mut out = String::new();
    let line = |r: &Map<String, Value>, out: &mut String| {
        let mut l = format!("{:name$}", cell(r, "name"));
        if r.contains_key("version") {
            let _ = write!(l, "  {:version$}", cell(r, "version"));
        }
        if latest {
            let mark = match r.get("latest-status").and_then(Value::as_str) {
                Some("semver-safe-update") => "!",
                Some("update-possible") => "~",
                Some("cooldown") => "c",
                _ => "=",
            };
            let _ = write!(l, "  {:newest$}", format!("{mark} {}", cell(r, "latest")));
        }
        // `--sort-by-age`: how old the installed version is.
        if r.contains_key("release-age") {
            let _ = write!(l, "  {:age$}", cell(r, "release-age"));
        }
        if r.contains_key("description") {
            let _ = write!(
                l,
                "  {}",
                cell(r, "description").lines().next().unwrap_or_default()
            );
        }
        if r.contains_key("path") {
            let _ = write!(l, " {}", cell(r, "path"));
        }
        let _ = writeln!(out, "{}", l.trim_end());
        if let Some(w) = r.get("warning").and_then(Value::as_str) {
            let _ = writeln!(out, "  ⚠ {w}");
        }
    };
    if latest && !direct {
        for (title, is_direct) in [
            ("Direct dependencies:", true),
            ("Transitive dependencies:", false),
        ] {
            let group: Vec<&Map<String, Value>> = (rows.iter())
                .filter(|r| r.get("direct-dependency") == Some(&Value::Bool(is_direct)))
                .collect();
            let _ = writeln!(out, "{title}");
            if group.is_empty() {
                let _ = writeln!(out, "  Everything up to date");
            }
            for r in group {
                line(r, &mut out);
            }
        }
    } else if latest && outdated && rows.is_empty() {
        let _ = writeln!(out, "All your direct dependencies are up to date");
    } else {
        for r in rows {
            line(r, &mut out);
        }
    }
    print!("{}", sanitize(&out));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `release-age` as Composer 2.11.2's `ShowCommand::getRelativeTime` gives it at 2025-12-23 10:00 UTC (expected
    /// values from its code run in PHP 8.5 with that `now`): "today" by the date in the release's own offset, then
    /// `DateTime::diff`'s days, months and years.
    #[test]
    fn release_ages_as_composer() {
        let now = pun_packages::resolver::filters::timestamp("2025-12-23T10:00:00+00:00").unwrap();
        for (released, age) in [
            ("2025-12-23T01:00:00+00:00", "from today"),
            ("2025-12-22T23:30:00-02:00", "from this week"),
            ("2025-12-24T00:30:00+02:00", "from this week"),
            ("2025-12-17T10:00:00+00:00", "from this week"),
            ("2025-12-10T10:00:00+00:00", "from last week"),
            ("2025-12-02T10:00:00+00:00", "3 weeks old"),
            ("2025-11-23T10:00:00+00:00", "1 month old"),
            ("2025-11-22T10:00:00+00:00", "1 month old"),
            ("2025-10-01T10:00:00+00:00", "2 months old"),
            ("2025-01-01T10:00:00+00:00", "11 months old"),
            ("2024-12-23T10:00:00+00:00", "1 year old"),
            ("2022-06-01T10:00:00+00:00", "3 years old"),
        ] {
            assert_eq!(
                release_age(released, now).as_deref(),
                Some(age),
                "{released}"
            );
        }
    }

    #[test]
    fn release_dates_read_as_atom() {
        let date = |time: &str| {
            let data: Map<String, Value> = serde_json::from_value(json!({"time": time})).unwrap();
            let package = pun_packages::query::Repo::of(
                vec![serde_json::from_value(json!({"name": "a/b", "version": "1.0.0"})).unwrap()],
                Origin::Locked,
            )
            .unwrap();
            released(&View {
                package: package.packages().next().unwrap().package,
                data: &data,
            })
        };
        // Values from PHP's `(new DateTime($time, new DateTimeZone('UTC')))->format(DATE_ATOM)`.
        assert_eq!(
            date("2024-01-02T03:04:05+00:00").as_deref(),
            Some("2024-01-02T03:04:05+00:00")
        );
        assert_eq!(
            date("2024-01-02 03:04:05").as_deref(),
            Some("2024-01-02T03:04:05+00:00")
        );
        assert_eq!(
            date("2024-01-02T03:04:05Z").as_deref(),
            Some("2024-01-02T03:04:05+00:00")
        );
    }
}
