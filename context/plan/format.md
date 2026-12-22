# Plan: format (`pun format`)

This plan covers how the formatter works, the decided design and the build list (§7). The shared config schema is in
config.md, and the output is in output.md.

## 1. What it is

`pun format` rewrites PHP layout exactly as Pint does and never changes what code does. `pun check --fix` writes the
same bytes as `pint` on any project. `pun format` alone runs only the safe subset (§4).

Three tools check parity. `pun-harness format` compares Pint with `pun migrate` followed by `pun check --fix` on every
corpus project, with the laravel and psr12 presets. `scripts/cli-parity.sh` compares exit codes, machine formats and
files. `scripts/fuzz-parity.sh` compares mutated corpus files, CRLF and mixed line endings included. The current
results are in the [scoreboard](../reports/scoreboard.md).

## 2. How it works

Pint wraps PHP-CS-Fixer, a token fixer that edits only the tokens a rule objects to. A pretty-printer cannot match
that byte for byte, so Pun reimplements PHP-CS-Fixer's fixers. Pun runs these steps on each file:

1. **Lex** the file into tokens identical to `token_get_all` (pun-tokens).
2. **Transform** tokens into PHP-CS-Fixer's custom kinds, such as array brackets, the nullable `?`, the union `|`,
   named-argument colons and attribute brackets.
3. **Lint** with PHP's own grammar. Pun reports and skips files with syntax errors, as Pint does.
4. **Run the fixers** once each on the shared token list, in PHP-CS-Fixer's order: by priority, then by name. There is
   no loop that repeats until the output is stable, because upstream has none.
5. **Print** the tokens. Unchanged tokens keep their bytes.

File discovery follows Pint's finder (`finder.rs` in pun-cli), and files run in parallel. A result cache
(`crates/pun-cli/src/cache.rs`, PLAN.md §2) reuses the results of unchanged files, and `--no-cache` turns it off.

Pun runs no upstream PHP (config.md Decisions). An unported rule in pun.toml is a config error. `pun migrate` names the
rule, skips it and asks for a PR.

**Blade with Prettier.** With `[format] blade = "prettier"`, Prettier and prettier-plugin-blade format `.blade.php`
files in Node, or in Bun when the project has a Bun lock file, as Pint 1.32 does. A few threads format templates,
largest first. Each of these threads has one long-lived worker, with one worker per 32 templates and at most
`--max-processes`. The other threads format PHP. The worker that the dependency probe starts becomes the first
formatting worker. Pun stops an unused probe worker on early exits, on non-Blade stdin and on selections with only PHP
files.

**Native Blade (opt-in).** `[format] blade = "native"` uses crates/pun-blade, a Rust port of prettier-plugin-blade 3.3
and the parts of Prettier 3.10 it uses: the doc printer, the HTML printer and embeds. Pint's passes before and after
Prettier stay the same. oxc's formatters format embedded JS, CSS, JSON, YAML and Markdown, and Pun converts oxc's IR
into Prettier docs. oxc's CSS formatter is vendored and patched in third_party/oxc_formatter_css (PATCHES.md). Pun
does not port Tailwind class sorting, so class order stays as written. Parity is byte for byte against Prettier with
the Blade plugin on every golden file outside tests/blade/tailwind, except six that sort classes, and on 2,752 real
templates from 16 Laravel apps and packages. The risk is that oxc has its own gaps against Prettier. We fix those in
the vendored copies.

## 3. The config

