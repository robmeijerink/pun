# pun-tokens

The package `punphp-tokens`, imported as `pun_tokens`, holds a lexer that matches `token_get_all` and the token layer
the fixers run on. It follows the behaviour of PHP-CS-Fixer v3.95.25, the version bundled in the oracle Pint.

## Public API

Method names follow PHP-CS-Fixer's token API in snake_case. Indices are `usize`, and an optional index is
`Option<usize>`. Ranges are inclusive.

- **Kinds.** Kinds look like `Kind::T_STRING` and `Kind::CT_ARRAY_BRACKET_OPEN`. `kind.name()` gives `"T_STRING"` or
  `"CT::T_ARRAY_BRACKET_OPEN"`, and `Kind::from_name` goes the other way. `Kind::T_PAAMAYIM_NEKUDOTAYIM` is an alias.
- **Token.** A token is `Token { id: Option<Kind>, content: Content }`, built with `Token::new(kind, content)` or
  `Token::char("(")`. It has these queries: `equals(proto, case_sensitive)`, `equals_any(&[..], cs)`,
  `equals_token(&Token, cs)`, `is_kind`, `is_given_kind`, `is_array`, `is_comment`, `is_whitespace(Option<&[u8]>)`,
  `is_cast`, `is_classy`, `is_object_operator`, `is_keyword`, `is_magic_constant`, `get_id`, `get_content`,
  `get_name`.
- **Proto.** A `Proto` is a token prototype, built as `"(".into()`, `T_STRING.into()` or `(T_STRING, "foo").into()`.
- **Tokens: build and print.** `Tokens::from_code(&[u8])` and `from_array(Vec<Token>)` build a list, and `set_code`
  replaces it. `generate_code() -> Vec<u8>` and `generate_partial_code(start, end)` print it.
- **Tokens: edit.** `tokens[i]` reads a token. `tokens.set(i, token)` writes one and keeps the found-kinds and block
  caches current. The other edit methods are `len`/`count`, `iter`, `is_empty_at`, `clear_at`, `clear_range`,
  `override_range(start, end, Vec<Token>)`, `insert_at(i, Vec<Token>)`, `insert_slices(BTreeMap<usize, Vec<Token>>)`,
  `clear_empty_tokens`, `clear_token_and_merge_surrounding_whitespace`, `ensure_whitespace_at_index(i, offset, ws) ->
  bool`, `remove_leading_whitespace(i, ws)` and `remove_trailing_whitespace(i, ws)`.
- **Tokens: navigate.** The navigation methods are `get_next_meaningful_token`, `get_prev_meaningful_token`,
  `get_meaningful_token_sibling(i, dir)`, `get_next/prev_non_whitespace(i, ws)`, `get_non_whitespace_sibling`,
  `get_next/prev_token_of_kind(i, &[Proto], cs)`, `get_token_of_kind_sibling`,
  `get_token_not_of_kind_sibling(i, dir, &[Proto])`, `get_token_not_of_kinds_sibling(i, dir, &[Kind])` and
  `get_non_empty_sibling`.
- **Tokens: blocks.** The block methods are `find_block_end(Tokens::BLOCK_TYPE_PARENTHESIS, i)`, `find_block_start`,
  `Tokens::detect_block_type(&token) -> Option<(BlockType, is_start)>` and `Tokens::block_edges(t)`. They take `&self`,
  because the cache is interior-mutable.
- **Tokens: search.** The search methods are `find_given_kind(k, start, end) -> Vec<usize>`,
  `find_given_kinds(&[k], ..) -> BTreeMap<Kind, Vec<usize>>`,
  `find_sequence(&[Proto], start, end, |key| cs) -> Option<Vec<usize>>`, which returns indices and not tokens,
  `is_token_kind_found(Kind | "content")`, `is_any_token_kinds_found`, `is_all_token_kinds_found`, `count_token_kind`,
  `is_changed`, `clear_changed`, `is_monolithic_php`, `is_partial_code_multiline` and `has_alternative_syntax`.
- **TokensAnalyzer.** `TokensAnalyzer::new(&tokens)` gives these methods: `get_classy_elements() -> BTreeMap<index,
  ClassyElement>`, `get_classy_modifiers`, `get_import_use_indexes(per_ns)`, `is_array`, `is_array_multi_line`,
  `is_block_multiline`, `get_method_attributes`, `is_anonymous_class`, `is_lambda`,
  `get_last_token_index_of_arrow_function`, `is_unary_successor_operator`, `is_unary_predecessor_operator`,
  `is_binary_operator`, `is_while_part_of_do_while`, `is_enum_case` and `is_super_global`.
