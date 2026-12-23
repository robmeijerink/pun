//! Composer 2.11.2's audit (`Auditor`, with the audit side of `PolicyConfig` and the `FilterListAuditor`): the
//! security advisories, abandoned packages and filter-list entries (malware and custom lists) of a set of packages,
//! read from each Composer repository's security-advisories and filter APIs, and what the policy ignores.

use crate::Env;
use crate::constraint::{self, Constraint};
use crate::error::{Error, Result, bail};
use crate::fetch::Fetcher;
use crate::lock::LockedPackage;
use crate::resolver::composer_repo::{ComposerRepository, Raw};
use crate::resolver::filters::date;
use crate::version::{branch_alias, is_platform, name_matches, normalize, stability_of};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// What a policy list does in an audit (`ListPolicyConfig::AUDITS`); a value that is none of the three acts as
/// `report`, as Composer only compares with `ignore` and `fail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Ignore,
    Report,
    Fail,
}

impl Mode {
    fn of(v: Option<&Value>) -> Mode {
        match v.and_then(Value::as_str) {
            None | Some("fail") => Mode::Fail,
            Some("ignore") => Mode::Ignore,
            Some(_) => Mode::Report,
        }
    }

    /// The `--abandoned` option and `COMPOSER_AUDIT_ABANDONED`: one of the three words.
    pub fn parse(word: &str) -> Option<Mode> {
        match word {
            "ignore" => Some(Mode::Ignore),
            "report" => Some(Mode::Report),
            "fail" => Some(Mode::Fail),
            _ => None,
        }
    }
}

/// An `IgnorePackageRule`: a package name pattern (`*` globs) at versions, with a reason, for audits or not.
#[derive(Debug, Clone)]
struct Rule {
    pattern: String,
    constraint: Constraint,
    reason: Option<String>,
    on_audit: bool,
}

/// A filter list's audit side: malware or a custom list.
#[derive(Debug, Clone)]
struct List {
    name: String,
    audit: Mode,
    ignore: Vec<Rule>,
    /// Malware's `ignore-source`.
    ignore_source: Vec<String>,
    /// A custom list's `sources`: the URLs of filter APIs.
    sources: Vec<String>,
}

/// The cooldown policy's audit side (`CooldownPolicyConfig`): its period, what the audit does with an installed
/// package still in it, and the packages its `ignore` leaves out of audits.
#[derive(Debug, Clone)]
struct Cooldown {
    period: Option<i64>,
    audit: Mode,
    ignore: Vec<Rule>,
}

/// The audit side of Composer's `PolicyConfig` (`PolicyConfig::fromConfig` and the audit command's options).
#[derive(Debug, Clone)]
pub struct Policy {
    /// `policy` is not false: the filter lists are read.
    enabled: bool,
    /// `getIgnoreListForOperation('audit')`: advisory IDs, CVEs, remote IDs and package names, with their reasons.
    ignore: Vec<(String, Option<String>)>,
    /// `getIgnoreSeverityForOperation('audit')`.
    ignore_severity: Vec<(String, Option<String>)>,
    pub abandoned: Mode,
    /// `abandoned->getFlatIgnoreForOperation('audit')`: package name patterns.
    ignore_abandoned: Vec<String>,
    lists: Vec<List>,
    cooldown: Cooldown,
    /// `ignoreUnreachable->audit`.
    pub ignore_unreachable: bool,
}

fn debug_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "string",
        _ => "array",
    }
}

/// A PHP array's entries: a list's by index, an object's by key, with whether the key is an integer.
fn entries(v: Option<&Value>) -> Vec<(String, &Value, bool)> {
    match v {
        Some(Value::Array(items)) => (items.iter().enumerate())
            .map(|(i, v)| (i.to_string(), v, true))
            .collect(),
        Some(Value::Object(m)) => (m.iter())
            .map(|(k, v)| {
                (
                    k.clone(),
                    v,
                    k.parse::<i64>().is_ok_and(|i| i.to_string() == *k),
                )
            })
            .collect(),
        _ => vec![],
    }
}

/// `ListPolicyConfig::parseLegacySingleIgnore`: the reason, and whether the entry applies to audits.
fn legacy_single(key: &str, int_key: bool, value: &Value) -> Result<(Option<String>, bool)> {
    match value {
        Value::String(_) if int_key => Ok((None, true)),
        Value::String(s) => Ok((Some(s.clone()), true)),
        Value::Array(_) | Value::Object(_) => {
            let apply = value.get("apply").unwrap_or(&Value::Null);
            let apply = match apply {
                Value::Null => "all",
                Value::String(s) if ["audit", "block", "all"].contains(&s.as_str()) => s,
                other => bail!(
                    "Invalid 'apply' value for '{key}': {}. Expected 'audit', 'block', or 'all'.",
                    other.as_str().unwrap_or_else(|| debug_type(other))
                ),
            };
            let reason = value
                .get("reason")
                .and_then(Value::as_str)
                .map(String::from);
            Ok((reason, apply != "block"))
        }
        _ => Ok((None, true)),
    }
}

/// PHP's `(string)` of an array key's value, for a list entry.
fn key_of(key: String, int_key: bool, value: &Value) -> String {
    match value {
        Value::String(s) if int_key => s.clone(),
        Value::Number(n) if int_key => n.to_string(),
        _ => key,
    }
}

