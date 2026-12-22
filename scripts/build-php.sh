#!/usr/bin/env bash
# Builds Pun's own PHP: one `php` file with the extensions Laravel and Symfony projects use, for this machine's
# system. StaticPHP compiles it from PHP's source. On Linux it needs glibc 2.17 or later and loads shared
# extensions such as Xdebug. UPX stays off, because unpacking makes every start slower.
#
#   scripts/build-php.sh 8.5 [folder]    writes php-<version>-<target>.tar.gz and its .sha256 to the folder (default .)
#
# The work folder (PUN_PHP_WORK, default ./target/php) keeps the sources and libraries for the next build.
# .github/workflows/php.yml runs this on each system.
set -euo pipefail

minor=${1:?usage: scripts/build-php.sh <8.3|8.4|8.5|8.6> [folder]}
out=$(mkdir -p "${2:-.}" && cd "${2:-.}" && pwd)
work=${PUN_PHP_WORK:-target/php}

# The build tool, pinned. Its digests are in `gh api repos/crazywhalecc/static-php-cli/releases/tags/<version>`.
spc_version=3.0.1
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64)
        spc=linux-x86_64 target=x86_64-unknown-linux-gnu
        sha=5997fa626bd625b48e677fce87e5be64183b53f3ac8cb3445c8fa187a47dbdc0 ;;
    Linux-aarch64)
        spc=linux-aarch64 target=aarch64-unknown-linux-gnu
        sha=9f1b71dcc4c9e163e61af52b55a2872403cc7d011426a7e3269ec8212c4fad25 ;;
    Darwin-x86_64)
        spc=macos-x86_64 target=x86_64-apple-darwin
        sha=172cc20a4d24cb6a838d353394d8d514f278bf4a337e67692f10abb2f4bc04f2 ;;
    Darwin-arm64)
        spc=macos-aarch64 target=aarch64-apple-darwin
        sha=a69cdcfa0386dcc95e1899a9dcc35af5cb50ee520fc522f36886214efbdf4a47 ;;
    *) echo "no build for $(uname -sm)" >&2; exit 1 ;;
esac

extensions=apcu,bcmath,calendar,ctype,curl,dom,exif,fileinfo,filter,ftp,gd,gmp,iconv,igbinary,intl,mbregex,mbstring
extensions+=,mysqli,mysqlnd,opcache,openssl,pcntl,pdo,pdo_mysql,pdo_pgsql,pdo_sqlite,pgsql,phar,posix,readline,redis
extensions+=,session,shmop,simplexml,soap,sockets,sodium,sqlite3,sysvmsg,sysvsem,sysvshm,tokenizer,xml,xmlreader
extensions+=,xmlwriter,xsl,zip,zlib

mkdir -p "$work"
cd "$work"
checksum() { if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }
if ! echo "$sha  spc.tar.gz" | checksum -c - >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o spc.tar.gz \
        "https://github.com/crazywhalecc/static-php-cli/releases/download/$spc_version/spc-$spc.tar.gz"
    echo "$sha  spc.tar.gz" | checksum -c -
fi
tar xzf spc.tar.gz

if [[ $spc == linux-* ]]; then
    # Not `native`, which builds for this machine's processor and stops with an illegal instruction on an older one.
    export SPC_TARGET=$(uname -m)-linux-gnu.2.17
    # SQLite's configure would take these headers, which don't fit the glibc 2.17 ones.
    if [[ -e /usr/include/readline/readline.h ]]; then
        echo "remove the system's readline headers first: sudo apt-get remove libreadline-dev" >&2
        exit 1
    fi
elif [[ -e /usr/local/include/openssl/ssl.h ]]; then
    # Homebrew puts its headers here on an Intel Mac. clang reads them, and they don't fit the libraries built here.
    echo "move Homebrew's headers away first: sudo mv /usr/local/include /usr/local/include.off" >&2
    exit 1
fi
# The buildroot of another PHP version is no use here; the downloads and built packages stay.
rm -rf buildroot source/php-src
./spc doctor --auto-fix --no-interaction
./spc build:php "$extensions" --build-cli --dl-with-php="$minor" --dl-parallel=8 --dl-retry=5 \
    --dl-ignore-cache=php-src --dl-prefer-binary --no-interaction

php=$PWD/buildroot/bin/php
version=$("$php" -n -r 'echo PHP_VERSION;')
[[ $version == "$minor".* ]] || { echo "asked for PHP $minor, built $version" >&2; exit 1; }
# Each extension answers; mbregex is part of mbstring, and opcache has another name.
"$php" -n -r '
    $missing = array_filter(explode(",", $argv[1]), fn ($e) => ! extension_loaded(["opcache" => "Zend OPcache", "mbregex" => "mbstring"][$e] ?? $e));
    if ($missing || ! function_exists("mb_ereg")) { fwrite(STDERR, "missing: ".implode(" ", $missing)."\n"); exit(1); }
    if (! str_contains(file_get_contents("https://repo.packagist.org/packages.json"), "metadata-url")) { exit(1); }
' "$extensions"

name=php-$version-$target
rm -rf "$name"
mkdir "$name"
cp "$php" "$name/php"
cp -R buildroot/license "$name/licenses"
tar czf "$out/$name.tar.gz" "$name"
(cd "$out" && checksum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$out/$name.tar.gz"
