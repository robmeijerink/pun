# Plan: terminal output for every command

Every command shares one human output (`crates/pun-cli/src/render/`), which extends the output in format.md §9.

**The contract.** Machine formats and exit codes match upstream. Format, lint and check use Pint's
`--format=json|agent|checkstyle|junit|gitlab|github`, and analyse uses PHPStan's `--error-format` formats. There is one
exception. A run error, where Pun couldn't run, exits 2 where Pint exits 1. The human and agent output are Pun's own.
`scripts/cli-parity.sh` compares machine output and exit codes with Pint.

## 1. The shared parts

**1. File lines.** Format and `--fix` runs print what happened to each file, with rule IDs in a fixed column.
```
 ✔ app/Models/User.php        format/imports/ordered, lint/dead-code/no-unused-private-method
```

**2. Problem blocks.** Lint and analyse print one block per problem with the code, in the style of oxlint and rustc.
```
 ✖ lint/laravel/no-debug-calls  dd() left in the code                        fixable
   ╭─ app/Http/Controllers/PostController.php:42:9
 41│     $post = Post::find($id);
 42│     dd($post);
   │     ━━━━━━━━━
   ╰─ help: remove the dd() call, or use Log::debug()
```

**3. The summary line.** It is always last, its parts come in a fixed order, and it shows only the parts that are not
zero.
```
✖ 3 errors · 1 warning · 2 fixable (run pun check --fix) · 2 files need formatting · 412 files in 0.31s
```

**4. Run errors.** A bad config, an unknown or unported rule, or an unreadable file prints one red line, then a hint.
The run exits 2.
```
✖ pun.toml:7  unknown rule `lint/style/no-short-ternry`
  did you mean `lint/style/no-short-ternary`?
```

A red ✖ marks an error, a yellow ⚠ a warning, and a green ✔ a fixed or clean file. Rule IDs are cyan and link to
their docs page. Paths are clickable (`path:line:col`). Unchanged files and timings are dim. Glyphs have ASCII
fallbacks. Colour is on for a terminal and off when piped, and `NO_COLOR` and `--color=always|never` override it. A
spinner with a file counter appears only on a terminal and only after one second.

## 2. Per command

| Command | Shows | Exit code |
| --- | --- | --- |
| `pun format` | File lines (✔ formatted) and the summary | 0 (Pint parity) |
| `pun format --test` | File lines (✖ needs formatting) and the summary | 1 if any file needs formatting (Pint parity) |
| `pun lint` | Problem blocks and the summary | 1 if any error |
| `pun lint --fix` | File lines for what Pun fixed, problem blocks for what remains, and the summary | 1 if errors remain |
| `pun analyse` | Problem blocks and the summary | 1 if any error |
| `pun check` | One status line per step with its problems under it, and one summary | 1 if any error or any file needs formatting |
| `pun migrate` | One line per config moved, a ⚠ block for each unsupported item, and the summary | 0 when the rest migrated |
| `pun init` | See init.md §2 | 0 |

For every command, exit code 2 means Pun itself couldn't run, because of a bad config, an unreadable file or a crash.

## 3. Agent mode

Under a coding agent, every command prints compiler-style lines instead of JSON. Pun detects an agent from the
laravel/agent-detector v2 environment list and `/opt/.devin`, then from the agent-detector crate. Cursor's
`CURSOR_TRACE_ID` alone doesn't count. `PUN_AGENT=1|0`, `--agent` or `--no-agent`, and `PAO_FORCE` or `PAO_DISABLE`
override the detection.

```
pun analyse: fail, 3 errors in 2 files (412 files checked, 0.21s)
app/Models/User.php:42:9 analyse/undefined/method Call to undefined method App\Models\User::foo().
app/Http/Kernel.php:12:1 lint/style/prefer-early-return [fix:safe] Use an early return.
+2 more; run with -v for all
```

The summary line comes first, and a passing run prints only that line. Each problem is
`path:line:col rule message`, with an optional `[fix:safe|unsafe]`. Diff hunks are bare. Agent mode prints no ANSI,
progress or boxes. It caps lists with `+N more` and prints errors on one line (`pun format: error: <message>`).
`--format=json` stays available, and exit codes don't change. The code is in `crates/pun-cli/src/agent.rs`, and the
tests are in `crates/pun-cli/tests/agent.rs`.

## Decisions

Pushpak:

- format.md §9 is the starting point. Only a lint `error` fails a run, as in oxlint. Analyse findings are always
  errors.
