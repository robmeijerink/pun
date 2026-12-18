# Extensions

Laravel, Pest and PHPUnit support are extensions. Each one is a Rust type compiled into `pun` that implements one
`Extension` trait, with a hook per command. That trait is the same API any extension would use. Extensions are Rust
only for now (Pushpak).

## Design

### The Extension trait

`crates/pun-extension` defines the trait, and `crates/pun-cli/src/extensions.rs` lists the built-ins:

```rust
pub trait Extension: Send + Sync {
    fn meta(&self) -> &'static ExtensionMeta;
    fn format(&self, _: &mut FixerRegistry) {}
    fn lint(&self, _: &mut RuleRegistry) {}
}

pub(crate) static ALL: [&dyn Extension; 3] = [&Laravel, &Pest, &Phpunit];
```

`ExtensionMeta` (`crates/pun-config/src/extensions.rs`) holds only data:
- `id`, `name` and `description`.
- `groups`, the rule groups the extension owns, such as `laravel`, plus their version groups, such as `laravel-12`.
- `packages`, the locked packages that show a project uses the extension, such as `laravel/framework`. The first
  package gates the version groups.

These parts are not built yet:
- An `analyse` hook. Larastan uses `pun_analyse::AnalyseExtension` directly until step 5.
- A `packages` hook for ports of Composer plugins. Today the `NATIVE` list in `crates/pun-packages/src/plugins.rs`
  holds them.
- The `aliases` field, and the `rules` field for a mapping.toml fragment (step 6).

### Registration per command

- **Format.** `FixerRegistry::add` registers fixers. Fixers sort by priority, then by name, so registration order
  changes no output.
- **Lint.** `RuleRegistry::add` takes native lint rules and keeps insertion order, because the order of fix rounds
  changes the bytes. Token fixers behind lint rules, `Pun/*` included, stay in pun-fixers' core list. The Laravel
  extension's `format` hook adds only the Blade fixer.
- **Analyse.** Analyse has two layers:
  - Mago's `PluginRegistry`, passed through, holds providers and expression hooks.
  - `pun_analyse::AnalyseExtension` has the shape of PHPStan's extension points, because parity is with Larastan. It
    has `stub_files`, `bundled_stub`, `class_aliases`, `prepare_codebase`, `load`, `register` (the `PluginRegistry`,
    per file), `settings`, `typed_expressions` and `type_node`. Still to add are `from_parameters` for activation, the
    rule callbacks `visit_*`, `enter_function`, `leave_function` and `finish` for collecting, and `identifiers`.
  - A crate-private `ClassReflectionExtension` (`rules/class_reflection.rs`) answers method and property lookups. It
    has `method`, which returns `MethodAnswer::{Forward(Type, Reflected), Exists(Option<String>)}`, `has_property`,
    `calls_inaccessible_method` for a model's `increment` and `decrement`, and `static_forward` for a static model
    call to a builder method. It takes the crate-private `Checker`, so it stays private until step 7 adds a public
    reflection facade.

  The checker will hold `&[&dyn AnalyseExtension]` in place of `Option<&Larastan>`.
- **Packages.** These are ports of Composer plugins, such as `pestphp/pest-plugin`, keyed by package name. They have
  no hook yet.

### pun.toml

```toml
[extensions]
laravel = "on"
pest = "on"
```

- An extension runs only when `[extensions]` says `"on"`, so pun.toml alone shows what runs (Pushpak). A locked
  package never turns an extension on. `pun migrate` and `pun init` write `"on"` for each extension whose package
  composer.lock locks. `"auto"` is a config error.
- When an extension is on, the rules of its groups run if `[lint] preset` or `[lint] sets` holds them. Its rules in no
  set, such as upgrade groups and opinionated codemods, stay opt-in by name or group. Analyse rules follow the analyse
  preset.
- Format rules don't depend on extensions. `format/laravel/blade` is a `[format.rules]` entry, and migrate writes it
  only when pint.json turns it on.
- The group switches in `[lint.groups]` and `[analyse.rules]` keep working. `pun config` prints the resolved table.

### Rule IDs

IDs stay `<command>/<group>/<name>`, and each extension owns its groups. Tests in `crates/pun-cli/src/extensions.rs`
fail when a core rule sits in an extension's group, or when an extension's rule or fixer sits in a group the extension
does not own. Nothing checks this at run time, and nothing checks that two extensions own different groups.

### Distribution

- **Now.** Extensions are compiled in. First-party extensions become `crates/pun-ext-*`, and third-party ones arrive by
  pull request.
- **Later.** A custom binary passes its extensions to `pun_cli::main(&[&dyn Extension])`. Every crate is
  `publish = false`, so this needs git dependencies pinned to a tag and a copy of the `[patch]` section for the
  patched Mago crates.
- **Rejected.** Dynamic libraries, because Rust has no stable ABI and Pun ships static musl binaries.
- **Future.** Extensions may run in worker processes or as WASM.

## Migration

No step changes output. Every step keeps the parity tests, `pun-harness`, `scripts/cli-parity.sh` and
`cargo nextest run -p punphp-analyse` green. Lint rules stay in pun-lint, because moving them would make about 400
helpers public. The `php_unit_*` fixers stay in core, as in PHP-CS-Fixer.

5. **`AnalyseExtension`, one seam at a time**, with Larastan implementing it in place.
   4. Node callbacks and `finish` come next. This step also moves the static-forward gate in `calls.rs` off
      `c.larastan`.
   5. Identifiers.
   6. `Project.larastan` becomes `extensions`. `Project::extensions()` still yields `project.larastan`, and `load`
      takes `&mut self`, so this step needs owned extensions.

   *Done when* `pun analyse` JSON on pinkary, larastan, pest and laravel-framework is byte-identical to the base
   commit.
6. **mapping.toml.** Ecosystem rows move into per-extension fragments. This step lands with step 7, because the Rust
   section loader and eight scripts read the one file, and `gen-phpstan-parameters.py` rewrites it in place.
7. **Physical crates** `crates/pun-ext-{laravel,pest,phpunit}`. This step makes public the helpers they use.

## Decisions

- Pun has three built-in extensions: Laravel, Pest and PHPUnit. Pun does not support Doctrine or Symfony.
- **Method lookup order** (Pushpak). `MethodPhase::BeforeMixins` runs after the class's own methods, and when a
  forward finds nothing, the lookup continues. `MethodPhase::Last` runs after `@mixin` and
  `@phpstan-require-extends`. PHPStan asks once, before `@mixin`. Moving to PHPStan's order needs its own corpus proof.

## Risks

- Lint registration order changes the fixed bytes. A test in `crates/pun-cli/src/extensions.rs` compares the
  registry's ID list with `pun_lint::rules::all()`. Deleting `all()` loses that check.
- Larastan branches still sit in core rules (`calls.rs`, `declared.rs`, `property_access.rs`, `types/access.rs`,
  `types/convert.rs`, `driver.rs`).
