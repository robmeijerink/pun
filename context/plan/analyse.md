# Plan: analyse (`pun analyse`)

This plan covers how the analyser works, the decided design and the build list (§6). The shared config schema is in
config.md, and the output is in output.md.

## 1. What it is

`pun analyse` (alias `pun analyze`) reports type errors, undefined symbols, impossible conditions, type-aware dead
code and Laravel misuse. It never edits a file (commands.md).

| Upstream | What comes over |
| --- | --- |
| PHPStan core | Pun runs every rule natively, and the levels become presets |
| Larastan | Pun builds it in, covering models, relations, facades, the container and config |
| phpstan-strict-rules, phpstan-deprecation-rules | The type-aware rules come over. The syntax-only bans of strict-rules are lint rules. |

The goal is that on a project migrated from phpstan.neon, `pun analyse` reports the same problems as
`phpstan analyse`, with the same file, line and rule, so CI can switch. Messages may differ.

## 2. How it works

- pun-phpstan holds the NEON parser, includes, parameters and schema validation, `ignoreErrors` and
  `@phpstan-ignore`. It also holds PHPStan's type model, which gives the type descriptions for messages and
  `accepts()`, and the built-in symbols in `data/symbols.json`.
- pun-analyse runs these steps:
  1. It parses with Mago's parser and resolves names.
  2. It collects project and vendor symbols into Mago's codex.
  3. It infers types with Mago's analyser (§7). The `laravel` extension registers Larastan's knowledge as providers
     and hooks (`src/larastan/`, `src/laravel/`, extensions.md).
  4. It checks files in parallel. Rules read Mago's types after `rules/types/convert.rs` converts them to
     pun-phpstan's types.
  5. It drops the problems that ignores and the baseline cover.
- `pun analyse` (crates/pun-cli/src/analyse.rs) reads `[analyse]`, selects rules by preset, prints Pun's output,
  PHPStan's machine formats and agent output, and writes the baseline. `pun check` runs it after lint and format.
- PLAN.md §0 and `python3 -I scripts/check-rule-mapping.py` give the rule counts. The gap lists
  (`tests/fixtures/**/gaps*.txt` and the `GAPS` constants) record the known differences from PHPStan.

## 3. The config

The schema is in config.md §3 and §5. pun-config reads it into `Config.analyse`, which holds the preset, paths,
exclude, baseline, type switches and enabled rules.

```toml
[analyse]
preset = "recommended"          # basic | essential | recommended | strict | max | phpstan/level_0..10 | phpstan/level_max
exclude = ["tests/**"]          # added to [files] exclude; not analysed and not scanned for symbols
baseline = "pun-baseline.toml"

[analyse.rules]
"types/missing-iterable-value-type" = "off"      # on or off only; no warn
"dead-code/if-always-constant" = { treat-php-doc-types-as-certain = false }   # PHPStan's treatPhpDocTypesAsCertain
```

- **PHPStan level presets.** `phpstan/level_<n>` and `phpstan/level_max` run what that PHPStan level runs with default
  parameters. `pun_config::phpstan_level_rules` builds them from the levels in mapping.toml's
  `[upstream.phpstan-classes]` and its `gated_by` defaults. A level preset runs no opt-in, strict-rules or
  deprecation-rules rules. It runs bleeding-edge rules only with `bleeding-edge = true`. It also runs Larastan's
  defaults when Laravel is on, the level's switches, and the `[lint]` rules that are PHPStan checks. `pun migrate`
  writes the level's preset plus what phpstan.neon changes. On a terminal, `--offer-preset` offers Pun's closest
  preset with a count of new problems.
- **No numeric levels.** `[analyse] level`, or a number as the preset, is an error that names the PHPStan preset.
- Laravel analysis runs when `[extensions] laravel = "on"`. `pun migrate` and `pun init` set it when composer.lock
  locks laravel/framework. Larastan's rules stay off for a Laravel version that Larastan 3 does not support.
- Levels 7 to 10 are four switches: `union-types`, `nullables`, `explicit-mixed` and `implicit-mixed` (config.md §5).
  The presets turn them on.
- PHPStan's parameters come from pun.toml (`Analyse::parameters` in pun-config). Level-tied parameters, such as
  `checkClassCaseSensitivity`, `checkThisOnly` and `checkMaybeUndefinedVariables`, follow the switches and the highest
  PHPStan level among the enabled rules. Other parameters are rule options (`[phpstan-parameters]` in mapping.toml).
  Each `strictRules.*` switch follows its rule, and turning on any strict-rules rule applies strict-rules' own
  parameters. Its three `polluteScope*` ones need the `strict` preset or a strict-rules rule the preset doesn't have,
  so `essential` and `recommended` read loops and blocks as plain PHPStan does. `featureToggles.checkImportedClassNameCase` and `featureToggles.internalTag` have no key and stay off.

## 4. Rules

