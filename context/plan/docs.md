# Plan: rule docs and migration mapping pages

Status: what is left is content (§6).

A script generates every page from [`crates/pun-config/rules/mapping.toml`](../../crates/pun-config/rules/mapping.toml).
That file lists each Pun rule, and each upstream entry with its Pun rule or the reason it is dropped or unsupported.
Prose and examples are fields in mapping.toml too (§7.3).

## 1. Pages and URLs

| Page | URL |
| --- | --- |
| Rules directory | `/docs/rules` |
| Group page | `/docs/rules/<command>/<group>` |
| Rule page | `/docs/rules/<command>/<group>/<name>`. The rule ID is the path. |
| Preset or set page | `/docs/rules/presets/<preset>`, `/docs/rules/sets/<set>` |
| Migration mapping | `/docs/migrate/from/<tool>`, for pint, php-cs-fixer, rector, phpstan, larastan and mago |

Preset URLs include the command (`format-laravel`, `analyse-basic`). The generated folders use Blume's collapsible
groups.

## 2. Rules directory (`/docs/rules`)

- The page shows the totals, then a grid of the groups, each with a count and a one-line purpose. Ecosystem groups
  (laravel, pest, phpunit) and upgrade groups (php-8.4, laravel-12) get their own rows.
- One searchable table has the columns `ID | summary | enabled by | fix`. Search matches the Pun ID and every upstream
  name, so `no_alias_functions` or `method.notFound` finds the Pun rule.
- Filter chips, kept in the URL, filter by command, group, preset or set, fix (safe, unsafe, mixed or none),
  ecosystem, upstream tool, and "not in any preset".

## 3. Rule page

A rule page has these parts, in this order:

1. Title. The full ID, with a copy button.
2. Badges, written as sentences: "Enabled by the `coding-style` set.", "Fix: unsafe (can change behaviour).", "Runs
   when Laravel is installed." and "Planned: not in Pun yet." They come from `ported`, `gated_by` and `intent`.
3. Replaces. Every upstream name, linked to its upstream docs.
4. Turn it on. The `pun.toml` snippet and the ignore comment (`// @pun-ignore ...`).
5. What it does and why. The summary, then a short paragraph.
6. Examples. An Avoid and Prefer pair, or a diff for fixing rules. Analyse rules show the code and Pun's exact
   message.
7. Options, for format rules. The Pun name, type, allowed values, default and upstream option name.
8. Linked rules. `fixed_by` in both directions, and `[meta] conflicts`.
9. Footer. The other rules in the group, the source file, and "Edit this page".

## 4. Group, preset and set pages

- A group page shows the description and the counts per command, then the rules as compact cards. Each command has its
  own group page.
- A preset or set page shows its purpose, every rule it turns on with its config, then the rules it leaves off.
  Analyse preset pages also say which PHPStan levels the preset covers and what each level adds.

## 5. Migration mapping (`/docs/migrate/from/<tool>`)

Each upstream tool has one page, linked from `pun migrate`'s page. The page has these parts:

1. Config translation. It says where the existing keys go. Examples: `pint.json` `preset` goes to `[format] preset`.
   PHPStan `level: 5` becomes `recommended` plus on and off lines. `ignoreErrors` goes to `[[analyse.ignore]]`. Rector
   sets become lint sets. The page also covers Larastan's neon booleans.
2. Rule table, with the columns `upstream name (linked) | Pun rule (linked) | notes`. The notes say `same`,
   `merged with X`, which options carry over or drop, or the reason a rule is dropped or unsupported. The table is
   searchable and has an "unsupported only" filter.
3. Unsupported rules, grouped by reason. Each group ends with "send a PR".
4. Pun-only rules (`pun_only`).

The PHPStan page maps at identifier level and expands pattern identifiers (`%s.alwaysFalse`).

## 6. Content gaps (what mapping.toml doesn't hold yet)

- 355 of the 378 analyse rules have no `summary`. Every format and lint rule has one.
- No rule has examples. Four rules have a "why" paragraph (`format/casts/no-short-bool`,
  `format/operators/new-expression-parentheses`, `lint/laravel/prefer-request-facade`,
  `lint/laravel/prefer-request-server`). Format examples will come from the fixtures in `crates/pun-fixers/tests`, lint
  examples from oracle runs rewritten in Pun's words, and analyse examples from oracle runs.
- Options carry types but no prose for each option.

PLAN.md §3 tracks each gap as its own row. The generator does not invent placeholder prose.

## 7. Decisions

1. Every rule gets a page. The page marks an unported rule as Planned.
2. The pages are generated MDX. A script writes one `.mdx` per rule into `docs/content/docs/rules/`, and a check fails
   when the pages are out of sync.
3. Examples and prose live in mapping.toml, as fields on each rule (why, examples).
4. Each tool has one mapping page under `/docs/migrate/from/`, and a short overview page links them.
5. One table lists every rule, with search across upstream names and filter chips kept in the URL.

## 8. Checks

These checks keep the pages correct:

- `python3 scripts/gen-rule-docs.py --check`, which CI runs beside the mapping check, and
  `python3 scripts/test-rule-docs.py`.
- `bun run build` in docs/ runs `node check-links.mjs`. Every internal link in dist/ and every island rule link must
  resolve the way the host resolves it.
- CLI links come from `pun_config::rule_docs_url`. It gives `https://punphp.com/docs/rules/` plus the rule ID, with
  dots written as dashes. `lint/php-8.4/x` is at `lint/php-8-4/x`, because the static host returns 404 for a dotted
  last segment. `pun explain`'s `docs` row and the terminal hyperlink on each rule ID use it. `deployment.site` in
  `docs/blume.config.ts` has the same origin.
