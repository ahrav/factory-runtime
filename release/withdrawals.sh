#!/bin/sh
# The maintainers' check of a change to the status table, as docs/RELEASING.md has it under "The
# status": a withdrawn row stays. It prints each row that refs/remotes/origin/main reads
# `withdrawn` and that the table at HEAD does not hold byte for byte. It reads no working tree
# and changes nothing.
#
#   git fetch origin && sh release/withdrawals.sh
#
# Status 0: the head holds each such row. Status 1: at least one row is printed. Status 2: no
# check ran.
set -u
LC_ALL=C
export LC_ALL
main=$(git cat-file blob refs/remotes/origin/main:release/status.tsv) &&
    head=$(git cat-file blob HEAD:release/status.tsv) || exit 2
printf '%s\n' "$main" | HEAD=$head awk -F '\t' '
    $4 == "withdrawn" && !index("\n" ENVIRON["HEAD"] "\n", "\n" $0 "\n") { print; lost = 1 }
    END { exit lost }'
