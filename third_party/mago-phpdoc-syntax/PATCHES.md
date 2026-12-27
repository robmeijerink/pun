# Mago PHPDoc syntax 1.68.0: maintained patch

## Source

The library source and normalized manifest come from the published `mago-phpdoc-syntax` 1.68.0
package (checksum `ae1b4c6389f9f4455597c31a8bb74f3870014013c240e9c9ff5cfca4358ef193`). Its
`.cargo_vcs_info.json` identifies upstream revision
[`5b3c41f0`](https://github.com/carthage-software/mago/tree/5b3c41f0df77fbcdfed0e852e73cf005ddb2d79c/crates/phpdoc-syntax).
Both license files come from that revision. Registry bookkeeping, the package lockfile, and
external tests are omitted, along with their manifest targets. The `indoc` development dependency
remains because the upstream lexer unit tests use it. Sibling Mago dependencies stay pinned to
`=1.68.0`. The root manifest patches this crate and excludes it from Pun's workspace members.

## Superseded by upstream 1.62.0

- "Quoted shape-key source tokens": upstream's `ShapeKey::String::raw` holds the quoted token, or the value itself
  for a bare key. mago-codex's `ttype/builder.rs` tells them apart by the leading quote.

## Mago 1.61.0 changes rejected for PHPStan parity

- `parser/internal/type/keyword.rs`: upstream 1.61 reads `decimal-int-string` as the `numeric-string` keyword and
  `non-decimal-int-string` as the `string` keyword. PHPStan keeps both as their own accessories
  (`AccessoryDecimalIntegerStringType` and its inverse), so `@param decimal-int-string $s` dumps as
  `decimal-int-string`, not `numeric-string`. The two lookups are removed, as in 1.57.0. The names stay type
  references, and codex's `builder.rs` builds `TString::decimal_integer()` from them (see codex PATCHES.md
  "Decimal-integer string accessories"). `tests/decimal_string_producers.rs` and `tests/refined_isset_keys.rs` check
  this, as does the `levels` case `NonexistentOffsetInArrayDimFetchRuleTest::testUnsealedArrayShapes`.

## Superseded by upstream 1.66.x

- "A by-reference callable parameter without a name": upstream's `parser/internal/type/composite.rs` now ends the
  type at an `&` followed by `)`, `,` or `=`, so `\Closure(string, ?array<string, mixed>&=): bool` takes its second
  argument by reference without Pun's patch. The file is upstream's.
  `crates/pun-analyse/tests/closure_by_ref_parameters.rs` still covers it against PHPStan 2.3.5 (shipfastlabs/pun#265).

## Type alias templates

`parser/internal/tag/type_alias.rs` and `cst/tag/type_alias.rs`: a type alias declares templates between its name and its
type, `@phpstan-type Name<T of Bound, U = T> ...`, as phpdoc-parser 2.4's `parseTypeAliasTagValue()` reads them. They
use the `@method` tag's template list (`parse_method_templates()`), so `TypeAliasTagValue` is unchanged for an alias
without templates. `crates/pun-analyse/tests/generic_type_aliases.rs` covers it against PHPStan 2.4.1
(shipfastlabs/pun#308).

## Templates declared by array keys

`cst/type/generics.rs`, `cst/type/mod.rs` and `parser/internal/type/generics.rs`: an argument of a generic type may
declare a template, `array<K of string, Box<K>>`, as phpdoc-parser 2.4's `tryParseTemplateDeclaration()` reads it. It is
`Type::TemplateDeclaration`, a type of its own as upstream's `TemplateDeclarationTypeNode` is.
`crates/pun-analyse/tests/array_key_templates.rs` covers it against PHPStan 2.4.1 (shipfastlabs/pun#298).

## A union beside an unparenthesized intersection

`parser/internal/type/composite.rs`, `parse_type_with_precedence_inner()`: a union with an unparenthesized intersection
on either side (`A&B|C`, `A|B&C`) is a parse error, as phpdoc-parser's `TypeParser::parse()` reads a union, or an
intersection, of atomic types. PHPStan drops such a tag, and codex now does too. `(A&B)|C` and `A|(B&C)` stay valid.
Mockery's `mock()` declares `@param array<class-string<TMock>|TMock|Closure(…):LegacyMockInterface&MockInterface&TMock|array<TMock>> $args`,
which no longer infers `TMock`. `crates/pun-analyse/tests/fixtures/coverage/mixed-union-intersection-tags` covers it
against PHPStan 2.3.5 (shipfastlabs/pun#427).
