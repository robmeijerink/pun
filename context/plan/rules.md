# Plan: rule placement, overlaps, naming and the mapping data

Pun replaces PHP-CS-Fixer and Pint, Rector, PHPStan with its extensions, Larastan and Mago's linter. This file says
where each rule lives, how overlaps resolve, how rules are named and ignored, and what the mapping data holds. Rule
IDs, groups, presets, sets and levels are in config.md §4-§5.

The data is [`crates/pun-config/rules/mapping.toml`](../../crates/pun-config/rules/mapping.toml). It lists every Pun
rule and every upstream rule. Each upstream entry points at a Pun rule or gives a reason for a drop or for being
unsupported. The file drives `pun migrate`, `pun explain <rule>` and the generated migration docs.
`scripts/check-rule-mapping.py` checks it (§5).

## 1. Placement

| Command | Owns | Never | Fix |
| --- | --- | --- | --- |
| `pun format` | Layout, casing, and the spelling of the same construct (`array()` to `[]`, quotes, `else if` to `elseif`, `\Foo` to an import). It also sorts lists whose order means nothing (imports, union types, `implements`, PHPDoc tags) | Changes behaviour, removes code, adds or removes PHPDoc, rewrites one construct into another, or changes declarations or member order | Always applied, and safe on save |
| `pun lint` | Every other edit, and every report that one file can decide. Types may make a fix safer | Pure layout | Each fix is labelled safe, unsafe or none, and `--fix` applies all of them |
| `pun analyse` | Reports that need type inference or other files | Edits files | None. A report that a lint or format rule can fix belongs to that rule |

Pun applies these tests in order, and the first match wins:

1. **Risky in PHP-CS-Fixer?** The rule goes to lint, labelled unsafe. Pun keeps upstream's risky flag as it is.
2. **Only layout, casing or spelling?** The rule goes to format. A Rector or Mago rule that does the same maps onto
   the format rule.
3. **Any other edit?** The rule goes to lint, labelled safe or unsafe. This includes the 40 safe PHP-CS-Fixer fixers
   that delete or restructure code (commands.md §4).
4. **A report that one file can decide without types?** The rule goes to lint, with no fix.
5. **Anything else** goes to analyse.

**Exception for parity.** Every PHPStan core and Larastan identifier stays in analyse until 1.0, so `pun analyse`
matches `phpstan analyse`. Two of them are carved out and map to format: `whitespace.bom` and `whitespace.fileEnd`.
The tests place strict-rules and deprecation-rules like any other rule.

## 2. Overlaps

Every overlap cluster ends as one Pun rule in one command, unless the one-to-one rule in §7 splits it.

| # | Overlap | Home | The others at migrate time |
| --- | --- | --- | --- |
| O1 | A format-safe PHP-CS-Fixer fixer and a Rector or Mago rule | The format rule, or the lint rule if the fixer is one of the 40 | Enabling the Rector or Mago rule enables it. PHP-CS-Fixer's options win, and migrate prints the other options it drops |
| O2 | A risky PHP-CS-Fixer fixer and anything | One lint rule, unsafe | All of them map to it |
| O3 | Rector, Mago and Pun rules with no PHP-CS-Fixer rule | One lint rule | All of them map to it. Where their strategies differ, the rule covers both |
| O4 | A syntax-only strict-rules ban and a fixer | Lint | `ignoreErrors` entries and `@phpstan-ignore` comments for the identifier move to the lint rule |
| O5 | A type-aware report and a fixer (PHPStan `method.unused` and an unused-private-method fixer) | The lint (or format) rule. Analyse keeps only the identifiers that no rule fixes (Pushpak) | The PHPStan class and identifiers map to the fixer, so `ignoreErrors`, `@phpstan-ignore` and `pun migrate` move to it. `pun analyse` still reports them, under the lint rule's ID, when a PHPStan class that reports them runs, which happens when its analyse rule or the lint rule is on. The reason is that lint rules see no types, and an error must show in lint or analyse (Pushpak) |
| O6 | A fixer whose safety depends on types | One lint rule | The fix is safe where analysis proves it and unsafe otherwise. `--fix` applies both |
| O7 | Rules that contradict each other | Both stay | They are listed in `[meta] conflicts`, and config loading refuses a config that enables both |
| O8 | Upstream rules that are deprecated or do nothing | The successor | Each maps to the successor, or migrate drops it with a note in its output |
| O9 | Out of scope: rector-symfony, rector-doctrine, rector-downgrade-php, Rector core's and PHP-CS-Fixer's Doctrine, Symfony, Behat and JMS rules, Mago's WordPress, Psl, Symfony and Drupal rules, PHPStan's `phpstanApi.*` | None | Each is `unsupported`, and migrate names it and skips it |

