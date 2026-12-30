//! The packages a project has, for the commands that only read them (`licenses`, `show`, `depends`, ...): Composer's
//! local repository (`vendor/composer/installed.json`), its locked repository (composer.lock) and its root package,
//! loaded as the resolver loads a package, with each package's JSON kept beside it for the fields the commands print.

use crate::error::{Result, bail};
use crate::installed::Root;
use crate::lock::Lock;
use crate::resolver::package::Origin;
use crate::resolver::package::{Link, Package, alias_package, load_with};
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

/// A list of packages, in the order Composer's repository holds them: an aliased package after its alias.
#[derive(Default)]
pub struct Repo<'a> {
    /// Each package's JSON, as read.
    raw: Vec<Cow<'a, Map<String, Value>>>,
    /// The packages, aliases included.
    pub arena: Vec<Package>,
    /// For each package of `arena`, its JSON in `raw` (an alias shares its package's).
    raw_of: Vec<usize>,
    /// The packages of `arena` in the repository's order.
    pub list: Vec<usize>,
    /// installed.json's `dev-package-names`.
    pub dev_names: Vec<String>,
    /// Composer's warnings about the installed plugins it didn't load.
    pub warnings: Vec<String>,
}

/// What Composer reads, besides the vendor dir, when it opens a project's local repository: the root's composer.json
/// (its `allow-plugins` and requirements), its lock (which `allow-plugins` may need), and `--no-plugins`.
pub struct Local<'a> {
    pub manifest: &'a Map<String, Value>,
    pub lock_file: &'a Path,
    pub no_plugins: bool,
}

/// A package and its JSON.
#[derive(Clone, Copy)]
pub struct View<'r> {
    pub package: &'r Package,
    pub data: &'r Map<String, Value>,
}

