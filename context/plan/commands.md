# Plan: who does what (format, lint, analyse) and `pun check`

Status: Build 3 and 5 are open (§5). This file gives the split between the commands, how we place a rule, and how
`pun check` runs.

## 1. Gaps

`pun check` still runs analyse as a separate pass that reads every path again (crates/pun-cli/src/run.rs). The shared
parse and the re-index of only the changed files (§3) are not built (§5).

## 2. Pun's split into three questions

| Command | Question | Promise | Needs | Edits |
| --- | --- | --- | --- | --- |
| `pun format` | How does the code look? | It never changes what the code does. | The file's tokens. | Always. It is safe on save. |
| `pun lint` | Is there a better way to write this? | It labels every change safe or unsafe. `--fix` applies all of them, and `fix = "off"` keeps a rule report-only. | One file's syntax tree. Types are optional and make more fixes safe. | With `--fix`. |
| `pun analyse` | Is this wrong? | It never touches your files. | Types and symbols from the whole project. | Never. |

`pun check` runs all three in one pass, and CI and agents run it. `pun migrate` only moves config into pun.toml.
rules.md §1 has the placement tests. In short:

- CS-Fixer's risky fixers are lint, so format-on-save is always safe. `pun check --fix` is the command that equals
  `pint`.
- Rector's style rules map onto the matching format rule. The rest of Rector is lint.
- PHPStan's syntax-only bans are lint. PHPStan core identifiers stay in analyse until 1.0.
- When lint or format can fix what analyse finds, analyse drops it (Pushpak; rules.md O5).

## 3. How `pun check` works

`pun check` is one process for CI, pre-commit and agents. It reads and parses each file once.

Report only:

1. Find files. Pun takes `[files]` plus each command's `exclude` (config.md §3), and reads versions from composer.json
   and composer.lock.
2. Index pass, in parallel. Pun parses every file once into Mago's syntax tree and collects classes, functions and
   constants into one project index. Pun does not cache the index.
3. Check pass, in parallel, one file at a time. On the same parse, Pun runs the lint rules, runs the format rules on
   the tokens without writing, and runs analyse against the index.
4. Report, grouped by step (output.md Decisions). Each problem shows its full rule ID and `[fix:safe]` or
   `[fix:unsafe]`. When analyse and lint report the same thing, only the lint problem prints.
5. Exit code. Pun exits 1 if anything is at `error` or needs formatting.

With `--fix`:

1. Lint fixes. Pun applies every fix of every enabled rule except the rules set to `fix = "off"`. It needs no
   `--unsafe`, and it loops until the code stops changing.
2. Format. Pun formats the result.
3. Write. Pun writes each changed file once.
4. Analyse. Pun analyses the final code and re-indexes only the changed files. Analyse never edits.
5. Report. Pun reports what it fixed in each file, then what remains.

**Pint parity.** On a project migrated from pint.json, `pun check --fix` writes Pint's bytes. CS-Fixer's risky fixers
stay token fixers and run inside step 2, in PHP-CS-Fixer's priority order.

The single commands remain for editors and for runs of one step.

## 4. Which format rules move to lint

Format may only change these things:

- whitespace, line breaks and indentation
- casing
- the spelling of the same construct (`array()` to `[]`, quotes, cast spelling, `else if` to `elseif`, `\Foo` to an
  import)
- the order of lists whose order means nothing (imports, union types, `implements`, PHPDoc tags)

Anything else is lint with a safe fix. That covers removing code, adding or removing PHPDoc, rewriting one construct
into another, changing a declaration or member order, and adding test metadata.

By this test, 40 of PHP-CS-Fixer's safe fixers are lint rules, 11 of them in the laravel preset and 2 in psr12. Format
has 164 rules. The laravel preset has 115 of them and psr12 has 50. rules.md Decisions gives the lint names.

- These 40 rules stay token fixers in format's pass, which runs in priority order, so `pun check --fix` writes Pint's
  bytes.
- `pun migrate` writes the ones that a pint.json enables under `[lint.rules]`, at `error`.
- `lint/control-flow/prefer-bare-return` and `lint/complexity/require-consistent-return` conflict with each other.

## 5. Build (`pun check`)

Each step keeps `pun check --fix` equal to Pint on pint.json projects.

3. One parse per file. Lint and analyse share Mago's tree, format uses the tokens, and an index pass runs before the
   check.
5. The `--fix` loop. What is left is re-indexing only the changed files, which needs step 3, and the corpus check.
   *Done when* `pun check --fix` gives the same result as `pun lint --fix`, `pun format` and `pun analyse` run in
   that order, on every corpus project.

## Decisions

Pushpak decided:

- Each command has one job. The three questions in §2 decide where every rule goes.
- `pun check` runs lint with fixes, format and analyse together (§3).
- There is no `pun upgrade` command. Version upgrades (PHP, Laravel, PHPUnit, Pest) and codemods are lint rules in
  their own groups.
- `pun migrate` carries an old config over completely (pint.json, .php-cs-fixer.php, rector.php, phpstan.neon). It
  names anything it does not support and never drops it silently.
- There are no levels. Users turn rules on by name and through presets.
- Pun supports every PHPStan core rule natively.
- Fixers that delete or restructure code are lint (§4).
- Laravel support is built in, with nothing to install.
- Modernisation rules (Rector's PHP sets as `prefer-*`) are lint, and the project's PHP version gates them.

Assistant's default: report-only rules stay in lint (`no-eval`, `no-debug-calls`). Placement depends on what a rule
needs, not on whether it fixes.
