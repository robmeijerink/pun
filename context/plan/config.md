# Plan: config, rule names and presets (pun.toml)

This file defines the one pun.toml schema that format.md, lint.md, analyse.md, init.md and commands.md use. Rule
placement, naming style and ignore comments are in rules.md. The data is in crates/pun-config/rules/mapping.toml.

## 1. What it is

pun.toml is the only config Pun reads. Every command stops without it and prints this message:
"No pun.toml found. Run `pun migrate`, or `pun init` for a new project." `pun migrate` (migrate.md) and `pun init`
(init.md) write it. `pun config` prints the fully resolved config.

## 3. The decided schema

```toml
[php]
version = "8.4"                       # override only; the default comes from composer.json's require.php

[files]                               # shared by every command, like Mago's [source]
paths = ["app", "tests"]              # what to check when no paths are given
exclude = ["build", "storage/**"]

[extensions]                          # laravel | pest | phpunit; each is on only when listed "on" (extensions.md)
laravel = "on"

[format]
preset = "laravel"                    # laravel | psr12 | empty
exclude = ["app/Generated/**"]        # added to [files] exclude, for format only
not-path = ["app/Legacy.php"]         # Pint's notPath
not-name = ["*.inc"]                  # Pint's notName
blade = "native"                      # prettier | native; left out, Blade files are not formatted

[format.rules]                        # only what differs from the preset
"imports/ordered" = { sort = "alphabetical" }
"arrays/syntax" = "off"

[lint]
preset = "recommended"                # see §5

[lint.rules]                          # a rule's own line wins over its group
style = "warn"                        # a level for a whole group
laravel-13 = "error"                  # turn an upgrade on
"laravel/no-debug-calls" = "error"
"style/prefer-early-return" = { level = "warn", fix = "off" }
"types/no-loose-comparison" = "off"

[[lint.overrides]]
files = ["tests/**"]
rules = { "laravel/no-debug-calls" = "off" }

[analyse]
preset = "recommended"                # basic | essential | recommended | strict | max
exclude = ["tests/**"]                # added to [files] exclude; not analysed and not scanned for symbols
baseline = "pun-baseline.toml"

[analyse.rules]
"types/missing-iterable-value-type" = "off"
"undefined/method" = { magic = true } # options in a table mean "on, with these options"
```

`pun init` writes only the three `preset` keys. Every other key is optional. `[files]` applies to every command, and
each command adds its own `exclude` on top. Pun never checks `vendor/`, but analyse reads it for symbols.

## 4. Rule names and groups

- A rule ID has the shape `<command>/<group>/<name>`, for example `format/imports/ordered`,
  `lint/dead-code/no-unused-private-method` and `analyse/undefined/method`. Inside a `[<command>.rules]` table the
  command part is implied.
- All three commands share one group list. mapping.toml fixes it and gives each group a description. It has topic
  groups (`imports`, `arrays`, `types`, and more), ecosystem groups (`laravel`, `pest`, `phpunit`), and one upgrade
  group per target (`laravel-13`, `php-8.5`). The format table is in format.md §8.
- There are no aliases. An old Pun name, a PHP-CS-Fixer name or a PHPStan identifier in a `rules` table is an error
  that names the Pun ID. Only `pun migrate` reads upstream names.
- Intent (correctness, suspicious, style) and fix safety are data in mapping.toml. Output and docs show them.

## 5. Presets, sets and levels

- The format presets are `laravel`, `psr12` and `empty`. There is no `per` or `symfony` preset. Migrate expands a
  pint.json that used one of them into explicit rules.
- lint.md §8 covers lint presets and Rector sets. `[lint] preset` is `essential`, `recommended` or `strict`, and each
  includes the one below it. `[lint] sets` takes Rector's set names exactly (`rector/dead-code`, `rector/php-sets`,
  `rector-laravel/laravel-code-quality`, and so on). When an extension is on, its rules in the preset or sets run.
  Other rules are opt-in by name or group.
- Lint levels follow oxlint. Each rule or group is `"off"`, `"warn"` or `"error"`. A rule that a set enables is
  `error`. Only `error` fails a run, and `--deny-warnings` and `--max-warnings <n>` tighten that. `-A` / `-W` /
  `-D <rule or group>` set a level for one run. `[[lint.overrides]]` changes levels per path.
- `--fix` applies every fix of every enabled rule. `fix = "off"` keeps a rule report-only.
- The analyse presets follow PHPStan's level bands, and each includes the one below it: `basic` (0-1), `essential`
  (2-3), `recommended` (4-5, default), `strict` (6-8) and `max` (9-10). The presets turn on the four type switches
  (`union-types`, `nullables`, `explicit-mixed`, `implicit-mixed`). An analyse rule is on or off, with no `warn`.
- The PHPStan level presets `phpstan/level_0` to `phpstan/level_10` and `phpstan/level_max` run exactly PHPStan's
  level (analyse.md §3), including the lint rules that are PHPStan checks.
