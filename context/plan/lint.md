# Plan: lint (`pun lint`)

This plan covers how the linter works, the decided design and the build list (§7). The shared config schema is in
config.md, and the output is in output.md.

## 1. What it is

`pun lint` holds every rule that can change what code does. `pun lint` reports problems, and `pun lint --fix` applies
the fixes.

| Upstream | What moves into lint |
| --- | --- |
| Rector, with rector-laravel, rector-phpunit and pest-plugin-rector | Every rule except the Symfony, Doctrine and downgrade rules, rules upstream deprecated, and post-processors (../PLAN.md §2) |
| PHP-CS-Fixer and Pint | The risky fixers (format.md §4) and the code rules moved from format |
| Mago's linter | Its rules, as normal lint rules under Pun names |

The goal is that Pun makes the same changes as `rector process` for the rules a project uses, and that
`pun check --fix` writes the same bytes as `rector process && pint`.

## 2. How it works

Two engines run on a file in one pass (crates/pun-cli/src/run.rs):

1. **Native rules** (crates/pun-lint) run on Mago's syntax tree (§6). They return problems with a span, a message and
   help, and they return fixes as byte-range text edits. `Linter::fix` applies the fixes with
   `pun_lint::problem::apply_fixes` in rounds until none is left, with at most 100 rounds. `@pun-ignore` (rules.md
   §4) and the `[[lint.overrides]]` levels (crates/pun-cli/src/lint_plan.rs) apply here.
2. **The token path.** Lint rules that are PHP-CS-Fixer fixers run in the formatter's pipeline (format.md §2) in
   PHP-CS-Fixer's priority order, so `pun check --fix` keeps Pint's bytes. These are the risky fixers, the rules moved
   from format, and the `Pun/*` Mago ports. They report a file at its first changed line (Build 3).

All lint rules except `laravel/prefer-pivot-class` (rector-laravel 2.7.3) are native (PLAN.md §0). Type-aware rules
read no expression types from analyse yet (Build 8).

## 3. The config

The schema is in config.md §3 and §5. `[lint] preset`, `sets` and `[lint.rules]` (rules and groups) take `"off"`,
`"warn"` or `"error"`. Options go in a table with `level`, and `fix = "off"` makes a rule report-only.
`[[lint.overrides]]` work per path. Only `error` fails a run. `--deny-warnings`, `--max-warnings <n>` and `-A`, `-W`
and `-D` adjust a single run. A PHP-CS-Fixer or Rector name in `[lint.rules]` is an error that names the Pun ID.
pun-config resolves everything into `Config.lint.rules` (config.md), and pun-cli applies it per file
(lint_plan.rs).

## 4. Rules

Every lint rule in crates/pun-config/rules/mapping.toml is for 1.0. Each rule has a group, a fix safety, sets and a
source. The source is one upstream rule, several upstream rules in `merged`, or Mago (`origin = "mago"`). An upstream
rule is a Rector rule, a risky or moved PHP-CS-Fixer fixer, or a PHPStan rule class. rules.md §7 explains what is in
and out. For counts by source, preset and group, run `python3 -I scripts/check-rule-mapping.py`. The groups are the
topic groups that lint shares with format (format.md §8, config.md).

These are unsupported on purpose (../PLAN.md §2): rector-symfony, rector-doctrine and rector-downgrade-php; the
Symfony, Doctrine, JMS and Behat rules of Rector core; deprecated rules; post-processors; rules whose input does not
compile on PHP 8.4; and rules that upstream registers in no set by mistake. `pun migrate` names and skips them
(migrate.md §3).

## 5. Rector's CLI, flag for flag

| Rector | Pun |
| --- | --- |
| `rector process --dry-run` | `pun lint` |
| `rector process` | `pun lint --fix`, which does not format afterwards. `pun check --fix` does both. |
| `--config rector.php` | `--config pun.toml`. Only `pun migrate` reads rector.php. |
| `--only=SomeRector` | `--only <rule>`, not built yet |
| `--output-format console/json/github/gitlab/junit` | `--format`, with the same formats as `pun format` (format.md §9) |
| `--no-diffs`, `--no-progress-bar` | Pun does not need them, and `-q` prints nothing |
| `--clear-cache` | `--no-cache` (format.md §2) |
| `rector list-rules` | `pun explain <rule>` |

## 6. How lint edits code (decided: text edits)

Pun does not port Rector's format-preserving printer. Pun works as Ruff, Biome, oxlint and Mago do:
- Each rule finds a node in Mago's syntax tree and returns byte-range text edits.
- The engine applies the edits that do not overlap and loops until no rule has more.
- `pun format` or `pun check --fix` then fixes the layout of the inserted code.