/// `IgnorePackageRule::parseIgnoreMap`.
fn ignore_map(config: Option<&Value>) -> Result<Vec<Rule>> {
    let rule = |name: &str, v: Option<&Value>| -> Result<Rule> {
        let constraint = match v.and_then(|v| v.get("constraint")) {
            Some(c) => constraint::parse(&c.as_str().map_or_else(|| c.to_string(), String::from))?,
            None => Constraint::Any,
        };
        let flag = |k: &str| {
            v.and_then(|v| v.get(k))
                .and_then(Value::as_bool)
                .unwrap_or(true)
        };
        Ok(Rule {
            pattern: name.to_string(),
            constraint,
            reason: v
                .and_then(|v| v.get("reason"))
                .and_then(Value::as_str)
                .map(String::from),
            on_audit: flag("on-audit"),
        })
    };
    let mut rules = vec![];
    for (key, value, int_key) in entries(config) {
        match value {
            Value::Null => rules.push(rule(&key, None)?),
            Value::String(s) if int_key => rules.push(rule(s, None)?),
            Value::String(s) => {
                let mut r = rule(&key, None)?;
                r.reason = Some(s.clone());
                rules.push(r);
            }
            Value::Array(list) if !int_key && !list.is_empty() => {
                for item in list {
                    if !(item.is_object() || item.is_array()) {
                        bail!(
                            "Invalid ignore rule for \"{key}\": expected an object, got {}.",
                            debug_type(item)
                        );
                    }
                    rules.push(rule(&key, Some(item))?);
                }
            }
            Value::Object(_) | Value::Array(_) if !int_key => rules.push(rule(&key, Some(value))?),
            _ => bail!(
                "Invalid ignore entry at key \"{key}\": value of type {} is not a supported shape. Expected null, a reason string, a rule object, or a list of rule objects.",
                debug_type(value)
            ),
        }
    }
    Ok(rules)
}

/// `IgnoreIdRule::parseIgnoreIdMap` and `IgnoreSeverityRule::parseIgnoreSeverityMap`: each key with its reason, for
/// the ones that apply to audits.
fn id_map(
    config: Option<&Value>,
    what: &str,
    expected: &str,
) -> Result<Vec<(String, Option<String>)>> {
    let mut out = vec![];
    for (key, value, int_key) in entries(config) {
        if int_key {
            let Value::String(s) = value else {
                bail!(
                    "Invalid {what} entry at index {key}: expected {expected} string, got {}.",
                    debug_type(value)
                );
            };
            out.push((s.clone(), None));
            continue;
        }
        match value {
            Value::Null => out.push((key, None)),
            Value::String(s) => out.push((key, Some(s.clone()))),
            Value::Array(_) | Value::Object(_) => {
                if value
                    .get("on-audit")
                    .and_then(Value::as_bool)
                    .unwrap_or(true)
                {
                    let reason = value
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(String::from);
                    out.push((key, reason));
                }
            }
            _ => bail!(
                "Invalid {what} entry for \"{key}\": value of type {} is not a supported shape. Expected null, a reason string, or a rule object.",
                debug_type(value)
            ),
        }
    }
    Ok(out)
}

/// `ListPolicyConfig::mergeReason`: `key`'s reason in `map` with `reason` added.
fn merge_reason(map: &mut Vec<(String, Option<String>)>, key: &str, reason: Option<String>) {
    let Some(at) = map.iter().position(|(k, _)| k == key) else {
        map.push((key.to_string(), reason));
        return;
    };
    let existing = &mut map[at].1;
    match (existing.as_mut(), reason) {
        (_, None) => {}
        (None, new) => *existing = new,
        (Some(old), Some(new)) => {
            if *old != new && !old.split(';').any(|p| p.trim() == new) {
                old.push_str("; ");
                old.push_str(&new);
            }
        }
    }
}

/// `getFlatIgnoreForOperation('audit')` of package rules: each name with its merged reason.
fn flat(rules: &[Rule]) -> Vec<(String, Option<String>)> {
    let mut out = vec![];
    for r in rules.iter().filter(|r| r.on_audit) {
        merge_reason(&mut out, &r.pattern, r.reason.clone());
    }
    out
}