mapping.toml has one analyse rule per in-scope PHPStan rule (`[upstream.phpstan-classes]`), covering PHPStan core,
strict-rules, deprecation-rules and Larastan. A rule carries every identifier its upstream rule emits. Each identifier
is a `variant` in `[upstream.phpstan]` or in the strict-rules, deprecation-rules and Larastan tables, so migrated
ignores and baselines keep their narrow scope. Upstream rules that are lint or format rules follow rules.md O4 and O5.
PHPStan's own API checks and its playground-only and stub-only rules are unsupported. The groups are the topic groups
(config.md), so names such as `undefined/method` and `types/argument` read naturally. For counts by group,
preset and source, run `python3 -I scripts/check-rule-mapping.py`.

## 5. PHPStan's CLI, flag for flag

| PHPStan | Pun |
| --- | --- |
| `phpstan analyse [paths]` | `pun analyse [paths]` |
| `-c phpstan.neon` | `--config pun.toml`. Only `pun migrate` reads phpstan.neon. |
| `-l 6` | `[analyse] preset` in pun.toml |
| `--generate-baseline` | `pun analyse --generate-baseline`, which writes pun-baseline.toml |
| `--error-format=json/github/gitlab/checkstyle/junit/raw/teamcity` | `--format` or `--error-format`, with the same formats except `table` and `prettyJson` |
| `--memory-limit`, `--xdebug`, `--debug` | Pun does not need them |
| `clear-result-cache` | `--no-cache` |
| `--pro`, `--watch` | `pun analyse` has no `--watch` yet |

## 6. Build

Steps 3 to 6 are in progress, and PLAN.md §3 Track C has their rows. Step 7 comes after 1.0.

3. **Finish level 0.** *Done when* `tests/fixtures/rules/gaps.txt` is empty and the corpus diffs are 0. Pun analyses
   a trait in the context of each class that uses it, and only for traits in analysed files. Facade aliases belong to
   step 6.
4. **Type inference on Mago's analyser** (§7). This step covers expression types, narrowing and PHPDoc generics,
   mapped to PHPStan's type descriptions. Every preset from `essential` up depends on it.
5. **Levels 1 to 10 as rules** with the four switches, in the five presets. Strict-rules and deprecation rules become
   plain rules. *Done when* each `phpstan/level_<n>` preset reports the same errors as `phpstan analyse --level <n>`
   on the corpus and PHPStan's rule tests, compared unfiltered by file, line and identifier. tests/levels.rs compares
   only the identifiers Pun reports at a level and has no level-0 or level-10 fixtures.
6. **Larastan built in** (§8). The seven improvements (§8.3) are left. The known differences from Larastan are in
   `tests/fixtures/larastan*/gaps.txt`.
7. **Pest built in** (§9), with the PHPUnit typing it needs. **After 1.0**, except for `$this`, which is the bound test
   case. `[analyse] exclude` can leave test files out.

## 7. What Pun builds on

**Pun builds analyse on Mago's analyser and does not port PHPStan's inference.** Mago walks the tree with a block
context, narrows types with a reconciler, and reads PHPDoc generics and templates. It takes compiled-in providers for
return, property and assertion types, and compiled-in hooks for calls, expressions, statements and declarations.

- Every PHPStan rule is a Pun check that reads Mago's inferred types. Pun uses a Mago issue code directly only where
  it matches PHPStan exactly, because Mago's codes fire far more widely.
- Laravel support is the built-in `laravel` extension. It uses Mago providers and hooks plus
  `pun_analyse::AnalyseExtension`, which has the shape of PHPStan's extension points (extensions.md).
- The parity test compares PHPStan's rule fixtures and the corpus on file, line and Pun rule, not on message text.
  Differences go in the gap lists. We fix each gap in a Pun check or a Mago plugin.
- The baseline is mago-reporting's, loose by default. `pun migrate` does not copy phpstan-baseline.neon. It tells the
  user to generate a new baseline. `ignoreErrors` is config, so migrate converts it to Pun rule IDs.
- Pun keeps these parts of pun-phpstan: the NEON reader, includes and `ignoreErrors` for migrate, the
  `@phpstan-ignore` parser that migrate uses to rewrite those comments, and PHPStan's type model for messages and
  `accepts()`.

## 8. Larastan, built in

The `laravel` extension (§3) carries Larastan's knowledge and rules. None of it runs PHP. Pun reads the files instead.

**3. Improvements over Larastan.** All seven ship in 1.0.
- `config('services.stripe.key')` has the value's real type, and a missing config key is an error.
- An unknown route name in `route()`, `to_route()` or `redirect()->route()` is an error, and so are missing route
  parameters.
- `view('emails.welcome')` is an error when no such Blade file exists.
- Pun checks `__()` and `trans()` keys against lang/ for every locale.
- Pun checks `env()` keys against `.env.example`.
- `Inertia::render('Posts/Show')` is an error when no such page component exists.
- Pun re-reads migrations on every run, so model data is never stale and the project needs no ide-helper or fresh
  schema dump.

