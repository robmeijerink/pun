# Plan: run PHP (`pun <file>`, `pun serve`, Pun's own PHP)

Status: `pun <file>` and `pun serve` work. Pun's own PHP builds with scripts/build-php.sh and is not published (§5).

## 1. The engine is PHP itself

Pun runs the real PHP engine, so every extension, framework and package works. A Rust rewrite of PHP is not an option
yet: the ones we tried on 2026-12-22 can't run a new Laravel app with its tests. Pun makes PHP faster around the engine:
it caches compiled code, serves with more than one worker, and will ship a tuned build.

## 2. `pun <file>` (crates/pun-cli/src/php.rs)

- `pun index.php`, `pun artisan` and `pun -S` replace Pun's process with PHP. The arguments, input, signals and exit
  code are PHP's own. Pun's commands come before a file of the same name.
- The compiled code is kept with opcache's file cache in `$PUN_CACHE_DIR/opcache/<project>/<state>/`. The state is a
  hash of `vendor/composer/installed.json`, or a phar's modification time and size, because opcache compares only the
  time of a file and a phar's files keep one time in every build.
- The optimiser stays off. With it, pcov reports other lines as covered, and a command starts no faster.
- `--jit` turns on PHP's tracing JIT for one run, without the file cache. It is a flag because it helps long
  calculations and makes a framework's commands slower than plain PHP.
- Child processes get the cache through `PHP_INI_SCAN_DIR`, except those of `artisan serve`, which serves faster on
  PHP's own settings.

## 3. `pun serve` (crates/pun-cli/src/serve.rs)

- FrankenPHP serves: the one on the PATH, else a pinned release with its SHA-256 in the source. It carries one PHP
  version, so a project whose `php` or `ext-*` requirements it can't meet gets PHP's own server with several workers.
  So does an Intel Mac, which has no FrankenPHP build.
- FrankenPHP's nightly workflow rebuilds the files of its latest release in place, so the pinned digests go stale. Pun
  never runs a build it didn't pin: it uses PHP's own server then, until a Pun release updates the digests.
- `--worker` keeps the app in memory: Octane's worker for Laravel, `public/index.php` for symfony/runtime 7.4 and
  later. It is a flag because an app keeps its static state between requests. FrankenPHP watches the project's
  folders, but not `storage` and `var`, where the app writes PHP files itself. Laravel's worker lies in Pun's cache, so
  the project needs no new file; `match *` is what lets FrankenPHP run it from there.
- FrankenPHP is not used for commands. Its `php-cli` starts slower than PHP, and `artisan test` fails because
  `PHP_BINARY` is FrankenPHP itself.

## 4. Pun's own PHP (scripts/build-php.sh)

StaticPHP compiles one `php` file per PHP version and system, with the extensions Laravel and Symfony projects use. The
ready-made StaticPHP downloads are no use: some are packed with UPX and start slowly, and the others lack `pdo_pgsql`.

PHP is compiled twice. scripts/train-php.sh runs a new Laravel app's commands, tests and pages on the first one, and the
compiler arranges the second one for the code they used. Pages, tests and cached commands then take less processor time,
and nothing we timed got slower.

## 5. Build

1. Publish the builds. .github/workflows/php.yml builds them on request, and publishes a finished build in a second run.
   Publishing needs Pushpak's go. The archive has the license of every library; `licenses/php/` holds the texts that
   StaticPHP lacks. GMP and libiconv are LGPL, so its README says how to build the file again with a changed copy.
2. Pin them: `scripts/pin-php.sh <tag>` writes `crates/pun-cli/data/php-builds.txt`. Until then Pun offers no PHP of its
   own. Done when a clean container with only Pun runs a new Laravel app and its tests.
3. `pun run <script>` for composer.json's scripts, and `pun test`.