impl<'a> Repo<'a> {
    /// Composer's local repository as `Factory::createComposer` leaves it: `vendor/composer/installed.json` (empty when
    /// it is missing), without the packages that aren't installed. Before it Composer's plugin manager reads
    /// `allow-plugins` (and, without any, the lock), and the plugins it loads decide where a package is installed.
    pub fn installed(vendor: &Path, local: &Local) -> Result<Repo<'static>> {
        let config = local.manifest.get("config").and_then(Value::as_object);
        let rules = crate::loaded_plugins::rules(config, local.lock_file)?;
        let path = vendor.join("composer/installed.json");
        let Ok(text) = std::fs::read(&path) else {
            return Ok(Repo::default());
        };
        let invalid = || {
            format!(
                "Invalid repository data in {}, packages could not be loaded",
                path.display()
            )
        };
        // `FilesystemRepository::initialize`: `JsonFile::read`'s error, which names jsonlint's exception.
        let json =
            crate::validate::parse_json(&text, Some(&path.to_string_lossy())).map_err(|e| {
                crate::error::Error::msg(format!(
                    "{}: [Seld\\JsonLint\\ParsingException] {e}",
                    invalid()
                ))
            })?;
        let (packages, dev_names) = match json {
            Value::Object(mut m) => {
                let names = (m.get("dev-package-names").and_then(Value::as_array))
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect();
                (m.remove("packages").unwrap_or(Value::Object(m)), names)
            }
            v => (v, vec![]),
        };
        // PHP reads an object as an array of its values, as it does a list.
        let packages = match packages {
            Value::Array(list) => list,
            Value::Object(m) => m.into_iter().map(|(_, p)| p).collect(),
            _ => bail!(
                "{}: [UnexpectedValueException] Could not parse package list from the repository",
                invalid()
            ),
        };
        let mut repo = Repo {
            dev_names,
            ..Repo::default()
        };
        for p in packages {
            let Value::Object(p) = p else {
                bail!("{}", invalid());
            };
            repo.push(Cow::Owned(p), Origin::Locked)?;
        }
        let any_plugin = if local.no_plugins {
            false
        } else {
            let root_requires: Vec<String> = ["require", "require-dev"]
                .iter()
                .filter_map(|k| local.manifest.get(*k).and_then(Value::as_object))
                .flat_map(|links| links.keys().map(|t| t.to_ascii_lowercase()))
                .collect();
            let optional = |id: usize| {
                (repo.raw[repo.raw_of[id]].get("extra")).and_then(|e| e.get("plugin-optional"))
                    == Some(&Value::Bool(true))
            };
            let (any, warnings) = crate::loaded_plugins::load(
                &repo.arena,
                &repo.list,
                &root_requires,
                &rules,
                optional,
            )?;
            repo.warnings = warnings;
            any
        };
        // `Factory::purgePackages`: a package whose directory is gone isn't installed (a metapackage has none). Its
        // directory is vendor/<name>, Composer's own installer's, unless a plugin loads: an installer plugin may have
        // put it where installed.json says.
        let installed: Vec<bool> = (repo.raw.iter())
            .map(|p| {
                let kind = p.get("type").and_then(Value::as_str);
                let recorded = p.get("install-path").and_then(Value::as_str);
                kind == Some("metapackage")
                    || match recorded.filter(|_| any_plugin) {
                        Some(path) => vendor.join("composer").join(path).exists(),
                        None => (p.get("name").and_then(Value::as_str))
                            .is_some_and(|n| vendor.join(n).exists()),
                    }
            })
            .collect();
        let Repo { list, raw_of, .. } = &mut repo;
        list.retain(|i| installed[raw_of[*i]]);
        Ok(repo)
    }

    /// A repository of these packages, such as the platform's.
    pub fn of(packages: Vec<Map<String, Value>>, origin: Origin) -> Result<Repo<'static>> {
        let mut repo = Repo::default();
        for p in packages {
            repo.push(Cow::Owned(p), origin)?;
        }
        Ok(repo)
    }

    /// Composer's locked repository: the lock's packages, with its dev packages when `dev`, and its root aliases.
    pub fn locked(lock: &'a Lock, dev: bool) -> Result<Repo<'a>> {
        // `Locker::getLockedRepository`.
        if dev && lock.dev_missing {
            bail!(
                "The lock file does not contain require-dev information, run install with the --no-dev option or delete it and run composer update to generate a new lock file."
            );
        }
        let mut repo = Repo::default();
        let dev_packages = if dev { &lock.packages_dev[..] } else { &[] };
        for p in lock.packages.iter().chain(dev_packages) {
            repo.push(Cow::Borrowed(&p.0), Origin::Locked)?;
        }
        let aliases = lock.settings.get("aliases").and_then(Value::as_array);
        for alias in aliases.into_iter().flatten() {
            let s = |k: &str| alias.get(k).and_then(Value::as_str).unwrap_or_default();
            let package = s("package").to_ascii_lowercase();
            // The last package of that name that isn't an alias, as Composer's `$packageByName` holds it.
            let of = (repo.list.iter().rev())
                .find(|i| repo.arena[**i].name == package && repo.arena[**i].alias_of.is_none());
            if let Some(&of) = of {
                let at = alias_package(
                    &mut repo.arena,
                    of,
                    s("alias_normalized").into(),
                    s("alias").into(),
                    true,
                );
                repo.raw_of.push(repo.raw_of[of]);
                repo.list.push(at);
            }
        }
        Ok(repo)
    }

    /// Adds a package and its branch alias, as Composer's `ArrayLoader` loads it.
    fn push(&mut self, data: Cow<'a, Map<String, Value>>, origin: Origin) -> Result<()> {
        source_and_dist(&data)?;
        let at = self.raw.len();
        let loaded = load_with(&data, Arc::from(""), origin, &mut self.arena)?;
        self.raw.push(data);
        self.raw_of.resize(self.arena.len(), at);
        self.list.extend(loaded);
        Ok(())
    }

    /// The packages in the repository's order.
    pub fn packages(&self) -> impl Iterator<Item = View<'_>> {
        self.list.iter().map(|i| self.view(*i))
    }

    pub fn view(&self, i: usize) -> View<'_> {
        View {
            package: &self.arena[i],
            data: &self.raw[self.raw_of[i]],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Composer's `RepositoryUtils::filterRequiredPackages`: the packages `requirer` requires, and theirs, through
    /// every name a package has (its own, what it provides and replaces), in the order they are reached.
    pub fn required_by(&self, requirer: &Package, dev: bool) -> Vec<usize> {
        let mut by_name: std::collections::HashMap<&str, Vec<usize>> =
            std::collections::HashMap::default();
        for (index, i) in self.list.iter().enumerate() {
            for name in self.arena[*i].names(true) {
                by_name.entry(name).or_default().push(index);
            }
        }
        let mut seen = vec![false; self.list.len()];
        let mut bucket = vec![];
        self.collect(requirer, dev, &by_name, &mut seen, &mut bucket);
        bucket
    }

    fn collect(
        &self,
        requirer: &Package,
        dev: bool,
        by_name: &std::collections::HashMap<&str, Vec<usize>>,
        seen: &mut [bool],
        bucket: &mut Vec<usize>,
    ) {
        let dev_requires = if dev { &requirer.dev_requires[..] } else { &[] };
        let mut matches: Vec<usize> = (requirer.requires.iter().chain(dev_requires))
            .flat_map(|l| {
                by_name
                    .get(l.target.as_str())
                    .into_iter()
                    .flatten()
                    .copied()
            })
            .collect();
        matches.sort_unstable();
        matches.dedup();
        for index in matches {
            if !seen[index] {
                seen[index] = true;
                let i = self.list[index];
                bucket.push(i);
                self.collect(&self.arena[i], false, by_name, seen, bucket);
            }
        }
    }
}

