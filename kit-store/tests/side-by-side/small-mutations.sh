#!/usr/bin/env bash
set -eu
ulimit -n 8192
umask 022
export TMPDIR="$CARGO_TARGET_DIR/scratch"; mkdir -p "$TMPDIR"
pass=kit-store/src/pass.rs
mod=kit-store/src/deployment/mod.rs
trap 'git restore -- "$pass" "$mod"' EXIT
for build in original per_kit loses_previous; do
  printf '\n=== %s\n' "$build"
  git restore -- "$pass" "$mod"
  case "$build" in
  per_kit)
    sed -i 's/^    let mut running = Vec::new();/    let mut running: Vec<(usize, thread::JoinHandle<bool>)> = Vec::new();/;s/^        while running.len() < CHECKERS {/        while due.front().is_some_and(|\&n| { let kit = \&join_of(\&turns[n]).unwrap().kit; running.iter().filter(|(i, _)| \&join_of(\&turns[*i]).unwrap().kit == kit).count() < CHECKERS }) {/' "$pass" ;;
  loses_previous)
    sed -i 's/^                save(\&path, \&before)?;/                save(\&path, \&Selection { previous: None, ..before })?;/' "$mod" ;;
  esac
  git diff -- "$pass" "$mod"
  cargo build --locked -p kit-store
  bash mutation-fixtures.sh
  if cargo test --locked --no-fail-fast -p kit-store --test host -- beside:: rebuilt:: > "$CARGO_TARGET_DIR/$build.log" 2>&1; then rc=0; else rc=$?; fi
  grep -E '^test result:|^error|FAILED|panicked at' "$CARGO_TARGET_DIR/$build.log" | cut -c1-420 || :
  printf 'regression tests return code: %s\n' "$rc"
done
