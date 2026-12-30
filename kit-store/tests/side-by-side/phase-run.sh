#!/usr/bin/env bash
set -eu
ulimit -n 8192
export TMPDIR="$CARGO_TARGET_DIR/scratch"; mkdir -p "$TMPDIR"
trap 'git restore -- kit-store/tests/host.rs kit-store/src' EXIT
cat fleet-cases.rs >> kit-store/tests/host.rs
cat phase.rs >> kit-store/tests/host.rs
for build in base head; do
  if [[ $build == head ]]; then git restore --source=54e767197 --worktree -- kit-store/src; fi
  printf '\n=== %s\n' "$build"
  cargo test --locked -p kit-store --test host -- review_post_steps_between_checks --nocapture --test-threads=1
done
