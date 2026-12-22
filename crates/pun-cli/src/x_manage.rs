//! The commands of `pun x` that manage its installs and aliases: `list`, `update`, `clean`, `alias`, `aliases` and
//! `unalias`.

use crate::Exit;
use crate::x::{ALIASES, Target, Tool, install, installed_version, installs, resolve};
use anyhow::{Context, Result, bail};
use clap::Parser;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The first words that are these commands, not packages.
pub(crate) const COMMANDS: [&str; 6] = ["list", "update", "clean", "alias", "aliases", "unalias"];

/// How long after its last run `clean` keeps an install.
const UNUSED: Duration = Duration::from_hours(30 * 24);

#[derive(Parser)]
#[command(name = "punx", disable_help_subcommand = true)]
enum Manage {
    /// Show each install and its version
    List(Output),
    /// Update every install, or only those named
    Update {
        /// A package, an alias or a vendor.
        packages: Vec<String>,
        #[command(flatten)]
        output: Output,
    },
    /// Remove the installs not used in the last 30 days, or those of the packages named
    Clean {
        /// Remove every install.
        #[arg(long, conflicts_with = "packages")]
        all: bool,
        /// A package, or a package with its constraint for that install only.
        packages: Vec<String>,
        #[command(flatten)]
        output: Output,
    },
    /// Give a package a short name
    Alias {
        /// The package (`vendor/name` or `vendor/name:^1.2`) or its folder.
        package: String,
        /// The short name. Without one, it is the package's name after the slash.
        name: Option<String>,
        /// The command to run, when the package has several.
        #[arg(long)]
        command: Option<String>,
    },
    /// Show the aliases
    Aliases(Output),
    /// Remove one of your aliases
    Unalias { name: String },
}

#[derive(clap::Args)]
struct Output {
    /// Print JSON.
    #[arg(long)]
    json: bool,
}

pub(crate) fn run(args: &[String]) -> Result<Exit> {
    let args = std::iter::once("punx").chain(args.iter().map(String::as_str));
    match Manage::parse_from(args) {
        Manage::List(o) => list(o.json),
        Manage::Update { packages, output } => update(&packages, output.json),
        Manage::Clean {
            all,
            packages,
            output,
        } => clean(all, &packages, output.json),
        Manage::Alias {
            package,
            name,
            command,
        } => alias(&package, name, command),
        Manage::Aliases(o) => aliases(o.json),
        Manage::Unalias { name } => unalias(&name),
    }
}

/// An install as the spec that runs it.
fn spec(name: &str, constraint: &str) -> String {
    match constraint {
        "*" => name.to_string(),
        _ => format!("{name}:{constraint}"),
    }
}

/// Prints the rows with their first column padded to one width.
fn print_rows(rows: &[(String, String)]) {
    let width = rows.iter().map(|(s, _)| s.len()).max().unwrap_or(0);
    for (first, second) in rows {
        println!("{first:width$}  {second}");
    }
}

/// A directory a run is still installing into has no version yet and isn't listed.
fn list(json: bool) -> Result<Exit> {
    let found: Vec<_> = (installs()?.into_iter())
        .filter_map(|(name, constraint, dir)| {
            let version = installed_version(&dir, &name)?;
            Some((name, constraint, version))
        })
        .collect();
    if json {
        let rows = (found.iter())
            .map(|(n, c, v)| json!({ "package": n, "constraint": c, "version": v }))
            .collect();
        println!("{}", serde_json::Value::Array(rows));
    } else if found.is_empty() {
        println!("No packages are installed.");
    } else {
        let rows: Vec<_> = (found.into_iter())
            .map(|(n, c, v)| (spec(&n, &c), v))
            .collect();
        print_rows(&rows);
    }
    Ok(Exit::Success)
}

/// The installs an argument names: a vendor's, a package's, or with a constraint one of them.
enum Wanted {
    Vendor(String),
    Package(String, Option<String>),
}

impl Wanted {
    fn read(word: &str) -> Result<Wanted> {
        let (target, _) = resolve(word)?;
        let Target::Package(Tool { name, constraint }) = target else {
            bail!("{word} is a folder, which punx runs without installing it");
        };
        let pinned = constraint != "*" || word.contains([':', '@']);
        Ok(Wanted::Package(name, pinned.then_some(constraint)))
    }

