#!/usr/bin/env bash
# Makes Pun download the PHP builds of a release that .github/workflows/php.yml published: writes their versions, sizes
# and digests to crates/pun-cli/data/php-builds.txt.
#
#   scripts/pin-php.sh php-20270104
set -euo pipefail

tag=${1:?usage: scripts/pin-php.sh <tag of the release>}
out=$(cd "$(dirname "$0")/.." && pwd)/crates/pun-cli/data/php-builds.txt
builds=$(gh api "repos/shipfastlabs/pun/releases/tags/$tag" --jq '
    .assets[]
    | select(.name | endswith(".tar.gz"))
    | (.name | capture("^php-(?<version>[0-9.]+)-(?<target>.+)\\.tar\\.gz$")) as $build
    | "\($build.version) \($build.target) \(.size) \(.digest | ltrimstr("sha256:"))"')
# The newest version first: Pun takes the first one that a project allows.
{ echo "$tag"; sort -t' ' -k1,1Vr -k2,2 <<< "$builds"; } > "$out"
cat "$out"
