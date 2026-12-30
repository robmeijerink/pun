#!/usr/bin/env bash
# Runs what PHP does for a Laravel project: commands, requests, tests and Composer. scripts/build-php.sh runs it on a
# PHP that records which code is busy, and compiles PHP again with that record.
#
#   scripts/train-php.sh <php> <folder>    installs a new Laravel app in the folder first, unless it has one
set -euo pipefail

php=$(realpath "${1:?usage: scripts/train-php.sh <php> <folder>}")
mkdir -p "${2:?usage: scripts/train-php.sh <php> <folder>}"
cd "$2"
# The Composer that Pun's plugin host pins (crates/pun-packages/src/plugin_host.rs).
sha=dd158c0afd41d15fac89e1b4e47b5d42911fe316c3687cd5edac98319b25d028
[[ -f composer.phar ]] || curl -fsSL --retry 3 -o composer.phar https://getcomposer.org/download/2.11.2/composer.phar
echo "$sha  composer.phar" | if command -v sha256sum >/dev/null; then sha256sum -c -; else shasum -a 256 -c -; fi

# `php` is the trained one for Composer's scripts and the test runner too. A php.ini of this machine stays out.
mkdir -p bin
ln -sf "$php" bin/php
export PATH=$PWD/bin:$PATH PHP_INI_SCAN_DIR= PHPRC=$PWD COMPOSER_HOME=$PWD/composer COMPOSER_NO_INTERACTION=1
printf 'opcache.enable=1\nopcache.enable_cli=0\n' > php.ini
[[ -f app/artisan ]] || php composer.phar create-project --quiet laravel/laravel app
cd app

cached=(-d opcache.enable_cli=1 -d opcache.file_cache="$PWD/storage/framework/cache" -d opcache.file_cache_only=1)
for _ in 1 2 3; do
    php artisan list > /dev/null
    php "${cached[@]}" artisan route:list > /dev/null
    php "${cached[@]}" artisan migrate:fresh --seed --force --quiet
    php vendor/bin/phpunit > /dev/null
done
php ../composer.phar update --dry-run --quiet
php ../composer.phar dump-autoload --optimize --quiet

port=$((20000 + RANDOM % 20000))
cd public
# An error page is no 200 without display_errors, so curl stops the script at it.
php -d display_errors=0 -S "127.0.0.1:$port" \
    ../vendor/laravel/framework/src/Illuminate/Foundation/resources/server.php > /dev/null 2>&1 &
server=$!
trap 'kill -INT $server 2>/dev/null || true' EXIT
curl -fs --retry 20 --retry-connrefused --retry-delay 1 -o /dev/null "http://127.0.0.1:$port/"
for _ in $(seq 300); do
    curl -fsS -o /dev/null "http://127.0.0.1:$port/"
done
# It writes its record as it ends.
kill -INT $server
wait $server || true
trap - EXIT