    fn matches(&self, name: &str, constraint: &str) -> bool {
        match self {
            Wanted::Vendor(v) => name.split('/').next() == Some(v),
            Wanted::Package(n, c) => n == name && c.as_ref().is_none_or(|c| c == constraint),
        }
    }
}

fn update(packages: &[String], json: bool) -> Result<Exit> {
    let installs = installs()?;
    let mut wanted = vec![];
    for word in packages {
        let vendor = Wanted::Vendor(word.to_ascii_lowercase());
        let is_vendor = installs.iter().any(|(n, c, _)| vendor.matches(n, c));
        let one = match Wanted::read(word) {
            Ok(one) => one,
            Err(_) if is_vendor => vendor,
            Err(e) => return Err(e),
        };
        if !installs.iter().any(|(n, c, _)| one.matches(n, c)) {
            bail!("{word} has no install to update: `punx list` shows them");
        }
        wanted.push(one);
    }
    let (mut rows, mut data, mut failed) = (vec![], vec![], 0);
    for (name, constraint, dir) in installs {
        if !wanted.is_empty() && !wanted.iter().any(|w| w.matches(&name, &constraint)) {
            continue;
        }
        let guard = std::fs::File::open(dir.join(".lock"));
        let _ = guard.as_ref().map(std::fs::File::lock);
        let from = installed_version(&dir, &name);
        let error = match install(&dir, &name, &constraint) {
            Ok(Exit::Success) => None,
            Ok(code) => Some(format!("the update was refused (exit {})", code as u8)),
            Err(e) => Some(format!("{e:#}")),
        };
        let to = installed_version(&dir, &name);
        failed += usize::from(error.is_some());
        let shown = |v: &Option<String>| v.clone().unwrap_or_else(|| "none".into());
        rows.push((
            spec(&name, &constraint),
            match &error {
                Some(e) => format!("failed: {e}"),
                None if from == to => format!("{} is the newest", shown(&to)),
                None => format!("{} -> {}", shown(&from), shown(&to)),
            },
        ));
        data.push(json!({
            "package": name, "constraint": constraint, "from": from, "to": to, "error": error,
        }));
    }
    if json {
        println!("{}", serde_json::Value::Array(data));
    } else if rows.is_empty() {
        println!("No packages are installed.");
    } else {
        print_rows(&rows);
    }
    Ok(if failed == 0 {
        Exit::Success
    } else {
        Exit::RunError
    })
}

/// Whether no run used the install in the last 30 days. A run sets the time of `.lock`; an install without one
/// goes by its composer.lock.
fn unused(dir: &Path) -> bool {
    let time = |file: &str| std::fs::metadata(dir.join(file)).and_then(|m| m.modified());
    (time(".lock").or_else(|_| time("composer.lock")))
        .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > UNUSED))
}

fn clean(all: bool, packages: &[String], json: bool) -> Result<Exit> {
    let wanted = (packages.iter())
        .map(|p| Wanted::read(p))
        .collect::<Result<Vec<_>>>()?;
    let (mut removed, mut kept) = (vec![], 0);
    for (name, constraint, dir) in installs()? {
        let remove = if wanted.is_empty() {
            all || unused(&dir)
        } else {
            wanted.iter().any(|w| w.matches(&name, &constraint))
        };
        if !remove {
            kept += 1;
            continue;
        }
        if let Ok(guard) = std::fs::File::open(dir.join(".lock")) {
            let _ = guard.lock();
        }
        std::fs::remove_dir_all(&dir).with_context(|| format!("can't remove {}", dir.display()))?;
        let package_dir = dir.parent();
        let _ = package_dir.map(std::fs::remove_dir);
        let _ = package_dir.and_then(Path::parent).map(std::fs::remove_dir);
        removed.push(json!({ "package": name, "constraint": constraint }));
    }
    if json {
        println!("{}", json!({ "removed": removed, "kept": kept }));
        return Ok(Exit::Success);
    }
    let s = |n: usize| if n == 1 { "" } else { "s" };
    println!("Removed {} install{}.", removed.len(), s(removed.len()));
    if wanted.is_empty() && kept > 0 {
        println!(
            "Kept {kept} install{} used in the last 30 days: `punx clean --all` removes every install.",
            s(kept)
        );
    }
    Ok(Exit::Success)
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct Alias {
    /// `vendor/name`, `vendor/name:<constraint>` or a folder's absolute path.
    pub(crate) package: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) command: Option<String>,
}