For example, PHP-CS-Fixer's `strict_comparison` and Mago's `identity-comparison` map to
`lint/types/no-loose-comparison`. Its fix is `mixed`. The fix is safe where analysis proves both operands have the
same type, and unsafe otherwise.

These pairs conflict and are listed in `[meta] conflicts`: `format/imports/single-per-statement` and
`format/imports/group`, `lint/control-flow/prefer-bare-return` and `lint/complexity/require-consistent-return`, and
`lint/style/prefer-short-ternary` and `lint/style/no-short-ternary`. No preset or set may enable both sides.

## 3. Naming style and vocabulary

config.md §4 defines the ID shape (`<command>/<group>/<name>`), the group list and the rule that there are no aliases.
Within that shape:

- Format names describe the construct (`arrays/syntax`, `imports/ordered`). A format name starts with `no-` only when
  the rule removes something (`whitespace/no-trailing`). See format.md §8.
- Lint names start with a verb. `no-` removes or bans something. `prefer-X` replaces code with X. `add-` inserts
  something Pun can infer (types, attributes, PHPDoc). `require-` reports, and may insert, what a policy requires.
  Most PHP-version rules are `prefer-X`, and the ones that fix code a newer PHP removed are `no-X`.
- Configurable codemods use `rename-`, `replace-`, `remove-`, `change-` and `wrap-`, and only in the `refactor` group.
- Analyse names name the problem: `undefined/method`, `types/argument`, `condition-always-true`.
- A name does not repeat its group, is kebab-case, and is unique within its group.
- A name is short and familiar. It has two to four words and never names the upstream mechanism. Prefer the name that
  Biome, ESLint, oxlint, Ruff or typescript-eslint uses for the same idea. Without one, use Mago's name, and without
  that, PHPStan's wording. The reader is a Laravel developer who never used Rector or PHPStan, so
  `modernize_strpos` is `prefer-str-contains`.

Each of these words means one thing in every command:

| Word | Means | Examples |
| --- | --- | --- |
| `unused` | Declared, assigned or computed, but never read | `no-unused-assignment`, `unused-private-method`, `no-unused-ignore` |
| `undefined` | Referenced, but declared nowhere | `undefined-method`, `undefined-variable` |
| `missing` | Something required is absent. Lint inserts it with `add-` or `require-` | `missing-return-type`, `missing-argument` |
| `redundant` | Has no effect because something else already guarantees it | `no-redundant-nullsafe`, `redundant-null-coalesce` |
| `useless` | Has no effect on its own, so removing it never changes behaviour | `no-useless-cast`, `no-useless-override` |
| `dead` | A branch or handler that can never run | `no-dead-catch`, `dead-catch` |
| `unreachable` | Statements after `return`, `throw` or `exit` | `no-unreachable-code`, `unreachable-code` |
| `invalid` | Malformed, or contradicts its declaration | `invalid-attribute`, `invalid-phpdoc` |
| `impossible` / `always-true` / `always-false` | A check whose result the types decide | `impossible-type-check`, `condition-always-false` |
| `deprecated` | Uses something marked deprecated | `deprecated-method` |

Pun does not use `unnecessary`. `redundant` covers it.

**Merged duplicates** (Pushpak). One lint rule may map to several upstream rules that do the same thing. The rule
that stays, the keeper, lists its primary sources in `merged`, which is required when there are two or more, and lists
old Pun IDs in `replaces`. A PHP-CS-Fixer or `Pun/*` token fixer wins over other implementations, for Pint parity.
When every implementation is native, they all run under the keeper's ID, and the linter reports a span once,
preferring the report that has a fix. The keeper's `note` describes behaviour it lacks. An old ID in pun.toml, in
`-A`/`-W`/`-D` or in `pun explain` names the keeper. docs/content/docs/migrate/merged-rules.mdx lists every merge.
Families with different strategies stay separate: strict flags, loose comparison, nullsafe, protected in final, void
return, PHPUnit attributes and dedicated asserts, PHPDoc cleanup, useless else, and call_user_func. Analyse rules stay
one to one with PHPStan `Rule` classes. Mago-derived rules keep their Mago mapping. Format rules may have several
sources. PHPStan identifiers are `variant`s of the rule of the class that emits them (§5).

## 4. Ignore comments

