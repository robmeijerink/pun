//! `pun migrate --update`: an existing pun.toml in the spelling Pun writes today. It edits the text, so comments and
//! order stay.

use anyhow::{Context, Result, bail};
use std::path::Path;
use toml_edit::{Decor, DocumentMut, InlineTable, Item, Key, RawString, Table, Value};

pub struct Update {
    pub toml: String,
    /// What changed, one line each; empty when pun.toml is up to date.
    pub changes: Vec<String>,
}

pub fn update(root: &Path, text: &str) -> Result<Update> {
    let mut doc: DocumentMut = (text.replace("\r\n", "\n").parse())
        .with_context(|| format!("invalid {}", root.join("pun.toml").display()))?;
    let mut changes = rename_merged(&mut doc);
    let before = super::rector::resolve(root, &doc.to_string())?;
    changes.extend(blade(&mut doc));
    changes.extend(switches(&mut doc));
    changes.extend(groups(&mut doc));
    if changes.is_empty() {
        return Ok(Update {
            toml: text.into(),
            changes,
        });
    }
    let toml = doc.to_string();
    if super::rector::resolve(root, &toml)?.show() != before.show() {
        bail!(
            "updating pun.toml would change its settings, so it stays as it is. Please report this with your pun.toml: https://github.com/shipfastlabs/pun/issues"
        );
    }
    Ok(Update {
        toml: if text.contains("\r\n") {
            toml.replace('\n', "\r\n")
        } else {
            toml
        },
        changes,
    })
}

/// Lint rules merged into another one take its name. One whose new name is there too stays, and reading the config
/// names both.
fn rename_merged(doc: &mut DocumentMut) -> Vec<String> {
    let mut changes = vec![];
    let Some(lint) = doc.get_mut("lint") else {
        return changes;
    };
    if let Some(rules) = child(lint, "rules") {
        rename_in(rules, &mut changes);
    }
    match child(lint, "overrides") {
        Some(Item::ArrayOfTables(overrides)) => {
            for o in overrides.iter_mut() {
                if let Some(rules) = o.get_mut("rules") {
                    rename_in(rules, &mut changes);
                }
            }
        }
        Some(Item::Value(Value::Array(overrides))) => {
            for o in overrides.iter_mut() {
                let rules = o.as_inline_table_mut().and_then(|o| o.get_mut("rules"));
                if let Some(Value::InlineTable(rules)) = rules {
                    rename_inline(rules, &mut changes);
                }
            }
        }
        _ => {}
    }
    changes
}

fn rename_in(rules: &mut Item, changes: &mut Vec<String>) {
    match rules {
        Item::Table(t) => {
            let names: Vec<String> = t.iter().map(|(k, _)| k.to_string()).collect();
            for name in &names {
                let (key, item) = t.remove_entry(name).expect("a key of this table");
                let key = renamed(key, |new| t.contains_key(new), &names, changes);
                t.insert_formatted(&key, item);
            }
        }
        Item::Value(Value::InlineTable(t)) => rename_inline(t, changes),
        _ => {}
    }
}

fn rename_inline(t: &mut InlineTable, changes: &mut Vec<String>) {
    let names: Vec<String> = t.iter().map(|(k, _)| k.to_string()).collect();
    for name in &names {
        let (key, value) = t.remove_entry(name).expect("a key of this table");
        let key = renamed(key, |new| t.contains_key(new), &names, changes);
        t.insert_formatted(&key, value);
    }
}

fn renamed(
    key: Key,
    taken: impl Fn(&str) -> bool,
    names: &[String],
    changes: &mut Vec<String>,
) -> Key {
    let new = crate::merged_into(key.get()).and_then(|id| id.strip_prefix("lint/"));
    match new.filter(|new| !taken(new) && !names.iter().any(|n| n == new)) {
        Some(new) => {
            changes.push(format!("`{}` is now `{new}`", key.get()));
            Key::new(new).with_leaf_decor(key.leaf_decor().clone())
        }
        None => key,
    }
}

