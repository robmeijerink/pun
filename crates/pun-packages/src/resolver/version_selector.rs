//! Composer 2.11.2's `VersionSelector::findBestCandidate` as `create-project` calls it: the newest version of one
//! package that the repositories have at the stability asked for, whose platform requirements the platform meets.

use super::package::{Package, stability_value};
use super::pool::{Loaded, Repository, Stabilities};
use crate::constraint::Constraint;
use crate::error::{Result, bail};
use crate::version::{IgnorePlatform, compare, is_platform, normalize};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// The versions of one package the repositories have, and what they were loaded into.
pub struct Candidates {
    pub arena: Vec<Package>,
    /// Indexes into `arena`, newest first.
    pub found: Vec<usize>,
}

/// `RepositorySet::findPackages` with a set whose minimum stability is `stability` and no flags: the versions of
/// `name` that match `constraint` (all of them without one), from the first repository that has the name at all, as
/// Composer stops there. `stability` is a name Composer's `STABILITIES` holds (`stable`, `RC`, `beta`, `alpha`,
/// `dev`).
///
/// Then `findBestCandidate`'s sort, newest first. Its comparator also puts a version less stable than the stability
/// asked for after a more stable one, but none such reaches it here: the set only loads versions at least as stable.
pub fn find_packages(
    repos: &mut [Box<dyn Repository + '_>],
    name: &str,
    constraint: Option<&Constraint>,
    stability: &str,
) -> Result<Candidates> {
    let stabilities = Stabilities {
        minimum: stability_value(stability),
        flags: HashMap::new(),
    };
    let batch = [(
        name.to_string(),
        constraint.cloned().unwrap_or(Constraint::Any),
    )];
    let mut arena = vec![];
    let mut found = vec![];
    for (index, repo) in repos.iter_mut().enumerate() {
        let loaded = repo.load(index, &mut arena, &batch, &stabilities, &Loaded::new())?;
        found.extend(loaded.packages);
        if loaded.names.iter().any(|n| n == name) {
            break;
        }
    }
    // PHP's `usort` is stable since 8.0, as `sort_by` is.
    found.sort_by(|&a, &b| compare(&arena[b].version, &arena[a].version).cmp(&0));
    Ok(Candidates { arena, found })
}

/// The platform's packages (`platform::detect`'s, the overrides of `config.platform` included) as `VersionSelector`
/// holds them: each name with the version it has, as an `==` constraint.
#[derive(Default)]
pub struct Platform(HashMap<String, Vec<Constraint>>);

pub fn platform_constraints(platform: &[Map<String, Value>]) -> Platform {
    let mut out: HashMap<String, Vec<Constraint>> = HashMap::new();
    for package in platform {
        let field = |k: &str| package.get(k).and_then(Value::as_str).unwrap_or_default();
        let version = normalize(field("version")).unwrap_or_else(|_| field("version").to_string());
        (out.entry(field("name").to_ascii_lowercase()).or_default())
            .push(Constraint::exact(&version));
    }
    Platform(out)
}

/// A warning of `findBestCandidate`: the candidate it is about, its text, and whether it is the first for that
/// package (and requirement), which Composer shows without `-v`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub candidate: usize,
    pub text: String,
    pub first: bool,
}

