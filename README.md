# factory-runtime

factory-runtime is a portable runtime for a software factory. It provides the orchestration, scaling
and durability that the factory's work runs on. The project is under construction: it has published 0
releases, and its crate holds the parts of the runtime built so far.

## What stands today

The tree holds these parts of the runtime: the three commands of one dashboard update, the request
and result files, the local process runner, and the local stack with its checks. The sections
"What the runtime owns" and "Design" state what the runtime is built toward, and
[docs/DECISIONS.md](docs/DECISIONS.md) gives the order in which the rest follows.

## First outcome

The runtime delivers one dashboard update from request through assignment, application, independent
verification and a reply to the requester. The update finishes when the lead loses context or stops
responding.

The binary `factory-runtime` runs it by three commands on a Temporal server that serves the
namespace, here on a copy of the shipped example in a fresh directory, whose dashboard target is
the file `dashboard/dashboard.md` beside its request. The commands need a server that listens at
the address `TEMPORAL_ADDRESS` names and holds the namespace `TEMPORAL_NAMESPACE` names, and no
command of the runtime starts a server or registers a namespace. The prerequisites of
`./check.sh` under "Checks" below are the example's as well. In one shell, from the repository's
root,

    ./check.sh stack

starts the stack of the checks, registers the namespace `default` and serves until an interrupt,
which stops and removes the stack. Its one line on the standard output names the server and the
namespace to a second shell; with `FACTORY_RUNTIME_PORT_BASE` unset it reads

    export TEMPORAL_ADDRESS=127.0.0.1:17231 TEMPORAL_NAMESPACE=default

and with another base the printed line takes the place of the script's own line of the server.
In the second shell, saved as a script and run by `sh` from the repository's root, the commands
stop at the first one that fails and stop the worker and `request` on exit, an interrupt among
them:

    set -e
    cargo build
    export PATH="$PWD/target/debug:$PATH"
    demo=$(mktemp -d)
    cp -R examples/dashboard-update/. "$demo"
    cd "$demo"
    mkdir dashboard
    printf '# Dashboard\n' > dashboard/dashboard.md
    export TEMPORAL_ADDRESS=127.0.0.1:17231 TEMPORAL_NAMESPACE=default
    factory-runtime worker --apply "sh apply.sh" --verify "sh verify.sh" & worker=$!
    factory-runtime request request.json & request=$!
    trap 'kill $worker $request 2>/dev/null || true' EXIT
    trap 'exit 1' HUP INT TERM
    until [ -f assignments/ada/dashboard-update-1.md ]; do kill -0 $worker; kill -0 $request; sleep 1; done
    factory-runtime answer --request dashboard-update-1 --as ada
    while kill -0 $request 2>/dev/null; do kill -0 $worker; sleep 1; done
    wait $request

The worker runs the workflow and its activities until it is stopped; it creates no namespace, and
it starts the scripts in its own working directory. It splits each command into words at blank
space, so a script is named by a path free of blanks. On SIGTERM or SIGINT it takes no new task,
waits for the scripts it runs, reports them and ends at status 0. `request` starts the update and
waits for its reply. An update goes on where its `request` ends ahead of the reply, and its result
stands at the request's `result` path once a worker has replied. The owner `ada` finds an
instruction in `assignments/ada/dashboard-update-1.md` and answers with the third command once it
stands. While it waits for the instruction and while it waits for the reply, the script ends where
the worker or `request` ends first: it asks for each of the two by a `kill -0` of its own, since a
shell's `kill` of two processes can succeed while one of them lives. Its second trap turns a HUP,
an INT or a TERM into an exit, since a shell such as dash ends on such a signal without its EXIT
trap, and `request`, started in the background, takes no INT. Where no answer in the
owner's name comes by the duty's deadline, the instruction goes to the successor `lin`. Both
deadlines count from the moment the server accepts the request. One process applies the change,
another reads the target and verifies it, and `request` ends at status 0 once `result.json` reads
`completed` with the verifier's evidence, and above status 0 with the failed stage otherwise. The
result names the failed stage, and the stages leave their files: a failed application or
verification leaves each run's instruction and output, and the evidence where the run wrote one,
under `runs/<id>/` beside the result, and a failed assignment leaves the laid instructions under
`assignments/` and no `runs/<id>/`.

`./check.sh` runs these commands as its whole-run case, beside cases of a stopped lead, of a
reported success over an unchanged target, of no answer at all, of a failed application, of a
request that waits for its worker, of a worker that starts behind the request's deadline, of a
linked `assignments` directory, of a worker stopped over an open application, of a request file
that the reader refuses, which fails the update ahead of every activity, of a result named as the
runtime's directory `runs`, which the activities refuse, and of an answer that waits with the
start; each case runs in namespaces of its own, and the cases run side by side. One more case
runs the script above as its text stands, but for the line that names the server and the
namespace: its first run completes the example, a second run of the same id ends at status 1
where `request` ends first, and a run whose worker the case ends behind the assignment ends above
status 0.

The applier runs once for a request: where it fails, or runs to its 60 seconds, the update
fails at `application`. Laying an instruction and verifying each have up to 3 attempts of 60
seconds. The worker kills the process group of an applier or a verifier that reaches its 60
seconds, so a hung script holds the worker no longer; an applier stopped there can leave the
target changed in part, and a process that left the script's group runs on. Where the request's
deadline passes over an open application or verification, the reply names that stage, and the
stage's script runs on until it ends or reaches its 60 seconds, so the target can still change
behind the reply. A rerun of the example in the same namespace takes a new id in `request.json`,
in the instruction's path that the script waits for and in the `answer` command. A rerun meets
three refusals: the server refuses an id that the namespace has seen, for as long as the
namespace keeps the closed update, and `request` refuses a result that stands at the request's
`result` path and an id whose `runs/<id>` stands beside the result.