impl View<'_> {
    fn str(&self, key: &str) -> Option<&str> {
        self.data.get(key).and_then(Value::as_str)
    }

    fn reference(&self, kind: &str) -> Option<&str> {
        self.data.get(kind)?.get("reference")?.as_str()
    }

    /// The source's type, `""` when there is none.
    pub fn source_type(&self) -> &str {
        (self.data.get("source").and_then(|s| s.get("type")))
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    /// `BasePackage::getFullPrettyVersion()`: the pretty version, with the commit (its first 7 characters) for a dev
    /// version installed from git or hg, or from a dist alone.
    pub fn full_pretty_version(&self) -> Cow<'_, str> {
        let pretty = self.package.pretty_version.as_str();
        let kind = self.source_type();
        let dist = self.reference("dist").unwrap_or_default();
        if !self.package.is_dev()
            || (!matches!(kind, "hg" | "git") && (!kind.is_empty() || dist.is_empty()))
        {
            return Cow::Borrowed(pretty);
        }
        let reference = match self.reference("source") {
            Some(r) if !r.is_empty() => r,
            _ => match self.reference("dist") {
                Some(r) => r,
                None => return Cow::Borrowed(pretty),
            },
        };
        if reference.len() == 40 && kind != "svn" {
            Cow::Owned(format!("{pretty} {}", &reference[..7]))
        } else {
            Cow::Owned(format!("{pretty} {reference}"))
        }
    }

    /// The package's licenses: `license` as a list, a single one as a list of one, none when it is empty.
    pub fn licenses(&self) -> Vec<&str> {
        match self.data.get("license") {
            Some(Value::String(s)) if !s.is_empty() && s != "0" => vec![s.as_str()],
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        }
    }

    pub fn description(&self) -> Option<&str> {
        self.str("description")
    }

    pub fn homepage(&self) -> Option<&str> {
        self.str("homepage")
    }

    /// `PackageInfo::getViewSourceUrl`: `support.source`, else the source's URL.
    pub fn source_url(&self) -> Option<&str> {
        match self
            .data
            .get("support")
            .and_then(|s| s.get("source"))
            .and_then(Value::as_str)
        {
            Some(s) if !s.is_empty() => Some(s),
            _ => self.data.get("source")?.get("url")?.as_str(),
        }
    }

    /// The package's `suggest`: each suggested package with its reason, `self.version` read as the version.
    pub fn suggests(&self) -> impl Iterator<Item = (&str, &str)> {
        (self.data.get("suggest").and_then(Value::as_object))
            .into_iter()
            .flatten()
            .map(|(k, v)| {
                let reason = v.as_str().unwrap_or_default();
                if reason.trim() == "self.version" {
                    (k.as_str(), self.package.pretty_version.as_str())
                } else {
                    (k.as_str(), reason)
                }
            })
    }
}

