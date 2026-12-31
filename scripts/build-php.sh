#!/usr/bin/env bash
# Builds Pun's own PHP: one `php` file with the extensions Laravel and Symfony projects use, for this machine's
# system. StaticPHP compiles it from PHP's source. On Linux it needs glibc 2.17 or later and loads shared
# extensions such as Xdebug. UPX stays off, because unpacking makes every start slower.
#
# PHP is compiled twice. The first one records which of its code a Laravel project runs (scripts/train-php.sh), and the
# compiler arranges the second one for that code.
#
#   scripts/build-php.sh 8.5 [folder]    writes php-<version>-<target>.tar.gz and its .sha256 to the folder (default .)
#   scripts/build-php.sh 8.5 dist --dl-custom-local=gmp:/path    builds with another copy of a library; what follows
#                                                                the folder goes to StaticPHP
#
# The work folder (PUN_PHP_WORK, default ./target/php) keeps the sources and libraries for the next build.
# .github/workflows/php.yml runs this on each system.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
minor=${1:?usage: scripts/build-php.sh <8.3|8.4|8.5|8.6> [folder] [StaticPHP options]}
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
    # PHP 8.6's configure takes epoll_pwait2() from Zig's headers, which declare it for every glibc; it came with 2.35.
    export ac_cv_have_decl_epoll_pwait2=no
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
php=$PWD/buildroot/bin/php profile=$PWD/profile
cflags=$(./spc dev:env --no-interaction | sed -n 's/^SPC_CMD_VAR_PHP_MAKE_EXTRA_CFLAGS=//p')
[[ $cflags == *-O3* ]] || { echo "can't read StaticPHP's compiler flags" >&2; exit 1; }
# Apple's compiler only warns where an extension doesn't fit a new PHP; the one on Linux stops.
cflags+=" -Werror=incompatible-pointer-types -Wno-error=incompatible-pointer-types-discards-qualifiers"
if [[ $minor == 8.6 ]]; then
    # No igbinary release compiles with PHP 8.6 (3.2.17RC1 is the newest); this commit passes its tests there.
    igbinary=938c05d3eb953663b20f4bcc7ca5b4cafb249b52
    rm -rf igbinary
    git init -q igbinary
    git -C igbinary fetch -q --depth 1 https://github.com/igbinary/igbinary.git "$igbinary"
    git -C igbinary checkout -q FETCH_HEAD
    set -- "$minor" "$out" --dl-custom-local="ext-igbinary:$PWD/igbinary" "${@:3}"
fi
# With the default number of value counters, PHP runs out of them.
SPC_CMD_VAR_PHP_MAKE_EXTRA_CFLAGS="$cflags -fprofile-generate=$profile -mllvm -vp-counters-per-site=8" \
SPC_CMD_VAR_PHP_MAKE_EXTRA_LDFLAGS_PROGRAM="-fprofile-generate=$profile" \
    ./spc build:php "$extensions" --build-cli --dl-with-php="$minor" --dl-parallel=8 --dl-retry=5 \
    --dl-ignore-cache=php-src --dl-prefer-binary --no-interaction "${@:3}"

# The build ran PHP too: only the training counts.
rm -rf "$profile"
"$repo/scripts/train-php.sh" "$php" train
if [[ $spc == linux-* ]]; then
    ./spc install-pkg llvm-tools --no-interaction
    profdata=$(echo pkgroot/*/llvm-tools/bin/llvm-profdata)
else
    profdata=$(xcrun --find llvm-profdata)
fi
"$profdata" merge -o php.profdata "$profile"

rm -rf source/php-src "$php"
SPC_CMD_VAR_PHP_MAKE_EXTRA_CFLAGS="$cflags -fprofile-use=$PWD/php.profdata" \
    ./spc build:php "$extensions" --build-cli --dl-with-php="$minor" --dl-parallel=8 --dl-retry=5 \
    --dl-prefer-binary --no-interaction "${@:3}"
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
# StaticPHP names these libraries in SUMMARY.json but has no text for them.
cp "$repo"/licenses/php/*_LICENSE.txt "$name/licenses/"
"$php" -n -r '
    foreach (json_decode(file_get_contents("$argv[1]/SUMMARY.json"), true)["artifacts"] as $library => $_) {
        is_file("$argv[1]/{$library}_LICENSE.txt") || $missing[] = $library;
    }
    if (isset($missing)) { fwrite(STDERR, "no license text for: ".implode(" ", $missing)."\n"); exit(1); }
' "$name/licenses"
# GMP and libiconv are under the LGPL: whoever gets the file must be able to build it with a changed copy of them.
"$php" -n -r '
    printf("This is PHP %s, built with StaticPHP %s by scripts/build-php.sh of https://github.com/shipfastlabs/pun\n", PHP_VERSION, $argv[1]);
    printf("at commit %s. The licenses folder has the license of every library in it.\n\n", $argv[2]);
    printf("GNU MP %s and GNU libiconv are under the GNU LGPL and unchanged. Their source is at\n", GMP_VERSION);
    printf("https://ftp.gnu.org/gnu/gmp/gmp-%s.tar.xz\n", GMP_VERSION);
    printf("https://ftp.gnu.org/gnu/libiconv/libiconv-%s.tar.gz\n\n", ICONV_VERSION);
    echo "To use a changed copy of either, build PHP again with it:\n\n";
    printf("    scripts/build-php.sh %d.%d dist --dl-custom-local=gmp:/path/to/gmp\n", PHP_MAJOR_VERSION, PHP_MINOR_VERSION);
' "$spc_version" "$(git -C "$repo" rev-parse HEAD)" > "$name/README"
tar czf "$out/$name.tar.gz" "$name"
(cd "$out" && checksum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$out/$name.tar.gz"