The worker runs every update that a client of its namespace starts, with the worker's own
permissions and at the paths the request names, so its Temporal server admits trusted clients
alone. The local stack that `./check.sh` starts authenticates no client. The worker and the
example's scripts act in the directories a request names with the worker's own permissions, so
those directories are writable by the worker's user and by parties it trusts alone; a
shared-writable directory is no place for a request, as [docs/TRUST.md](docs/TRUST.md) states. An
update's files are written to survive a killed process; what a loss of power leaves of the
evidence a result names and of an instruction's name is outside this increment.

The live step stays outstanding. A live update needs a dashboard of a running factory as its
target, an applier and a verifier for that dashboard, and the adopting factory's grant of one live
target for a pinned release. Until then every result reads `live_adoption` as `pending`.

## What the runtime owns

- Durable execution.
- Routing: a request is addressed by scope and responsibility and keeps a stable ID across handoffs.
- Deadlines, handoffs and recovery: one authoritative record for each duty and one owner for each retry.
- A local process runner.
- Compatibility tests and migration tools.

## What the factory owns

The factory owns plans, priorities, budgets, permissions, staffing policy and success criteria. A
small adapter, pinned to a runtime release, connects a factory to the runtime.

## Design

- Rust, self-hosted Temporal and standard PostgreSQL: one production backend, one scheduler and one
  workflow database.
- Temporal handles durable waits, retries and recovery. Agent calls and external actions run outside
  replayed workflow code. Workflows upgrade independently.
- The interface is a command and plain files. Request and result formats carry versions. Instructions
  and evidence are Markdown.
- Engine IDs, cloud services, terminal sessions and agent-specific formats stay behind adapters.
- Delivery of a message alone completes no duty.
- At a safe pause the runtime exports a portable checkpoint: the request, the target revision, the
  owner and the authority version, the successor, the original deadlines, and the outstanding actions,
  callbacks, retries, results and evidence. A reader finds the next safe action in the checkpoint
  without Temporal, and a fresh installation resumes from it with no prior engine history.
- One lead serves quiet work. Independent work is redistributed ahead of the start of further leads,
  and after sustained spare capacity the pending duties transfer ahead of the retirement of the extra
  sessions.
- Mandatory infrastructure carries OSI-approved licenses. Each release documents its pinned versions
  and their licenses.

## Checks

One command runs the checks and the tests on a local stack, from the top directory:

    ./check.sh

It runs the three plain checks, holds the tree's pins to [docs/VERSIONS.md](docs/VERSIONS.md),
starts the pinned Temporal server on a PostgreSQL cluster of its own, runs every test marked
`#[ignore]` on them, and stops and removes what it started. Every listener binds the loopback
address. What the runtime trusts on its host stands in [docs/TRUST.md](docs/TRUST.md). It ends at
status 0 where every step passed, and above status 0 with the failed step named. With the pins
and ahead of the three checks and of every build, it checks the toolchain's version, the programs
of the last three of the prerequisites below, the PostgreSQL major and `btree_gin`, so a missing
one is named first. With the word `stack` it runs none of the three plain checks and no test, and
serves the stack of the example above until a HUP, an INT or a TERM. The three plain checks run
alone with no stack:

    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    cargo test --workspace --all-features --locked

The project holds no Python: `cargo test` fails on a Python file and on a line that calls the
interpreter (`tests/no_python.rs`). In a checkout it reads the files that git lists, and it runs
the commit hook on a scratch repository, so it needs `git`. Enable the commit hook once in a clone:

    git config core.hooksPath hooks

Among its tests, `cargo test` runs `check.sh` itself on stand-ins of `cargo`, of the PostgreSQL
programs and of the server. For these it needs the programs of the last two of the prerequisites
below, and neither PostgreSQL nor Temporal.

The prerequisites of `./check.sh`:

- The Rust toolchain that `rust-toolchain.toml` names, with rustfmt and clippy; rustup installs
  it on first use. A C compiler and linker for the build of the dependencies; no `protoc`.
- The PostgreSQL server programs `initdb`, `pg_ctl` and `postgres` of the pinned major on the
  `PATH`, with the contributed module `btree_gin` (on Amazon Linux 2023, the packages
  `postgresql17-server` and `postgresql17-contrib`).
- `git`, for the test that the tree holds no Python and the test of the commit hook.
- `bash`, `curl`, `tar`, `gzip`, `sha256sum`, `awk`, `sed`, `grep` and `setsid` (util-linux), and
  network access to crates.io and to the server's release archive on github.com.

It runs as a user other than root, since `initdb` and `pg_ctl` refuse root, and needs no container
runtime and no system service. It reads `TMPDIR` for its scratch directory, a path of the
characters `A-Z a-z 0-9 / . _ + -`. Two variables move what it uses:

- `FACTORY_RUNTIME_PORT_BASE`: the first of its 10 ports on 127.0.0.1, default 17230.
- `FACTORY_RUNTIME_CACHE`: the directory of the cached server archive, a directory of the caller's
  own outside the tree; default `factory-runtime` under `$XDG_CACHE_HOME`, else under `~/.cache`.

The platforms: Linux on arm64 or amd64.

## Public text

Every text of this repository is public. Commits, issues, logs and release artifacts hold 0
credentials, internal identifiers, raw traces and run records.
