# Oracle

This file lists the pinned upstream tools that every Pun change is judged against. `scripts/oracle.sh` installs and
verifies them in `.oracle/`, which git ignores. `scripts/corpus.sh` checks the corpus out into `corpus/`.

## Pinned versions

| component | version | ref |
|---|---|---|
| PHP | 8.5.12 (system, NTS) | |
| Composer | 2.11.2 (system; also the package manager's oracle, plan/packages.md) | |
| laravel/pint | v1.32.1 | `006bd7825eb01daf92959d060b89cd9514fe4253` |
| friendsofphp/php-cs-fixer | v3.95.25 (bundled in Pint's PHAR and its composer.lock) | `2cdfc1f3daf173d83a1ebb6177949b58c95de6ff` |
| rector/rector | 2.9.2 (`.oracle/rector-bin`, locked by `scripts/oracle-rector/composer.lock`) | |
| phpstan/phpstan for Rector | 2.3.5 (both Rector oracle locks, pinned apart from the analyse oracle's PHPStan) | |
| rectorphp/rector-src | 2.9.2 (source and `rules-tests/` fixtures in `.oracle/rector`) | `e8210558743a0d5fc3e2fc32c385b78833765822` |
| rector/rector-phpunit | dev-main@d0b6caa (bundled in rector/rector 2.9.2) | |
| driftingly/rector-laravel | 2.7.3 (`.oracle/rector-ecosystem`, locked by `scripts/oracle-rector-ecosystem/composer.lock`; tests and stubs at `699f25b`) | |
| pestphp/pest-plugin-rector | 5.x-dev (`.oracle/rector-ecosystem`, same lock, `minimum-stability: dev` with `prefer-stable`) | `8c1b780c5e551cb78150ee91ceb73d34cd029946` |
| prettier / prettier-plugin-blade / prettier-plugin-tailwindcss | 3.10.1 / 3.3.3 / 0.8.1 (only for `Pint/laravel_blade`, in `corpus/pinkary/node_modules`) | |
| Node | v26.12.1 (system; scripts/oracle.sh does not pin it) | |

- Run Pint as `php .oracle/pint/builds/pint`, which is the PHAR committed at the tag. `.oracle/pint` is the source
  with dev dependencies, and `scripts/pint-boot.php` uses it to resolve configs.
- Run PHP-CS-Fixer as `php .oracle/php-cs-fixer/php-cs-fixer`. It is a source checkout with `tests/` and PHPUnit at
  the bundled ref.
- Run Rector as `php .oracle/rector-bin/vendor/bin/rector process --config <rector.php>`. Its rule fixtures are in
  `.oracle/rector/rules-tests/`.
- Pint has three custom fixers. `Pint/laravel_blade` runs Prettier through Node, or through Bun in a project with a Bun
  lock file. No preset enables `Pint/phpdoc_type_annotations_only`, which has priority 56.
  `Pint/prettier_cache_fingerprint` is a no-op that only changes the cache signature. Pun has no port of it, and
  nothing enables it. Pint makes `no_unused_imports`, `fully_qualified_strict_types`, `global_namespace_import` and
  `declare_strict_types` skip `*.blade.php`. Pun does the same with `BLADE_UNSAFE` in `pun-format`.

## Scripts

| script | what |
|---|---|
| `scripts/oracle.sh` | It installs or verifies `.oracle/`, and checks that the PHAR bundles the pinned php-cs-fixer ref. |
| `scripts/corpus.sh [name...]` | It makes shallow checkouts as `corpus/manifest.toml` lists them, and builds the derived `pinkary-dirty`. |
| `scripts/effective-rules.php [pint.json]` | It prints the effective fixer list with run order, options, priority, risky flag, class and file. |
| `scripts/export-fixtures.php <effective.json> <outdir>` | It exports upstream data-provider test cases to JSON. |
| `scripts/cli-parity.sh [--project DIR] [--tty [--cols N]] [--env K=V] "ARGS"...` | For each argument set, it runs Pint, and `pun migrate` followed by `pun format`, in the same directory. It compares the exit code and the files, and for machine formats it also compares stdout and stderr byte for byte. |
| `scripts/export-phpunit-stub.php` | It exports PHPUnit's declarations for `crates/pun-lint/tests/phpunit-stubs`. |
| `scripts/gen-third-party-licenses.sh [--check]` | It generates `licenses/THIRD_PARTY_LICENSES.md` with cargo-about. |
| `scripts/perturb.php <dir>` | It makes a deliberately unformatted copy, with an anti-Laravel config and token noise, and checks it with `php -l`. |
| `php scripts/fixer-metadata.php --gitlab > crates/pun-cli/src/gitlab_fixers.json` | It writes the gitlab reporter's fixer descriptions and docs paths. |

## Rector

Rector is the lint oracle (lint.md §6). A Pun lint rule ports one Rector rule. Its tests are that rule's fixtures from
`.oracle/rector/rules-tests/`, copied verbatim into `crates/pun-lint/tests/rector/<Rule>/`. A fixture holds the input,
a `-----` line and the expected output. When the rule must leave the input alone, the fixture holds only the input.
The rule's `config/configured_rule.php` gives the PHP version. A rule reaches parity when
`format(pun lint --fix) == format(expected)`. Use the Rector oracle's PHPStan for lint expectations, not the analyse
oracle's.

For an input the fixtures miss, run Rector on it and paste its output as the expectation in
`crates/pun-lint/tests/oracle/`. Put a rector.php next to a `src/` of inputs, with `->withPaths([__DIR__.'/src'])`,
`->withRules([...])` and `->withPhpVersion(80400)`, then run
`php .oracle/rector-bin/vendor/bin/rector process --no-progress-bar --no-diffs --clear-cache --config rector.php`.
Two traps make the output look like an upstream change:

- A case that uses PHPUnit needs PHPUnit's classes loaded before Rector's stub `TestCase`. Register an autoloader for
  `tests/phpunit-stubs` in a file that you pass through `->withBootstrapFiles([...])`. Rector reads package versions,
  such as PHPUnit 12.5 and Laravel 13, from `vendor/composer/installed.json` next to the config.
- Autoload the classes the test names with `->withAutoloadPaths([...])`. These are the rule's `Source/`, and `Stubs/`
  where the test has one. Without them, Rector resolves no annotation class and leaves Doctrine annotations alone.

## pun-harness

```
cargo build -p punphp-harness
target/debug/pun-harness format                         # every corpus project, regenerates context/reports/scoreboard.md
target/debug/pun-harness format --corpus pinkary        # one project (repeatable)
target/debug/pun-harness format --fixer single_quote --corpus pinkary-dirty --diffs 5
```

For each project, `pun-harness` copies `corpus/<name>` twice into a temporary directory, without `.git` and with
`node_modules` symlinked. It runs Pint in one copy, and `pun migrate` then `pun check --fix` in the other. It then
compares every file except pun.toml byte for byte. It prints counts and the first `--diffs` unified diffs
(`--- oracle` / `+++ pun`), and it exits 1 on any difference.

`--fixer <name>` writes a pint.json with the project's finder keys, `"preset": "empty"` and only that rule. The rule
gets the project's options, or `true` if the project doesn't enable it. Pint and `pun migrate` both get this file as
`--config`, and `pun-harness` leaves the scoreboard alone.

## Fixtures

`crates/pun-fixers/tests/fixtures/<fixer>.json` has one entry for each test method with a data provider. The entry
holds the method's params (name, type and default), the required PHP version, `declared_in`, the PHP body and every
case as `{provider, key, args}`. The exporter dumps objects as `{"__class": ..., props}` and non-UTF-8 strings as
`{"__base64": ...}`. The file also includes providers that test no fix, such as invalid-configuration cases, so filter
on `method`.

## CLI output parity

The human output is Pun's own (plan/output.md). `crates/pun-cli/tests/output.rs` checks it against hand-derived
samples, with and without colour, piped and on a terminal. `scripts/cli-parity.sh` and `output.rs` compare with the
PHAR the parts that stay Pint's:

- exit codes and resulting files
- `-q`
- every `--format=` reporter (json, txt, agent, checkstyle, junit, xml and gitlab), on stdout and with
  `--output-to-file`
- abort boxes and the prettier pre-flight check

Syntax-error messages are PHP's own, and Pun produces them without running PHP. `pun-format`'s grammar
(`php_grammar.rs`, from `scripts/gen-php-grammar.py`) fails with the messages that `token_get_all(..., TOKEN_PARSE)`
gives.

These differences are intentional:

- With `-vvv`, Pun doesn't print the PHAR wrapper's "Box Requirements Checker" block. cli-parity.sh strips it.
- When the prettier packages for `Pint/laravel_blade` are missing, Pun always takes the non-interactive answer, which is
  no, and aborts with Pint's message.
- Pun keeps its own result cache in `$PUN_CACHE_DIR/results`, outside the project, instead of PHP-CS-Fixer's cache
  file. The output is the same, because a dry run caches no file that needs fixing.
- For errors other than Pint's `abort()`, such as an unreadable path or a bad config, Pun prints the message without
  Symfony's "In File.php line N:" box.

## PHPStan (crate `pun-phpstan`)

| component | version | ref |
|---|---|---|
| phpstan/phpstan | 2.3.5 (Pun's parity target; PHAR, vendor prefixed `_PHPStan_95d9e8b05\`) | phpstan-src `95d9e8b0578ebf75439a3744a845ef25417028fa` |
| larastan/larastan | v3.14.0 | |
| phpstan/phpstan-deprecation-rules | ^2.0 (Pinkary requires it) | |
| nette/neon | v3.3.4 (bundled in the PHAR) | `bb88bf3a54dd21bf4dbddb5cd525d7b0c61b7cda` |
| nette/di / nette/schema | 3.1.10 / 1.2.5 (bundled in the PHAR) | |

- `scripts/oracle.sh` builds `.oracle/phpstan` with `composer install` from
  `scripts/oracle-phpstan/composer.{json,lock}`. The binary is `php .oracle/phpstan/vendor/phpstan/phpstan/phpstan.phar`.
  The corpus parity tests also use its `vendor/`. They symlink it into a farm, so `%rootDir%` and
  `includes: vendor/...` resolve as in a real project.
- `.oracle/neon` holds the nette/neon source and tests at v3.3.4. `scripts/oracle.sh` does not fetch it.
- `.oracle/phpstan-src` holds phpstan-src at 2.3.5, for data providers and the PHPStan rule inventory.
- `.oracle/phpstan-phar` is an extracted copy of the PHAR, for reading only.
- The rule mapping's inventory read phpstan/phpstan-strict-rules 2.0.12 and phpstan/phpstan-deprecation-rules 2.0.5
  (`crates/pun-config/rules/upstream/phpstan-extensions.json`).

Every exporter runs the PHAR's real code, so nobody writes expected values by hand. After you touch an exporter's
cases, re-run it, then run the tests.

| script | writes (under `crates/pun-phpstan/tests/fixtures/`) |
|---|---|
| `php scripts/export-neon-fixtures.php .oracle/neon > neon.json` | It writes every Neon decode and encode that nette/neon's tests make. With `neon-extra-inputs.json` as the second argument, it decodes those strings into `neon-extra.json`. |
| `php scripts/phpstan-config.php <phar> <cwd> [-c f] [-l n] [--generated-config f] [--generate-baseline f] [path...]` | It prints to stdout the resolved parameters and allConfigFiles as `phpstan analyse` gets them, or PHPStan's stderr error. |
| `php scripts/export-phpstan-config-fixtures.php [case...]` | It writes `config/<case>/expected.json` from `case.json`, and `config-corpus/<name>.json` for pinkary, larastan, laravel-pint and laravel-framework-src/-types. |
| `php scripts/export-schema-fixtures.php` | It writes `schema.json`, which covers parameter schema validation. |
| `php scripts/export-ignore-fixtures.php` | It writes `comments.json` for ignore comments, `local-processor.json` for local ignores, and `ignore.json` for `ignoreErrors` matching and result processing. |
| `php scripts/export-local-ignore-fixtures.php` | It writes `local.json` from a real `phpstan analyse` on `local/*.php`, once with comments blanked and once with them kept. |
| `php scripts/export-php-helpers-fixtures.php` | It writes `php.json`, which covers regex matching, preg_quote, file helpers, relative paths, fnmatch, (string) casts and `phpfile/ok-*.php`. |
| `php scripts/export-phpstan-symbols.php` | It writes `../data/symbols.json`, which holds every built-in function, method, class and constant as PHPStan 2.3.5 reflects them on PHP 8.4, with the 8.5 differences. It also writes `type-strings.json`, every signature type string resolved and described, and `reflected-types.json`, every type in those signatures as PHPDoc and described. |
| `php scripts/export-phpstan-symbols.php probes` | It writes `type-probes.json`, the descriptions and iterable key and value of hand-picked and generated type strings. It also writes `type-super.json`, the `isSuperTypeOf()` result of every ordered pair within each atom set. |

Pun does not re-implement how PHPStan builds a built-in's signature. The exporter stores PHPStan's reflection of every
built-in in `crates/pun-phpstan/data/symbols.json`. `phpdoc.rs`, `resolve.rs` and `types.rs` read it back, and the
tests check them against the fixtures above.

### `pun analyse` (crate `pun-analyse`)

Rule fixtures and corpus parity run the real PHAR at level 0. The scripts handle two environment traps:

- PHPStan detects AI agents (`AI_AGENT`, `CLAUDECODE`, `AMP_CURRENT_THREAD_ID`, ...) and switches its output format.
  The scripts unset those variables.
- PHP 8.5's `max_memory_limit`, 512M in php.ini, caps `--memory-limit`. It also caps it in workers, which don't
  inherit `-d`. The scripts set `PHP_INI_SCAN_DIR=:target-analyse/php-ini` and put `max_memory_limit = -1` there.

| script | writes |
|---|---|
| `php scripts/export-rule-fixtures.php [--resume] [--budget=SECONDS]` | It writes `crates/pun-analyse/tests/fixtures/rules/<Dir>/<Test>.json`. For every level-0 rule test, it takes every `analyse()` call, with data providers expanded and PHP version requirements applied, and re-runs it as `phpstan analyse --level 0` on the same files. It also copies the data files under `data/`. |
| `php scripts/export-phpstan-api-stub.php > crates/pun-phpstan/data/phpstan-api.php` | It writes the PHAR's unprefixed classes with their bodies stripped. These are PHPStan, PhpParser with its compatibility aliases, phpdoc-parser and BetterReflection. Pun scans the stub when an analysed file names those namespaces. |
| `python3 scripts/analyse-corpus.py setup\|oracle\|diff\|rank <project>` | It makes corpus checkouts under `target-analyse/corpus`, with larastan at tag v3.14.0. It writes PHPStan's level-0 JSON to `target-analyse/oracle/<p>.json`, from a cold run with one worker. It also writes the diff for each identifier against `examples/analyse`. |

`tests/rules.rs` compares only the identifiers that `pun_analyse::IDENTIFIERS` lists. `tests/fixtures/rules/gaps.txt`
lists the cases that still differ, with reasons, and the list must be exact.

Mago provides parsing, name resolution, the codex with its prelude for built-ins, and each expression's final type. It
has no scope snapshot for each statement. Mago falls short in these places:

- Mago sets its user-defined flag only for host files, so vendored symbols need `!is_built_in()`.
- Mago inherits constructors only from "consistent" parents and drops private parent methods. `rules/members.rs`
  therefore does its own method lookup through the class's own methods, traits with `as` aliases, parents and
  interfaces. It takes built-ins from `symbols.json`.
- `@consistent-constructor` and a final constructor set the same flag.
- Mago types an object of an unknown class as `mixed`, so `new $object` on it can't report the missing class.
- Mago has no class aliases, so the API stub declares them as subclasses. Laravel's aliases come from Pun's statically
  resolved registry ([analyse-behaviour.md](analyse-behaviour.md)).
- Every rule decision about built-ins uses `symbols.json`, not Mago's prelude.

## The rule mapping's inventories

`crates/pun-config/rules/upstream/{rector-core,rector-ecosystem,phpstan-core,phpstan-extensions}.json` list every
upstream rule at the pinned versions. Each entry gives the class and package, the sets (Rector) or the identifiers
and level (PHPStan), whether a planned set registers it (`in_scope`, with `out_of_scope_reason`), and whether it is
deprecated. Larastan 3.14's new rules are not in `phpstan-extensions.json` yet (../PLAN.md §3 Foundations).
`scripts/check-rule-mapping.py` checks mapping.toml against them (rules.md §5, §7). Rector core and rector-phpunit
come from `.oracle/rector-bin`, rector-laravel and Pest from `.oracle/rector-ecosystem`, and PHPStan from
`.oracle/phpstan` and `.oracle/phpstan-src`.