impl Policy {
    /// `PolicyConfig::fromConfig` for an audit: `audit` and `policy` are the merged config's values
    /// (`Config::get`, which applies `COMPOSER_AUDIT_ABANDONED` and `COMPOSER_POLICY`).
    #[expect(clippy::too_many_lines, reason = "one PHP method, ported in order")]
    pub fn from_config(audit: &Value, policy: &Value, env: Env) -> Result<Policy> {
        if *policy == Value::Bool(false) {
            return Ok(Policy {
                enabled: false,
                ignore: vec![],
                ignore_severity: vec![],
                abandoned: Mode::Ignore,
                ignore_abandoned: vec![],
                lists: vec![],
                cooldown: Cooldown {
                    period: None,
                    audit: Mode::Ignore,
                    ignore: vec![],
                },
                ignore_unreachable: true,
            });
        }
        let empty = Value::Object(Map::new());
        let policy = if policy.is_object() || policy.is_array() {
            policy
        } else {
            &empty
        };
        let audit_set = audit.as_object().is_some_and(|a| !a.is_empty())
            || audit.as_array().is_some_and(|a| !a.is_empty());
        let get = |k: &str| policy.get(k);

        // Advisories.
        let (ignore, ignore_severity) = if get("advisories").is_none() && audit_set {
            let mut ids = vec![];
            let mut packages = vec![];
            for (key, value, int_key) in entries(audit.get("ignore")) {
                let (reason, on_audit) = legacy_single(&key, int_key, value)?;
                let id = key_of(key, int_key, value);
                if !on_audit {
                    continue;
                }
                if id.contains('/') {
                    packages.push(Rule {
                        pattern: id,
                        constraint: Constraint::Any,
                        reason,
                        on_audit,
                    });
                } else {
                    ids.retain(|(k, _): &(String, Option<String>)| *k != id);
                    ids.push((id, reason));
                }
            }
            let mut severities = vec![];
            for (key, value, int_key) in entries(audit.get("ignore-severity")) {
                let (reason, on_audit) = legacy_single(&key, int_key, value)?;
                if on_audit {
                    severities.push((key_of(key, int_key, value), reason));
                }
            }
            let mut list = ids;
            for (name, reason) in flat(&packages) {
                merge_reason(&mut list, &name, reason);
            }
            (list, severities)
        } else {
            match get("advisories") {
                Some(Value::Bool(false)) => (vec![], vec![]),
                a => {
                    let a = a
                        .filter(|a| a.is_object() || a.is_array())
                        .unwrap_or(&empty);
                    let mut list = id_map(a.get("ignore-id"), "ignore-id", "an advisory ID")?;
                    for (name, reason) in flat(&ignore_map(a.get("ignore"))?) {
                        merge_reason(&mut list, &name, reason);
                    }
                    let severities =
                        id_map(a.get("ignore-severity"), "ignore-severity", "a severity")?;
                    (list, severities)
                }
            }
        };

        // Abandoned packages.
        let (mut abandoned, ignore_abandoned) = if get("abandoned").is_none() && audit_set {
            let mut names = vec![];
            for (key, value, int_key) in entries(audit.get("ignore-abandoned")) {
                let (_, on_audit) = legacy_single(&key, int_key, value)?;
                if on_audit {
                    names.push(key_of(key, int_key, value));
                }
            }
            (Mode::of(audit.get("abandoned")), names)
        } else {
            match get("abandoned") {
                Some(Value::Bool(false)) => (Mode::Ignore, vec![]),
                a => {
                    let a = a
                        .filter(|a| a.is_object() || a.is_array())
                        .unwrap_or(&empty);
                    let names = flat(&ignore_map(a.get("ignore"))?)
                        .into_iter()
                        .map(|(n, _)| n)
                        .collect();
                    (Mode::of(a.get("audit")), names)
                }
            }
        };
        if let Some(v) = env("COMPOSER_AUDIT_ABANDONED") {
            abandoned = Mode::parse(&v).ok_or_else(|| {
                Error::msg(format!(
                    "Invalid value for COMPOSER_AUDIT_ABANDONED: {v}. Expected one of ignore, report, fail."
                ))
            })?;
        }

        // `CooldownPolicyConfig::fromRawConfig`: off when `false`, unless COMPOSER_POLICY_COOLDOWN_PERIOD sets a
        // period; its `audit` is `ignore` unless set.
        let period_env = env("COMPOSER_POLICY_COOLDOWN_PERIOD").filter(|v| !v.is_empty());
        let cooldown = match get("cooldown") {
            Some(Value::Bool(false)) if period_env.is_none() => Cooldown {
                period: None,
                audit: Mode::Ignore,
                ignore: vec![],
            },
            c => {
                let c = c
                    .filter(|c| c.is_object() || c.is_array())
                    .unwrap_or(&empty);
                let mut period = crate::resolver::filters::duration(c.get("period"))?;
                if let Some(p) = &period_env {
                    period = crate::resolver::filters::duration(Some(&Value::String(p.clone())))
                        .map_err(|_| {
                            Error::msg(format!(
                                "Invalid value for COMPOSER_POLICY_COOLDOWN_PERIOD: {p}. Use formats like '7 days', '24 hours', or an integer number of seconds."
                            ))
                        })?;
                }
                let audit = match c.get("audit").and_then(Value::as_str) {
                    None | Some("ignore") => Mode::Ignore,
                    Some("fail") => Mode::Fail,
                    Some(_) => Mode::Report,
                };
                Cooldown {
                    period,
                    audit,
                    ignore: ignore_map(c.get("ignore"))?,
                }
            }
        };

        // Filter lists: malware, then the custom ones.
        let mut lists = vec![];
        let malware = match get("malware") {
            Some(Value::Bool(false)) => None,
            m => Some(
                m.filter(|m| m.is_object() || m.is_array())
                    .unwrap_or(&empty),
            ),
        };
        if let Some(m) = malware {
            lists.push(List {
                name: "malware".into(),
                audit: Mode::of(m.get("audit")),
                ignore: ignore_map(m.get("ignore"))?,
                ignore_source: (m
                    .get("ignore-source")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten())
                .filter_map(Value::as_str)
                .map(String::from)
                .collect(),
                sources: vec![],
            });
        }
        for (name, config) in policy.as_object().into_iter().flatten() {
            if [
                "advisories",
                "abandoned",
                "malware",
                "cooldown",
                "ignore-unreachable",
            ]
            .contains(&name.as_str())
            {
                continue;
            }
            check_list_name(name)?;
            let config = match config {
                Value::Bool(true) => &empty,
                Value::Object(_) | Value::Array(_) => config,
                _ => continue,
            };
            let mut sources = vec![];
            for source in config
                .get("sources")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if !(source.is_object() || source.is_array()) {
                    continue;
                }
                match source.get("type") {
                    None => bail!("Source configuration is missing the \"type\" field."),
                    Some(Value::String(t)) if t == "url" => {}
                    Some(t) => bail!(
                        "Unsupported source type \"{}\". Only \"url\" is currently supported.",
                        t.as_str().map_or_else(|| t.to_string(), String::from)
                    ),
                }
                let Some(url) = source.get("url").and_then(Value::as_str) else {
                    bail!("Source configuration is missing a string \"url\" field.");
                };
                if !url.starts_with("https://") {
                    bail!(
                        "Source URL for policy list \"{name}\" must start with \"https://\"; got \"{url}\"."
                    );
                }
                sources.push(url.to_string());
            }
            if let Some(scope) = config.get("block-scope")
                && !["update", "install", "all"].contains(&scope.as_str().unwrap_or_default())
            {
                bail!(
                    "Invalid block-scope for policy list \"{name}\": expected one of \"update\", \"install\", \"all\", got {scope}."
                );
            }
            lists.push(List {
                name: name.clone(),
                audit: Mode::of(config.get("audit")),
                ignore: ignore_map(config.get("ignore"))?,
                ignore_source: vec![],
                sources,
            });
        }

        let ignore_unreachable = match (get("ignore-unreachable"), audit.get("ignore-unreachable"))
        {
            (Some(Value::Array(scopes)), _) => scopes.iter().any(|s| s.as_str() == Some("audit")),
            (Some(v), _) if !v.is_null() => v.as_bool().unwrap_or_else(|| crate_truthy(v)),
            (_, Some(v)) if !v.is_null() => crate_truthy(v),
            _ => false,
        };
        Ok(Policy {
            enabled: true,
            ignore,
            ignore_severity,
            abandoned,
            ignore_abandoned,
            lists,
            cooldown,
            ignore_unreachable,
        })
    }

    /// `withIgnoreSeverity`: `--ignore-severity`, for each severity not ignored yet.
    pub fn ignore_severities(&mut self, severities: &[String]) {
        for s in severities {
            if !self.ignore_severity.iter().any(|(k, _)| k == s) {
                self.ignore_severity.push((s.clone(), None));
            }
        }
    }
}

