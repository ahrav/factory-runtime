# factory-runtime

factory-runtime is a portable runtime for a software factory. It provides the orchestration, scaling
and durability that the factory's work runs on. The project is under construction: it has published 0
releases, and its crate holds the parts of the runtime built so far.

## First outcome

The runtime delivers one dashboard update from request through assignment, application, independent
verification and a reply to the requester. The update finishes when the lead loses context or stops
responding.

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
status 0 where every step passed, and above status 0 with the failed step named. The three plain
checks run alone with no stack:

    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    cargo test --workspace --all-features --locked

The project holds no Python: `cargo test` fails on a Python file and on a line that calls the
interpreter (`tests/no_python.rs`). In a checkout it reads the files that git lists, and it runs
the commit hook on a scratch repository, so it needs `git`. Enable the commit hook once in a clone:

    git config core.hooksPath hooks

Among its tests, `cargo test` runs `check.sh` itself on stand-ins of `cargo`, of the PostgreSQL
programs and of the server. For these it needs the programs of the last line of the prerequisites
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
