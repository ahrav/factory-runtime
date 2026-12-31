#!/bin/sh
# build.sh OUT [COMMIT]: builds kit-store for the host at COMMIT and creates the executable at OUT. An existing OUT causes the build to fail.
#
# COMMIT has to be on the first-parent line of `main`. It defaults to the newest commit there. The version is `0.3.N`, where N counts
# the commits on that line up to COMMIT. The last line of output has the version, the commit and the SHA-256 of OUT.
#
# Two machines have to make the same bytes. So Cargo gets an environment of its own, a home of its own, the toolchain that the commit names and `/` as
# its directory. The paths of the build and of the toolchain have fixed names in the program. Of the caller's settings, those of a proxy and of the
# certificates alone go on, since `Cargo.lock` has the sum of each crate. The C compiler has to work without settings.
set -eu
[ $# -le 2 ] || { echo "build.sh: OUT and COMMIT are the only words" >&2; exit 1; }
out=${1:?"build.sh OUT [COMMIT]"} commit=${2:-origin/main}
source=${KIT_STORE_SOURCE:-https://github.com/ahrav/factory-runtime}
fail() { echo "build.sh: $*" >&2; exit 1; }

unset RUSTUP_TOOLCHAIN GIT_TEMPLATE_DIR $(git rev-parse --local-env-vars)
export GIT_NO_REPLACE_OBJECTS=1 GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_ATTR_NOSYSTEM=1 XDG_CONFIG_HOME=/dev/null

case $out in /*) ;; *) out=$PWD/$out ;; esac
[ ! -e "$out" ] || fail "$out stands already"
mkdir -p "$(dirname "$out")"
work=$(mktemp -d "$(dirname "$out")/.kit-store-build.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT
trap 'exit 1' HUP INT TERM
work=$(CDPATH= cd "$work" && pwd -P)
git clone -q --template= --no-tags --branch main -- "$source" "$work/clone"
cd "$work/clone"
[ "$(git rev-parse --is-shallow-repository)" = false ] || fail "$source lacks a part of its history"
commit=$(git rev-parse -q --verify "$commit^{commit}") || fail "the clone of $source has no commit $2"
git rev-list --first-parent origin/main > "$work/line"
grep -qx "$commit" "$work/line" || fail "$commit is not on the first-parent line of main"
number=0.3.$(git rev-list --count --first-parent "$commit")
git checkout -q --detach "$commit"

root=$(rustc --print sysroot) || fail "no toolchain is here"
pin=$(sed -n 's/^channel = "\([^"]*\)".*/\1/p' rust-toolchain.toml)
for tool in rustc cargo; do
    about=$("$root/bin/$tool" -vV) || fail "$root has no $tool"
    release=$(echo "$about" | sed -n 's/^release: //p') hash=$(echo "$about" | sed -n 's/^commit-hash: //p')
    [ -n "$pin" ] && [ "$release" = "$pin" ] || fail "$commit names the toolchain $pin, and $tool is $release"
    [ $tool = cargo ] || rust=$hash
done
[ -n "$rust" ] || fail "rustc names no commit of its own"
for file in /.cargo/config /.cargo/config.toml; do
    [ ! -e "$file" ] || fail "Cargo would read $file"
done
case $root$work in *"$(printf '\037')"*) fail "a path has the byte that parts the flags of rustc" ;; esac
flags=$(printf -- '--remap-path-prefix=%s=/rustc/%s\037--remap-path-prefix=%s=/build' "$root/lib/rustlib/src/rust" "$rust" "$work")
# Each name of the environment goes but these. A proxy can have a password in its name, so names alone stand in the command line.
names=$(awk 'BEGIN { for (name in ENVIRON) print name }') || fail "awk does not name the settings of the caller"
set --
while IFS= read -r name; do
    case $name in
    PATH | http_proxy | https_proxy | HTTPS_PROXY | all_proxy | ALL_PROXY | no_proxy | NO_PROXY) ;;
    SSL_CERT_FILE | SSL_CERT_DIR | CARGO_HTTP_PROXY | CARGO_HTTP_CAINFO | CARGO_HTTP_PROXY_CAINFO) ;;
    *) set -- "$@" -u "$name" ;;
    esac
done <<NAMES
$names
NAMES
cd /
env "$@" HOME="$work" TMPDIR="$work" CARGO_HOME="$work/cargo" CARGO_TARGET_DIR="$work/target" RUSTC="$root/bin/rustc" \
    CARGO_ENCODED_RUSTFLAGS="$flags" KIT_STORE_VERSION="$number" \
    "$root/bin/cargo" build --quiet --release --locked --manifest-path "$work/clone/Cargo.toml" -p kit-store
made=$work/target/release/kit-store
said=$("$made" version)
[ "$said" = "$number" ] || fail "the program of $commit says $said where $number was set"
sum=$(sha256sum < "$made")
ln -T "$made" "$out"
echo "$number $commit ${sum%% *}"