Parity means that `format(pun lint --fix)` equals `format(rector process)` of Rector 2.9.2, on Rector's fixtures and
the corpus, except where Pun differs on purpose (PLAN.md §2). A later Rector release does not change this target.
Lint and analyse share Mago's tree, so `pun check` parses once. Type-aware rules, such as `add-return-type`, ask
pun-analyse for types, as Rector asks PHPStan.

## 7. Build

Steps 3, 7 and 8 are left (PLAN.md §3 Track B).

3. **Per-line problems for the token path.** *Done when* each change of a token-path rule is its own problem with a
   span, and the `@pun-ignore` line forms work for it.
7. **Every rule ported,** each passing Rector's fixtures. *Done when* every lint rule is native, which is the 1.0 bar.
   `laravel/prefer-pivot-class` is left.
8. **Type-aware rules** query analyse's index (analyse.md Build 3) instead of PHPStan. Until then, they read types from
   the syntax (Decisions). *Done when* pun-lint rules can read expression types, class subtyping and resolved
   constant values.

**Known differences from Rector.** These are step 7 follow-ups, with rows in PLAN.md §3 Track B.
- When a rule empties an alternative-syntax body, Rector rewrites the body with braces. Pun does so only in
  `no-useless-continue`.
- When Rector prints a heredoc anew, the heredoc gets php-parser's indent in Rector and keeps its bytes in Pun.
- Take a `switch` with only a `default`, or an `if` and `return null` pair, that is a whole function body, `if` body or
  loop body. Rector reprints the parent. Pun does so only for the function bodies of `no-redundant-null-check`, so
  elsewhere a signature split over several lines stays split.
- `no-useless-override` and `no-useless-constructor` treat reordered union types as different and compare
  intersections in declared order. These two rules and `no-redundant-default-argument` do not read a non-empty array
  default or a class constant default, and they keep the code. Pun does not read a parent's `@method` tag.

## 8. `pun init` and lint presets

**New project.** `pun init` asks for the format preset (`laravel` or `psr12`), the analyse preset (`basic` to `max`,
default `recommended`, analyse.md Decisions) and the lint preset (`essential`, `recommended` or `strict`, default
`recommended`). It does not ask about Laravel, Pest and PHPUnit. `pun init` writes `[extensions]` from composer.lock.

**Migrated project.** `pun migrate` writes the exact rules the old config runs. It writes Rector's sets as `rector/*`
sets, then only the rules that differ. On a terminal, `--offer-preset` then offers the closest preset with a count of
new problems.

```toml
[lint]
preset = "recommended"                              # Pun's picks: essential < recommended < strict
sets = ["rector/dead-code", "rector/code-quality"]  # Rector's sets, exactly
```

- **Presets.** Each lint rule's `preset` field in mapping.toml names the lowest preset that holds it. `essential`
  holds likely bugs and dead code with safe fixes. `recommended` adds modernize, code-quality and ecosystem quality
  rules. `strict` adds types, privatization, early returns, coding style and every unsafe fix. Rules in no preset are
  opt-in.
- **Rector sets.** scripts/gen-rector-sets.py writes them to rules/rector-sets.json. They are `rector/<set>`,
  `rector-laravel/<set>`, `rector-phpunit/<set>`, `pest/<set>`, and `rector/php-sets` for `withPhpSets()`, which holds
  every `rector/phpNN` up to `[php] version`. When only a set brings in a merged rule, that rule runs only the set's
  Rector rules, through the `checks` options that `pun migrate` writes. Rector rules that are format rules in Pun stay
  in `[format]`.
- **When a rule runs.** A rule runs when the preset or a set holds it, its gates (PHP version, extension) allow it, and
  no group or rule line turns it off. With no preset and no sets, only named rules and groups run.
- The old sets (`dead-code`, `modernize`, ...) are config errors that name their `rector/*` replacement.

## Decisions

Pushpak:
- Lint uses text edits (§6). Pun does not port the php-parser printer.
- **Topic groups**, shared with format and analyse (`lint/imports/no-unused`, `lint/laravel/no-request-all`). Intent
  stays as data. Each upgrade target has its own group (`lint/laravel-13/...`, `lint/php-8.5/...`).
- New projects get presets and sets, and migrated projects get explicit rules (§8).
- **Laravel, Pest and PHPUnit rules come from `[extensions]`** (../PLAN.md §2 "Extensions"). `pun init` and
  `pun migrate` fill it from composer.lock, version rules included. Users can switch off each extension's group. There
  is nothing to install.
- **`--fix` applies every fix of every enabled rule**, as Rector does. There is no `--unsafe` flag, and `[fix:unsafe]`
  is only an output label. A report-only rule takes `fix = "off"`.
- **Only `error` fails, and `warn` never does.** Enabled rules are `error` unless set to `warn`. `pun migrate` sets
  every rule to `error`.