/// PHP's `(bool)`.
fn crate_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !(s.is_empty() || s == "0"),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `PolicyConfig::assertCustomListNameAllowed`.
fn check_list_name(name: &str) -> Result<()> {
    const FUTURE: [&str; 10] = [
        "package",
        "packages",
        "license",
        "licence",
        "licenses",
        "licences",
        "support",
        "maintenance",
        "security",
        "minimum-release-age",
    ];
    if ["advisories", "abandoned", "cooldown"].contains(&name) {
        bail!(
            "Invalid custom dependency policy name \"{name}\": this name is reserved for a built-in dependency policy."
        );
    }
    if name.starts_with("ignore") {
        bail!(
            "Invalid custom dependency policy name: \"{name}\" starts with reserved prefix \"ignore\"."
        );
    }
    if FUTURE.contains(&name) {
        bail!("Invalid custom dependency policy name: \"{name}\" is reserved for future use.");
    }
    Ok(())
}

/// A package as the audit sees it: a package of the lock or of installed.json, or the alias its `branch-alias`
/// gives it.
#[derive(Debug, Clone)]
pub struct Audited<'a> {
    /// The lowercase name.
    pub name: String,
    pub pretty: &'a str,
    /// The normalized version (the alias's for an alias).
    pub version: String,
    pub alias: bool,
    pub package: &'a LockedPackage,
}

impl<'a> Audited<'a> {
    /// `packages` with their branch aliases after each, as Composer's loader makes them.
    pub fn all(packages: &[&'a LockedPackage]) -> Vec<Audited<'a>> {
        let mut out = vec![];
        for p in packages {
            let version = (p
                .get("version_normalized")
                .and_then(Value::as_str)
                .map(String::from))
            .or_else(|| normalize(p.version()).ok())
            .unwrap_or_else(|| p.version().to_string());
            let alias = branch_alias(&p.0);
            out.push(Audited {
                name: p.name(),
                pretty: p.pretty_name(),
                version,
                alias: false,
                package: p,
            });
            if let Some((normalized, _)) = alias {
                out.push(Audited {
                    name: p.name(),
                    pretty: p.pretty_name(),
                    version: normalized,
                    alias: true,
                    package: p,
                });
            }
        }
        out
    }

    /// `abandoned`: `None` when the package is not abandoned, else its suggested replacement.
    #[expect(
        clippy::option_option,
        reason = "not abandoned, or abandoned with or without a replacement"
    )]
    fn abandoned(&self) -> Option<Option<&'a str>> {
        match self.package.get("abandoned") {
            Some(Value::String(s)) if !s.is_empty() => Some(Some(s.as_str())),
            Some(v) if crate_truthy(v) => Some(None),
            _ => None,
        }
    }
}

/// A package's names: its own, and the names it replaces and provides (`getNames()`).
pub fn names(p: &LockedPackage) -> Vec<String> {
    let mut out = vec![p.name()];
    for kind in ["replace", "provide"] {
        out.extend(p.link_targets(kind));
    }
    out
}

/// `RepositoryUtils::filterRequiredPackages`: the packages `requires` (the root's) need, directly or through each
/// other, in the order Composer finds them.
pub fn required<'a>(packages: &[&'a LockedPackage], requires: &[String]) -> Vec<&'a LockedPackage> {
    fn walk<'a>(
        packages: &[&'a LockedPackage],
        names: &[Vec<String>],
        requires: &[String],
        seen: &mut [bool],
        out: &mut Vec<&'a LockedPackage>,
    ) {
        let matches: Vec<usize> = (0..packages.len())
            .filter(|&i| names[i].iter().any(|n| requires.contains(n)))
            .collect();
        for i in matches {
            if !seen[i] {
                seen[i] = true;
                out.push(packages[i]);
                let next: Vec<String> = packages[i].link_targets("require").collect();
                walk(packages, names, &next, seen, out);
            }
        }
    }
    let names: Vec<Vec<String>> = packages.iter().map(|p| names(p)).collect();
    let mut seen = vec![false; packages.len()];
    let mut out = vec![];
    walk(packages, &names, requires, &mut seen, &mut out);
    out
}

/// A security advisory as Composer's `PartialSecurityAdvisory`, `SecurityAdvisory` and `IgnoredSecurityAdvisory`
/// serialize it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advisory {
    pub advisory_id: String,
    pub package_name: String,
    pub affected_versions: String,
    #[serde(flatten)]
    pub details: Option<Details>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_reason: Option<String>,
    #[serde(skip)]
    constraint: Constraint,
}

/// What a full advisory has beyond a partial one.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub title: String,
    pub cve: Option<String>,
    pub link: Option<String>,
    pub reported_at: String,
    pub sources: Value,
    pub severity: Option<String>,
}

impl Advisory {
    /// `PartialSecurityAdvisory::create`.
    fn create(package: &str, data: &Map<String, Value>) -> Advisory {
        let s = |k: &str| data.get(k).and_then(Value::as_str).map(String::from);
        let affected = s("affectedVersions").unwrap_or_default();
        let (constraint, pretty) = if let Ok(c) = constraint::parse(&affected) {
            (c, affected)
        } else {
            {
                let lead: String = {
                    let ops = affected.trim_start_matches(['>', '=', '<', '^', '~']);
                    let digits = ops.len()
                        - ops
                            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
                            .len();
                    if digits == 0 {
                        String::new()
                    } else {
                        affected[..affected.len() - ops.len() + digits].to_string()
                    }
                };
                match constraint::parse(&lead) {
                    Ok(c) if !lead.is_empty() => (c, lead),
                    _ => (
                        Constraint::Single(constraint::Op::Eq, "0.0.0-invalid-version".into()),
                        "== 0.0.0-invalid-version".into(),
                    ),
                }
            }
        };
        let details = match (s("title"), data.get("sources"), s("reportedAt")) {
            (Some(title), Some(sources), Some(reported)) if !sources.is_null() => Some(Details {
                title,
                cve: s("cve"),
                link: s("link"),
                reported_at: rfc3339(&reported),
                sources: sources.clone(),
                severity: s("severity"),
            }),
            _ => None,
        };
        Advisory {
            advisory_id: s("advisoryId").unwrap_or_default(),
            package_name: package.to_string(),
            affected_versions: pretty,
            details,
            ignore_reason: None,
            constraint,
        }
    }
}

