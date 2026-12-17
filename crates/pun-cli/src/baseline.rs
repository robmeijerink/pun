use crate::analyse::Finding;
use crate::render::RunError;
use crate::report::Abort;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// The command a baseline belongs to: `pun analyse` (`[analyse] baseline`) or `pun lint` (`[lint] baseline`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Analyse,
    Lint,
}

impl Kind {
    pub(crate) fn command(self) -> &'static str {
        match self {
            Kind::Analyse => "analyse",
            Kind::Lint => "lint",
        }
    }

    pub(crate) fn default_file(self) -> &'static str {
        match self {
            Kind::Analyse => "pun-baseline.toml",
            Kind::Lint => "pun-lint-baseline.toml",
        }
    }

    fn header(self) -> String {
        let (cmd, what) = match self {
            Kind::Analyse => ("analyse", "errors"),
            Kind::Lint => ("lint", "problems"),
        };
        format!(
            "# Pun's {cmd} baseline: {what} `pun {cmd}` doesn't report. Regenerate it with\n# `pun {cmd} --generate-baseline`.\n\n"
        )
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Baseline {
    variant: Variant,
    #[serde(default)]
    issues: Vec<Issue>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Variant {
    Loose,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
struct Issue {
    file: String,
    code: String,
    message: String,
    count: u32,
}

type Key = (String, String, String);

/// The files a run checked when it checked only some of the project's (paths, `--dirty`, `--diff`, `--staged`),
/// relative to the root with `/` separators; `None` for a run over the whole project.
pub(crate) type Scope = Option<HashSet<String>>;

/// Whether the entry for `file` is about a file the run checked. An analyse entry's `path (in context of Class)`
/// belongs to `path`.
fn in_scope(scope: Option<&HashSet<String>>, file: &str) -> bool {
    let file = file.split_once(" (in context of ").map_or(file, |f| f.0);
    scope.is_none_or(|s| s.contains(file))
}

/// The entries of a baseline not yet used up: each (file, rule, message) with the count still to hide.
pub(crate) struct Left(BTreeMap<Key, u32>);

impl Left {
    /// Hides one problem when an entry still covers it.
    pub(crate) fn take(&mut self, file: &str, rule: &str, message: &str) -> bool {
        let key = (
            file.replace('\\', "/"),
            rule.to_string(),
            message.to_string(),
        );
        match self.0.get_mut(&key) {
            Some(n) if *n > 0 => {
                *n -= 1;
                true
            }
            _ => false,
        }
    }

    /// The counts no problem used up, among the entries of the files the run checked: an entry for a file a
    /// partial run left alone is not stale.
    pub(crate) fn unmatched(&self, scope: Option<&HashSet<String>>) -> usize {
        (self.0.iter())
            .filter(|((file, _, _), _)| in_scope(scope, file))
            .map(|(_, &n)| n as usize)
            .sum()
    }
}

/// The baseline at `path` that generating one for `scope` (part of the project) adds to: nothing for a whole
/// project's run, or when there is none yet.
pub(crate) fn previous(
    path: &Path,
    kind: Kind,
    scope: Option<&HashSet<String>>,
) -> Result<Option<Baseline>> {
    if scope.is_none() || !path.exists() {
        return Ok(None);
    }
    Baseline::read(path, kind).map(Some)
}

impl Baseline {
    /// A baseline of `problems`, each a (file, rule, message).
    pub(crate) fn of<'a>(
        problems: impl IntoIterator<Item = (&'a str, &'a str, &'a str)>,
    ) -> Baseline {
        let mut counts: BTreeMap<Key, u32> = BTreeMap::new();
        for (file, rule, message) in problems {
            let key = (
                file.replace('\\', "/"),
                rule.to_string(),
                message.to_string(),
            );
            *counts.entry(key).or_default() += 1;
        }
        Baseline {
            variant: Variant::Loose,
            issues: (counts.into_iter())
                .map(|((file, code, message), count)| Issue {
                    file,
                    code,
                    message,
                    count,
                })
                .collect(),
        }
    }

    pub(crate) fn read(path: &Path, kind: Kind) -> Result<Baseline> {
        let fail = |message: String| -> anyhow::Error {
            let error = RunError {
                path: Some(path.to_path_buf()),
                line: None,
                message: message.clone(),
                hint: Some(format!(
                    "run `pun {} --generate-baseline` to write it again",
                    kind.command()
                )),
            };
            Abort::pun(format!("{}: {message}", path.display()), error).into()
        };
        let text = std::fs::read_to_string(path)
            .map_err(|e| fail(format!("can't read the baseline: {e}")))?;
        toml::from_str(&text).map_err(|e| fail(format!("invalid baseline: {}", e.message())))
    }

    pub(crate) fn write(&self, path: &Path, kind: Kind) -> Result<()> {
        let text = format!("{}{}", kind.header(), toml::to_string(self)?);
        crate::run::write_generated(path, text.as_bytes()).map_err(|e| {
            let message = format!("can't write the baseline to {}: {e}", path.display());
            Abort::plain(message, None).into()
        })
    }

    /// The entries to use up; an entry listed twice (a hand-merged baseline) covers both counts.
    pub(crate) fn left(&self) -> Left {
        let mut left: BTreeMap<Key, u32> = BTreeMap::new();
        for i in &self.issues {
            let n = left
                .entry((i.file.clone(), i.code.clone(), i.message.clone()))
                .or_default();
            *n = n.saturating_add(i.count);
        }
        Left(left)
    }

    /// Drops the ignorable findings the baseline covers; the counts no finding used up in `scope`.
    pub(crate) fn filter(
        &self,
        findings: &mut Vec<Finding>,
        scope: Option<&HashSet<String>>,
    ) -> usize {
        let mut left = self.left();
        findings.retain(|f| !(f.ignorable() && left.take(&f.rel, &f.rule, &f.message)));
        left.unmatched(scope)
    }

    /// This baseline, plus the entries of `old` for the files outside `scope`: generating a baseline from part of
    /// the project replaces only that part's entries.
    pub(crate) fn keeping(
        mut self,
        old: Option<Baseline>,
        scope: Option<&HashSet<String>>,
    ) -> Baseline {
        let (Some(old), Some(_)) = (old, scope) else {
            return self;
        };
        (self.issues).extend(old.issues.into_iter().filter(|i| !in_scope(scope, &i.file)));
        self.issues.sort();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::Baseline;
    use std::collections::HashSet;

    fn of(problems: &[(&str, &str, &str)]) -> Baseline {
        Baseline::of(problems.iter().copied())
    }

    /// A baseline generated from part of the project keeps the other files' entries; a whole run replaces them.
    #[test]
    fn a_partial_baseline_keeps_the_rest() {
        let old = || {
            of(&[
                ("a.php", "r", "m"),
                ("b.php", "r", "m"),
                ("c.php (in context of C)", "r", "m"),
            ])
        };
        let scope = HashSet::from(["a.php".to_string(), "c.php".to_string()]);
        let new = of(&[("a.php", "r", "other")]).keeping(Some(old()), Some(&scope));
        assert_eq!(new, of(&[("a.php", "r", "other"), ("b.php", "r", "m")]));
        assert_eq!(of(&[]).keeping(Some(old()), None), of(&[]));
    }

    /// Only the entries of the files a run checked can go stale; a duplicated entry covers both counts.
    #[test]
    fn unmatched_counts_the_checked_files() {
        let b = of(&[("a.php", "r", "m"), ("b.php", "r", "m")]);
        let scope = HashSet::from(["a.php".to_string()]);
        assert_eq!(b.left().unmatched(Some(&scope)), 1);
        assert_eq!(b.left().unmatched(None), 2);

        let mut twice = of(&[("a.php", "r", "m")]);
        twice.issues.extend(of(&[("a.php", "r", "m")]).issues);
        let mut left = twice.left();
        assert!(left.take("a.php", "r", "m") && left.take("a.php", "r", "m"));
        assert!(!left.take("a.php", "r", "m"));
    }
}
