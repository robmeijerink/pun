//! `pun composer browse` (`home`): Composer 2.11.2's `HomeCommand`, which opens a package's repository URL (or with
//! --homepage its homepage) in the browser, or with --show prints it.

use crate::Exit;
use crate::composer::Globals;
use crate::install::{Project, Unloaded, fetcher, print_warnings, project_without_lock};
use anyhow::{Result, bail};
use pun_packages::constraint::Constraint;
use pun_packages::resolver::package::{Package, stability_value};
use pun_packages::resolver::pool::{Loaded, Repository, Stabilities};
use pun_packages::resolver::repos;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(clap::Args)]
pub(crate) struct BrowseArgs {
    /// The packages to browse to; without one, the root package.
    packages: Vec<String>,
    /// Open the homepage instead of the repository URL.
    #[arg(short = 'H', long)]
    homepage: bool,
    /// Only show the homepage or repository URL.
    #[arg(short = 's', long)]
    show: bool,
    #[command(flatten)]
    taken: crate::composer::Taken,
}

/// `pun composer browse`: each package looked up in the root package, then the installed packages, then the
/// repositories (those of the global config without a project), each in its order; the first version with a URL
/// `filter_var` takes is opened or shown. A package no repository has, or none with such a URL, makes it exit 1.
pub(crate) fn run(a: &BrowseArgs, globals: &Globals) -> Result<Exit> {
    let dir = globals.working_dir.as_ref();
    // `tryComposer`, as every Composer command runs it: JSON it can't read, or a refused environment, stops it; no
    // composer.json, or one Composer refuses, leaves the command without the project.
    let project = match project_without_lock(dir) {
        Ok(project) => Some(project),
        Err(e)
            if matches!(
                Unloaded::of(&e),
                Some(Unloaded::Missing | Unloaded::Refused)
            ) =>
        {
            None
        }
        Err(e) => return Err(e),
    };
    let mut names = a.packages.clone();
    if names.is_empty() {
        eprintln!("No package specified, opening homepage for the root package");
        let root = match &project {
            Some(project) => root_name(&project.manifest),
            None => root_name(&require_project(dir)?.manifest),
        };
        names.push(root);
    }
    let root = match &project {
        Some(p) => p.root.clone(),
        None => crate::install::bare_project(dir)?.root,
    };
    let empty = Map::new();
    let manifest = project.as_ref().map_or(&empty, |p| &p.manifest);
    let downloads = fetcher(&root, manifest)?;
    let global = crate::update::global_config()?;
    let env = |k: &str| pun_packages::env::var(k);
    let installed = match &project {
        Some(p) => Some(crate::composer::local_repository(p, a.taken.no_plugins)?),
        None => None,
    };
    // Composer's repositories, each opened once the lookup gets to it (as Composer initializes each only when it is
    // first asked), and the packages they load.
    let global_repositories = global.as_ref().and_then(|g| g.get("repositories"));
    let sources: Vec<&Value> = (global_repositories.into_iter())
        .chain(manifest.get("repositories"))
        .collect();
    let configs = repos::configs(&sources)?;
    let open_repository = |config: &Map<String, Value>| -> Result<Box<dyn Repository + '_>> {
        Ok(repos::open_one(&root, config, &downloads, &env, None)?)
    };
    let mut opened = vec![];
    let mut arena = vec![];
    let mut exit = Exit::Success;
    for name in &names {
        let wanted = name.to_ascii_lowercase();
        let mut exists = false;
        let mut url = None;
        // `RootPackageRepository`, then the local repository.
        if let Some(project) = &project
            && root_name(&project.manifest) == wanted
        {
            exists = true;
            url = url_of(&project.manifest, a.homepage, false);
        }
        if url.is_none()
            && let Some(installed) = &installed
        {
            for p in installed.packages().filter(|p| p.package.name == wanted) {
                exists = true;
                url = url_of(p.data, a.homepage, false);
                if url.is_some() {
                    break;
                }
            }
        }
        if url.is_none() {
            let mut repositories = Repositories {
                configs: &configs,
                opened: &mut opened,
                arena: &mut arena,
                open: &open_repository,
            };
            let (found, versions) = repositories.find(&wanted, a.homepage)?;
            exists |= found;
            url = versions;
        }
        match url {
            Some(url) if a.show => println!("{url}"),
            Some(url) => open(&url),
            None => {
                exit = Exit::Failure;
                if !exists {
                    eprintln!("Package {name} not found");
                }
                let what = if a.homepage {
                    "Invalid or missing homepage"
                } else {
                    "Invalid or missing repository URL"
                };
                eprintln!("{what} for {name}");
            }
        }
    }
    print_warnings(&downloads);
    Ok(exit)
}

/// The root package's name as Composer reads it: composer.json's, lowercase, else `__root__`.
fn root_name(manifest: &Map<String, Value>) -> String {
    (manifest.get("name").and_then(Value::as_str))
        .map_or_else(|| "__root__".into(), str::to_ascii_lowercase)
}