- **NamespacesAnalyzer.** It has `get_declarations`, `get_namespace_at` and `is_global_namespace`. The other token
  analyzers, for arguments, attributes, functions, imports and constant invocation, are in
  `pun-fixers/src/analyzers/`.
- **Transformers.** `transformers::tokenize_name` splits a name into its tokens.
- **php_compat.** This module has PHP's byte-oriented string functions with ASCII-only case mapping (`strlen`,
  `strtolower`, `strcasecmp`, `strnatcmp`, `strnatcasecmp`, `strpos`, `substr`, `explode`, `trim`, `rtrim_chars`,
  ...). It also has PHP's regex handling (`preg_parse`, `preg_compile`, `preg_quote`), `fnmatch`, `glob` and value
  formatting (`var_export_string`, `float_to_string`, `intval`).
- **Lexer.** `tokenize(&[u8]) -> Vec<RawToken { kind, text, line }>` is `token_get_all`.
  `apply_parse_mode(&mut [RawToken])` applies its `TOKEN_PARSE` retagging. `ParseLexer` feeds `ParseToken`s to
  pun-format's PHP grammar and stops with PHP's lexer error (`LexError`).
- **PhpVersion.** `PhpVersion` holds a PHP version as `PHP_VERSION_ID` (`80400`). Config, phpstan, lint and analyse
  share it.

Where upstream throws on code it cannot handle, such as a null index after a failed lookup or an unbalanced block in a
transformer, Pun panics at the same point. Callers that want to skip such a file wrap `from_code` in `catch_unwind`.

## Representation choices

- **Bytes, not `String`.** `Content` is bytes, stored inline up to 22 bytes and as a boxed slice above that. PHP
  source may be invalid UTF-8 or hold binary data after `__halt_compiler`.
- **Kinds by name, not number.** `Kind` is a `u16` enum, because PHP's token numbers change between versions.
  `id: None` marks a single-character token whose identity is its content, such as `'('`, `'b"'` or the empty cleared
  token.
- **Caches kept.** The found-kinds registry and the block-edge cache follow upstream's invalidation rules, because a
  stale cache is observable. Pun leaves out the static code-hash cache.
- **TOKEN_PARSE.** `parse_mode.rs` retags semi-reserved keywords used as identifiers (`Foo::class`, `function list()`,
  `case Default`, the named argument `default:`) to `T_STRING`. It uses a heuristic over neighbouring tokens that
  covers every such grammar position. It does not detect parse errors.
- **Transformer order.** Transformers run in descending priority. Ties run in the order the oracle machine reports.
- **Own lexer, not mago-syntax.** `lexer.rs` follows PHP's scanner as `token_get_all` drives it. Mago's lexer has a
  different structure for newlines after tags, comments before `?>`, property-name context, ampersand tokens,
  `T_BAD_CHARACTER`, the `__halt_compiler` tail, integer overflow, casts, unterminated constructs, keyword context and
  line numbers. Pun still uses Mago for parsing and analysis elsewhere.

The lexer assumes `short_open_tag=Off` and the PHP 8.5 token set.

## Parity

`cargo run --release -p punphp-tokens --example parity -- --mode raw|parse|fixer|classy <path>...` runs
`tools/dump.php` under system PHP 8.5.12 and diffs every `.php` file. It skips `vendor/` and `node_modules/`. The modes
compare these:

- `raw` compares (kind, text, line) with `token_get_all`.
- `parse` compares with `token_get_all(.., TOKEN_PARSE)`.
- `fixer` compares (kind including `CT::`, content) with PHP-CS-Fixer's tokens from `.oracle/php-cs-fixer`.
- `classy` compares the classy elements.

`cargo test -p punphp-tokens` runs every mode on `tests/fixtures/`. The fixtures cover heredoc and nowdoc, inline HTML,
`?>` at EOF, `<?=`, `__halt_compiler` with a binary tail, CRLF, BOM, invalid UTF-8, attributes, property hooks,
asymmetric visibility, casts, number overflow, unterminated constructs, TOKEN_PARSE demotions and every CT kind.

Every mode matches on every file of pinkary, laravel/framework @86864f3, pestphp/pest, larastan, laravel/pint,
laravel/laravel and tests/fixtures, except the files PHP itself rejects under TOKEN_PARSE.

## Known gaps

- Pun does not support `short_open_tag=On`.
- `strcasecmp` returns PHP's exact byte difference, and only the sign when one string is a prefix of the other.
- We assume that the transformer tie order inside Pint's PHAR equals the source checkout's.