/// The root package as Composer loads it: composer.json with the version `root` detected, its links and its
/// commit as the source and dist reference.
pub fn root_package(
    manifest: &Map<String, Value>,
    root: &Root,
) -> Result<(Package, Map<String, Value>)> {
    let mut data = Map::new();
    for key in [
        "name",
        "type",
        "require",
        "require-dev",
        "conflict",
        "provide",
        "replace",
        "license",
        "description",
        "homepage",
        "suggest",
        "support",
        "keywords",
        "autoload",
        "funding",
        "abandoned",
    ] {
        if let Some(v) = manifest.get(key) {
            data.insert(key.into(), v.clone());
        }
    }
    if !data.contains_key("name") {
        data.insert("name".into(), "__root__".into());
    }
    data.insert("version".into(), root.pretty_version.clone().into());
    data.insert("version_normalized".into(), root.version.clone().into());
    if let Some(commit) = &root.reference {
        let reference = serde_json::json!({"type": "", "url": "", "reference": commit});
        data.insert("source".into(), reference.clone());
        data.insert("dist".into(), reference);
    }
    let mut arena = vec![];
    let loaded = load_with(&data, Arc::from(""), Origin::Root, &mut arena)?;
    let at = *loaded.last().expect("the root package");
    Ok((arena.swap_remove(at), data))
}

/// The links of `kind` (`require`, `require-dev`, `provide`, `replace`, `conflict`) of a package.
pub fn links<'p>(p: &'p Package, kind: &str) -> &'p [Link] {
    match kind {
        "require" => &p.requires,
        "require-dev" => &p.dev_requires,
        "conflict" => &p.conflicts,
        "provide" => &p.provides,
        _ => &p.replaces,
    }
}

/// The root's minimum stability and the stability flags its requirements set (`dev-main`, `^1.0@beta`), as Composer's
/// `RootPackageLoader` reads them.
pub fn root_stabilities(
    manifest: &Map<String, Value>,
) -> Result<(u8, std::collections::HashMap<String, u8>)> {
    let minimum = crate::resolver::package::stability_value(
        manifest
            .get("minimum-stability")
            .and_then(Value::as_str)
            .unwrap_or("stable"),
    );
    let mut flags = indexmap::IndexMap::new();
    for kind in ["require", "require-dev"] {
        crate::resolver::stability_flags(
            &crate::resolver::links(manifest, kind),
            minimum,
            &mut flags,
        )?;
    }
    Ok((minimum, flags.into_iter().collect()))
}

/// Every version of `batch`'s packages the repositories have, aliases included, that `stabilities` accept, each
/// repository asked once for the whole batch: a package comes from the first repository that has its name, as
/// Composer's `RepositorySet::findPackages` takes it.
pub fn load_remote(
    repos: &mut [Box<dyn crate::resolver::pool::Repository + '_>],
    batch: &[(String, crate::constraint::Constraint)],
    stabilities: &crate::resolver::pool::Stabilities,
) -> Result<(Vec<Package>, Vec<usize>)> {
    let (mut arena, mut list) = (vec![], vec![]);
    let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut batch = batch.to_vec();
    for (index, repo) in repos.iter_mut().enumerate() {
        if batch.is_empty() {
            break;
        }
        let found = repo.load(
            index,
            &mut arena,
            &batch,
            stabilities,
            &crate::resolver::pool::Loaded::default(),
        )?;
        list.extend(
            found
                .packages
                .into_iter()
                .filter(|i| !taken.contains(&arena[*i].name)),
        );
        batch.retain(|(n, _)| !found.names.contains(n));
        taken.extend(found.names);
    }
    Ok((arena, list))
}

/// `VersionSelector::findBestCandidate`'s sort of `candidates` (one package's versions): a version less stable than
/// `preferred` after a more stable one, else the newer first.
pub fn sort_candidates(arena: &[Package], candidates: &mut [usize], preferred: u8) {
    let min = i32::from(preferred);
    candidates.sort_by(|a, b| {
        let (a, b) = (&arena[*a], &arena[*b]);
        let (ap, bp) = (i32::from(a.stability), i32::from(b.stability));
        if min < ap && bp < ap {
            return std::cmp::Ordering::Greater;
        }
        if (min < ap && ap < bp) || (min >= ap && min < bp) {
            return std::cmp::Ordering::Less;
        }
        crate::version::compare(&b.version, &a.version).cmp(&0)
    });
}

/// One row of `depends` or `prohibits`: a package, its link, and the rows of what leads to that package.
pub struct Relation<'r> {
    pub package: &'r Package,
    pub source: String,
    /// `requires`, `requires (for development)`, `replaces`, `conflicts`, or `does not require`.
    pub kind: &'static str,
    pub target: String,
    /// The link's constraint as written, with what is wrong with it for a requirement nothing can meet.
    pub pretty: String,
    /// What leads to the package: `None` where Composer stops (a package already in the branch, a conflict, a
    /// requirement that fails), else the rows (none without recursion).
    pub children: Option<Vec<Relation<'r>>>,
}

