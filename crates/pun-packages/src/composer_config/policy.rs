//! `PolicyCommand`: `add-source`, which adds a source to a custom dependency policy's `sources` in composer.json (or
//! config.json with `--global`, or `--file`'s).

use super::command::{Base, Dirs, Outcome, initialize, parse_json};
use super::source::{Source, read};
use super::{Env, is_int_key, isset, php_string};
use crate::error::{Result, bail};
use crate::manifest_edit::Php;
use serde_json::Value;
use std::path::Path;

/// `PolicyConfig::BUILTIN_LIST_NAMES`: the built-in dependency policies, which take no sources.
const BUILTIN: [&str; 4] = ["advisories", "abandoned", "malware", "cooldown"];

/// `PolicyConfig::FUTURE_RESERVED_PREFIXES`.
const RESERVED_PREFIXES: [&str; 1] = ["ignore"];

/// `PolicyConfig::FUTURE_RESERVED_NAMES`.
const RESERVED_NAMES: [&str; 10] = [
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

/// What `policy` was given: its action, the policy's name, and the source (a type and a URL, or JSON).
pub struct Words<'a> {
    pub action: Option<&'a str>,
    pub name: Option<&'a str>,
    pub arg1: Option<&'a str>,
    pub arg2: Option<&'a str>,
}

/// Composer 2.11.2's `PolicyCommand`: `BaseConfigCommand::initialize`, then Symfony's check of the arguments (the
/// action is required), then `add-source`, which appends the source to `config.policy.<name>.sources` unless a
/// source of that type and URL is there already.
pub fn policy(
    cwd: &Path,
    dirs: &Dirs,
    env: &Env,
    global: bool,
    file: Option<&str>,
    words: &Words,
) -> Result<Outcome> {
    let Base {
        file, file_path, ..
    } = initialize(cwd, dirs, env, global, file)?;
    let Some(action) = words.action else {
        bail!("Not enough arguments (missing: \"action\").");
    };
    let action = action.to_ascii_lowercase();
    if action != "add-source" {
        bail!("Unknown action \"{action}\". Use add-source.");
    }
    let Some(name) = words.name else {
        bail!(
            "You must pass a dependency policy name. Example: composer policy add-source my-policy url https://example.org"
        );
    };
    check_name(name)?;
    let Some(arg1) = words.arg1 else {
        bail!("You must pass the source type and a url, or a JSON string.");
    };
    // `Preg::isMatch('{^\s*\{}')`: PCRE's `\s` without the `u` modifier.
    let source = if arg1
        .trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r'])
        .starts_with('{')
    {
        parse_json(arg1)?
    } else {
        let Some(arg2) = words.arg2 else {
            bail!(
                "You must pass the source type and a url. Example: composer policy add-source my-policy url https://example.org"
            );
        };
        Php::Array(vec![
            ("type".into(), Php::Scalar(Value::from(arg1))),
            ("url".into(), Php::Scalar(Value::from(arg2))),
        ])
    };
    let url = check_source(name, &source)?.to_string();
    let data = read(&file_path, &file)?;
    // `$data['config']['policy'][$listName]['sources'] ?? []`, an array or none.
    let mut sources = match (data.get("config"))
        .and_then(|c| c.get("policy"))
        .and_then(|p| p.get(name))
        .and_then(|l| l.get("sources"))
    {
        Some(Php::Array(entries)) => entries.clone(),
        _ => vec![],
    };
    let same = |existing: &Php| {
        matches!(existing, Php::Array(_))
            && existing.get("type") == source.get("type")
            && existing.get("url") == source.get("url")
    };
    if sources.iter().any(|(_, existing)| same(existing)) {
        return Ok(Outcome {
            stdout: format!("Source {url} already present in policy {name}\n"),
            stderr: String::new(),
        });
    }
    // `$currentSources[] = $sourceConfig`: the key after the highest integer key.
    let next = (sources.iter())
        .filter(|(k, _)| is_int_key(k))
        .filter_map(|(k, _)| k.parse::<i64>().ok())
        .max()
        .map_or(0, |max| max + 1);
    sources.push((next.to_string(), source));
    let target = Source {
        path: file_path,
        shown: file,
        auth: false,
    };
    target.add_config_setting(&format!("policy.{name}.sources"), &Php::Array(sources))?;
    Ok(Outcome::default())
}

/// `assertCustomListName`: no built-in policy, no reserved name, and neither empty nor dotted.
fn check_name(name: &str) -> Result<()> {
    if BUILTIN.contains(&name) {
        bail!(
            "Built-in dependency policy \"{name}\" does not support sources. Use `composer config policy.{name}.<field>` to configure it."
        );
    }
    if let Some(prefix) = RESERVED_PREFIXES.iter().find(|p| name.starts_with(*p)) {
        bail!("\"{name}\" starts with reserved prefix \"{prefix}\".");
    }
    if RESERVED_NAMES.contains(&name) {
        bail!("\"{name}\" is reserved for future use.");
    }
    if name.is_empty() || name.contains('.') {
        bail!("Invalid dependency policy name \"{name}\".");
    }
    Ok(())
}

/// `SourceValidator::validate`: a source of type `url` with a string URL that starts with `https://`; its URL.
fn check_source<'a>(name: &str, source: &'a Php) -> Result<&'a str> {
    let kind = match source.get("type") {
        Some(kind) if isset(Some(kind)) => kind,
        _ => bail!("Source configuration is missing the \"type\" field."),
    };
    if matches!(kind, Php::Array(_) | Php::Object(_)) {
        // PHP's warning as the message puts an array in a string, which Composer's `ErrorHandler` throws.
        bail!("Array to string conversion");
    }
    if *kind != Php::Scalar(Value::from("url")) {
        bail!(
            "Unsupported source type \"{}\". Only \"url\" is currently supported.",
            php_string(kind)
        );
    }
    let Some(Php::Scalar(Value::String(url))) = source.get("url") else {
        bail!("Source configuration is missing a string \"url\" field.");
    };
    if !url.starts_with("https://") {
        bail!("Source URL for policy list \"{name}\" must start with \"https://\"; got \"{url}\".");
    }
    Ok(url)
}