| Form | Applies to |
| --- | --- |
| `$x = foo(); // @pun-ignore <id>` | The line it trails |
| `// @pun-ignore <id>` on its own line | The next line, as PHPStan's `@phpstan-ignore` does |
| `// @pun-ignore-next-line <id>` | The next line, explicitly |
| `// @pun-ignore-file <id>` before the first statement | The whole file. It is the only form for format rules, and it keeps the meaning of `@php-cs-fixer-ignore` |
| `// @pun-ignore-start <id>` ... `// @pun-ignore-end` | A region |

- A comment takes one or more comma-separated IDs. Each is a full ID, a `group/name`, or a group (`lint/security` or
  `security`). A bare `@pun-ignore` is an error.
- Text after ` -- ` is the reason: `// @pun-ignore lint/security/no-eval -- legacy plugin loader`.
- The `/* */` and `/** */` forms work too.
- `comments/no-unused-ignore` reports unused ignores, and its safe fix deletes them. `comments/invalid-ignore`
  reports malformed ones.
- Migrate rewrites `@phpstan-ignore <id>` to `@pun-ignore <pun id>`, and removes duplicate IDs that map to one rule.
  `@phpstan-ignore-next-line` becomes `@pun-ignore-next-line`. `@phpstan-ignore-line` becomes `@pun-ignore` with the
  rules of the errors that `pun analyse` reports on its line, because migrate runs no PHP. Migrate leaves the comment
  as it is, and names its line and the reason, in three cases: the line has no error, the Pun comment would cover
  another line, or one comment holds two tags. `pun analyse` still honours such a comment.
  `@php-cs-fixer-ignore <rule>` becomes `@pun-ignore-file <format id>`.

## 5. The mapping data

The comment block at the top of mapping.toml documents every field. Example entries:

```toml
[rules.lint]
"types/no-loose-comparison" = { fix = "mixed", intent = "suspicious", sets = ["code-quality"], ported = true, status = "decided", summary = "Comparisons should be strict." }

[upstream.phpstan]
"method.unused" = { pun = "lint/dead-code/no-unused-private-method", variant = "method.unused", level = "4", options = "none", status = "decided" }
```

- Rules sit under `[rules.<command>]`, keyed `<group>/<name>`. Every `pun`, `fixed_by` and `conflicts` reference is
  a full ID. `[meta.groups]` holds the group list with descriptions. Lint rules have `sets`, analyse rules have a
  `preset`, and format rules have `presets` (`laravel`, `psr12`). `fix` is safe, unsafe, mixed or none. Rules have no
  aliases, severities or tiers.
- The `[upstream.<tool>]` sections cover `php-cs-fixer`, `pint`, `pun` (the `Pun/*` Mago ports), `rector`,
  `rector-laravel`, `pest-plugin-rector`, `rector-phpunit`, `rector-symfony`, `rector-doctrine`,
  `rector-downgrade-php`, `phpstan-classes`, `phpstan`, `phpstan-strict-rules`, `phpstan-deprecation-rules`,
  `larastan`, `mago-linter` and `mago-analyzer`. `phpstan-classes` has one entry per `Rule` class, with `class`,
  `package`, `identifiers`, `level` and `gated_by`. `phpstan` is keyed by identifier, its `level` is the lowest level
  that emits the identifier, and `pattern = true` marks `%s` identifiers. A separate `[phpstan-parameters]` table
  holds PHPStan's parameters.
- Upstream keys are the exact upstream IDs. Rector and Pest entries also have the fully qualified `class`. `options`
  says how upstream options carry over.
- `variant` keeps the original PHPStan identifier when one Pun rule replaces several, for `-v` output and for narrow
  migrated `ignoreErrors`.
- `[meta] upstream` pins these upstream versions: PHP-CS-Fixer 3.95.25, Pint 1.32.1, Rector 2.9.2 (with
  rector-phpunit dev-main@d0b6caa bundled), rector-laravel 2.7.3, pest-plugin-rector 5.x-dev@8c1b780, PHPStan 2.3.5,
  strict-rules 2.0.12, deprecation-rules 2.0.5, Larastan 3.14.0 and Mago 1.61.0. reference/oracle.md says how to
  fetch each. Lint rules follow Rector 2.9.2 and do not track later releases.
- Rector names are append-only. `rules/rector-classes.txt` lists every Rector class that has an entry, and the checker
  fails when one loses its entry. Add classes after an inventory bump, and never remove one.