- **Problem blocks show code by default.** `--concise` prints one line per problem.
- **`pun check` groups by command**, as Vite+'s `vp check` does. It prints one status line per step with the step's
  problems under it, and the summary last. A passing step is one line. The look follows Pushpak's brand mockup.
- **GitHub annotations are automatic** when `GITHUB_ACTIONS` is set, and `--format=github` forces them.
- **Clean files print nothing.** `-v` adds a dim line per clean file. This was the assistant's default, and Pushpak
  approved it.
- **Pun drops Pint's human screen.** Exit codes and machine formats stay compatible with Pint and PHPStan.
- **Brand colours** come from docs/design/tokens.json (Sticker Pop). Pun uses truecolor when `COLORTERM` is
  `truecolor` or `24bit`, else the nearest 256-colour value, else the standard 16. The light or dark variant follows
  the terminal background, and Pun picks dark when the background is unknown.
- **No `--ansi` or `--no-ansi`.** `--color=always|never` also decorates machine reports, as Pint's flags do.

The assistant's calls where the plan is silent:

**Layout.**
- File lines pad the path to 27 characters, or to the longest path plus two, so rules start in one column. Lines show
  full rule IDs in the order the rules ran.
- A problem's `fixable` label starts at character 78 of its header, or two spaces after a longer message. An unsafe fix
  reads `fixable (unsafe)`.
- Code frames show one line of context before the span unless that line is blank, and none after. A tab shows as 4
  spaces. Pun cuts indentation deeper than 4 columns to 4, but never past the span's start. A blank line inside a span
  gets no marker. A span over 3 lines shows its first two lines, `…`, and its last line. An empty span, or a span at
  the end of a line, gets a one-column marker. With no help, a bare `╰─` closes the frame. Columns count bytes
  (`pun_lint::problem::LineIndex`).
- `--concise` prints ` ✖ path:line:col  rule  message  fixable`.
- The summary glyph is ✖ when there is any error or any file needing formatting, ⚠ when there are only warnings, and
  otherwise ✔ `No problems`.
- `pun format` prints file lines sorted by path, with `--fix`'s remaining fixes as ✖ lines. Then it prints a blank
  line, the error blocks and the summary. `-v` adds a dim ✔ line per unchanged or empty file.
- `pun format`'s summary has no glyph. It reads `Formatted N files, M unchanged · T files in Xs`. Under `--test`, it
  reads `N of T files need formatting · run \`pun format\` to fix · Xs`, with `needs` for one file, or
  `All T files formatted · Xs`. Failed files add a red `E errors` before the hint or the time. A `--test` run with
  only errors reads `E errors · T files in Xs`. The time is dim.
- The `-v` diff under each changed file has the shape `   <old> <new> │ <sign><line>`. The numbers are right-aligned
  to the widest one, and blank on the side where a line doesn't exist. Removed lines are red, added lines green and
  context dim. `…` separates hunks. The diff has no `---`/`+++` lines and no `\ No newline`.
- Syntax errors use the problem block, with the rule `syntax-error`. The message is PHP's, without `Parse error: ` and
  the final ` on line N.`. The empty span sits at the first non-blank column of the line PHP names. When PHP names the
  line after the last one, the span sits on the last line.
- A fixer that produced invalid code, or threw, is a run error that names the file, with the hint "a rule failed on
  this file; please report it at https://github.com/shipfastlabs/pun/issues".
- An abort, such as an unreadable file, prints the abort box alone, with no progress before it.

**Colour, links and spinner.**
- Colour detection goes in this order. `--color=always|never` wins. Then a non-empty `NO_COLOR` or `TERM=dumb` turns
  colour off. Then a terminal gets colour and a pipe doesn't. Pun uses 256 colours when `TERM` contains `256`. The
  light variant applies when `COLORFGBG`'s background is 7 or 9 to 15. Pun uses Unicode with a UTF-8 locale, read
  from the first of `LC_ALL`, `LC_CTYPE` and `LANG` that is set, unless `TERM=linux`. It also uses Unicode in Windows
  Terminal.