impl Relation<'_> {
    /// `(string) $link`, which a table shows once.
    pub fn key(&self) -> String {
        format!(
            "{} {} {} ({})",
            self.source, self.kind, self.target, self.pretty
        )
    }
}

fn relation<'r>(
    package: &'r Package,
    kind: &'static str,
    link: &Link,
    children: Option<Vec<Relation<'r>>>,
) -> Relation<'r> {
    Relation {
        package,
        source: package.name.clone(),
        kind,
        target: link.target.clone(),
        pretty: link.pretty.clone(),
        children,
    }
}

/// Composer's `InstalledRepository::getDependents`: the packages of `packages` (the root among them) that require,
/// replace or conflict with one of `needles`, or with `invert`, that keep the `constraint` version of them out.
#[expect(
    clippy::too_many_lines,
    reason = "InstalledRepository::getDependents, in its order"
)]
pub fn dependents<'r>(
    packages: &[&'r Package],
    needles: &[String],
    constraint: Option<&crate::constraint::Constraint>,
    invert: bool,
    recurse: bool,
    found: Option<&[String]>,
) -> Vec<Relation<'r>> {
    use crate::constraint::Constraint;
    let mut needles: Vec<String> = needles.iter().map(|n| n.to_ascii_lowercase()).collect();
    let found: Vec<String> = found.map_or_else(|| needles.clone(), <[String]>::to_vec);
    let root = packages.iter().copied().find(|p| p.origin == Origin::Root);
    let mut results = vec![];
    for &package in packages {
        let mut in_tree = found.clone();
        // `$links = requires (+ replaces) (+ the root's dev requires)`, each target once.
        let mut links: Vec<(&'static str, &Link)> =
            package.requires.iter().map(|l| ("requires", l)).collect();
        let add =
            |kind: &'static str, list: &'r [Link], links: &mut Vec<(&'static str, &'r Link)>| {
                for l in list {
                    if !links.iter().any(|(_, x)| x.target == l.target) {
                        links.push((kind, l));
                    }
                }
            };
        if !invert {
            add("replaces", &package.replaces, &mut links);
            let snapshot = needles.clone();
            for link in &package.replaces {
                for needle in &snapshot {
                    if package.name != *needle
                        || !constraint.is_none_or(|c| link.constraint.matches(c))
                    {
                        continue;
                    }
                    if in_tree.contains(&link.target) {
                        results.push(relation(package, "replaces", link, None));
                        continue;
                    }
                    in_tree.push(link.target.clone());
                    let children = if recurse {
                        dependents(
                            packages,
                            std::slice::from_ref(&link.target),
                            None,
                            false,
                            true,
                            Some(&in_tree),
                        )
                    } else {
                        vec![]
                    };
                    results.push(relation(package, "replaces", link, Some(children)));
                    needles.push(link.target.clone());
                }
            }
        }
        if package.origin == Origin::Root {
            add(
                "requires (for development)",
                &package.dev_requires,
                &mut links,
            );
        }
        for (kind, link) in &links {
            for needle in &needles {
                if link.target != *needle
                    || constraint.is_some_and(|c| link.constraint.matches(c) == invert)
                {
                    continue;
                }
                if in_tree.contains(&package.name) {
                    results.push(relation(package, kind, link, None));
                    continue;
                }
                in_tree.push(package.name.clone());
                let children = if recurse {
                    dependents(
                        packages,
                        std::slice::from_ref(&package.name),
                        None,
                        false,
                        true,
                        Some(&in_tree),
                    )
                } else {
                    vec![]
                };
                results.push(relation(package, kind, link, Some(children)));
            }
        }
        let conflicting = |link: &Link| {
            named(packages, &link.target)
                .filter(|p| link.constraint.matches(&Constraint::exact(&p.version)) == invert)
                .count()
        };
        if invert && needles.contains(&package.name) {
            for link in &package.conflicts {
                for _ in 0..conflicting(link) {
                    results.push(relation(package, "conflicts", link, None));
                }
            }
        }
        for link in &package.conflicts {
            if needles.contains(&link.target) {
                for _ in 0..conflicting(link) {
                    results.push(relation(package, "conflicts", link, None));
                }
            }
        }
        let wanted = invert
            && needles.contains(&package.name)
            && constraint.is_some_and(|c| c.matches(&Constraint::exact(&package.version)));
        if !wanted {
            continue;
        }
        'links: for link in &package.requires {
            if crate::version::is_platform(&link.target) {
                let meets = named(packages, &link.target)
                    .any(|p| link.constraint.matches(&Constraint::exact(&p.version)));
                if meets {
                    continue;
                }
                let description = match named(packages, &link.target).next() {
                    Some(p) => format!("but {} is installed", p.pretty_version),
                    None => "but it is missing".into(),
                };
                results.push(Relation {
                    pretty: format!("{} {description}", link.pretty),
                    ..relation(package, "requires", link, None)
                });
                continue;
            }
            for &p in packages {
                if !p.names(true).contains(&link.target.as_str()) {
                    continue;
                }
                let version = if link.target == p.name {
                    Constraint::exact(&p.version)
                } else {
                    (p.replaces.iter().chain(&p.provides))
                        .find(|l| l.target == link.target)
                        .map_or_else(|| Constraint::exact(&p.version), |l| l.constraint.clone())
                };
                if !link.constraint.matches(&version) {
                    results.push(relation(package, "requires", link, None));
                    if let Some(root) = root {
                        let root_links = root.requires.iter().map(|l| ("requires", l)).chain(
                            root.dev_requires
                                .iter()
                                .map(|l| ("requires (for development)", l)),
                        );
                        for (kind, r) in root_links {
                            if p.names(true).contains(&r.target.as_str())
                                && !r.constraint.matches(&link.constraint)
                            {
                                results.push(relation(root, kind, r, None));
                                continue 'links;
                            }
                        }
                        results.push(Relation {
                            package: root,
                            source: root.name.clone(),
                            kind: "does not require",
                            target: link.target.clone(),
                            pretty: format!("but {} is installed", p.pretty_version),
                            children: None,
                        });
                    }
                }
                continue 'links;
            }
        }
    }
    results
}