The checker, `scripts/check-rule-mapping.py`, lists every check in its docstring. It enforces the naming in §3, the
group list, references, conflicts, and exactly one of pun, drop or unsupported per upstream entry. Against the
inventories in `crates/pun-config/rules/upstream/*.json` it enforces §7. Every in-scope upstream rule maps to a Pun
rule, and no deprecated or out-of-scope rule does. Each lint or analyse rule has one primary source, or has `merged`,
or is Mago-derived. A Rector-backed rule sits in a Laravel upgrade group below Laravel 12 only when its sources come
from rector-laravel's sets below `laravel-120`. An upstream bump regenerates the inventories, so every new upstream
rule needs a decision.

## 6. Counts

These counts come from mapping.toml, and `scripts/check-rule-mapping.py` prints them:

| Upstream (version) | Entries | To format | To lint | To analyse | Dropped | Unsupported |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| PHP-CS-Fixer 3.95.25 | 300 | 163 | 115 | - | 18 (deprecated, mapped to the successor) | 4 |
| Pint's own fixers | 3 | 1 | 1 | - | 1 | - |
| Pun `Pun/*` (Mago ports) | 15 | - | 15 | - | - | - |
| Rector core 2.9.2 | 523 | 15 | 263 | - | 2 | 243 |
| rector-laravel 2.7.3 | 141 | - | 94 | - | - | 47 |
| pest-plugin-rector 5.x-dev@8c1b780 | 61 | - | 59 | - | - | 2 |
| rector-phpunit (bundled) | 116 | - | 81 | - | - | 35 |
| rector-symfony, doctrine and downgrade-php | 267 | - | - | - | - | 267 |
| PHPStan-family `Rule` classes | 433 | 4 | 31 | 370 | - | 28 |
| PHPStan 2.3.5 core identifiers | 697 | 5 | 24 | 646 | 7 | 15 |
| PHPStan level parameters | 18 | - | - | 13 options and 5 switches | - | - |
| phpstan-strict-rules 2.0.12 identifiers | 44 | 1 | 17 | 26 | - | - |
| phpstan-deprecation-rules 2.0.5 identifiers | 46 | - | - | 46 | - | - |
| Larastan 3.14.0 identifiers | 20 | - | 4 | 16 | - | - |
| Mago 1.61.0 linter | 194 | 29 | 144 | - | 2 | 19 |
| Mago 1.61.0 analyzer codes | 335 | - | 8 | 192 | - | 135 |
| Pun rules (1,214) | 3,215 | 164 | 680 | 370 | | |

Ported rules (`ported = true`) are 164 of 164 format rules, 679 of 680 lint rules and 364 of 370 analyse rules. In
scope are 518 Rector-family rules (503 to lint, 15 to format) and 405 PHPStan-family classes (370 to analyse, 31 to
lint, 4 to format).

## 7. The one-to-one mapping

Each lint and analyse rule has one primary upstream source: one Rector rule, PHP-CS-Fixer fixer, Pint fixer or
PHPStan-family `Rule` class. Merged keepers (§3) and Mago-derived rules (`origin = "mago"`) are the exceptions. An
identifier maps to the rule of the class that emits it.

**In scope.** A Rector rule is in scope when a planned set registers it. The inventories record this as `in_scope`.
The planned sets are Rector's `dead-code`, `code-quality`, `coding-style`, `type-declaration` with its docblocks set,
`early-return`, `privatization`, `naming`, `instanceof` and `rector-preset`; the PHP sets from `php82` up;
rector-laravel's quality sets and its version sets from `laravel-120` up, plus `livewire-40`; rector-phpunit's quality
sets and `phpunit110` up; and Pest's `coding-style`. A rule is out of scope when it is deprecated, when only upgrade
sets below PHP 8.2, Laravel 12 or PHPUnit 11 register it, when only other sets register it (`named-args`, `if`,
`datetime-to-carbon`, `php-polyfills`, Lumen, old package majors), or when no set does. A PHPStan class is in scope
when a config registers it, and O9 keeps `phpstanApi.*` out.

- PHP 8.2 and 8.3 sets (Pushpak). Pun ports them, though they are below Pun's PHP 8.3 floor, into `php-8.2` and
  `php-8.3`.
- Upgrades below the floor (Pushpak). Rector's PHP upgrade rules below `php82` and its `php-polyfills` rules are
  being ported into `php-5.3` to `php-8.1`. The inventories mark them out of scope, so the checker allows a Pun rule
  for them but does not require one. A rule whose input no longer parses on PHP 8.3+ (`$s{0}`, an unparenthesized
  nested ternary) stays `unsupported` with that reason.
- rector-phpunit rules below `phpunit110` go into the `phpunit` group and into no lint set. rector-phpunit has no
  per-version sets, only `composer-based`. The checker allows these rules but does not require them. The two
  configurable core rules that those sets configure (`AddParamTypeDeclarationRector`,
  `AddReturnTypeDeclarationRector`) go into `refactor`.