/// `reportedAt` as `DateTimeImmutable($reportedAt, UTC)->format(DATE_RFC3339)` gives it, for the forms Packagist
/// sends (`Y-m-d H:i:s`, or ISO 8601 with a zone); any other text is kept.
fn rfc3339(at: &str) -> String {
    let b = at.as_bytes();
    let date = b.len() >= 19
        && b[4] == b'-'
        && b[7] == b'-'
        && (b[10] == b' ' || b[10] == b'T')
        && b[13] == b':'
        && b[16] == b':';
    if !date {
        return at.to_string();
    }
    let rest = &at[19..];
    let zone = match rest {
        "" | "Z" | "+00:00" | "UTC" | " UTC" => "+00:00".to_string(),
        z if z.len() == 6 && (z.starts_with('+') || z.starts_with('-')) => z.to_string(),
        _ => return at.to_string(),
    };
    format!("{}T{}{zone}", &at[..10], &at[11..19])
}

/// A filter-list entry that matched a package (`FilterListEntry`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub package_name: String,
    pub list_name: String,
    pub constraint: String,
    pub url: Option<String>,
    pub reason: Option<String>,
    pub id: Option<String>,
    pub source: Option<String>,
}

/// What an audit found, in Composer's order: advisories and ignored ones by package name (sorted), abandoned and
/// filtered packages in the packages' order.
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub advisories: BTreeMap<String, Vec<Advisory>>,
    #[serde(
        rename = "ignored-advisories",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub ignored: BTreeMap<String, Vec<Advisory>>,
    #[serde(
        rename = "unreachable-repositories",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub unreachable: Vec<String>,
    /// Each abandoned package's pretty name, with its suggested replacement.
    #[serde(serialize_with = "pairs")]
    pub abandoned: Vec<(String, Option<String>)>,
    /// Each package that matched a filter list, with its entries.
    #[serde(serialize_with = "pairs")]
    pub filter: Vec<(String, Vec<Entry>)>,
    /// Each installed package still in the cooldown period, by name.
    #[serde(serialize_with = "pairs")]
    pub cooldown: Vec<(String, CooldownEntry)>,
    /// Whether the audit fails: an advisory not ignored, or abandoned packages or filtered ones whose policy fails.
    #[serde(skip)]
    pub failed: bool,
    /// Whether an abandoned package counts against the audit (`--abandoned=fail`).
    #[serde(skip)]
    pub abandoned_fail: bool,
    /// The filter entries in lists that fail the audit.
    #[serde(skip)]
    pub filtered_failing: usize,
    /// Whether the packages in the cooldown fail the audit (`policy.cooldown.audit` is `fail`).
    #[serde(skip)]
    pub cooldown_fail: bool,
}

/// A package `CooldownAuditor::collect` finds still in the cooldown period.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CooldownEntry {
    pub pretty_version: String,
    /// When it was published (`published-time`, else `time`), as ATOM.
    pub release_date: String,
    /// `formatTimeUntilAvailable`: how long until the period ends.
    pub available_in: String,
    /// `published-time` or `time`: where the date came from.
    pub source: &'static str,
}

fn pairs<S: serde::Serializer, T: Serialize>(
    v: &[(String, T)],
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap;
    let mut map = s.serialize_map(Some(v.len()))?;
    for (k, item) in v {
        map.serialize_entry(k, item)?;
    }
    map.end()
}

/// The Composer repositories of a project, as its `repositories` (and the global config's) and Packagist give
/// them: each one's URL and the filter lists its config turns off (`filter: false`, or a list set to false).
pub fn repositories(
    manifest: &Map<String, Value>,
    global: Option<&Value>,
) -> Result<Vec<(String, Option<Vec<String>>)>> {
    let mut sources = vec![];
    if let Some(r) = manifest.get("repositories") {
        sources.push(r);
    }
    if let Some(r) = global.and_then(|g| g.get("repositories")) {
        sources.push(r);
    }
    let configs = crate::resolver::repos::configs(&sources)?;
    Ok((configs.iter())
        .filter(|c| c.get("type").and_then(Value::as_str) == Some("composer"))
        .filter_map(|c| {
            let url = c.get("url")?.as_str()?.to_string();
            let skipped = match c.get("filter") {
                Some(Value::Bool(false)) => None,
                Some(Value::Object(m)) => Some(
                    (m.iter())
                        .filter(|(_, v)| **v == Value::Bool(false))
                        .map(|(k, _)| k.clone())
                        .collect(),
                ),
                _ => Some(vec![]),
            };
            Some((url, skipped))
        })
        .collect())
}

/// Adds `version` to `name`'s versions in `list`, once.
fn add_version<'a>(list: &mut Vec<(&'a str, Vec<&'a str>)>, name: &'a str, version: &'a str) {
    match list.iter_mut().find(|(n, _)| *n == name) {
        Some((_, v)) if !v.contains(&version) => v.push(version),
        Some(_) => {}
        None => list.push((name, vec![version])),
    }
}

