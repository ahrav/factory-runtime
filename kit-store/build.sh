#!/bin/sh
# build.sh OUT [COMMIT]: builds kit-store for the host at COMMIT and creates the executable at OUT. An existing OUT causes the build to fail.
#
# COMMIT has to be on the first-parent line of `main`. It defaults to the newest commit there. The version is `0.3.N`, where N counts
# the commits on that line up to COMMIT. The last line of output has the version, the commit and the SHA-256 of OUT.
set -eu
[ $# -le 2 ] || { echo "build.sh: OUT and COMMIT are the only words" >&2; exit 1; }
out=${1:?"build.sh OUT [COMMIT]"} commit=${2:-origin/main}
source=${KIT_STORE_SOURCE:-https://github.com/ahrav/factory-runtime}
fail() { echo "build.sh: $*" >&2; exit 1; }

for name in RUSTC RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER RUSTFLAGS RUSTUP_TOOLCHAIN $(git rev-parse --local-env-vars) \
    $(env | sed -n 's/^\(CARGO_[A-Z0-9_]*\)=.*/\1/p'); do
    [ "$name" = CARGO_HOME ] || unset "$name"
done
export GIT_NO_REPLACE_OBJECTS=1 GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

case $out in /*) ;; *) out=$PWD/$out ;; esac
[ ! -e "$out" ] || fail "$out stands already"
mkdir -p "$(dirname "$out")"
work=$(mktemp -d "$(dirname "$out")/.kit-store-build.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT
trap 'exit 1' HUP INT TERM
git clone -q --no-tags --branch main -- "$source" "$work/clone"
cd "$work/clone"
[ "$(git rev-parse --is-shallow-repository)" = false ] || fail "$source lacks a part of its history"
commit=$(git rev-parse -q --verify "$commit^{commit}") || fail "the clone of $source has no commit $2"
git rev-list --first-parent origin/main > "$work/line"
grep -qx "$commit" "$work/line" || fail "$commit is not on the first-parent line of main"
number=0.3.$(git rev-list --count --first-parent "$commit")
git checkout -q --detach "$commit"

# A toolchain with the component rust-src names the files of the standard library by their place on this machine, and each crate has its place too.
# The program gets the same names on every machine instead, so two builds of one commit have one SHA-256.
root=$(rustc --print sysroot) && rust=$(rustc -vV | sed -n 's/^commit-hash: //p') && [ -n "$rust" ] || fail "rustc does not say what it is"
CARGO_ENCODED_RUSTFLAGS=$(printf -- '--remap-path-prefix=%s=/rustc/%s\037--remap-path-prefix=%s=/cargo' \
    "$root/lib/rustlib/src/rust" "$rust" "${CARGO_HOME:-$HOME/.cargo}")
export CARGO_ENCODED_RUSTFLAGS
made=$work/target/release/kit-store
CARGO_TARGET_DIR=$work/target KIT_STORE_VERSION=$number cargo build --quiet --release --locked -p kit-store
said=$("$made" version)
[ "$said" = "$number" ] || fail "the program of $commit says $said where $number was set"
sum=$(sha256sum < "$made")
ln -T "$made" "$out"
echo "$number $commit ${sum%% *}"