/// What `findBestCandidate` picks from `found` (one package's versions in `arena`, newest first): the newest whose
/// platform requirements (those `ignore` doesn't leave out) the platform meets, unchecked when `ignore` leaves out
/// all of them or the platform has no packages; the package an alias stands for. With it, Composer's warning for each
/// newer version passed over that `shown` lets through (`$showWarnings`), in order: the first for a package and
/// requirement among those is the one Composer writes without `-v`.
pub fn best_candidate(
    arena: &[Package],
    found: &[usize],
    platform: &Platform,
    ignore: &IgnorePlatform,
    shown: &dyn Fn(&Package) -> bool,
) -> Best {
    let mut rejected = false;
    let mut warnings = vec![];
    let mut seen = vec![];
    let mut warned: Vec<(&str, &str)> = vec![];
    let mut chosen = None;
    for &i in found {
        if *ignore == IgnorePlatform::All || platform.0.is_empty() {
            chosen = Some(i);
            break;
        }
        let package = &arena[i];
        let mut skip = false;
        for link in &package.requires {
            // `--ignore-platform-req=name+` accepts a version above the constraint's upper bound.
            let Some(constraint) = (is_platform(&link.target))
                .then(|| ignore.filter_constraint(&link.target, &link.constraint))
                .flatten()
            else {
                continue;
            };
            let reason = match platform.0.get(&link.target) {
                Some(provided) if provided.iter().any(|p| constraint.matches(p)) => continue,
                Some(_) => "is not satisfied by your platform",
                None => "is missing from your platform",
            };
            let latest = if seen.contains(&package.name) {
                ""
            } else {
                "'s latest version"
            };
            seen.push(package.name.clone());
            skip = true;
            if !shown(package) {
                continue;
            }
            let first = !warned.contains(&(&package.name, &link.target));
            warned.push((&package.name, &link.target));
            let text = format!(
                "Cannot use {}{latest} {} as it requires {} {} which {reason}.",
                package.pretty_name, package.pretty_version, link.target, link.pretty
            );
            warnings.push(Warning {
                candidate: i,
                text,
                first,
            });
        }
        if !skip {
            chosen = Some(i);
            break;
        }
        rejected = true;
    }
    Best {
        chosen: chosen.map(|i| arena[i].alias_of.unwrap_or(i)),
        warnings,
        rejected,
    }
}

/// What `findBestCandidate` settles on: the version (the package an alias stands for), the warnings, and whether it
/// passed a version over for the platform (`getPlatformRejectedCandidates`), shown or not.
#[derive(Debug)]
pub struct Best {
    pub chosen: Option<usize>,
    pub warnings: Vec<Warning>,
    pub rejected: bool,
}

/// A version's `published-time` and `time`, read without the rest of its JSON.
fn release_times(package: &Package) -> (Option<i64>, Option<i64>) {
    #[derive(serde::Deserialize)]
    struct Times {
        #[serde(rename = "published-time")]
        published: Option<Value>,
        time: Option<Value>,
    }
    let times: Times =
        serde_json::from_str(&package.data).expect("the JSON a package was loaded from");
    let date = |v: Option<Value>| v.as_ref().and_then(crate::resolver::filters::date);
    (date(times.published), date(times.time))
}

/// A version the cooldown policy holds back, and when it was published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Withheld {
    pub candidate: usize,
    pub published: i64,
}

