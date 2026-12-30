//! `RepositoryInterface::search` (Composer 2.11.2), as `composer search` asks each repository: the query, how it is
//! matched, and what a found package reports.

use super::package::Package;
use crate::error::{Result, bail};
use pcre2::bytes::{Regex, RegexBuilder};
use serde_json::{Map, Value};
use std::fmt::Write as _;

/// `RepositoryInterface::SEARCH_FULLTEXT`, `SEARCH_NAME` and `SEARCH_VENDOR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Fulltext,
    Name,
    Vendor,
}

/// What a repository is asked: the query (which `SearchCommand` has `preg_quote`d for the name and vendor modes),
/// the mode, and the package type (`--type`).
pub struct Query<'a> {
    pub text: &'a str,
    pub mode: Mode,
    pub kind: Option<&'a str>,
}

/// `Preg::split('{\s+}', $text)`: the pieces between runs of PCRE's `\s` (space, tab, newline, vertical tab, form feed
/// and carriage return), an empty one at either end kept.
pub fn split(text: &str) -> Vec<&str> {
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    let mut out = vec![];
    let mut rest = text;
    while let Some(at) = rest.find(space) {
        out.push(&rest[..at]);
        rest = rest[at..].trim_start_matches(space);
    }
    out.push(rest);
    out
}

/// `'{(?:'.implode('|', Preg::split('{\s+}', $text)).')}i'`: any of the words, as patterns, case-insensitively. A
/// pattern PCRE refuses stops the search with PHP's warning from `function`, which Composer throws.
pub fn regex(text: &str, function: &str) -> Result<Regex> {
    match RegexBuilder::new()
        .caseless(true)
        .build(&format!("(?:{})", split(text).join("|")))
    {
        Ok(regex) => Ok(regex),
        Err(e) => {
            // PCRE2's message, after the crate's `PCRE2: error compiling pattern at offset N: `.
            let text = e.to_string();
            let message = (text.split_once(" at offset "))
                .and_then(|(_, rest)| rest.split_once(": "))
                .map_or(text.as_str(), |(_, message)| message);
            bail!(
                "{function}(): Compilation failed: {message} at offset {}",
                e.offset().unwrap_or_default()
            )
        }
    }
}

/// Whether `regex` matches `text` (`Preg::isMatch`).
pub fn matches(regex: &Regex, text: &str) -> bool {
    regex.is_match(text.as_bytes()).unwrap_or(false)
}

/// `ArrayRepository::search` over `packages`, each with its JSON, in the repository's order: each name (or vendor)
/// once, the first package of it whose type is `--type`'s and whose name matches (or, in the full-text mode, whose
/// keywords and description do). A vendor reports its name; a package its name, description and abandonment.
pub fn in_packages<'a>(
    packages: impl IntoIterator<Item = (&'a Package, Map<String, Value>)>,
    query: &Query,
) -> Result<Vec<Map<String, Value>>> {
    let text = if query.mode == Mode::Fulltext {
        crate::php::preg_quote(query.text)
    } else {
        query.text.to_string()
    };
    let regex = regex(&text, "preg_match")?;
    let mut found: Vec<(String, Map<String, Value>)> = vec![];
    for (package, data) in packages {
        let name = match query.mode {
            Mode::Vendor => package
                .name
                .split('/')
                .next()
                .unwrap_or_default()
                .to_string(),
            _ => package.name.clone(),
        };
        if found.iter().any(|(n, _)| *n == name) {
            continue;
        }
        // `ArrayLoader` keeps the type in lowercase, `library` without one.
        let kind = (data.get("type").and_then(Value::as_str))
            .map_or_else(|| "library".to_string(), str::to_lowercase);
        if query.kind.is_some_and(|k| k != kind) {
            continue;
        }
        let description = data.get("description").and_then(Value::as_str);
        let words = || {
            let keywords: Vec<String> = (data
                .get("keywords")
                .and_then(Value::as_array)
                .into_iter()
                .flatten())
            .map(|k| match k {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .collect();
            format!("{} {}", keywords.join(" "), description.unwrap_or_default())
        };
        if !(matches(&regex, &name) || (query.mode == Mode::Fulltext && matches(&regex, &words())))
        {
            continue;
        }
        let mut result = Map::new();
        if query.mode == Mode::Vendor {
            result.insert("name".into(), Value::from(name.as_str()));
            result.insert("description".into(), Value::Null);
        } else {
            result.insert("name".into(), Value::from(package.pretty_name.as_str()));
            result.insert(
                "description".into(),
                description.map_or(Value::Null, Value::from),
            );
            // `isAbandoned`, `(bool) $abandoned`; then `getReplacementPackage() ?: true`.
            match data.get("abandoned") {
                Some(Value::String(replacement)) if truthy(&Value::from(replacement.as_str())) => {
                    result.insert("abandoned".into(), Value::from(replacement.as_str()));
                }
                Some(abandoned) if truthy(abandoned) => {
                    result.insert("abandoned".into(), Value::Bool(true));
                }
                _ => {}
            }
        }
        found.push((name, result));
    }
    Ok(found.into_iter().map(|(_, result)| result).collect())
}

/// PHP's truthiness of a JSON value (`(bool)`, `!empty()`).
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !(s.is_empty() || s == "0"),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `Preg::grep($regex, $names)`: the names that match, in their order.
pub fn grep(regex: &Regex, names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|n| matches(regex, n))
        .cloned()
        .collect()
}

/// What `ComposerRepository::search` reports for a name it only knows from a list: the name, an empty description.
pub fn named(name: &str) -> Map<String, Value> {
    let mut result = Map::new();
    result.insert("name".into(), Value::from(name));
    result.insert("description".into(), Value::from(""));
    result
}

/// PHP's `urlencode`: letters, digits, `-`, `_` and `.` as they are, a space as `+`, any other byte as `%XX`.
pub fn urlencode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}