Larastan's own type and rule fixtures (scripts/export-larastan-fixtures.php) are the parity test. The corpus adds
pinkary and larastan's source.

## 9. Built-in support, not an extension system

Framework support is a Rust extension compiled into the binary (extensions.md), and `[extensions]` turns it on. There
is no third-party extension system.

- Laravel support is all of §8.
- Pest support works as `pestphp/pest-plugin-phpstan` does. `$this` in test closures is the test case that `uses()` or
  `pest()->extend()` binds (`crates/pun-analyse/src/pest.rs`), an assertion on `expect()` returns the expectation, and
  a property or a method of its value is a higher-order expectation. The narrowing of the expectation's value, a
  `beforeEach()` in `tests/Pest.php` and the plugin's rules come after 1.0. The
  PHPUnit typing they need comes with them, so `createMock()` returns `MockObject&Foo` and assertions narrow types. That
  typing also covers plain PHPUnit tests.
- Deprecation rules and strict-rules come as plain rules. The syntax-only strict-rules are lint rules.
- Carbon macros, Livewire, Filament and similar libraries come later as extensions. `pun migrate` names each one as
  not supported yet, and does the same for a project's own PHP rules and type extensions. `stubFiles` keep working.

## Decisions

Pushpak:
- Every PHPStan core rule runs natively, and Larastan is built in.
- The engine is Mago's analyser (§7). Pushpak delegated this choice to the assistant. The requirement is one Pun rule
  per PHPStan rule.
- Pun may reword messages.
- The baseline is Pun's own (`--generate-baseline`). Migrate never copies a PHPStan baseline.
- Pun has PHPStan level presets beside its own: `phpstan/level_0` to `phpstan/level_10` and `phpstan/level_max`, which
  match PHPStan's levels exactly. Migrate writes them. Pun's own presets stay its own picks.
- **No numeric levels.** Pun has five presets, and each includes the one below it. mapping.toml's `preset` field uses
  these names:
  - `basic` covers levels 0 and 1.
  - `essential` covers levels 2 and 3, which add PHPDoc and return types.
  - `recommended` covers levels 4 and 5, which add dead code and argument types. It is the default.
  - `strict` covers levels 6 to 8, which add missing types, unions and nulls.
  - `max` covers levels 9 and 10, which add mixed.
- Laravel, Pest and PHPUnit are extensions that `[extensions]` turns on. `pun migrate` and `pun init` turn on each one
  that composer.lock locks (PLAN.md §2, Extensions).
- **No `warn` in analyse.** A rule is on, off, or a table of options, and every finding is an error. `off` stays for
  migrated rule sets.
- Analyse never edits files. `pun check` runs it after lint and format.
- **Analyse reuses its last result while nothing changed** (2026-12-26, replaces "no result cache"). The errors come
  from the cache when Pun, the config, the paths and every file an analysis can read are the same (`engine` in
  pun-cli's analyse.rs). One change analyses the whole project again: a cache per file needs each file's dependencies,
  and #195 showed how much code that takes. A config that names a path outside the project gets no cache.
- Extensions are built-in only (extensions.md). They are Laravel (§8), Pest with its PHPUnit part after 1.0, and
  deprecation rules and strict-rules (§9). Migrate names a project's own PHPStan PHP code as unsupported.
- **All seven Larastan improvements (§8.3) ship in 1.0.**
- Pun gets model knowledge from migrations and the schema dump, without running PHP.

Assistant's calls:
- One Mago expression hook that retypes `$model->column` provides model attributes, because Mago has no
  magic-property provider. A declared property or `@property` tag wins, as in PHPStan.
- Pun skips a file when Mago's analyser panics on a debug assertion in it.
- Inputs that PHPStan cannot parse or stops on, such as modifier errors that Mago accepts or an internal error, still
  get Pun's checks. Those fixture cases are in the gap lists.
- Pun prints names in messages as PHPStan prints them: built-in types in lowercase, classes and constants fully
  qualified, and a constant value by its resolved name.
- Anonymous classes display as `<parent>@anonymous/<path>:<line>`. The parent is the class as written, else the first
  interface, else `class`. Pun adds `:<index>` when several anonymous classes start on one line. The path is relative
  to the analysed paths' common directory below the working directory. The internal name is `AnonymousClass` plus an
  md5 of the path and line. Pun labels a trait walked in a class's context as `T.php (in context of class X)`.
- Pun reads `final` and `abstract` from the source keyword, because Mago's flags also hold `@final` and body-less
  methods.
- Below level 2, rules that PHPStan restricts to `$this` check only `$this`. Pun does not report classes with magic
  `__get`, `__set` or `__callStatic` at level 0.
- The printf and scanf checks follow PHP 8.5's format parsing whatever the target PHP version is, because PHPStan uses
  its runtime's parsing.
