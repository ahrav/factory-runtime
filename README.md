# factory-runtime

factory-runtime is a portable runtime for a software factory. It provides the orchestration, scaling
and durability that the factory's work runs on. The project is under construction: it has published 0
releases, and its crate holds 0 runtime code.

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

Run these from the top directory. They need a Rust toolchain with rustfmt and clippy.

    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    cargo test --workspace --all-features --locked

The project holds no Python: `cargo test` fails on a Python file and on a line that calls the
interpreter (`tests/no_python.rs`). Enable the commit hook once in a clone:

    git config core.hooksPath hooks

## Public text

Every text of this repository is public. Commits, issues, logs and release artifacts hold 0
credentials, internal identifiers, raw traces and run records.