/// Runs `Auditor::audit` on `packages` against `repositories`.
#[expect(clippy::too_many_lines, reason = "one PHP method, ported in order")]
pub fn audit(
    fetcher: &Fetcher,
    repositories: &[(String, Option<Vec<String>>)],
    policy: &Policy,
    packages: &[Audited],
) -> Result<Report> {
    // `getMatchingSecurityAdvisories`: each name with the versions it is at, unversioned branches left out.
    let mut versions: Vec<(&str, Vec<&str>)> = vec![];
    let mut all_versions: Vec<(&str, Vec<&str>)> = vec![];
    for p in packages {
        add_version(&mut all_versions, &p.name, &p.version);
        if !(p.version.starts_with("dev-") || p.version == "9999999-dev") {
            add_version(&mut versions, &p.name, &p.version);
        }
    }
    let names: Vec<&str> = versions.iter().map(|(n, _)| *n).collect();
    let lists: Vec<&List> = (policy.lists.iter())
        .filter(|l| policy.enabled && l.audit != Mode::Ignore)
        .collect();
    let list_names: Vec<String> = lists.iter().map(|l| l.name.clone()).collect();

    let mut report = Report::default();
    let mut found: Vec<(String, Advisory)> = vec![];
    let mut entries: Vec<(String, Map<String, Value>)> = vec![];
    // One thread per repository: its advisories and filter entries are asked for at once.
    let answers: Vec<(Result<Raw>, Result<Raw>)> = std::thread::scope(|scope| {
        // Collected first, so every repository's thread starts before any is joined.
        #[expect(clippy::needless_collect, reason = "the threads run at once")]
        let jobs: Vec<_> = (repositories.iter())
            .map(|(url, skipped)| {
                let (names, all_versions, list_names) = (&names, &all_versions, &list_names);
                scope.spawn(move || {
                    let mut repo = ComposerRepository::open(fetcher, url);
                    let advisories = match repo.has_advisories() {
                        Ok(true) => repo.security_advisories(names),
                        Ok(false) => Ok(vec![]),
                        Err(e) => Err(e),
                    };
                    let filter = (|| {
                        let Some(skipped) = skipped else {
                            return Ok(vec![]);
                        };
                        if list_names.is_empty() {
                            return Ok(vec![]);
                        }
                        let served = repo.filter_lists(skipped)?;
                        let wanted: Vec<String> = list_names
                            .iter()
                            .filter(|l| served.contains(l))
                            .cloned()
                            .collect();
                        if wanted.is_empty() {
                            return Ok(vec![]);
                        }
                        repo.filter_entries(all_versions, &wanted)
                    })();
                    (advisories, filter)
                })
            })
            .collect();
        let mut out: Vec<_> = jobs
            .into_iter()
            .map(|j| j.join().expect("an audit thread"))
            .collect();
        // Each custom list's URL sources.
        for list in &lists {
            for url in &list.sources {
                let purls: Vec<String> = all_versions
                    .iter()
                    .map(|(n, _)| format!("pkg://composer/{n}"))
                    .collect();
                let body = serde_json::json!({"packages": purls, "lists": [list.name]}).to_string();
                let answer = fetcher
                    .post(url, "application/json", body.as_bytes())
                    .map(|b| {
                        let decoded: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
                        let mut raw = vec![];
                        for e in decoded
                            .get("filter")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                        {
                            if let Some(e) = e.as_object()
                                && e.contains_key("constraint")
                                && e.contains_key("package")
                            {
                                raw.push((list.name.clone(), e.clone()));
                            }
                        }
                        raw
                    });
                out.push((Ok(vec![]), answer));
            }
        }
        out
    });
    for (advisories, filter) in answers {
        match advisories {
            Ok(raw) => {
                for (name, data) in raw {
                    let a = Advisory::create(&name, &data);
                    let at = versions.iter().find(|(n, _)| *n == name);
                    if at.is_some_and(|(_, v)| {
                        v.iter()
                            .any(|v| a.constraint.matches(&Constraint::exact(v)))
                    }) {
                        found.push((name, a));
                    }
                }
            }
            Err(e) if policy.ignore_unreachable => report.unreachable.push(e.to_string()),
            Err(e) => return Err(e),
        }
        match filter {
            Ok(raw) => entries.extend(raw),
            Err(e) if policy.ignore_unreachable => report.unreachable.push(e.to_string()),
            Err(e) => return Err(e),
        }
    }

    // `processAdvisories`.
    let ignored_by = |a: &Advisory| -> Option<Option<String>> {
        let key = |k: &str| {
            policy
                .ignore
                .iter()
                .find(|(i, _)| i == k)
                .map(|(_, r)| r.clone())
        };
        let mut reason = None;
        if let Some(r) = key(&a.package_name) {
            reason = Some(r);
        }
        if let Some(r) = key(&a.advisory_id) {
            reason = Some(r);
        }
        if let Some(d) = &a.details {
            if let Some(sev) = &d.severity
                && let Some((_, r)) = policy.ignore_severity.iter().find(|(s, _)| s == sev)
            {
                reason = Some(Some(
                    r.clone()
                        .unwrap_or_else(|| format!("{sev} severity is ignored")),
                ));
            }
            if let Some(cve) = &d.cve
                && let Some(r) = key(cve)
            {
                reason = Some(r);
            }
            for source in d.sources.as_array().into_iter().flatten() {
                if let Some(id) = source.get("remoteId").and_then(Value::as_str)
                    && let Some(r) = key(id)
                {
                    reason = Some(r);
                    break;
                }
            }
        }
        reason
    };
    for (name, mut a) in found {
        match ignored_by(&a) {
            None => report.advisories.entry(name).or_default().push(a),
            Some(reason) => {
                if a.details.is_some() {
                    a.ignore_reason = reason;
                }
                report.ignored.entry(name).or_default().push(a);
            }
        }
    }

    // `filterAbandonedPackages`.
    if policy.abandoned != Mode::Ignore {
        for p in packages.iter().filter(|p| !p.alias) {
            if let Some(replacement) = p.abandoned()
                && !policy
                    .ignore_abandoned
                    .iter()
                    .any(|i| name_matches(i, &p.name))
            {
                report
                    .abandoned
                    .push((p.pretty.to_string(), replacement.map(String::from)));
            }
        }
        report.abandoned_fail = policy.abandoned == Mode::Fail && !report.abandoned.is_empty();
    }

    // `FilterListAuditor`: the entries that match each package, per list, less what the list ignores.
    for p in packages {
        if is_platform(&p.name) {
            continue;
        }
        let exact = Constraint::exact(&p.version);
        for (list_name, data) in &entries {
            let Some(list) = lists.iter().find(|l| l.name == *list_name) else {
                continue;
            };
            let package = data
                .get("package")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            if package != p.name {
                continue;
            }
            let source = data.get("source").and_then(Value::as_str);
            if list.name == "malware"
                && source.is_some_and(|s| list.ignore_source.iter().any(|i| i == s))
            {
                continue;
            }
            if (list.ignore.iter()).any(|r| {
                r.on_audit && name_matches(&r.pattern, &p.name) && r.constraint.matches(&exact)
            }) {
                continue;
            }
            let pretty = data
                .get("constraint")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Ok(constraint) = constraint::parse(pretty) else {
                continue;
            };
            // `collectFilterLists` keeps an entry that matches one of the name's versions, and the package
            // takes it when it matches its own.
            let at = all_versions.iter().find(|(n, _)| *n == p.name);
            if !at.is_some_and(|(_, v)| v.iter().any(|v| constraint.matches(&Constraint::exact(v))))
                || !constraint.matches(&exact)
            {
                continue;
            }
            let s = |k: &str| data.get(k).and_then(Value::as_str).map(String::from);
            let entry = Entry {
                package_name: package,
                list_name: list.name.clone(),
                constraint: pretty.to_string(),
                url: s("url"),
                reason: s("reason"),
                id: s("id"),
                source: s("source"),
            };
            let at = (report.filter.iter().position(|(n, _)| *n == p.name)).unwrap_or_else(|| {
                report.filter.push((p.name.clone(), vec![]));
                report.filter.len() - 1
            });
            let slot = &mut report.filter[at].1;
            if slot.contains(&entry) {
                continue;
            }
            if list.audit == Mode::Fail {
                report.filtered_failing += 1;
            }
            slot.push(entry);
        }
    }

    // `CooldownAuditor::collect`, at now.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or((0, false), |d| {
            (
                i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
                d.subsec_nanos() > 0,
            )
        });
    if policy.cooldown.audit != Mode::Ignore {
        report.cooldown = cooldown(&policy.cooldown, packages, now);
        report.cooldown_fail = policy.cooldown.audit == Mode::Fail && !report.cooldown.is_empty();
    }

    report.failed = !report.advisories.is_empty()
        || report.abandoned_fail
        || report.filtered_failing > 0
        || report.cooldown_fail;
    Ok(report)
}