/// `"laravel/blade" = true` in `[format.rules]` becomes `[format] blade`.
fn blade(doc: &mut DocumentMut) -> Option<String> {
    let format = doc.get_mut("format")?;
    let rules = child(format, "rules")?.as_table_like_mut()?;
    let name = ["laravel/blade", "format/laravel/blade"]
        .into_iter()
        .find(|n| {
            (rules.get(n)).is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("on"))
        })?;
    let mut kept = rules.key(name).map(|k| comments(k.leaf_decor()))?;
    kept += &comments(rules.get(name)?.as_value()?.decor());
    rules.remove(name);
    if rules.is_empty()
        && !(format.get("rules").and_then(Item::as_table))
            .is_some_and(|t| t.is_implicit() || !comments(t.decor()).is_empty())
    {
        format.as_table_like_mut()?.remove("rules");
    }
    if let Some(table) = format.as_table_mut().filter(|t| t.is_implicit()) {
        // The new `[format]` comes first, so it takes what stood above `[format.rules]`.
        if let Some(rules) = table.get_mut("rules").and_then(Item::as_table_mut) {
            let above = std::mem::take(rules.decor_mut());
            rules.decor_mut().set_prefix("\n");
            *table.decor_mut() = above;
        }
        table.set_implicit(false);
    }
    let format = format.as_table_like_mut()?;
    if !format.contains_key("blade") {
        format.insert("blade", toml_edit::value("prettier"));
    }
    if !kept.is_empty() {
        let mut key = format.key_mut("blade")?;
        let own = raw(key.leaf_decor().prefix()).to_string();
        key.leaf_decor_mut().set_prefix(format!("{kept}{own}"));
    }
    Some("`\"laravel/blade\"` in [format.rules] is now `blade` in [format]".into())
}

/// `true` and `false` in `[format.rules]` become `"on"` and `"off"`.
fn switches(doc: &mut DocumentMut) -> Option<String> {
    let rules = child(doc.get_mut("format")?, "rules")?;
    let mut changed = 0;
    for (_, item) in rules.as_table_like_mut()?.iter_mut() {
        if let Some(v) = item.as_value_mut()
            && let Some(on) = v.as_bool()
        {
            let decor = v.decor().clone();
            *v = Value::from(if on { "on" } else { "off" });
            *v.decor_mut() = decor;
            changed += 1;
        }
    }
    (changed > 0).then(|| {
        let rules = if changed == 1 { "rule" } else { "rules" };
        format!(
            "{changed} {rules} in [format.rules]: `true` and `false` are now `\"on\"` and `\"off\"`"
        )
    })
}

/// `[lint.groups]` joins `[lint.rules]`, groups first.
fn groups(doc: &mut DocumentMut) -> Option<String> {
    let lint = doc.get_mut("lint")?;
    if let Item::Value(Value::InlineTable(_)) = lint {
        *lint = Item::Table(std::mem::take(lint).into_table().ok()?);
    }
    let lint = lint.as_table_mut()?;
    let groups = lint.remove("groups")?;
    let Some(rules) = lint.remove("rules") else {
        lint.insert("rules", groups);
        return Some("[lint.groups] is now [lint.rules]".into());
    };
    let (mut groups, mut rules) = (groups.into_table().ok()?, rules.into_table().ok()?);
    let mut above = comments(groups.decor());
    let mut all = Table::new();
    *all.decor_mut() = rules.decor().clone();
    all.set_position(rules.position());
    all.set_dotted(rules.is_dotted());
    for from in [&mut groups, &mut rules] {
        let names: Vec<String> = from.iter().map(|(k, _)| k.to_string()).collect();
        for name in names {
            let (mut key, item) = from.remove_entry(&name)?;
            if !above.is_empty() {
                let own = raw(key.leaf_decor().prefix()).to_string();
                key.leaf_decor_mut()
                    .set_prefix(format!("{}{own}", std::mem::take(&mut above)));
            }
            all.insert_formatted(&key, item);
        }
    }
    lint.insert("rules", Item::Table(all));
    Some("[lint.groups] is now part of [lint.rules]".into())
}

/// The entry `key` of a table. `Item::get_mut` adds an empty one when there is none.
fn child<'i>(item: &'i mut Item, key: &str) -> Option<&'i mut Item> {
    item.as_table_like_mut()?.get_mut(key)
}

fn raw(text: Option<&RawString>) -> &str {
    text.and_then(RawString::as_str).unwrap_or_default()
}

/// The comments around a key, value or header, one per line.
fn comments(decor: &Decor) -> String {
    [decor.prefix(), decor.suffix()]
        .into_iter()
        .flat_map(|t| raw(t).lines())
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .flat_map(|l| [l, "\n"])
        .collect()
}