- Severity follows oxlint. A rule takes `"off"`, `"warn"` or `"error"`, and options go in a table with `level`
  (`"imports/ordered" = { level = "warn", sort = "alphabetical" }`). `style = "warn"` in `[lint.rules]` sets a group,
  and a rule's own line wins. A run takes `--deny-warnings`, `--max-warnings <n>`, and `-A`, `-W` or
  `-D <rule or group>`. `[[lint.overrides]]` take `files = ["tests/**"]`.
- **Every lint rule for 1.0 is native before 1.0.** That is every non-deprecated rule of Rector, rector-laravel,
  rector-phpunit and the Pest plugin, upgrade sets below the floor included, minus the exclusions in §4.
- Mago's rules are normal lint rules, and there is no `pun lint --mago`.
- **`pun lint --fix` doesn't format.** `pun check --fix` lints, then formats (commands.md §3).
- **Pun never delegates unported rules.** Migrate names and skips them. A hand-written pun.toml that names one is a
  config error (exit 2).
- Upgrades are lint rules in their own groups, not a separate command.

Assistant's calls:
- **Rule shape.** The engine calls a rule for every node with its ancestor stack. The rule returns reports with a
  span, a message, help and an optional `pun_lint::problem::Fix`, and it declares a lowest PHP version. When a round's
  fixes break the syntax, Pun leaves the file unchanged and reports an error that names the rules.
- **Rounds** run until nothing is left, with at most 100, as Ruff does. Rector 2.8.4 reruns on the same tree, so rules
  whose fix would match again use `Rule::once`. Where Pun still merges more than Rector, the Oracle fixtures leave
  those cases out. One example is three equal `if`s, which Pun merges into one where Rector merges two.
- **The Rector oracle** is rector-src at the tag that Pinkary's lock pins (fixtures, `.oracle/rector`), plus the
  released rector/rector that `scripts/oracle-rector/composer.lock` locks (`.oracle/rector-bin`).
- **Meaning over bytes.** Where Rector's output changes behaviour or is invalid PHP, Pun writes the valid fix that
  keeps the meaning. Where Rector crashes, Pun leaves the code alone. These cases are `Pun/` fixtures.
- **Parentheses.** Pun builds new code from the source text of the kept nodes. It adds parentheses where precedence
  needs them, including around a moved expression. It adds none on the right of the same associative operator, as
  Rector prints it.
- **Bodies.** Where one statement becomes several in a single-statement body, Pun adds braces, as Rector does. Colon
  bodies keep the colon syntax. Rector reprints them with braces, and the laravel format preset makes both equal. Pun
  leaves a statement that ends in `?>` alone.
- **Shared code** lives in `crates/pun-lint/src/rules/support/`. `rules/support/statement_edits.rs` still copies token
  helpers of `support/statements.rs` (PLAN.md row).
- **Syntax stands in for types until Build 8.** `syntax_types` decides `bool`, `int`, `array` or `string` from
  literals, typed parameters that are never written, locals with one type on every write, and the built-in functions
  listed in `crates/pun-lint/data/`. Pure functions and built-in throwables come from the same data, which
  `scripts/gen-lint-data.py` generates from pun-phpstan's symbols. Nothing in a trait has a type, as in Rector. Where
  the syntax cannot tell, the rule keeps the code.
- **Facts.** Rules that read classes, parents, interfaces and traits scan the whole project
  (`facts::set_project_scan`). Fixtures load rector-laravel's Illuminate stubs (`tests/rector-laravel-stubs`).
- **Types where Mago differs from PHPStan.** pun-lint gives `preg_match()` and `preg_match_all()` PHPStan's `$matches`
  types (data/phpstan-preg-match.stub). It follows `@mixin` along method-call chains as PHPStan does without Larastan.
  It types `parse_url()` with a constant component, and a narrowed `method_exists()`, as PHPStan does.
- **Mago's rules** are report-only unless noted. The expected problems (`start end message`) come from the Mago binary
  run on each rule's doc snippets plus extra cases, in `tests/mago/<group-name>/{Mago,Own}`.
  `tags/no-invalid-open-tag` reports the tag itself, and `control-flow/no-negated-condition` has an unsafe fix that
  Mago lacks.
- **Docblocks** print as Rector 2.6.1 printed them. Pun does not port Rector 2.8.4's format-preserving docblock printer
  or its Doctrine annotation parser. So some cases differ (the `Pun/` cases in tests/rector_types_doc.rs), and some
  refactor Oracle cases hold Rector 2.6.1's output (tests/rector_refactor.rs).
- **`scripts/lint-vs-rector.py`** runs `laravel/prefer-request-validate` alone, because the rule changes nodes in
  place and Rector's JSON never names it. The script's rector.php imports rector-laravel's config/config.php. Without
  that import, `laravel/prefer-request-server` writes invalid PHP.