/// `CooldownAuditor::collect`: each package (an alias as its package) published less than the period before `now`,
/// but for platform packages, dev versions and those the cooldown's `ignore` leaves out of audits; by name, with its
/// version, its date (`published-time`, else `time`) and how long until the period ends.
fn cooldown(
    config: &Cooldown,
    packages: &[Audited],
    (now, fraction): (i64, bool),
) -> Vec<(String, CooldownEntry)> {
    let Some(period) = config.period.filter(|p| *p > 0) else {
        return vec![];
    };
    let mut out = vec![];
    for p in packages.iter().filter(|p| !p.alias) {
        let exact = Constraint::exact(&p.version);
        let dev = stability_of(&p.version) == "dev";
        let ignored = (config.ignore.iter()).any(|r| {
            r.on_audit && name_matches(&r.pattern, &p.name) && r.constraint.matches(&exact)
        });
        if is_platform(&p.name) || dev || ignored {
            continue;
        }
        let published = p
            .package
            .get("published-time")
            .filter(|v| date(v).is_some());
        let Some((source, value)) = (published.map(|v| ("published-time", v)))
            .or_else(|| p.package.get("time").map(|v| ("time", v)))
        else {
            continue;
        };
        let Some(at) = date(value) else {
            continue;
        };
        if at <= now - period {
            continue;
        }
        out.push((
            p.name.clone(),
            CooldownEntry {
                pretty_version: p.package.version().to_string(),
                release_date: atom(value, at),
                available_in: available_in(at + period, now, fraction),
                source,
            },
        ));
    }
    out
}

/// A package's date as `DateTime::format(DATE_ATOM)` writes it: in the zone its text gives, UTC for a timestamp.
fn atom(value: &Value, at: i64) -> String {
    let text = value
        .as_str()
        .filter(|t| !t.bytes().all(|b| b.is_ascii_digit()));
    match text.map(rfc3339) {
        Some(written) if written.len() == 25 && written.as_bytes()[10] == b'T' => written,
        _ => {
            let (year, month, day, hour, minute, second) = crate::php::civil(at);
            format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}+00:00")
        }
    }
}

