#!/usr/bin/env bash
# Says which of the three long parts of the checks a change can reach, for `$GITHUB_OUTPUT`: the
# stack's cases (`./check.sh cases`), the walks (`tests/transitions.rs` and `tests/*_walk.rs`) and the
# kit store's tests.
#
#     .github/reach.sh [BASE]
#
# It reads the names of the files that HEAD changes against the commit BASE. A file that no pattern
# below names reaches each part. Without BASE, as for a commit of main, each part is reached. The
# plain tests, rustfmt and clippy run for each change: the plain tests read the documents and every
# file's name.
set -euo pipefail
cd "$(dirname "$0")/.."
stack=false walks=false kit=false
changed=
[ -z "${1:-}" ] || changed=$(git diff --name-only --no-renames "$1" HEAD)
while IFS= read -r file; do
    case $file in
    # The stack's cases run the commands of the one, and check.sh reads its pins in the other.
    README.md | docs/VERSIONS.md) stack=true ;;
    docs/*.md | release/* | AGENTS.md | REVIEW.md | LICENSE) ;;
    adapter/README.md | examples/planned-job/README.md | kit-store/README.md) ;;
    kit-store/src/* | kit-store/tests/* | kit-store/*.sh) kit=true ;;
    tests/transitions.rs | tests/transitions/*) walks=true ;;
    tests/*_walk* | tests/common/*) stack=true walks=true ;;
    tests/* | adapter/* | examples/* | benches/* | stack/* | bench.sh | check.sh) stack=true ;;
    *) stack=true walks=true kit=true ;;
    esac
done <<<"$changed"
printf 'stack=%s\nwalks=%s\nkit=%s\n' "$stack" "$walks" "$kit"
