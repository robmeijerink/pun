# Implicit state machines audit (2026-11-29)

Audit only, no code changed. Refs are on main at 9209ab20. Found by reading the code; nothing below was reproduced by running it.

## 1. Run lifecycle (`run::stage`, crates/pun-cli/src/run.rs:149)

Load config → plan → open cache → process files in parallel (read, fix, write) → `cache.save` → baseline → (check: analyse) → report → exit.

The flags that drive it: `Stage{fix}`, `a.test` (dry run), `a.repair`, `generate_baseline`.

| # | Sev | Finding |
|---|-----|---------|
| R1 | P1 | **A failed write aborts the run with files half-applied.** `replace(...)?` (run.rs:1303) returns `Err` out of one worker. `collect::<Result<_>>()?` (run.rs:243) then drops every result. By then other workers have already rewritten their files, but no report is printed, `cache.save` never runs and `remaining` is lost. The user sees "can't write X" and nothing about the N files that did change. Any other `?` in `process_file` has the same effect (`pipelines.get`, `check_annotations`). |
| R2 | P2 | **The write never checks that the file is unchanged since it was read (TOCTOU).** The file is read in `read_in_parallel` (run.rs:952), processed, then swapped in by `replace` (run.rs:1345). An editor save inside that window is overwritten with the fixed old content. The window is widest for Blade (Prettier round trip) and in watch mode (W1). |
| R3 | P3 | **`--fix --test` is a mixed state.** It is reachable because `test` is a FormatArgs flag with no conflict against `--fix`. Then `fix=true` and `dry_run=true`, so `unchanged_on_disk=false` (run.rs:1142). Problems are reported against the *fixed* text (`r.source = now`, run.rs:1307) while the file on disk is unchanged, so line numbers can point at text that isn't there. Either reject the combination or define it. |

## 2. Result cache (crates/pun-cli/src/cache.rs)

States: absent / damaged → empty → open (`old`, `old_body`, `others`) → `kept` filled by `hit`/`keep` → `save` (atomic rename).

| # | Sev | Finding |
|---|-----|---------|
| C1 | P2 | **Lost update across concurrent runs.** `open` snapshots the other run keys' sections (cache.rs:112). `save` writes this run's section plus that *snapshot* (cache.rs:199). If `pun format` and `pun lint` (or editor and CI) run at once on the same root, the last rename wins and the other run's fresh section is lost. Two runs with the same key lose each other's entries the same way. The rename keeps the file whole but there is no merge or lock. It only costs cache misses, never wrong results. |
| C2 | P2 | **A project-scan panic makes a "scan taken, never set" state that gets cached.** `build` (pun-lint/src/rules/types/facts.rs:1328) takes `PENDING`, then runs the scan while holding the lock. If the scan panics, `PENDING` is already `None`, the lock is poisoned and `PROJECT` stays `None`. That one file gets `Panicked`. Every later file lints with **no project facts** but still reports `reads.project = true` and `noted = false` (`NOTED` is only set by `contained`, facts.rs:1377). Those results are reported, and cached under the current fingerprint as if they were complete. Fix: set `NOTED` (or a "scan failed" flag) on that path. |
| C3 | P3 | The project fingerprint is the stat of files at open (run.rs:645), but the scan reads them later and lazily. This is safe because a mismatch always misses, never hits stale. A `--fix` run always invalidates the fingerprint for the next run, because it changes mtimes. |

## 3. Baselines (crates/pun-cli/src/baseline.rs, run.rs:434, analyse.rs:584)

