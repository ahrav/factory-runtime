#!/usr/bin/env bash
# Holds Cargo.lock to the RustSec advisory database of this moment, and each crate to crates.io, by
# the rules of deny.toml. It fetches cargo-deny at a pinned version and sum.
set -euo pipefail
VERSION=0.22.3
case $(uname -m) in
aarch64) sum=7058ed596d0c395c793f8b9da2a5f9c1701bcf80988bead0e3774b30fc15b68d ;;
x86_64) sum=f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c ;;
*)
    echo "advisories.sh: no pinned cargo-deny for $(uname -m)" >&2
    exit 1
    ;;
esac
cd "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
name=cargo-deny-$VERSION-$(uname -m)-unknown-linux-musl
curl --fail --silent --show-error --location --retry 3 --max-time 120 --output "$scratch/deny.tar.gz" \
    "https://github.com/EmbarkStudios/cargo-deny/releases/download/$VERSION/$name.tar.gz"
echo "$sum  $scratch/deny.tar.gz" | sha256sum --check --quiet
tar -xzf "$scratch/deny.tar.gz" -C "$scratch" --strip-components=1 "$name/cargo-deny"
"$scratch/cargo-deny" --locked check advisories sources
