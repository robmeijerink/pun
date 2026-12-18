# Contributing to Pun

[AGENTS.md](../AGENTS.md) explains how to build Pun, which checks to run, and which upstream tools Pun is tested against.

## Pull requests

- Keep a pull request to one bug or one rule. Link the issue it fixes with `Fixes #N`.
- Take each expected value in a test from the upstream tool's real output: Pint, PHP-CS-Fixer, Rector or PHPStan.
- Record every change to the vendored crates in `third_party/` in that crate's `PATCHES.md`.
- Ask in an issue before you start a large feature, so we can agree on the design first.

## Draft pull requests

A draft pull request is closed once it is more than one week old. Reopen it, or open a new one, when it is ready for review.
