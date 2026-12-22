//! The variables a run sets for itself and every process it starts, where Composer would `putenv` them
//! (`SHELL_VERBOSITY`, `COMPOSER_CACHE_DIR`, `COMPOSER`, `COMPOSER_ROOT_VERSION`, `COMPOSER_DEV_MODE`). The process's
//! own environment never changes: [`set`] records a value (or its removal) over it, [`var`] reads through the
//! record, and [`apply`] gives a child the same view.

use std::process::Command;
use std::sync::RwLock;

static SET: RwLock<Vec<(&'static str, Option<String>)>> = RwLock::new(Vec::new());

/// Sets `key` to `value` for the rest of the run, or removes it with `None`.
pub fn set(key: &'static str, value: Option<String>) {
    let mut set = SET.write().expect("the environment");
    set.retain(|(k, _)| *k != key);
    set.push((key, value));
}

/// The variable `key` as the run sees it: what [`set`] gave it, else the process's environment.
#[must_use]
pub fn var(key: &str) -> Option<String> {
    match SET
        .read()
        .expect("the environment")
        .iter()
        .find(|(k, _)| *k == key)
    {
        Some((_, value)) => value.clone(),
        None => std::env::var(key).ok(),
    }
}

/// Gives `command` the variables [`set`] changed, before any the caller sets on it.
pub fn apply(command: &mut Command) -> &mut Command {
    for (key, value) in SET.read().expect("the environment").iter() {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    command
}