The schema is in config.md §3. It has `[format] preset` (`laravel`, `psr12`, `empty`), `not-path`, and
`[format.rules]`, which lists changes to the preset with `group/name` keys (§8) and TOML options (Decisions, "Option
names"). Format rules have no levels. A file can ignore them only as a whole, with
`// @pun-ignore-file format/<group>/<name>` before the first statement (rules.md §4). `pun migrate` rewrites
`// @php-cs-fixer-ignore` to that comment.

## 4. Risky rules are not format rules

PHP-CS-Fixer's 76 risky fixers are lint rules (rules.md §1), so `pun format` is always safe on save. `pun migrate`
writes the risky rules a pint.json uses into `[lint.rules]` at `error`, and the laravel preset turns on 4 of them.
`pun check --fix` applies them. So on a project that uses risky rules, `pun format` alone does not match Pint, and
`pun check --fix` does.

## 5. Rules

Pun has 164 format rules, all native. They are PHP-CS-Fixer's safe fixers and Pint's Blade rule. Fixers that delete
code are lint rules (commands.md §4). The 4 Doctrine annotation fixers are unsupported (rules.md O9). The laravel
preset turns on 115 rules, and psr12 turns on 50. `pun migrate` names and skips a pint.json rule that has no Pun rule,
such as a deprecated fixer or a custom fixer class.

## 6. The CLI

`pun format` takes the Pint flags that change behaviour: `--test`, `--repair`, `--dirty`, `--diff=<branch>`,
`--config`, `--no-config`, `--preset`, `--format`, `--output-to-file`, `--output-format`, `--stdin-filename` with `-`
as the path, `--max-processes` (a positive number), `-v` and `-q`. It adds `--staged`, `--watch`, `--explain`,
`--color` and `--no-cache`.

Pun does not take these (Pushpak):
- `-p`/`--parallel` and `-n`/`--no-interaction`.
- `--blade`, because Blade is the `laravel/blade` rule.
- `--bail` and `--cache-file`.
- `--ansi`/`--no-ansi`, because `--color` covers them, machine reports included.
- The `txt` and `xml` formats.
- Pun's `--stdin` (`-`) and `--since`.
- `PHP_CS_FIXER_IGNORE_MISMATCHED_RULES_EXCEPTIONS`.

The human output is Pun's own (§9). Exit codes and machine formats (`--format=json|agent|checkstyle|junit|gitlab|github`)
stay compatible with Pint. Under a coding agent, `pun format` prints compact lines (output.md §3).

## 7. Build

6. **Pinkary's CI swap.** Pun replaces `vendor/bin/pint`. *Done when* Pinkary's CI is green on Pun. Todo (PLAN.md
   §3).

After 1.0, native Blade becomes the default, and Pun adds a preset that reprints whole files.

## 8. Grouped rule names (approved)

Every rule is `<group>/<name>`, and its full ID is `<command>/<group>/<name>` (`format/imports/ordered`,
`format/laravel/blade`).

1. **Groups are a fixed list in mapping.toml** (`[meta.groups]`), each with a one-line description.
   `scripts/check-rule-mapping.py` rejects a rule whose group isn't listed.
2. **Two kinds of group.** *Topic* groups name the part of the code a rule touches. *Ecosystem* groups (`laravel`,
   `phpunit`, `pest`) hold rules that are useless without that framework or tool.
3. **The same group names in all three commands.**
4. **The name doesn't repeat the group** (`imports/ordered`). It is kebab-case and unique in its group.
   `whitespace/no-blank-line-whitespace` is the one exception. Format names describe the construct (`arrays/syntax`).
   A name starts with `no-` only when the rule removes something (`whitespace/no-trailing`).
5. **No aliases.** Each rule has one name, and `pun migrate` maps Pint and PHP-CS-Fixer names onto it. Renames break
   configs, which is fine until 1.0.

The format topic groups are `arrays`, `attributes`, `casing`, `casts`, `classes`, `comments`, `control-flow`,
`functions`, `imports`, `operators`, `phpdoc`, `statements`, `strings`, `tags`, `types` and `whitespace`. The format
ecosystem groups are `laravel` and `phpunit`. `[rules.format]` in crates/pun-config/rules/mapping.toml lists every
rule with its presets, and so does `docs/content/docs/rules/format/`.

```toml
[format.rules]
imports.ordered = { sort = "alphabetical" }
phpdoc.align = false
arrays.syntax = "short"          # a rule with one option takes the value directly

[format.groups]
phpunit = false                  # every rule in the group
```

Ignore comments and output use the full ID: `// @pun-ignore-file format/strings/single-quote`.

## 9. Pun's own terminal output (approved)

output.md's assistant's calls record where Pun's output differs from these samples. The design follows Biome and
oxfmt for the summary line with a time, coloured diffs and code frames. It follows Ruff for one line per file and an
exact count.

`pun format`:
```
 ✔ app/Models/User.php      imports/ordered, imports/no-unused
 ✔ app/Http/Kernel.php      whitespace/no-trailing
Formatted 2 files, 482 unchanged · 484 files in 0.21s
```

`pun format --test`, which exits 1:
```
 ✖ app/Models/User.php      imports/ordered
2 of 484 files need formatting · run `pun format` to fix · 0.18s
```

`-v` adds a coloured diff per file with line numbers and context. Syntax errors get a code frame:
```
 ✖ app/Broken.php:12:1  syntax error, unexpected token "}"
    11 │     return $x
  > 12 │ }
       │ ^
```

A green ✔ marks a fixed file, and a red ✖ marks a file that needs fixing or an error. Warnings are yellow. Unchanged
files and timings are dim grey. Rule IDs sit in a fixed column. One summary line gives the count and the time. Pun
prints nothing for unchanged files unless `-v` is set. Colour is on for a terminal and off when piped, and `NO_COLOR`
and `--color=always|never` control it. Progress is one spinner line with a file counter, only on a terminal and only
for runs over a second (output.md §1). Exit codes and machine formats stay compatible with Pint.

## Decisions

Pushpak:
- **Risky rules are lint rules.** `pun format` never changes behaviour, and `pun check --fix` writes the same bytes as
  `pint`.
- Rule names are grouped, with the full ID `format/group/name` (§8). There are no aliases until 1.0.
- Pun's options have their own design for TOML, and `pun migrate` translates upstream options.
- **Three presets: `laravel`, `psr12`, `empty`.** `per`'s rules stay available one by one, and migrate expands a
  pint.json that uses `per`. Migrate stops on `symfony`.
- **With no pun.toml, Pun stops** and prints "Run `pun migrate`, or `pun init` for a new project".
- **Blade defaults to Node and Prettier.** Native Blade is opt-in (`[format] blade = "native"`). Its output is
  byte-identical to Prettier's except for Tailwind class sorting.
- **No PHP fallback for unported rules.** `pun migrate` names each unsupported rule, custom fixer classes included,
  skips it and asks for a PR:
  ```
  ⚠ phpdoc_tag_casing  not supported by Pun yet; skipped
    Want it? Send a PR to https://github.com/shipfastlabs/pun
  ```
- We want a Pun style after 1.0 (`preset = "pun"`), which reprints the whole file at a line width.
- Pun has its own terminal output (§9). scripts/cli-parity.sh and tests/output.rs cover only exit codes and machine
  formats.
- **Speed and memory are a priority.** Big runs stay parallel, with one worker per core.
- A result cache reuses the results of unchanged files, and `--no-cache` turns it off.

**Option names** (assistant's calls). The data is `[options."format/<group>/<name>"]` in
crates/pun-config/rules/mapping.toml. A test checks it against the pinned PHP-CS-Fixer's definitions in
crates/pun-config/tests/fixer_options.json, which scripts/export-fixer-options.php exports. The reader and writer are
in crates/pun-config/src/options.rs.

- **Names and values are kebab-case**, so `_` becomes `-`. PHP keywords (`include_once`) and free values keep their
  spelling. Free values are tag names, types, operators and text.
- **Few renames.** Sort options become `sort`, and `alpha` becomes `alphabetical`. `imports_order` becomes `order`.
  `null_adjustment` becomes `null-position` with `first` and `last`. `ascend` and `descend` become `ascending` and
  `descending`. `PHPDoc` becomes `phpdoc`. Every other option keeps PHP-CS-Fixer's word.
- **`null`.** Where `null` means "leave it alone", Pun writes `"ignore"`. Where it means "follow another option", Pun
  writes `"same-as-<option>"`. To get an option that defaults to `null`, leave the option out.
- **Shorthand.** A rule with exactly one option takes the option's value directly, unless the option is a bool or a
  table. `pun migrate` and `pun config` write the shorthand whenever it applies.
- **Errors.** pun.toml errors are Pun's own, and they name the Pun option when the config uses an upstream name.
  `pun migrate` stops with PHP-CS-Fixer's message (`[array_syntax] Invalid configuration: ...`) on options that
  PHP-CS-Fixer rejects. Migrate writes a value of the wrong type as it is, and pun.toml's reader names it. PHP's `[]`
  becomes an empty table for options that take a table.
- Lint rules that are fixers keep PHP-CS-Fixer's option names, in kebab-case. Pun names for them are a lint
  follow-up.
