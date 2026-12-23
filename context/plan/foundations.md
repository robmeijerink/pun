# Plan: foundations, pun-harness, docs and release

Status: this file covers the housekeeping parts that every command depends on (C0, C10-C14).

## 1. CI, gates and how threads work (C0)

**Build.**
1. Bring coverage to 100%. reports/COVERAGE.md has four crates under 100% (pun-config, pun-lint, pun-phpstan,
   pun-tokens), and its table has no row for pun-extension or pun-blade.

## 2. Parity checks with pun-harness, corpus and fuzz (C11)

pun-harness is for development only and is not in the release. `format` is its only mode.

**Build.**
2. Lint mode. It compares `format(pun lint --fix)` with `format(rector process)` for each project and each rule.
3. Analyse mode. It compares errors (file, line, identifier) with PHPStan plus Larastan for each project and preset.

## 3. Docs site and brand (C12)

**Build.** Update the pages as each command lands (`.claude/skills/blume-update-docs`). Output samples in the docs use
the brand colours. plan/docs.md covers the rule pages and the "Coming from" pages.

## 4. Release (C13)

Pun ships two ways. No crate, npm package or Homebrew tap is published.

- **Composer package `shipfastlabs/pun`.** `composer.json` is at the repo root, and `composer/bin/pun` is the shim
  (`composer/bin/punx` runs it as `pun x`).
  `.gitattributes` export-ignores everything else. A tag's zipball therefore holds only `composer.json`, the shims, the
  README, LICENSE, the Laravel Boost guideline and skill (`resources/boost/`), and the setup action (`action.yml` and
  the `docs/public/install` it runs). On first run the shim downloads `punphp-<target>.tar.gz` from the tag's GitHub
  release, checks its `.sha256` and caches the binary as `vendor/bin/pun-<version>-<target>`. The shim's
  `PUN_VERSION` follows the workspace version.
- **Standalone installer** `docs/public/install`, served as `https://punphp.com/install` (Pushpak).
  `curl -fsSL https://punphp.com/install | sh` installs the latest stable release, and `sh -s -- v0.1.0` installs a
  named one. The installer puts `punx` beside `pun`. It checks the `.sha256` and, when `gh` is signed in, the GitHub
  artifact attestation. `pun self-update` replaces the binary and verifies it the same way.

`build-archives.yml` builds four archives before the tag exists, for Linux (musl) and macOS on x86_64 and arm64, because
Packagist lists a version as soon as it is tagged. The tag's cargo-dist run reuses the archives of its commit, attests
them and publishes the release. The attestation has to come from the tag, since every released `pun self-update` checks
for that. `dist-workspace.toml` turns off dist's installers and the source tarball.

**Build.** Packagist picks up every tag through the GitHub hook. After that, check the Composer install on Linux and
macOS and the installer on macOS (../PLAN.md §3 Step 5). Publish 1.0 after ../PLAN.md §3 Step 4.

## 5. Later (C10, C14)

- The LSP is the last step, after 1.0's commands.
- Whether `pun run` and `pun test` ship in 1.0 or after is open (../PLAN.md §4). packages.md covers the package
  manager.
- The native Blade formatter as the default, and a Pun reprinting preset, come after 1.0 (format.md).
- More extensions (Mockery, Livewire, Filament, a project's own rules) come after 1.0 (analyse.md §9).
  plan/extensions.md covers the extension system.
