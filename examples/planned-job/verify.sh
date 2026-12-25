#!/bin/sh
# The verifier of a planned job. It reads the job's directory itself and takes nothing from the
# applier: whether a driver holds driver.lock, and what the factory's program `state` says of the
# plan. It passes where a driver runs or the plan has ended, and writes its evidence, Markdown, to
# the second word: the list items "- driver: running" or "- driver: none", "- plan: <action>",
# "- revision: <SHA-256 of what state printed>" and "- found: present".
#
# Where no driver runs and work is left it states "- found: absent" and ends at status 1. Where
# the lock or the state cannot be read it ends at status 1 and states no finding. An instruction that
# names no request, target or change ends it at status 2 with no evidence. It starts nothing and
# changes nothing but the time at which driver.lock was opened, or driver.lock itself where none
# stood.
#
# `- plan:` tells the factory what to do next: ask again under a new id while the word names a step,
# take the result where it reads `done`, and read the plan's stops where it reads `stopped`, `stuck`
# or `wait`.
set -eu

instruction=$1
evidence=$2

unset id target change
while LC_ALL=C IFS= read -r item || [ -n "$item" ]; do
    case $item in
    '- request: '*) [ -n "${id+set}" ] || id=${item#'- request: '} ;;
    '- target: '*) [ -n "${target+set}" ] || target=${item#'- target: '} ;;
    '- change: '*) [ -n "${change+set}" ] || change=${item#'- change: '} ;;
    esac
done <"$instruction" || true
id=${id-} target=${target-} change=${change-}
if [ -z "$id" ] || [ -z "$target" ] || [ -z "$change" ]; then
    echo "verify.sh: the instruction names no request, target or change" >&2
    exit 2
fi

fail() {
    printf '# Verification\n\nFailed: %s\n' "$1" >"$evidence"
    exit 1
}

held=0
flock -n -s "$target/driver.lock" true || held=$?
case $held in
0) driver=none ;;
1) driver=running ;;
*) fail "the lock at \`$target/driver.lock\` could not be read." ;;
esac
text=$(cd "$target" && ./state </dev/null) || fail "\`$target/state\` ended above status 0."
action=$(printf '%s\n' "$text" | sed -n '1s/^[[:space:]]*{[[:space:]]*"action"[[:space:]]*:[[:space:]]*"\([a-z-]*\)".*/\1/p')
[ -n "$action" ] || fail "\`$target/state\` names no action."
revision=$(printf '%s\n' "$text" | sha256sum)
revision=${revision%% *}

found=present
case $driver:$action in
running:* | none:done | none:stopped | none:stuck | none:wait) said='Passed: a driver runs, or the plan has ended.' ;;
*) found=absent said='Failed: no driver runs, and the plan has work left.' ;;
esac
printf '# Verification\n\n%s\n\n- driver: %s\n- plan: %s\n- revision: %s\n- found: %s\n' \
    "$said" "$driver" "$action" "$revision" "$found" >"$evidence"
[ "$found" = present ]