- The top-level `preset` (Pushpak) takes `essential | recommended | strict`. It sets the default of `[lint] preset`
  and `[analyse] preset` to that name, and of `[format] preset` to `laravel` when the Laravel extension is on, or to
  `psr12` otherwise. Each command's own key wins.
- Laravel, Pest and PHPUnit turn on only through `[extensions]`. Their versions in composer.lock gate the version
  groups. To switch off an ecosystem's rules, turn off its group (`laravel = "off"` in `[lint.rules]` and in
  `[analyse.rules]`).

## 7. `pun list-files` (Pushpak, after Mago's `list-files`)

The command prints the files Pun would check, one per line.

```
pun list-files [--command format|lint|analyse] [-0] [paths...]
```

- Without `--command`, it prints the `[files]` set. With `--command <c>`, it prints that command's set, with the
  command's `exclude` applied. `--command format` also applies Pint's finder rules: not-path, and `.blade.php` files
  only when the Blade rule is on.
- `-0` / `--zero-terminate` ends each name with a NUL byte.
- Paths are relative to the root and sorted. The command does not list files that analyse only reads for symbols
  (`vendor/`).
- Agent mode prints `pun list-files: N files[, <command> set] (Ts)`, then the full list. `-0` and `--format=json`
  (the only format) print no summary. `--config` works as it does on every command.

## Decisions

Pushpak decided these: pun.toml only, and stop without it; `group/name` with no aliases; three format presets; lint
sets; oxlint levels; `--fix` applies all, with `fix = "off"`; five analyse presets with `max` on top; analyse rules on
or off; ecosystems on only through `[extensions]`; the PHP version from composer.json; no PHP fallback;
`pun list-files`; the shared problem type; the top-level `preset` shorthand (§5). The assistant chose the defaults
`[files]` with a per-command `exclude`, and the `[analyse] preset` key.

The assistant made these calls where the plan is silent.

**Older spellings (Pushpak, 0.5.0).** Pun still reads `true` and `false` in `[format.rules]`, `[lint.groups]`, and
`"laravel/blade" = true`. `pun migrate --update` (migrate/update.rs) rewrites them and merged rule IDs, keeps comments,
and refuses to write when the resolved config would differ. A later release can then stop reading them. `[format]
blade` turns Blade on by itself, and an explicit `"laravel/blade" = "off"` still wins.

**Values and precedence.**
- A lint rule is `"error"`, `"warn"`, `"off"`, or a table with `level` (default `error`), `fix = "off"` and options.
  `true` and `false` are errors that name `"error"` and `"off"`. A lint group takes only a level.
- An analyse rule is `"on"`, `"off"` or a table of options, which turns it on. A group takes `"on"` or `"off"` in
  `[analyse.rules]`.
- When a fixer runs a rule, the rule's options reach it with snake_case top-level keys. Other rules keep their options
  as written. format.md Decisions ("Option names") covers format option names, `null` spellings and the one-option
  shorthand. Lint fixers keep PHP-CS-Fixer's option names, kebab-cased, until lint's own option pass.
- Precedence, from lowest to highest, is a set (at `error`), then a group, then the rule's own line.
- Gates apply only to what a set or preset turns on. A rule in an ecosystem group needs the ecosystem on (`"on"` in
  `[extensions]`, and its group not off). A `php-X.Y` rule needs `[php] version` >= X.Y. A `laravel-N` rule needs
  Laravel on and a locked version >= N. A locked branch passes no gate. A group's level or a rule's own line turns
  rules on regardless of the gates. Pun never detects `doctrine`.
- `[php] version` must be `major.minor`. The default is the lowest version that `require.php` admits, or 8.3 (the
  floor) when there is none. Pun reads the lock on every load.

**Errors.** Config errors exit 2 (output.md).
- A removed key is an error that names its replacement. The removed keys are `[format] preset = "per" | "symfony"`,
  `fix = "apply" | "safe-only"`, `"info"`, `severity`, `[format] paths` (the error names `[files] paths`), and
  `[analyse] level` or a number as `[analyse] preset` (the error names `phpstan/level_<n>` and the Pun preset that
  holds that level).
- Pun skips a rule it cannot run when a set or group turns the rule on. When pun.toml names the rule or the preset
  sets it, every `format`, `lint` and `check` run stops with
  `<pun.toml path>: rule(s) not supported by Pun yet: `<Pun ID>`, ...`. A rule without a Pun ID appears under its
  upstream name (such as `@PER-CS`), and `preset <name>` replaces the path when Pun read no pun.toml. The check uses
  the real fixer registry (`pun_fixers::all`), not the `ported` field in mapping.toml.

**composer.json and composer.lock.**
- `pun_config::composer::detect(root)` reads only those two files. It returns the `require.php` constraint with its
  lowest admitted version (`php_version()` gives `major.minor`). It also returns the locked versions of Laravel
  (`laravel/framework`), Pest (`pestphp/pest`) and PHPUnit (`phpunit/phpunit`), and marks each as `dev` when it comes
  from `packages-dev`.