/// `VersionSelector::filterCooldownCandidates` over `found` (newest first) at `now` (with whether it has a fraction
/// of a second): the versions the cooldown leaves, those it holds back, and its warnings for those `shown` lets
/// through, none for a package a newer version of which it left; the first for a package is the one Composer writes
/// without `-v`. A dev version, or one the cooldown's `ignore` leaves out, passes. A version whose repository needs a
/// `published-time` it lacks stops the run: `required`, by repository index, names those repositories
/// (`published_time_required`).
pub fn cooldown_candidates(
    arena: &[Package],
    found: &[usize],
    filters: &crate::resolver::filters::Filters,
    required: &[Option<String>],
    (now, fraction): (i64, bool),
    shown: &dyn Fn(&Package) -> bool,
) -> Result<(Vec<usize>, Vec<Withheld>, Vec<Warning>)> {
    let Some(period) = filters.cooldown_period() else {
        return Ok((found.to_vec(), vec![], vec![]));
    };
    let (mut kept, mut withheld, mut warnings) = (vec![], vec![], vec![]);
    let (mut accepted, mut seen): (Vec<&str>, Vec<&str>) = (vec![], vec![]);
    for &i in found {
        let package = &arena[i];
        let target = &arena[package.alias_of.unwrap_or(i)];
        if target.is_dev() || filters.cooldown_ignored(target) {
            kept.push(i);
            accepted.push(&package.name);
            continue;
        }
        let (published, time) = release_times(target);
        // `assertPublishedTimeProvided`.
        if published.is_none()
            && let super::package::Origin::Repository(index) = target.origin
            && let Some(Some(repository)) = required.get(index)
        {
            bail!(
                "{} {} from {repository} has no published-time, so the cooldown policy configured in \"policy.cooldown\" cannot tell whether it is new or old. Make sure the repository provides publication times (run \"composer clear-cache\" if it only recently started to), or set \"require-published-time\": false on that repository to fall back to the package-supplied \"time\" field, which offers weaker protection.",
                target.pretty_name,
                target.pretty_version
            );
        }
        let date = published.or(time);
        let Some(date) = date.filter(|d| *d > now - period) else {
            kept.push(i);
            accepted.push(&package.name);
            continue;
        };
        withheld.push(Withheld {
            candidate: i,
            published: date,
        });
        if accepted.contains(&package.name.as_str()) {
            continue;
        }
        let first = !seen.contains(&package.name.as_str());
        seen.push(&package.name);
        if !shown(package) {
            continue;
        }
        let available = crate::resolver::filters::available_in(date + period, now, fraction, false);
        let source = if published.is_some() {
            ""
        } else {
            ", based on the package-supplied time field as the repository provides no published-time"
        };
        let text = format!(
            "Cannot use {}{} {} as it is still in the cooldown period configured in \"policy.cooldown\" (available in {available}{source}).",
            package.pretty_name,
            if first { "'s latest version" } else { "" },
            package.pretty_version
        );
        warnings.push(Warning {
            candidate: i,
            text,
            first,
        });
    }
    Ok((kept, withheld, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolver::filters::Filters;
    use crate::resolver::pool::ArrayRepository;
    use serde_json::json;

    fn repo(packages: &Value) -> Box<dyn Repository> {
        let list = packages.as_array().unwrap().iter();
        Box::new(ArrayRepository::of(
            list.map(|p| p.as_object().unwrap().clone()).collect(),
        ))
    }

    fn versions(c: &Candidates) -> Vec<&str> {
        c.found
            .iter()
            .map(|&i| c.arena[i].pretty_version.as_str())
            .collect()
    }

    /// Composer 2.11.2's `RepositorySet::findPackages`: the versions at the set's stability or more stable, newest
    /// first by `version_compare` (`1.10.0` after `1.9.0`); only the first repository that has the name counts.
    #[test]
    fn finds_packages_as_composer() {
        // A repository holds the arena indexes of its first load: each find gets repositories of its own.
        let repos = || {
            vec![
                repo(&json!([{"name": "acme/other", "version": "9.0.0"}])),
                repo(&json!([
                    {"name": "acme/app", "version": "1.9.0"},
                    {"name": "acme/app", "version": "1.10.0"},
                    {"name": "acme/app", "version": "2.0.0-beta1"},
                    {"name": "acme/app", "version": "2.0.0-RC1"},
                ])),
                repo(&json!([{"name": "acme/app", "version": "3.0.0"}])),
            ]
        };
        let stable = find_packages(&mut repos(), "acme/app", None, "stable").unwrap();
        assert_eq!(versions(&stable), ["1.10.0", "1.9.0"]);
        let beta = find_packages(&mut repos(), "acme/app", None, "beta").unwrap();
        assert_eq!(
            versions(&beta),
            ["2.0.0-RC1", "2.0.0-beta1", "1.10.0", "1.9.0"]
        );
        let constraint = crate::constraint::parse("<1.10").unwrap();
        let below = find_packages(&mut repos(), "acme/app", Some(&constraint), "stable").unwrap();
        assert_eq!(versions(&below), ["1.9.0"]);
        let none = find_packages(&mut repos(), "acme/nope", None, "stable").unwrap();
        assert!(none.found.is_empty());
    }

    /// Composer 2.11.2's platform check: a version whose `php` requirement the platform's PHP doesn't meet, or which
    /// requires an extension the platform lacks, is passed over with a warning, the first one "latest version", shown
    /// without `-v` only the first time for that package and requirement; an ignored requirement doesn't count, and
    /// with every requirement ignored the newest version is taken unchecked.
    #[test]
    fn passes_over_versions_the_platform_cannot_install() {
        let mut repos = vec![repo(&json!([
            {"name": "Acme/App", "version": "3.0.0", "require": {"php": ">=9.0"}},
            {"name": "Acme/App", "version": "2.5.0", "require": {"php": ">=9.0"}},
            {"name": "Acme/App", "version": "2.0.0", "require": {"ext-missing": "*", "php": ">=8.0"}},
            {"name": "Acme/App", "version": "1.0.0", "require": {"php": ">=8.0"}},
        ]))];
        let candidates = find_packages(&mut repos, "acme/app", None, "stable").unwrap();
        let platform = platform_constraints(&[json!({"name": "php", "version": "8.5.4"})
            .as_object()
            .unwrap()
            .clone()]);
        let picked = |ignore: &IgnorePlatform| {
            let Best {
                chosen, warnings, ..
            } = best_candidate(
                &candidates.arena,
                &candidates.found,
                &platform,
                ignore,
                &|_| true,
            );
            let warnings: Vec<(String, bool)> =
                warnings.into_iter().map(|w| (w.text, w.first)).collect();
            (
                chosen.map(|i| candidates.arena[i].pretty_version.clone()),
                warnings,
            )
        };
        assert_eq!(
            picked(&IgnorePlatform::default()),
            (
                Some("1.0.0".into()),
                vec![
                    ("Cannot use Acme/App's latest version 3.0.0 as it requires php >=9.0 which is not satisfied by your platform.".to_string(), true),
                    ("Cannot use Acme/App 2.5.0 as it requires php >=9.0 which is not satisfied by your platform.".to_string(), false),
                    ("Cannot use Acme/App 2.0.0 as it requires ext-missing * which is missing from your platform.".to_string(), true),
                ]
            )
        );
        assert_eq!(
            picked(&IgnorePlatform::new(
                vec!["ext-*".into(), "php".into()],
                false
            )),
            (Some("3.0.0".into()), vec![])
        );
        assert_eq!(picked(&IgnorePlatform::All), (Some("3.0.0".into()), vec![]));
        let empty = find_packages(&mut [], "acme/nope", None, "stable").unwrap();
        assert_eq!(
            best_candidate(
                &empty.arena,
                &empty.found,
                &platform,
                &IgnorePlatform::All,
                &|_| true
            )
            .chosen,
            None
        );
        // `$showWarnings` picks what Composer writes: a warning it leaves out isn't the first, though its version
        // still counts as seen; a version passed over is rejected whether its warning is shown or not.
        let gated = |ignore: &IgnorePlatform, shown: &dyn Fn(&Package) -> bool| {
            let best = best_candidate(
                &candidates.arena,
                &candidates.found,
                &platform,
                ignore,
                shown,
            );
            let warnings: Vec<(String, bool)> = (best.warnings.into_iter())
                .map(|w| (w.text, w.first))
                .collect();
            (warnings, best.rejected)
        };
        assert_eq!(
            gated(&IgnorePlatform::default(), &|p| p.version != "3.0.0.0"),
            (
                vec![
                    ("Cannot use Acme/App 2.5.0 as it requires php >=9.0 which is not satisfied by your platform.".to_string(), true),
                    ("Cannot use Acme/App 2.0.0 as it requires ext-missing * which is missing from your platform.".to_string(), true),
                ],
                true
            )
        );
        assert_eq!(
            gated(&IgnorePlatform::default(), &|_| false),
            (vec![], true)
        );
        assert_eq!(gated(&IgnorePlatform::All, &|_| true), (vec![], false));
    }

    /// Composer 2.11.2's `filterCooldownCandidates` with a week's cooldown at 2025-12-23 10:00 UTC (a fraction of a
    /// second past it): a version from within the week is held back with a warning, the first "latest version",
    /// telling which date it went by; none once an older version of the package passed. A version without a date
    /// passes, as do a branch and a version the policy's `ignore` leaves out; a version a Composer repository should
    /// have dated (`require-published-time`) stops the run; `shown` picks the warnings written.
    #[test]
    fn holds_back_versions_in_the_cooldown_as_composer() {
        let at = |s: &str| crate::resolver::filters::timestamp(s).unwrap();
        let now = (at("2025-12-23T10:00:00+00:00"), true);
        let config = json!({"policy": {"cooldown": {"period": "7 days", "ignore": {"acme/trusted": "reviewed"}}}});
        let filters = Filters::from_config(config.as_object(), &|_| None).unwrap();
        // A repository holds the arena indexes of its first load: each find gets repositories of its own.
        let repos = || {
            vec![repo(&json!([
                {"name": "acme/app", "version": "4.0.0", "time": "2025-12-21T10:00:00+00:00"},
                {"name": "acme/app", "version": "3.5.0", "time": "2020-01-01T00:00:00+00:00", "published-time": "2025-12-16T10:30:00+00:00"},
                {"name": "acme/app", "version": "3.0.0", "time": "2025-12-01T00:00:00+00:00"},
                {"name": "acme/app", "version": "2.0.0", "time": "2025-12-22T00:00:00+00:00"},
                {"name": "acme/app", "version": "1.0.0"},
                {"name": "acme/trusted", "version": "2.0.0", "time": "2025-12-22T00:00:00+00:00"},
                {"name": "acme/branch", "version": "dev-main", "time": "2025-12-22T00:00:00+00:00"},
            ]))]
        };
        let app = find_packages(&mut repos(), "acme/app", None, "stable").unwrap();
        let version = |i: usize| app.arena[i].pretty_version.as_str();
        let filter = |shown: &dyn Fn(&Package) -> bool| {
            cooldown_candidates(&app.arena, &app.found, &filters, &[None], now, shown).unwrap()
        };
        let (kept, withheld, warnings) = filter(&|_| true);
        assert_eq!(
            kept.into_iter().map(version).collect::<Vec<_>>(),
            ["3.0.0", "1.0.0"]
        );
        assert_eq!(
            (withheld.into_iter())
                .map(|w| (version(w.candidate), w.published))
                .collect::<Vec<_>>(),
            [
                ("4.0.0", at("2025-12-21T10:00:00+00:00")),
                ("3.5.0", at("2025-12-16T10:30:00+00:00")),
                ("2.0.0", at("2025-12-22T00:00:00+00:00")),
            ]
        );
        let written = |warnings: Vec<Warning>| -> Vec<(String, bool)> {
            warnings.into_iter().map(|w| (w.text, w.first)).collect()
        };
        assert_eq!(
            written(warnings),
            [
                ("Cannot use acme/app's latest version 4.0.0 as it is still in the cooldown period configured in \"policy.cooldown\" (available in 5 days 23 hours, based on the package-supplied time field as the repository provides no published-time).".to_string(), true),
                ("Cannot use acme/app 3.5.0 as it is still in the cooldown period configured in \"policy.cooldown\" (available in 29 minutes).".to_string(), false),
            ]
        );
        assert_eq!(
            written(filter(&|p| p.version != "4.0.0.0").2),
            [("Cannot use acme/app 3.5.0 as it is still in the cooldown period configured in \"policy.cooldown\" (available in 29 minutes).".to_string(), false)]
        );
        for (name, stability) in [("acme/trusted", "stable"), ("acme/branch", "dev")] {
            let found = find_packages(&mut repos(), name, None, stability).unwrap();
            let (kept, withheld, _) =
                cooldown_candidates(&found.arena, &found.found, &filters, &[None], now, &|_| {
                    true
                })
                .unwrap();
            assert_eq!((kept, withheld), (found.found, vec![]), "{name}");
        }
        let required = [Some("composer repo (https://repo.test)".to_string())];
        assert_eq!(
            cooldown_candidates(&app.arena, &app.found, &filters, &required, now, &|_| true)
                .unwrap_err()
                .to_string(),
            "acme/app 4.0.0 from composer repo (https://repo.test) has no published-time, so the cooldown policy configured in \"policy.cooldown\" cannot tell whether it is new or old. Make sure the repository provides publication times (run \"composer clear-cache\" if it only recently started to), or set \"require-published-time\": false on that repository to fall back to the package-supplied \"time\" field, which offers weaker protection."
        );
        let off = cooldown_candidates(
            &app.arena,
            &app.found,
            &Filters::default(),
            &required,
            now,
            &|_| true,
        );
        assert_eq!(off.unwrap(), (app.found.clone(), vec![], vec![]));
    }

    /// A branch alias stands for its branch: `create-project` installs the branch's package, not the alias.
    #[test]
    fn takes_the_package_an_alias_stands_for() {
        let mut repos = vec![repo(&json!([
            {"name": "acme/app", "version": "dev-main", "extra": {"branch-alias": {"dev-main": "2.0.x-dev"}}},
        ]))];
        let candidates = find_packages(&mut repos, "acme/app", None, "dev").unwrap();
        let best = best_candidate(
            &candidates.arena,
            &candidates.found,
            &Platform::default(),
            &IgnorePlatform::default(),
            &|_| true,
        );
        assert_eq!(
            candidates.arena[best.chosen.unwrap()].pretty_version,
            "dev-main"
        );
    }
}
