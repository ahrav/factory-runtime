#!/usr/bin/env bash
# A separate host runs the lost-publisher drill daily:
#   drill.sh setup [PROGRAM]   install the drill with a daily timer, and run the first drill
#   drill.sh run               run one now, and print its outcome
#   drill.sh remove            stop a drill at work, and remove the timer, the units and the stored outcome
# PROGRAM is a build of kit-store. The default is the link `program` of this login's store, and each drill follows it anew.
# A drill takes that build through rehearse-loss.sh and rehearse-rotation.sh and writes ~/.local/share/kit-drill/outcome.json.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P) home=$(cd ~ && pwd -P) name=kit-drill
place=$home/.local/share/$name units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
low=$'Slice=background.slice\nNice=19\nIOSchedulingClass=idle'
s() { systemctl --user "$@"; }
# `sweep` requests stops for kit-drill-* units and removes matching entries from the user unit, timer-wants, store and state
# directories, plus $place/tmp. It returns 1 where `rm` fails.
sweep() {
    local path left=0
    s stop "$name-*.timer" || true
    s stop "$name-*" || true
    for path in "$units/$name"-* "$units/timers.target.wants/$name"-* "$home/.local/share/systemd/$name"-* \
        "${XDG_STATE_HOME:-$HOME/.local/state}/$name"-* "$place/tmp"; do
        [ -e "$path" ] || [ -L "$path" ] || continue
        [ -L "$path" ] || chmod -R u+rwX "$path" || true
        rm -rf "$path" || left=1
    done
    s daemon-reload || true
    s reset-failed "$name-*" 2> /dev/null || true
    return $left
}
case ${1:-} in
setup)
    program=${2:-$home/.local/share/systemd/kit-store/program}
    program=$(cd "$(dirname "$program")" && pwd -P)/$(basename "$program")
    [ -x "$program" ] || { echo "drill.sh: $program is no program" >&2; exit 1; }
    case $place$program in *[!a-zA-Z0-9/._-]*)
        echo "drill.sh: a unit takes paths of letters, digits, dots, dashes and underscores: $place, $program" >&2; exit 1 ;;
    esac
    s stop "$name.service" 2> /dev/null || true
    mkdir -p "$place" "$units"
    install -m 755 "$here"/{drill,rehearse-loss,rehearse-rotation,on-host}.sh "$place"
    cat > "$units/$name.service" << UNIT
[Unit]
Description=kit store: a drill of a lost publisher, with made hosts
[Service]
Type=oneshot
TimeoutStartSec=30min
TimeoutStopSec=5min
$low
Environment=PATH=/usr/local/bin:/usr/bin:/bin
ExecStart=$place/drill.sh pass $program
ExecStopPost=$place/drill.sh end
UNIT
    cat > "$units/$name.timer" << UNIT
[Unit]
Description=kit store: a drill of a lost publisher each day
[Timer]
OnCalendar=daily
[Install]
WantedBy=timers.target
UNIT
    s daemon-reload
    s enable "$name.timer"
    s restart "$name.timer"
    exec "$place/drill.sh" run
    ;;
run)
    [ -e "$units/$name.service" ] || { echo "drill.sh: no drill is set up here" >&2; exit 1; }
    status=0
    s start "$name.service" || status=$?
    cat "$place/outcome.json" || status=1
    exit $status
    ;;
remove)
    s disable --now "$name.timer" 2> /dev/null || true
    s stop "$name.service" 2> /dev/null || true
    sweep
    rm -rf "$units/$name".* "$units/timers.target.wants/$name.timer" "$place"
    s daemon-reload
    s reset-failed "$name.*" 2> /dev/null || true
    echo "the drill is removed"
    ;;
pass) # PROGRAM: the unit's ExecStart.
    exec > "$place/log" 2>&1
    # If Bash receives SIGTERM while waiting for a foreground command, it defers the trap until that command exits.
    trap 'exit 143' TERM
    program=$(readlink -f "$2")
    [ -x "$program" ] || { echo "$2 is no program"; exit 1; }
    echo "build $("$program" version) $(sha256sum < "$program" | cut -d ' ' -f 1)"
    sweep
    mkdir -p "$place/tmp" "$units/$name-.service.d"
    printf '[Service]\n%s\n' "$low" > "$units/$name-.service.d/low.conf"
    export TMPDIR=$place/tmp
    "$here/rehearse-loss.sh" "$program" "$name-loss"
    "$here/rehearse-rotation.sh" "$program" "$name-rotation"
    ;;
end) # The unit's ExecStopPost, which systemd runs behind a kill and behind the time limit too.
    outcome=passed days=14 now=$(date -u +%s) why=
    read -r _ build sum < <(grep -m 1 '^build ' "$place/log") || true
    seconds=$(sed -n 's/.* stands on five hosts, \([0-9]*\) s behind the loss$/\1/p' "$place/log" || true)
    [ -n "$seconds" ] || why="no first new release stood on all hosts"
    [ "${SERVICE_RESULT:-}" = success ] || why="the unit ended with: ${SERVICE_RESULT:-no result}"
    sweep || why="${why:+$why. }Something that the drill made is still there"
    [ -z "$why" ] || { outcome=failed days=0; why=$why$'\n'$(sed '/ FAILED$/q' "$place/log" | tail -n 15 || true); }
    jq -n --arg outcome $outcome --argjson at "$now" --argjson until $((now + days * 86400)) --arg build "${build:-unknown}" \
        --arg sum "${sum:-unknown}" --argjson seconds "${seconds:-null}" --arg why "$why" \
        '{$outcome, at: ($at | todate), good_until: ($until | todate), $build, $sum, $seconds, why: ($why | split("\n"))}' \
        > "$place/outcome.json.new" && mv "$place/outcome.json.new" "$place/outcome.json" ||
        { rm -rf "$place/outcome.json" "$place/outcome.json.new"; exit 1; }
    [ $outcome = passed ]
    ;;
*) sed -n '2,7s/^# \{0,1\}//p' "$0"; exit 2 ;;
esac