- rector-laravel rules below `laravel-120` (assistant's call) get one group per version set: `laravel-5.7`,
  `laravel-5.8`, and `laravel-8` to `laravel-11`. The legacy-factories migration goes into `laravel-8`. The locked
  Laravel version gates these groups, as it gates `laravel-12`. Package sets below current majors go into
  `cashier-13`, `livewire-3` and `faker-1`, the Lumen set goes into `lumen`, and configurable rules go into
  `refactor`.
- Rules removed as out of scope keep their Rust code until the performance rounds end.

The assistant made these calls:

- `Pun/*` ports count as Mago-derived, so a rule with one keeps its Mago mapping, and its Rector sources split off.
- A shared rule keeps its ID for the source closest to its name. PHP-CS-Fixer and `Pun/*` sources keep theirs.
- Syntax-only strict-rules classes stay lint rules (O4), one rule each.
- Rector-backed `refactor` codemods get no set. `naming` has no rules, because Rector deprecated all of its naming
  rules.
- When several classes emit an identifier, the identifier points at one of them. Core PHPStan comes first, then the
  class with the fewest identifiers, then the lowest level.
- An analyse rule's preset is the band of its class's level. strict-rules and deprecation-rules classes without a
  level keep their old preset, or else take `strict` / `recommended`.

## Borrowed from

- Biome gave the split between formatter and linter, `check` as the one command, region ignores, and
  `lint/<group>/<rule>` IDs.
- Ruff gave one rule per idea whatever its origin, and `modernize` gated by the target version.
- oxlint gave `off` / `warn` / `error`, `--deny-warnings`, `--max-warnings` and per-path overrides.
- Vite+ (`vp check`) gave one config file and one `check` in one process.
- Rector gave prepared sets, which became lint sets.
- ESLint, typescript-eslint and Biome gave the names `recommended` and `strict`.
- Go (`gofmt` / `vet`) gave the rule that the formatter never changes behaviour and is never configured per line.

## Decisions

The assistant made these calls where the plan is silent.

- **Groups beyond format.md §8.** Lint and analyse add `complexity`, `dead-code`, `debug`, `deprecated`,
  `performance`, `refactor` (codemods only), `security`, `style` and `undefined`. They also add one upgrade group per
  target (`php-8.1` to `php-8.6`, `laravel-12`), taken from the rule's Rector set or its `gated_by` version. The
  ecosystem groups are `laravel`, `pest` and `phpunit`. The full list is `[meta.groups]` in mapping.toml.
- `correctness` and `suspicious` are not groups. They are values of the `intent` field (config.md §4).
- **Lint `sets`** come from the Rector sets of the mapped upstream rules: `dead-code`, `code-quality`,
  `coding-style`, `early-return`, `privatization`, `naming`, `type-declaration` as `types`, and the PHP and Laravel
  level sets as `modernize`. A rule without a Rector source goes into `dead-code` when it finds dead or unused code,
  into `coding-style` when it enforces a style policy, and into `code-quality` when it finds likely bugs or
  simplifications. Pedantic and opt-in style rules and `refactor` codemods are in no set.
- **Analyse `preset`** is the band of the lowest PHPStan level that emits any mapped identifier: basic 0-1,
  essential 2-3, recommended 4-5, strict 6-8, max 9-10. A rule with no PHPStan level takes its old tier. `essential`
  becomes `basic`, `recommended` stays `recommended`, `strict` stays `strict`, and `pedantic` becomes `max`.
- **The pun.toml reader** accepts a full ID or `<group>/<name>` in the rule's own `[<command>.rules]` table. Any other
  name is an error. For an upstream key in any casing or separator, an old Pun name, or a rule of another command,
  the error names the Pun ID: ``pun.toml: `array-syntax` is `format/arrays/syntax` in pun.toml``. The reader does not
  guess ambiguous names.
- **Lint names for the 40 fixers moved from format** (commands.md §4) follow the verb rule in §3
  (`lint/imports/no-unused`, `lint/control-flow/prefer-bare-return`), and `[upstream.php-cs-fixer]` maps each one.
  `protected_to_private` merges with Mago's rule as `lint/classes/no-protected-in-final`. The three configurable
  `general_*` fixers are `refactor` codemods.
- **Other names.** Analyse names drop the word their group carries, so the rule is `types/argument`, not
  `types/argument-type`. The names `complexity/no-excessive-cyclomatic`, `strings/require-interpolation-style` and
  `comments/no-unused-ignore` stand.
