#!/usr/bin/env bash
# Refuses a crate version that entered Cargo.lock within DAYS of its publication.
#
#     .github/crate-age.sh BASE
#
# It reads each version of crates.io that Cargo.lock holds and Cargo.lock at the commit BASE does
# not, asks the index of crates.io when that version was published, and ends at 1 where one is
# younger than DAYS or has no time there. A line `NAME VERSION REASON` in .github/young-crates
# admits one version ahead of its time, for a security fix.
set -euo pipefail
export LC_ALL=C
DAYS=7
INDEX=${CRATE_INDEX:-https://index.crates.io}

cd "$(dirname "$0")/.."
base=$(git rev-parse --verify -q "${1:?usage: crate-age.sh BASE}^{commit}") || {
    echo "crate-age.sh: $1 names no commit" >&2
    exit 1
}
crates() {
    awk '/^name = / { name = $3 } /^version = / { version = $3 }
        /^source = "registry\+https:\/\/github.com\/rust-lang\/crates.io-index"$/ {
            gsub(/"/, "", name); gsub(/"/, "", version); print name, version }' | sort -u
}
held=$(crates <Cargo.lock)
# cargo accepts spellings of Cargo.lock that the awk program in `crates` does not match.
named=$(grep -ci "crates\.io" Cargo.lock || true)
if grep -q $'\r' Cargo.lock || [ "$named" -ne "$(grep -c . <<<"$held" || true)" ]; then
    echo "crate-age.sh: Cargo.lock is not in the form that cargo writes" >&2
    exit 1
fi
before=$(git show "$base:Cargo.lock" | crates)
new=$(comm -13 <(echo "$before") <(echo "$held"))
[ -n "$new" ] || {
    echo "crate-age.sh: no new version since $base"
    exit 0
}

now=$(date +%s) status=0
while read -r name version; do
    lower=$(tr '[:upper:]' '[:lower:]' <<<"$name")
    case ${#lower} in
    1 | 2) path=${#lower}/$lower ;;
    3) path=3/${lower:0:1}/$lower ;;
    *) path=${lower:0:2}/${lower:2:2}/$lower ;;
    esac
    entry=$(curl --fail --silent --show-error --location --retry 3 --max-time 30 "$INDEX/$path")
    published=$(jq -r --arg version "$version" \
        'select(.vers == $version) | .pubtime // empty | fromdateiso8601' <<<"$entry")
    if [ -z "$published" ]; then
        said="has no publication time in the index"
    elif [ $((now - published)) -ge $((DAYS * 86400)) ]; then
        echo "$name $version: published $(((now - published) / 86400)) days ago"
        continue
    else
        said="was published $(((now - published) / 3600)) hours ago, and the wait is $DAYS days"
    fi
    reason=$(awk -v name="$name" -v version="$version" '$1 == name && $2 == version && NF > 2 {
        sub(/^[^ ]+ +[^ ]+ +/, ""); print; exit }' .github/young-crates)
    if [ -n "$reason" ]; then
        echo "$name $version: $said; admitted: $reason"
    else
        echo "crate-age.sh: $name $version $said" >&2
        status=1
    fi
done <<<"$new"
exit "$status"
