# Plan: `pun init`

Status: Build 4 is open.

## 1. What it is

`pun init` writes pun.toml for a project with no Pint, PHP-CS-Fixer, Rector or PHPStan config. A project that has one
runs `pun migrate` instead. Without pun.toml, every other command stops and says "run `pun migrate`, or `pun init` for
a new project".

## 2. The flow

```
$ pun init

  Pun · new project setup
  Found Laravel 13, Pest 4, PHP ^8.4 (composer.json)

? Code style                    › laravel        laravel | psr12
? Lint preset                   › essential  [recommended]  strict
                                  [ ] early-return  [ ] privatization  [ ] naming  [ ] coding-style
? Analysis preset               › recommended    basic | essential | recommended | strict | max

  Extensions on from composer.lock: Laravel, Pest and PHPUnit. See [extensions] in pun.toml.

  ✔ Wrote pun.toml
  Checking the project with these settings…
  ✖ 14 files need formatting · 9 lint problems (9 fixable) · 3 analyse errors

? Fix what can be fixed now (pun check --fix)?          › yes
? Write a baseline for the 3 remaining analyse errors?  › no

  Done. Run `pun check` any time; `pun check --fix` before you commit.
  Add `pun check` to CI and your composer scripts.
```

1. Detect. init reads the PHP version, Laravel, Pest, PHPUnit and their versions from composer.json and
   composer.lock.
2. Ask three questions, with the detected values as the defaults.
3. Write pun.toml with the three choices and the `[extensions]` that composer.lock turns on.
4. Show what the settings find, with one `pun check` run.
5. Offer the next steps. On a terminal, init offers to fix now and to baseline the rest. It prints composer scripts,
   CI and hooks as commands and does not write them.

In a non-interactive run (agents, CI, no terminal, or `--yes`), init uses the defaults or the flags
`--style laravel --lint-sets dead-code,types --analyse strict`. It asks nothing, and it prints the next steps without
running them.

## 3. Build

4. After writing pun.toml, run one `pun check` with the new settings, then offer `--fix` and a baseline on a terminal
   only. Nothing blocks this step.

## Decisions

Pushpak decided:

- The defaults are the `laravel` style for a Laravel app and `psr12` otherwise, dead-code plus modernize, and
  `recommended`.
- When old configs are present, init offers migrate ("Found phpstan.neon. Migrate it instead? › yes"). Answering yes
  runs `pun migrate`.
- pun.toml holds only the three choices, plus `[extensions]` (../PLAN.md §2 "Extensions"). The presets carry the
  rules, and `pun config` prints the resolved list. init refuses to overwrite an existing pun.toml.
- init does not wire up workflows. It prints the commands. Later, the `pun-init` and `pun-migrate` agent skills will
  wire up composer, CI and hooks.

Assistant's calls, which anyone can change:

- init does not offer `empty`. It stays a valid `[format] preset`.
- With an old config and no terminal, init exits 2 and writes nothing. It prints "Found pint.json: this project fits
  `pun migrate`, which turns it into pun.toml. Nothing written." On a terminal, answering "no" to the migrate offer
  goes on to the questions.
- The header names major versions ("Laravel 13, Pest 4"), a branch by its locked name (`dev-main`), PHPUnit only when
  Pest is absent, the PHP constraint as written, and the composer files that init actually read.
- init prints the answers the way dialoguer's default theme reports them ("Code style: laravel"). Without a terminal
  it prints the same lines.
- init treats a `CI` variable as non-interactive when it is set and is not empty, `0` or `false`.
- Flags also set the defaults on a terminal. `pun init --style psr12` on a terminal starts the question on psr12.
- Flag errors keep schema.rs's wording, with the flag in place of the pun.toml location. Two examples are
  "--lint-sets: `x` is not a lint set; the sets are …" and "--analyse x: expected `basic`, …". `--lint-sets ""` means
  no sets.
- pun.toml starts with ``# Written by `pun init`.``, as migrate's does.
- `[files] exclude = ["tmp", "temp"]` keeps scratch folders out of every command. The finder already skips `vendor/`.
- In agent mode, init prints one line, `pun init: ok, pun.toml written, style …, lint …, analyse …, extensions …`,
  with the next steps as its item.
