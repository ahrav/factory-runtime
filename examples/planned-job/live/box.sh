#!/bin/sh
# Runs a command in the box of the live job JOB, in the current directory.
#
#   box.sh JOB COMMAND [ARGUMENT...]
#
# Whatever an agent starts or wrote runs in here: its client, the checks that its plan names, and git
# in a repository whose hooks and settings it can change. The login's home and /run/user are empty but for
# the settings' READ and WRITE, and so is each directory of HIDE. The job's directory can be written but
# for the settings, the authority, the request, the job's two programs, the meter, the kills, the
# runtime's records, the client's prices and landing.git. A command inside the box stays in it.
set -eu
here=$(cd "$(dirname "$0")" && pwd -P)
job=$(cd "$1" && pwd -P)
shift
# shellcheck disable=SC1091 # The job's own settings.
. "$job/settings"
[ -z "${JOB_BOX:-}" ] || exec env PI_CODING_AGENT_DIR="$job/client" "$@"
for path in settings authority.json request.md driver state meter runtime kills landing.git client/models.json client/settings.json; do
    set -- --ro-bind "$job/$path" "$job/$path" "$@"
done
set -- --bind "$job" "$job" "$@"
for path in $WRITE; do set -- --bind "$path" "$path" "$@"; done
for path in $READ "$here"; do set -- --ro-bind "$path" "$path" "$@"; done
for path in ${HIDE:-}; do set -- --tmpfs "$path" "$@"; done
login=$(readlink -f "$(getent passwd "$(id -u)" | cut -d: -f6)")
exec bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp --tmpfs /run/user --tmpfs "$login" \
    --setenv JOB_BOX 1 --setenv PI_CODING_AGENT_DIR "$job/client" --chdir "$PWD" --die-with-parent "$@"