/// `CooldownPolicyConfig::formatTimeUntilAvailable` (the long form): the days and hours from `now` to `available`,
/// or the minutes when neither, else "less than a minute". PHP's now has a `fraction` of a second where the dates
/// have none: timelib counts the days in whole seconds, but the hours and minutes a second short.
fn available_in(available: i64, now: i64, fraction: bool) -> String {
    let days = crate::php::date_diff(now, available).days;
    let diff = crate::php::date_diff(now + i64::from(fraction), available);
    let unit = |n: i64, one: &str| format!("{n} {one}{}", if n > 1 { "s" } else { "" });
    let mut parts = vec![];
    if days > 0 {
        parts.push(unit(days, "day"));
    }
    if diff.h > 0 {
        parts.push(unit(diff.h, "hour"));
    }
    if parts.is_empty() && diff.i > 0 {
        parts.push(unit(diff.i, "minute"));
    }
    if parts.is_empty() {
        "less than a minute".into()
    } else {
        parts.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Composer 2.11.2's `formatTimeUntilAvailable` for a week's cooldown at 2025-12-23 10:00 UTC (expected values
    /// from its code run in PHP 8.5 with that `now`, without and with a fraction of a second): whole days, hours,
    /// minutes, and the days counted in whole seconds while the hours fall a second short.
    #[test]
    fn available_in_as_composer() {
        let at = |s: &str| crate::resolver::filters::timestamp(s).unwrap();
        let now = at("2025-12-23T10:00:00+00:00");
        for (published, fraction, want) in [
            ("2025-12-21T10:00:00+00:00", false, "5 days"),
            ("2025-12-21T10:00:00+00:00", true, "5 days 23 hours"),
            ("2025-12-16T10:30:00+00:00", true, "29 minutes"),
            ("2025-12-16T09:59:30+00:00", false, "less than a minute"),
            ("2025-12-18T12:00:00+02:00", true, "2 days 23 hours"),
        ] {
            let got = available_in(at(published) + 604_800, now, fraction);
            assert_eq!(got, want, "{published} {fraction}");
        }
    }

    /// Composer 2.11.2's `CooldownAuditor::collect` with a century's cooldown at 2026-12-23 12:00 UTC (the packages,
    /// dates and sources of the `cooldown-report` case in tests/fixtures/audit.json, recorded from the pinned
    /// composer.phar; `availableIn` from its `formatTimeUntilAvailable` run in PHP at that time): the `ignore` rule
    /// leaves acme/old out, `on-audit: false` keeps acme/test in, `published-time` comes before `time`, a timestamp
    /// is UTC, an old package, a dev version and one without a date or with one it can't read are passed over.
    #[test]
    fn cooldown_collects_as_composer() {
        let policy = json!({"cooldown": {"period": "36500 days", "audit": "report",
            "ignore": {"acme/old": "accepted", "acme/test": {"on-audit": false}}}});
        let policy = Policy::from_config(&json!({}), &policy, &|_| None).unwrap();
        let package = |name: &str, version: &str, extra: Value| {
            let mut p = json!({"name": name, "version": version});
            p.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            LockedPackage(p.as_object().unwrap().clone())
        };
        let packages = [
            package(
                "acme/web",
                "1.1.0",
                json!({"time": "2026-12-20T10:00:00+00:00"}),
            ),
            package(
                "acme/log",
                "2.5.0",
                json!({"time": "1900-01-01T00:00:00+00:00", "published-time": "2026-12-21 10:00:00"}),
            ),
            package("acme/util", "4.0.0", json!({"time": "1797000000"})),
            package(
                "acme/old",
                "1.0.0",
                json!({"time": "2026-12-19T08:00:00+02:00"}),
            ),
            package(
                "acme/gone",
                "2.0.0",
                json!({"time": "1900-06-01T00:00:00+00:00"}),
            ),
            package("acme/evil", "1.0.0", json!({})),
            package(
                "acme/test",
                "8.0.0",
                json!({"time": "2026-12-22T00:00:00+00:00"}),
            ),
            package(
                "acme/dev-only",
                "dev-main",
                json!({"time": "2026-12-22T00:00:00+00:00"}),
            ),
            package("acme/odd", "1.0.0", json!({"time": "soon"})),
        ];
        let refs: Vec<&LockedPackage> = packages.iter().collect();
        let now = crate::resolver::filters::timestamp("2026-12-23T12:00:00+00:00").unwrap();
        let got: Vec<(String, [String; 4])> =
            cooldown(&policy.cooldown, &Audited::all(&refs), (now, false))
                .into_iter()
                .map(|(n, e)| {
                    (
                        n,
                        [
                            e.pretty_version,
                            e.release_date,
                            e.available_in,
                            e.source.into(),
                        ],
                    )
                })
                .collect();
        let row = |n: &str, v: &str, d: &str, a: &str, s: &str| {
            (n.to_string(), [v, d, a, s].map(String::from))
        };
        assert_eq!(
            got,
            [
                row(
                    "acme/web",
                    "1.1.0",
                    "2026-12-20T10:00:00+00:00",
                    "36496 days 22 hours",
                    "time"
                ),
                row(
                    "acme/log",
                    "2.5.0",
                    "2026-12-21T10:00:00+00:00",
                    "36497 days 22 hours",
                    "published-time"
                ),
                row(
                    "acme/util",
                    "4.0.0",
                    "2026-12-11T14:40:00+00:00",
                    "36488 days 2 hours",
                    "time"
                ),
                row(
                    "acme/test",
                    "8.0.0",
                    "2026-12-22T00:00:00+00:00",
                    "36498 days 12 hours",
                    "time"
                ),
            ]
        );
    }

    /// `CooldownPolicyConfig::fromRawConfig`'s audit side (messages from the pinned composer.phar): `audit` is
    /// `ignore` unless set; `false` turns the policy off unless `COMPOSER_POLICY_COOLDOWN_PERIOD` gives a period, which
    /// must be one Composer reads.
    #[test]
    fn cooldown_config_as_composer() {
        let read = |policy: Value, period: Option<&str>| {
            let env = move |k: &str| {
                (k == "COMPOSER_POLICY_COOLDOWN_PERIOD")
                    .then(|| period.map(String::from))
                    .flatten()
            };
            Policy::from_config(&json!({}), &policy, &env).map(|p| p.cooldown)
        };
        let c = read(json!({"cooldown": {"period": "1 day"}}), None).unwrap();
        assert_eq!((c.period, c.audit), (Some(86400), Mode::Ignore));
        let c = read(
            json!({"cooldown": {"period": "1 day", "audit": "fail"}}),
            None,
        )
        .unwrap();
        assert_eq!(c.audit, Mode::Fail);
        let c = read(json!({"cooldown": false}), None).unwrap();
        assert_eq!((c.period, c.audit), (None, Mode::Ignore));
        let c = read(json!({"cooldown": false}), Some("2 days")).unwrap();
        assert_eq!(c.period, Some(172_800));
        // Without a period there is no cooldown (`hasCooldown`), not even for a package dated after now.
        let c = read(json!({"cooldown": {"audit": "report"}}), None).unwrap();
        let ahead =
            json!({"name": "acme/new", "version": "1.0.0", "time": "2999-01-01T00:00:00+00:00"});
        let ahead = LockedPackage(ahead.as_object().unwrap().clone());
        assert!(cooldown(&c, &Audited::all(&[&ahead]), (0, false)).is_empty());
        assert_eq!(
            read(json!({}), Some("soon")).unwrap_err().to_string(),
            "Invalid value for COMPOSER_POLICY_COOLDOWN_PERIOD: soon. Use formats like '7 days', '24 hours', or an integer number of seconds."
        );
    }
}
