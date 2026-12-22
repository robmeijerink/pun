# Plan: `pun migrate`

Status: `--remove-tools` is still open (../PLAN.md §4).

## 1. What it is

`pun migrate` moves a project's pint.json, .php-cs-fixer(.dist).php, rector.php and phpstan.neon into one pun.toml. It
moves everything Pun supports and names everything it doesn't. pun-harness checks the result. Running `pun migrate`
and then `pun check --fix` gives the same files as the old tools.

## 3. The decided behaviour

**Migrate names each unsupported item, skips it, and asks for a PR.** It never falls back to PHP. Sample output:
```
 ✔ pint.json        → [format] preset laravel, 6 rules changed, 3 risky rules → [lint]
 ✔ phpstan.neon     → [analyse] 212 rules (level 6), 14 ignoreErrors
 ⚠ phpdoc_tag_casing                   not supported by Pun yet; skipped
   Want them? Send a PR to https://github.com/shipfastlabs/pun
 ⚠ phpstan-baseline.neon was not copied. Run `pun analyse --generate-baseline` for a Pun baseline.
```

- On a terminal, a picker lists the pint.json, .php-cs-fixer.php, phpstan.neon, rector.php and mago.toml files that
  migrate detects. `--from pint,phpstan`, `--yes`, agent mode and a run without a terminal skip the picker.
- Migrate does not support mago.toml yet, and the picker lists it as "not supported yet". When the project has no
  config at all, migrate offers a starter pun.toml.
- A second run of migrate gives the same result as the first.
- `--update` reads no other tool's config. It rewrites an existing pun.toml in the newest spelling (config.md Decisions).
- For pint.json and .php-cs-fixer.php, migrate writes the preset, then the rules that differ from it, with TOML option
  names. It expands `per` into explicit rules. A `symfony` preset stops migrate with an error. Risky and code-deleting
  rules go to `[lint.rules]` at `error`. Migrate names custom fixer classes as unsupported. `setIndent("\t")` and
  `setLineEnding("\r\n")` become the options of `whitespace/indentation-type` and `whitespace/line-ending`. Migrate
  names a 2-space indent as unsupported.
- Migrate expands rule sets from the pinned PHP-CS-Fixer's own definitions in `crates/pun-config/presets/sets.json`,
  which `scripts/export-rule-sets.php` exports. The `@auto` sets read the project's composer.json, so migrate leaves
  them unexpanded and names them. Without a pun.toml, `pun format --preset per` names per's unported rules by Pun ID.
- "Can run" means that Pun has a native fixer for the rule (`pun_fixers::all`). config.md Decisions ("Errors") applies
  the same test at run time. Migrate names a rule without a native fixer and leaves it out. That covers a rule with no
  Pun ID, a deprecated rule, a rule not ported yet, and a rule with an option that TOML can't hold. Migrate writes a
  preset rule that Pun can't run as `"off"`, so the migrated pun.toml always runs, and migrate exits 0.
- Migrate moves pint.json's paths, exclude, notPath and notName to `[format]` (`not-name`). It reads a
  `.php-cs-fixer.php` Finder in the same `php -r` run. `in()` folders become `[files] paths`, relative, with the root
  left out. `exclude()` without the default `vendor`, `notPath()` and `notName()` become `[format]` keys. Migrate names
  any other Finder call, a `name()` other than `*.php`, or a non-Symfony Finder as
  `Finder <call>: no pun.toml key for it`. It leaves out an empty Finder list.
- From rector.php, migrate carries over paths and skip. Rector's sets map one to one onto `rector/*` sets
  (`withPhpSets()` to `rector/php-sets`). Single rules go to `[lint.rules]`, and the PHP and Laravel level sets go to
  the upgrade groups, all at `error`. Migrate names Symfony, Doctrine and downgrade sets as unsupported.
- From phpstan.neon, migrate expands the level into the exact rules it ran, turns parameters into rule options, and
  turns `ignoreErrors` into `[[analyse.ignore]]`. `reportUnmatched: false` and `reportUnmatchedIgnoredErrors: false`
  become `report-unmatched = false` on each entry. Migrate names every extension that isn't built in. Larastan, Pest's
  plugin, phpstan-phpunit, strict-rules and deprecation-rules are built in. `stubFiles` carry over.
- Migrate writes `[extensions]` for the Laravel, Pest and PHPUnit packages that composer.lock locks.
- Upstream names that do the same thing, such as Pint's `array_push` and Rector's
  `ChangeArrayPushToArrayAssignRector`, map to one Pun rule, and migrate writes that rule once. When a pun.toml uses an
  old Pun ID, Pun stops with an error that names the new rule. `docs/content/docs/migrate/merged-rules.mdx` lists every
  merge.
- Migrate never copies baselines. It tells the user to run `pun analyse --generate-baseline`.
- Migrate rewrites ignore comments. `@php-cs-fixer-ignore` becomes `@pun-ignore-file` with Pun IDs. When the run also
  migrates phpstan.neon, `@phpstan-ignore <identifiers>` becomes `@pun-ignore <rule IDs>`. `@phpstan-ignore-line` and
  `-next-line` become `@pun-ignore` and `@pun-ignore-next-line`, naming the rules analyse reports on that line.
  Migrate leaves a comment it can't map as it is and names it.
- The closest-preset offer is opt-in. With `--offer-preset` on a terminal, migrate writes the exact rules and then
  offers the closest preset, with the count of problems the switch adds and drops. Without the flag it never asks,
  because the exact rules are what the project ran (Pushpak).
- Migrate does not edit workflows. It doesn't touch composer scripts, CI, hooks or editor settings. The future
  `pun-init` and `pun-migrate` agent skills will.

## Decisions

- Migration is complete and explicit (Pushpak). Migrate names unsupported items and skips them with a request for a
  PR, and never sends them to PHP. It never copies baselines. Everything migrates at `error`. Migrate does not wire up
  workflows.