/// The packages named `name`.
fn named<'a, 'r>(
    packages: &'a [&'r Package],
    name: &'a str,
) -> impl Iterator<Item = &'r Package> + 'a {
    packages.iter().copied().filter(move |p| p.name == name)
}

/// `ArrayLoader::configureObject`'s checks, made as Composer loads a package (after its name and version, which
/// `load_with` asks for): a `source` needs a `type`, a `url` and a `reference`, a `dist` a `type` and a `url`, none of
/// them null.
fn source_and_dist(data: &Map<String, Value>) -> Result<()> {
    let (Some(name), Some(_)) = (
        data.get("name").and_then(Value::as_str),
        data.get("version"),
    ) else {
        return Ok(());
    };
    let checks: [(&str, &[&str], &str); 2] = [
        (
            "source",
            &["type", "url", "reference"],
            r#"{"type": ..., "url": ..., "reference": ...}"#,
        ),
        (
            "dist",
            &["type", "url"],
            r#"{"type": ..., "url": ..., "reference": ..., "shasum": ...}"#,
        ),
    ];
    for (key, needed, shape) in checks {
        let Some(value) = data.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        if !needed
            .iter()
            .all(|k| value.get(k).is_some_and(|v| !v.is_null()))
        {
            bail!(
                "Package {name}'s {key} key should be specified as {shape},\n{} given.",
                crate::php::json_compact(value)
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Composer 2.11.2's `findBestCandidate` sort (its comparator run with PHP's `usort` over these versions): at the
    /// preferred stability or better the newer first, then the less stable ones, each after a more stable one.
    #[test]
    fn sorts_candidates_as_composer() {
        let mut arena = vec![];
        for v in [
            "2.0.0-beta1",
            "1.5.0",
            "dev-main",
            "2.0.0-RC1",
            "1.4.0",
            "2.1.0-alpha1",
        ] {
            let data = json!({"name": "acme/a", "version": v});
            crate::resolver::package::load(
                data.as_object().unwrap().clone(),
                Origin::Root,
                &mut arena,
            )
            .unwrap();
        }
        for (preferred, expected) in [
            (
                "stable",
                [
                    "1.5.0",
                    "1.4.0",
                    "2.0.0-RC1",
                    "2.0.0-beta1",
                    "2.1.0-alpha1",
                    "dev-main",
                ],
            ),
            (
                "beta",
                [
                    "2.0.0-RC1",
                    "2.0.0-beta1",
                    "1.5.0",
                    "1.4.0",
                    "2.1.0-alpha1",
                    "dev-main",
                ],
            ),
            (
                "dev",
                [
                    "2.1.0-alpha1",
                    "2.0.0-RC1",
                    "2.0.0-beta1",
                    "1.5.0",
                    "1.4.0",
                    "dev-main",
                ],
            ),
        ] {
            let mut candidates: Vec<usize> = (0..arena.len()).collect();
            sort_candidates(
                &arena,
                &mut candidates,
                crate::resolver::package::stability_value(preferred),
            );
            let got: Vec<&str> = candidates
                .iter()
                .map(|&i| arena[i].pretty_version.as_str())
                .collect();
            assert_eq!(got, expected, "{preferred}");
        }
    }

    /// Composer 2.11.2's `ArrayLoader` on a package's `source` and `dist` (expected messages from the pinned
    /// composer.phar): each needs its keys set and not null, `source` checked first, the value shown as PHP's
    /// `json_encode` prints the decoded array; a null `source` or a `dist` without a `reference` is fine.
    #[test]
    fn checks_source_and_dist_as_composer() {
        let load = |extra: Value| {
            let mut data = json!({"name": "Acme/A", "version": "1.0.0"});
            data.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            Repo::of(vec![data.as_object().unwrap().clone()], Origin::Locked)
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        let source = r#"Package Acme/A's source key should be specified as {"type": ..., "url": ..., "reference": ...},"#;
        let dist = r#"Package Acme/A's dist key should be specified as {"type": ..., "url": ..., "reference": ..., "shasum": ...},"#;
        for (extra, want) in [
            (
                json!({"source": {"url": "https://x/a.git", "reference": "r"}}),
                Err(format!(
                    "{source}\n{{\"url\":\"https:\\/\\/x\\/a.git\",\"reference\":\"r\"}} given."
                )),
            ),
            (
                json!({"source": {"type": "git", "url": "https://x/a.git", "reference": null}}),
                Err(format!(
                    "{source}\n{{\"type\":\"git\",\"url\":\"https:\\/\\/x\\/a.git\",\"reference\":null}} given."
                )),
            ),
            (
                json!({"source": "git"}),
                Err(format!("{source}\n\"git\" given.")),
            ),
            (json!({"source": null}), Ok(())),
            (
                json!({"dist": {"url": "https://x/a.zip", "reference": "r"}}),
                Err(format!(
                    "{dist}\n{{\"url\":\"https:\\/\\/x\\/a.zip\",\"reference\":\"r\"}} given."
                )),
            ),
            (json!({"dist": {}}), Err(format!("{dist}\n[] given."))),
            (
                json!({"dist": {"type": "zip"}}),
                Err(format!("{dist}\n{{\"type\":\"zip\"}} given.")),
            ),
            (
                json!({"dist": {"type": "zip", "url": "https://x/a.zip"}}),
                Ok(()),
            ),
            (
                json!({"source": {"url": "u"}, "dist": {"url": "u"}}),
                Err(format!("{source}\n{{\"url\":\"u\"}} given.")),
            ),
        ] {
            assert_eq!(load(extra.clone()), want, "{extra}");
        }
        // The name and the version are asked for first.
        let without = |data: Value| {
            Repo::of(vec![data.as_object().unwrap().clone()], Origin::Locked)
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        assert_eq!(
            without(json!({"name": "Acme/A", "dist": {"url": "u"}})),
            Err("Package Acme/A has no version defined.".into())
        );
        assert_eq!(
            without(json!({"version": "1.0.0", "dist": {"url": "u"}})),
            Err(
                r#"Unknown package has no name defined ({"version":"1.0.0","dist":{"url":"u"}})."#
                    .into()
            )
        );
    }
}