| # | Sev | Finding |
|---|-----|---------|
| B1 | **P1** | **`--generate-baseline` on a subset wipes the rest.** `pun lint --generate-baseline src/` (also `--dirty`, `--diff`) and `pun analyse --generate-baseline src/` build the baseline only from the files checked, then overwrite the whole file (run.rs:451, analyse.rs:608). Entries for every other file are silently lost. Fix: refuse paths, or merge (keep entries whose file wasn't checked). |
| B2 | P2 | **False "N baseline entries no longer matched" on subset runs.** `Left::unmatched` (baseline.rs:88) counts entries for files the run never checked. `pun check --dirty` reports most of the baseline as stale. Fix: count only entries whose file was checked. |
| B3 | P3 | `Baseline::left` collects into a `BTreeMap` (baseline.rs:146). A hand-merged baseline with the same (file, code, message) twice keeps only the last count instead of summing them. |
| B4 | P3 | Baselines are written with plain `std::fs::write` (`write_generated`, run.rs:1383), so they are truncated before being written. A concurrent `pun check` can read a half file and fail with "invalid baseline". The cache and lock files use temp+rename, but baselines don't. |

## 4. Watch mode (crates/pun-cli/src/watch.rs)

Loop: initial run → watch → debounce 100 ms → rediscover → filter by `done` hash → format → record hash.

| # | Sev | Finding |
|---|-----|---------|
| W1 | P2 | **Lost user edit.** Same TOCTOU as R2, and here it is the normal case: you save while Pun formats the previous save, and Pun writes the formatted old content over your new save. |
| W2 | P3 | **Edits during the first run are missed.** The watcher is registered *after* the initial full run (watch.rs:17 vs :20). Files saved during that run aren't formatted until they're touched again. |
| W3 | P3 | **A save can be marked done without being formatted.** `done` is hashed after the stage (watch.rs:89). A save landing between Pun's write and that hash is recorded as done, and the next event for it is skipped. |

## 5. Package install and update (crates/pun-packages, crates/pun-cli/src/update.rs)

Install: fingerprint fresh? → forget → verify → compare(installed.json, lock) → remove stale → download/unpack (parallel) → installed.json → bins → autoload → record fingerprint. `compare` checks that each package directory exists (install.rs:470), so a crash mid-install heals on the next `pun install`. That part is good.

| # | Sev | Finding |
|---|-----|---------|
| P1 | P2 | **The rollback message is wrong about vendor/.** After a failed install, `finish` (update.rs:288) restores composer.json and composer.lock, then prints "back as they were". vendor/ is left half-updated: packages removed or replaced, and installed.json possibly rewritten. A plain `pun update` (no edit) has no rollback at all. Also, a failing `restore(...)?` hides the original install error. |
| P2 | P3 | **composer.json lost update.** Its original text is read before resolving (network, seconds), then written back without re-checking (update.rs:271). Edits made meanwhile are overwritten, and the rollback restores the stale copy. |
| P3 | P3 | **Shared store race.** `Store::fill` moves a stale entry aside while another process may be inside `link_tree` on it (pun-packages/src/store.rs:141 vs :123/128). The other install fails with ENOENT. The failure is temporary and leaves no corruption. Two `pun install` runs in one project race in the same way on `remove(target)` + `rename` (fetch.rs:595). |

## Checked and fine

- `Cache::save` uses temp + rename and is owner-only.
- `private_sibling` uses `O_EXCL`.
- The project scan runs in its own pool, which avoids a work-stealing re-entry deadlock on `PENDING`.
- `tracking` restores the outer reads when calls nest.
- The Prettier worker is per lane, gets killed on a timeout and starts again.
- The analyse prelude (`FIRST`) is fine.
- `pun init` uses `create_new`.
- Migrate asks its questions before reading any files.

## Fix order

B1, then R1, then C2, then B2. The P3 items are cheap, but none is urgent.

## Status (2026-11-29, same day)

Fixed on main:

- **B1:** a partial `--generate-baseline` keeps the other files' entries (`Baseline::keeping`, `baseline::previous`).
- **B2:** the unmatched count covers only the files the run checked (`Scope`).
- **B3:** duplicate entries add up their counts.
- **B4:** generated files (baselines, reports) are swapped in through temp+rename when the target is a regular file (`swap_in`).
- **R1:** a failed write still saves the cache for the other files and names the files already fixed before the error. Pint's error output is unchanged.
- **R2 and W1:** `replace` re-reads the file before swapping. If the file changed since it was read, it isn't written and the file gets an error.
- **C1:** `save` re-reads the cache under a lock on `<file>.lock` and merges.
- **C2:** a scan panic is caught and named, and counts as a note, so no file that reads the project is cached by that run.
- **W2:** the watcher starts before the first run.
- **W3:** `done` holds the digest of what each run read or wrote (`FileResult::settled`), not a re-hash taken afterwards.
- **P1:** the message now says vendor/ may be partly updated. A failed restore no longer hides the install error. A plain update that fails says so too.
- **P2:** the manifest is checked against its original before it is written.
- **P3:** linking from the store retries when the entry is set aside. Installs into one project take a lock in the temp dir, waiting up to 2 minutes.

Not changed:

- **R3:** `--fix --test` is a deliberate preview mode (tests/cache.rs:116).
- **C3:** this was already correct, because a mismatch always misses the cache.
