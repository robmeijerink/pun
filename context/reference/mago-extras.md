# Mago extras: the `Pun/*` rules

The `Pun/*` rules are opt-in lint rules beyond Pint, adopted from
[Mago's linter](https://mago.carthage.software/1.61.0/en/tools/linter/rules/). None of them is a format rule, so
`pun format` stays byte-identical to Pint. All of them are ported.

- Each rule except `Pun/no_implicit_model_query` is one fixer in `crates/pun-fixers/src/fixers/pun_*.rs` at
  priority 0.
- A pint.json names them `Pun/<name>`. `pun migrate` turns `"Pun/prefer_fake_helper": true` into
  `"laravel/prefer-fake-helper" = "error"`. In pun.toml, you turn one on by its lint ID under `[lint.rules]`.
- Mago's test cases are the unit tests (`cargo test -p punphp-fixers --lib pun_`). Where Pun deliberately differs, the
  test asserts Pun's output and says why.
- A rule is risky when its fixer's `is_risky()` returns true, and `tests/pun_rules.rs` checks the list. The fix and the
  set come from `crates/pun-config/rules/mapping.toml`. "no set" means the rule is on only when a config names it.

| `Pun/*` name | lint ID | What it does | Status |
|---|---|---|---|
| `Pun/prefer_dedicated_status_assertion` | `laravel/prefer-dedicated-status-assertion` | It rewrites `->assertStatus(404)` to `->assertNotFound()`, for 25 status codes. It skips calls with comments inside. | safe, code-quality |
| `Pun/prefer_fake_helper` | `laravel/prefer-fake-helper` | It rewrites `$this->faker` to `fake()` in classes named `*Factory`. It skips write contexts, where `fake()` would not compile. | unsafe, code-quality |
| `Pun/prefer_array_validation_rules` | `laravel/prefer-array-validation-rules` | It rewrites `'required\|string'` to `['required', 'string']` in `rules()` and in the rules array of `Validator::make()`, `Factory::make()` and `Request::validate()`, which are rector-laravel's call sites. It applies only to string-literal keys whose value is the whole literal. | safe, code-quality |
| `Pun/no_implicit_model_query` | `laravel/no-implicit-model-query` | It rewrites `User::where(...)` to `User::query()->where(...)`. It is a native lint rule (`crates/pun-lint/src/rules/laravel/no_implicit_model_query.rs`), not a fixer, because the class must be an Eloquent model that does not declare the method, as rector-laravel checks. | unsafe, code-quality |
| `Pun/final_controller` | `laravel/require-final-controller` | It makes non-abstract classes named `*Controller` `final`. It skips a class named exactly `Controller` and controllers that a class in the same file extends. It is risky because subclasses and mocks in other files break. | risky, unsafe, no set |
| `Pun/use_dedicated_expectation` | `pest/prefer-dedicated-expectation` | It rewrites `expect(is_array($x))->toBeTrue()` to `expect($x)->toBeArray()`. It does the same for `str_starts_with`, `str_ends_with`, `property_exists` and the other `is_*` checks that have an exact matcher, and it keeps `->not`. It is risky because some matchers also require a string or an object. | risky, unsafe, coding-style |
| `Pun/use_simpler_expectation` | `pest/prefer-simpler-expectation` | It rewrites `expect($a > $b)->toBeTrue()` to `expect($a)->toBeGreaterThan($b)`, and does the same for `>=`, `<`, `<=`, `===`, `!==` and `instanceof`, when the comparison is the whole argument. It does not rewrite negations. | safe, coding-style |
| `Pun/no_only` | `pest/no-only` | It removes `->only()` and the whitespace before it from `test`, `it`, `describe`, `todo` and hook chains. | unsafe, coding-style |
| `Pun/prefer_array_spread` | `arrays/prefer-array-spread` | It rewrites `array_merge($a, [1], $b)` to `[...$a, 1, ...$b]`. It is risky because it needs PHP 8.1 or later, and a spread accepts `Traversable`s where `array_merge()` throws. | risky, unsafe, modernize |
| `Pun/prefer_first_class_callable` | `php-8.1/prefer-first-class-callable` | It rewrites `fn ($x) => $this->m($x)` to `$this->m(...)`, for methods only. It is risky because the callable then receives every argument the caller passes. | risky, unsafe, no set |
| `Pun/prefer_explode_over_preg_split` | `performance/prefer-explode-over-preg-split` | It rewrites `preg_split('/, /', $s)` to `explode(', ', $s)`. It drops a `-1`, `0` or `null` limit, because `explode()` reads `-1` as "all but the last piece". It skips empty patterns and non-literal limits. | safe, code-quality |
| `Pun/no_redundant_isset` | `complexity/no-redundant-isset` | It rewrites `isset($a, $a['b'])` to `isset($a['b'])`. | safe, code-quality |
| `Pun/no_redundant_literal_return` | `complexity/no-redundant-literal-return` | It rewrites `if ($x === null) { return null; } return $x;` to `return $x;`. Floats do not count as literals here, because `-0.0 === 0.0`. | safe, code-quality |
| `Pun/no_self_assignment` | `dead-code/no-self-assignment` | It deletes `$a = $a;` for variables only, because a property self-assignment can have effects through `__set`, hooks or mutators. | safe, dead-code |
| `Pun/sensitive_parameter` | `security/add-sensitive-parameter` | It adds `#[\SensitiveParameter]` to non-boolean parameters with names like `*password`, `*token`, `*secret`, `*apikey` or `*api_key`. | safe, code-quality |
| `Pun/no_redundant_nullsafe` | `complexity/no-redundant-nullsafe` | It rewrites `?->` to `->` in `$user?->name ?? 'Guest'` and `isset($user?->profile)`, only when the fetch is the whole left side of `??`. | safe, code-quality |

Mago's lint-only Laravel rules are native `pun-lint` rules in `crates/pun-lint/src/rules/laravel/`:
`laravel/no-request-all`, `laravel/prefer-casts-method`, `laravel/prefer-anonymous-migration`,
`laravel/prefer-view-array` and `laravel/no-controller-middleware`. Mago's other lint rules map to Pun lint rules in
mapping.toml (`[upstream.mago-linter]`).
