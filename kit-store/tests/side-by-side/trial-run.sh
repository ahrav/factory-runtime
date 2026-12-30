#!/usr/bin/env bash
set -eu
ulimit -n 8192
export TMPDIR="$CARGO_TARGET_DIR/scratch"; mkdir -p "$TMPDIR"
trap 'git restore -- kit-store/tests/host.rs kit-store/src' EXIT
cat fleet-cases.rs >> kit-store/tests/host.rs
cat trial-case.rs >> kit-store/tests/host.rs
for build in head base; do
  if [[ $build == base ]]; then git restore --source=b593df8d0 --worktree -- kit-store/src; fi
  printf '\n=== %s\n' "$build"
  cargo test --locked -p kit-store --test host -- review_after_collision --nocapture --test-threads=1
done