- Only the lock shows that a project uses an ecosystem. Pun does not fall back to `require`. `laravel/laravel` and
  `illuminate/*` do not count as the framework.
- A locked branch (`dev-main`, `3.x-dev`) keeps its raw version. A pre-release (`5.0.0-RC1`) counts as its release.
  A constraint that admits nothing gives no PHP version. `>8.4` gives 8.4.1.

**Migrate's writer.**
- Migrate writes risky and code-deleting fixers at `"error"`, or as an options table without `level` when they have
  options.
- Pint's `in` becomes `[files] paths`. A `per` or `symfony` preset becomes `empty` plus its rules, and migrate lists
  their sets as unsupported. The starter has no top-level `preset`.
- `pun migrate` reads a `.php-cs-fixer.php` through the project's PHP-CS-Fixer, in one `php -r` run
  (crates/pun-cli/src/php_cs_fixer_rules.php). No rule ever runs in PHP. A static read is an open follow-up.
- rules.md Decisions covers the lint names of the 40 fixers in commands.md §4, the added groups, and how `sets` and
  `preset` are derived.

**Files and globs.**
- An `exclude` entry with `*`, `?`, `[` or `{` is a glob on the root-relative path, and `*` crosses `/`, as in Mago.
  Any other entry is a root-relative path prefix.
- For format, plain entries in `[files] exclude` and `[format] exclude` keep Pint's meaning. That meaning is a folder
  name at any depth, or path segments under each `in` dir. Only glob entries take the glob meaning, also for
  `--stdin-filename`. A pint.json exclude with a glob character is a glob.
- The `[files]` set holds `*.php` files, `.blade.php` included. It skips `vendor` folders at any depth, dot files and
  VCS folders, and does not follow symlinked folders. Pint's own skips (`storage`, `build`, `node_modules`,
  `bootstrap/cache`, IDE helpers, Blade without the rule, not-path) apply to format only.
- Path arguments replace `[files] paths` (and `[analyse] paths`). Outside format, a pun.toml exclude also drops a
  file named on the command line. Format keeps Pint's rules. An explicit file bypasses every filter, and with `in`
  set the arguments replace the whole finder.
- A missing `[files] paths` entry fails with Pint's `The "x" directory does not exist.`, and a missing argument fails
  with `The path "x" is not readable.`. A `[files] paths` entry may name a file.
- `[lint] exclude` applies to `pun lint` and the lint half of `pun check`. `[analyse] paths` replaces `[files] paths`
  for analyse.

**`pun config`.**
- The command prints pun.toml's sections: `[php] version`, `[files]`, `[extensions]` (every built-in, `"on"` or
  `"off"`), `[format]` (preset, exclude, not-path, rules), `[lint]` (sets, exclude, rules, `[[lint.overrides]]`) and
  `[analyse]` (preset, paths, exclude, baseline, rules).
- It keys rules as `<group>/<name>`, as `pun migrate` writes them. A rule with no Pun ID keeps its upstream name. It
  expands groups and sets into rules, so it prints no group. Each `exclude` is the full list Pun
  applies.
- Two keys exist only in the resolved output: `ecosystems` (lint and analyse) and `[analyse] switches`. The TOML
  starts with `# Resolved from <files>.`, and has no such line when Pun read no file. Agent mode keeps its summary
  line.

**`pun explain <rule>`.**
- The command looks the name up as a full ID or `<group>/<name>` first, then as an upstream key from any
  `[upstream.<tool>]`, then with the loose match that pun.toml's errors use. For any name that is not an ID, the
  output starts with "`<name>` is `<id>` in Pun." and the command exits 0.
- An upstream key with no rule is an error. The error gives its `drop` or `unsupported` reason, or names its target
  when that target is not a rule (PHPStan parameters such as `checkUnionTypes`). An unknown name is an error. Errors
  exit 2.
- The text shows the ID and the summary when there is one. Then come these rows: `group` with its `[meta.groups]`
  line; `presets` / `sets` / `preset` by command, or `none (opt-in by name or group)` when empty; `intent` when set;
  `fix`, or `none` when the rule has no fix; `fixed by` for analyse rules that have it; `upstream`, with every mapping
  row as `name (tool)` in file order, or `none (Pun's own rule)`; and `docs`, which is `pun_config::RULE_DOCS_URL`
  plus the ID.

**The problem type.**
- Columns count bytes from 1, as PHP's `strlen` does (`é` is 2). Lines count from 1 and end at `\n`, `\r\n` or a
  lone `\r`. Pun clamps an offset past the end.
- Pun applies fixes in the order given, each one whole or not at all. Pun defers a fix to the next round when one of
  its edits overlaps an applied edit, or is an insertion at or inside one. Adjacent replacements both apply. A fix
  never applies when its edits are out of range, split a UTF-8 character or overlap each other.
- Levels serialize as `error` / `warning`, and safety as `safe` / `unsafe`. The rule ID is the full ID. The path is
  relative to the root.
