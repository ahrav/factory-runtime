#!/usr/bin/env bash
# A separate host runs the lost-publisher drill daily:
#   drill.sh setup [PROGRAM]   install the drill with a daily timer, and run the first drill
#   drill.sh run               run one now, and print its outcome
#   drill.sh remove            stop a drill at work, and remove the timer, the units and the stored outcome
# PROGRAM is a build of kit-store. The default is the link `program` of this login's store, and each drill follows it anew.
# A drill takes that build through rehearse-loss.sh and rehearse-rotation.sh and writes ~/.local/share/kit-drill/outcome.json.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P) home=$(cd ~ && pwd -P) name=kit-drill
place=$home/.local/share/$name made=$home/.local/share/$name/home units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
s() { systemctl --user "$@"; }
sweep() {
    for _ in $(seq 20); do
        [ -e "$made" ] || return 0
        chmod -R u+rwX "$made" || true
        if rm -rf "$made"; then return 0; fi
        sleep 0.5
    done
    return 1
}
note() { # stores standard input as the outcome
    cat > "$place/outcome.json.new" && mv "$place/outcome.json.new" "$place/outcome.json" ||
        { rm -rf "$place/outcome.json" "$place/outcome.json.new"; return 1; }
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
    install -m 755 "$here"/{drill,rehearse-loss,rehearse-rotation,on-host,two-roles}.sh "$place"
    cat > "$units/$name.service" << UNIT
[Unit]
Description=kit store: a drill of a lost publisher, with made hosts
[Service]
Type=oneshot
Delegate=yes
TimeoutStartSec=30min
TimeoutStopSec=5min
Slice=background.slice
Nice=19
IOSchedulingClass=idle
Environment=PATH=/usr/local/bin:/usr/bin:/bin:/usr/lib/systemd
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
    rm -rf "$units/$name".{service,timer}{,.d} "$units/timers.target.wants/$name.timer" "$place"
    s daemon-reload
    s reset-failed "$name.service" "$name.timer" 2> /dev/null || true
    echo "the drill is removed"
    ;;
pass) # PROGRAM: the unit's ExecStart.
    exec > "$place/log" 2>&1
    # If Bash receives SIGTERM while waiting for a foreground command, it defers the trap until that command exits.
    trap 'exit 143' TERM
    { cat "$place/outcome.json" 2> /dev/null || true; } | jq -s '(now | todate) as $at |
        {outcome: "running", $at, good_until: ([.[0].good_until // $at, (now + 3600 | todate)] | min)}' | note
    program=$(readlink -f "$2")
    [ -x "$program" ] || { echo "$2 is no program"; exit 1; }
    echo "build $("$program" version) $(sha256sum < "$program" | cut -d ' ' -f 1)"
    sweep
    # HOME and XDG_RUNTIME_DIR direct the rehearsals to their own systemd user manager.
    unset DBUS_SESSION_BUS_ADDRESS $(compgen -e XDG_)
    export HOME=$made XDG_RUNTIME_DIR=$made/run TMPDIR=$made/tmp
    mkdir -p "$TMPDIR" "$HOME/.config/systemd/user"
    mkdir -m 700 "$XDG_RUNTIME_DIR"
    printf '[Unit]\nDescription=The made hosts of a drill\n' > "$HOME/.config/systemd/user/basic.target"
    # Every manager of a login starts this unit, and its rules can name files outside of HOME.
    ln -s /dev/null "$HOME/.config/systemd/user/systemd-tmpfiles-setup.service"
    systemd --user --unit=basic.target & manager=$!
    until s show-environment > /dev/null 2>&1; do kill -0 $manager; sleep 0.1; done
    "$here/rehearse-loss.sh" "$program"
    "$here/rehearse-rotation.sh" "$program"
    ;;
end) # The unit's ExecStopPost, which systemd runs behind a kill and behind the time limit too.
    rm -f "$place/outcome.json"
    outcome=passed days=14 now=$(date -u +%s) why=
    read -r _ build sum < <(grep -m 1 '^build ' "$place/log") || true
    seconds=$(sed -n 's/.* stands on five hosts, \([0-9]*\) s behind the loss$/\1/p' "$place/log" || true)
    [ -n "$seconds" ] || why="no first new release stood on all hosts"
    [ "${SERVICE_RESULT:-}" = success ] || why="the unit ended with: ${SERVICE_RESULT:-no result}"
    sweep || why="${why:+$why. }Something that the drill made is still there"
    [ -z "$why" ] || { outcome=failed days=0; why=$why$'\n'$(sed '/ FAILED$/q' "$place/log" | tail -n 15 || true); }
    jq -n --arg outcome $outcome --argjson at "$now" --argjson until $((now + days * 86400)) --arg build "${build:-unknown}" \
        --arg sum "${sum:-unknown}" --argjson seconds "${seconds:-null}" --arg why "$why" \
        '{$outcome, at: ($at | todate), good_until: ($until | todate), $build, $sum, $seconds, why: ($why | split("\n"))}' | note
    [ $outcome = passed ]
    ;;
*) sed -n '2,7s/^# \{0,1\}//p' "$0"; exit 2 ;;
esac