/// The user's aliases file: `$XDG_CONFIG_HOME/pun/aliases.json`, else `~/.config/pun/aliases.json`. It isn't in the
/// cache, which can be deleted at any time.
fn aliases_file() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    let config = (env("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| Some(PathBuf::from(env("HOME")?).join(".config")))?;
    Some(config.join("pun/aliases.json"))
}

fn user_aliases() -> Result<BTreeMap<String, Alias>> {
    let Some(path) = aliases_file() else {
        return Ok(BTreeMap::new());
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            serde_json::from_str(&text).with_context(|| format!("invalid {}", path.display()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e).with_context(|| format!("can't read {}", path.display())),
    }
}

pub(crate) fn user_alias(name: &str) -> Result<Option<Alias>> {
    Ok(user_aliases()?.remove(name))
}

fn save(aliases: &BTreeMap<String, Alias>) -> Result<()> {
    let path = aliases_file().context("HOME is not set; set XDG_CONFIG_HOME")?;
    let dir = path.parent().expect("the file is in a directory");
    let tmp = dir.join(format!(".aliases-{}.tmp", std::process::id()));
    let text = serde_json::to_string_pretty(aliases).expect("strings serialize");
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&tmp, text + "\n"))
        .and_then(|()| std::fs::rename(&tmp, &path))
        .with_context(|| format!("can't write {}", path.display()))
}

fn alias(package: &str, name: Option<String>, command: Option<String>) -> Result<Exit> {
    let (target, own) = resolve(package)?;
    let (package, short) = match target {
        Target::Folder(dir) => {
            let short = dir.file_name().map(|n| n.to_string_lossy().into_owned());
            (dir.to_string_lossy().into_owned(), short)
        }
        Target::Package(Tool { name, constraint }) => {
            let short = name.rsplit('/').next().map(String::from);
            (spec(&name, &constraint), short)
        }
    };
    let name = (name.or(short).unwrap_or_default()).to_ascii_lowercase();
    let valid = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && (name.bytes()).all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'));
    if !valid {
        bail!("`{name}` can't be an alias: use letters, digits, `.`, `_` and `-`");
    }
    if COMMANDS.contains(&name.as_str()) {
        bail!("`{name}` can't be an alias: `punx {name}` is a command");
    }
    let mut all = user_aliases()?;
    let command = command.or(own);
    let done = format!("punx {name} now runs {package}.");
    all.insert(name, Alias { package, command });
    save(&all)?;
    println!("{done}");
    Ok(Exit::Success)
}

fn aliases(json: bool) -> Result<Exit> {
    let own = user_aliases()?;
    let built_in = (ALIASES.iter())
        .filter(|(name, ..)| !own.contains_key(*name))
        .map(|(name, package, command)| {
            let alias = Alias {
                package: (*package).to_string(),
                command: Some((*command).to_string()),
            };
            ((*name).to_string(), alias, true)
        });
    let all: Vec<_> = (own.iter())
        .map(|(name, alias)| (name.clone(), alias.clone(), false))
        .chain(built_in)
        .collect();
    if json {
        let rows = (all.iter())
            .map(|(name, a, built_in)| {
                json!({ "name": name, "package": a.package, "command": a.command, "built_in": built_in })
            })
            .collect();
        println!("{}", serde_json::Value::Array(rows));
    } else {
        let rows: Vec<_> = (all.into_iter())
            .map(|(name, a, built_in)| {
                let note = if built_in { "  (built in)" } else { "" };
                (name, format!("{}{note}", a.package))
            })
            .collect();
        print_rows(&rows);
    }
    Ok(Exit::Success)
}

fn unalias(name: &str) -> Result<Exit> {
    let mut all = user_aliases()?;
    if all.remove(&name.to_ascii_lowercase()).is_none() {
        bail!("`{name}` is not one of your aliases: `punx aliases` shows them");
    }
    save(&all)?;
    println!("Removed the alias {name}.");
    Ok(Exit::Success)
}