- The ASCII fallbacks are `x` `!` `ok`, the frame `,-` `|` `^` `` `- ``, `...`, and `-` for `·`.
- On dark terminals, ✖ is `gum`, ✔ is `mint`, rule IDs are `ok`, dim text is `ink-3` and warnings are `zap`. On light
  terminals, ✖ is `bad`, ✔ is the terminal's green, rule IDs are `ok`, and warnings use SGR 33 because no token reads
  well on light. With 16 colours, Pun uses red, yellow, green, cyan and SGR 2. With 256 colours, it uses the nearest
  xterm colour from 16 to 255 by RGB distance.
- Links (OSC 8) appear only on a terminal or with `--color=always`, and never under `--color=never`. They appear only
  in terminals known to support them: iTerm2, WezTerm, VS Code, Ghostty, Hyper, Windows Terminal, Konsole, VTE 0.50
  or later, kitty, Alacritty and foot. `FORCE_HYPERLINK` overrides this. Paths link to `file://<root>/<path>`,
  percent-encoded, and rule IDs link to `pun_config::RULE_DOCS_URL` plus the ID.
- The spinner runs on stderr with braille frames (`|/-\` in ASCII). It prints `⠋ 120/412 files` every 80 ms after one
  second, and Pun clears it when the spinner is dropped. It runs only during the file walk and only for human output,
  so not with `--format`, `-q` or an agent. Pun drops it before the report.

**Flags.**
- `pun format`, `pun lint`, `pun analyse` and `pun check` take `--color`.
- With `-q`, `pun format` and `pun check` keep Pint's stderr lines outside agent mode and without `--format`.
  `pun lint` and `pun analyse` print nothing under `-q`, in agent mode too.
- `pun format --watch` records every file's content after the first run, so events from its own writes don't start a
  second run.

**GitHub annotations.**
- An annotation has the shape `::error file=<path>,line=<n>,col=<c>,title=<rule IDs>::<message>`. A lint `warning`
  uses `::warning …`, and a run error uses `::error ::<message>`. This is PHPStan's `--error-format=github` with three
  differences. Pun writes the real column, with `col=0` for a whole file. It adds `title=` with the rule IDs joined by
  `, `. It escapes per GitHub's workflow-command rules. In the message, those rules cover newlines, `@mentions` in
  backticks, `%` and `\r`. In properties, they cover `%`, `\r`, `\n`, `:` and `,`.
- Pun annotates these places:
  - Under `--test`, and for `pun lint` and `pun check` without `--fix`, each file that needs changes, at the line of
    its first differing byte. The message is `File needs formatting` when only format rules change the file, and
    otherwise `<lint rule IDs> can fix this file`.
  - The fixes that remain after `--fix`, in the same way.
  - Syntax errors, at the problem block's place (`syntax-error`).
  - A fixer's failure, at its file (`fixer-error`).

  Fixed files print nothing.
- Automatic mode applies only when `GITHUB_ACTIONS=true` and only for human output. Annotations follow the human
  output on stdout. A run error prints Pun's run error on stderr plus `::error ::<message>` on stdout.
  `--format=github`, or `--output-format=github`, prints only the annotations, without colour.

**Exit code 2.**
- These are run errors: config load errors, an unported rule, a bad `--format` or `--output-format`, Node or prettier
  missing for Blade, an unwritable `--output-to-file`, an unreadable path or file, a malformed
  `@php-cs-fixer-ignore`, a fixer that threw or produced invalid code, and every error of `migrate`, `list-files`,
  `config` and `explain`. Findings exit 1. A finding is a file needing formatting, a lint error, or a syntax error in
  the input.
- Run errors print on stderr through `Renderer::run_error`. For a multi-line message, as Pint writes them, the first
  line is the error and the rest, indented, is the hint. Prettier and Node errors name `format/laravel/blade` and the
  install command for the project's package manager.
- Runs with `--format=<machine>` or `-q` keep Pint's box on stdout, with its yellow prettier warning, and exit 2.
  Config errors have no Pint box, so they print Pun's run error there too. Agent mode keeps `agent::error`.
- `scripts/cli-parity.sh` expects Pint to exit 1 and Pun to exit 2 for the argument sets in its `ABORTS` allow-list,
  and still compares machine stdout byte for byte.

**`pun check`'s grouped view** (Pushpak's brand mockup).
- Step lines start with the status glyph, then a coloured pill. The pill is `zap` for format, `gum` for lint and
  `lilac` for analyse, with bold `code-bg` ink. With 16 colours, the pills are bright yellow, magenta and blue. Without
  colour, the pill is a plain padded label. Step lines show no time per step.
- Problems under a step take two lines, `path:line:col  rule` and then the message in dim text, instead of code
  frames. `--concise` puts them on one line. Without `--fix`, lint fixes show at the first line they change, with the
  rule's summary.
- The summary has no `N files in Xs`. It is `zap`, and bold only on light terminals.
- Agent mode and every `--format` work as they do for the single commands.