/// `requireComposer`: the project, or the error Composer stops with: `Factory::createComposer`'s where the file
/// `COMPOSER` names (else composer.json) isn't there, otherwise the one the project didn't load with.
fn require_project(dir: Option<&PathBuf>) -> Result<Project> {
    match project_without_lock(dir) {
        Err(e) if Unloaded::of(&e) == Some(Unloaded::Missing) => {
            let here = match dir {
                Some(d) => d.canonicalize()?,
                None => std::env::current_dir()?,
            };
            let file = pun_packages::paths::composer_file(&|k| pun_packages::env::var(k));
            let message = if file == "composer.json" || file == "./composer.json" {
                format!(
                    "Composer could not find a composer.json file in {}",
                    here.display()
                )
            } else {
                format!("Composer could not find the config file: {file}")
            };
            bail!(
                "{message}\nTo initialize a project, please create a composer.json file. See https://getcomposer.org/basic-usage"
            )
        }
        other => other,
    }
}

/// The repositories a lookup goes through: their configs, those opened so far (with what they loaded in `arena`,
/// which each keeps indices into), and how to open the next.
struct Repositories<'r, 'f> {
    configs: &'r [Map<String, Value>],
    opened: &'r mut Vec<Box<dyn Repository + 'f>>,
    arena: &'r mut Vec<Package>,
    open: Open<'r, 'f>,
}

/// How a repository's config is opened.
type Open<'r, 'f> = &'r dyn Fn(&Map<String, Value>) -> Result<Box<dyn Repository + 'f>>;

impl Repositories<'_, '_> {
    /// Each repository's `findPackages`, in their order, each opened as the lookup gets to it: whether any has the
    /// package, and the first URL of its versions, in the repository's order (an alias's being its package's).
    fn find(&mut self, name: &str, homepage: bool) -> Result<(bool, Option<String>)> {
        let every = Stabilities {
            minimum: stability_value("dev"),
            flags: HashMap::new(),
        };
        let batch = [(name.to_string(), Constraint::Any)];
        let mut exists = false;
        for (index, config) in self.configs.iter().enumerate() {
            if self.opened.len() == index {
                self.opened.push((self.open)(config)?);
            }
            let found =
                self.opened[index].load(index, self.arena, &batch, &every, &Loaded::new())?;
            // `PackageRepository` loads its packages through `ValidatingArrayLoader`.
            let validated = config.get("type").and_then(Value::as_str) == Some("package");
            for i in found
                .packages
                .into_iter()
                .filter(|&i| self.arena[i].name == name)
            {
                exists = true;
                let data = self.arena[self.arena[i].alias_of.unwrap_or(i)].data();
                if let Some(url) = url_of(&data, homepage, validated) {
                    return Ok((true, Some(url)));
                }
            }
        }
        Ok((exists, None))
    }
}

/// `handlePackage`'s URL: `support.source`, else the source's URL, or the homepage when there is neither (or with
/// --homepage); none unless `filter_var($url, FILTER_VALIDATE_URL)` takes it. A `validated` package's `support.source`
/// and `homepage` are as `ValidatingArrayLoader` leaves them: gone unless they are http or https URLs (`filterUrl`).
fn url_of<'a>(data: &'a Map<String, Value>, homepage: bool, validated: bool) -> Option<String> {
    let kept = |v: Option<&'a Value>| {
        v.filter(|v| !validated || v.as_str().is_some_and(pun_packages::validate::http_url))
    };
    let support = kept(data.get("support").and_then(|s| s.get("source"))).filter(|v| !v.is_null());
    let mut url = support.or_else(|| data.get("source").and_then(|s| s.get("url")));
    if homepage || !url.is_some_and(truthy) {
        url = kept(data.get("homepage"));
    }
    // `!$url || !filter_var(...)`: a URL that is no string, or that PHP reads as false, has no scheme to pass.
    match url {
        Some(Value::String(url)) if pun_packages::php::is_url(url) => Some(url.clone()),
        _ => None,
    }
}

/// PHP's truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !(s.is_empty() || s == "0"),
        Value::Array(a) => !a.is_empty(),
        Value::Bool(true) => true,
        // An object decodes to an array, which is false when empty.
        Value::Object(o) => !o.is_empty(),
    }
}

/// `openBrowser`: `xdg-open` where `which` finds it, else `open`, else Composer's line with the URL. What the opener
/// prints is kept, and its exit code left aside, as Composer's `ProcessExecutor` keeps them.
fn open(url: &str) {
    let opener = ["xdg-open", "open"].into_iter().find(|name| on_path(name));
    match opener {
        Some(opener) => {
            let _ = std::process::Command::new(opener)
                .arg(url)
                .stdin(std::process::Stdio::null())
                .output();
        }
        None => eprintln!("No suitable browser opening command found, open yourself: {url}"),
    }
}

/// `which <name>`: an executable file of that name in a directory of `PATH`.
fn on_path(name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            std::fs::metadata(dir.join(name))
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}
