# Decisions

An entry is a heading with its date (UTC) and its subject, then `Decision`,
`Reason` and `What would change it`; entries stand oldest first; a later entry
that changes an earlier one names it, and the earlier one stays as written.

In these records "the owner" and "the project's maintainers" are the people
who hold the repository, never an agent run.

## 2026-12-20: The first increment and what waits behind it

**Decision:** the project builds first its foundation (its records, the pinned
stack, one command for the checks) and one dashboard update from request
through assignment, application, independent verification and the reply, on
real local Temporal and PostgreSQL, finishing when the lead stops. Behind it
wait, in the order of what builds on what: the duty contract (one record a
duty, transfer of authority, stable ids, adapters), the checkpoint and
scaling, verification depth, performance figures, and the first release.

**Reason:** the first increment builds what the others share, and the duty
contract is specified against working code.

**What would change it:** a first outcome that cannot run on the local stack.

## 2026-12-20: The pinned stack, and the local stack as processes of the caller

**Decision:** Rust 1.99.0, the Temporal Rust SDK 1.4.0, the Temporal server
v1.32.4 from its release archive held to its sha256, and PostgreSQL 17; one
command starts the server and a PostgreSQL cluster as processes of the caller
on the loopback address, with no container runtime, no root and no system
service, and stops and removes what it started.

**Reason:** building, testing and running the example need no cloud account
and no Kubernetes.

**What would change it:** a support statement of Temporal that excludes the
PostgreSQL major.

## 2026-12-20: The license: MIT as a working assumption, applied by the first release

**Decision:** no license file enters ahead of the first release, and
`publish = false` stays in `Cargo.toml` until then; the first release's change
lands the file `LICENSE` with the MIT text and the `license` field of
`Cargo.toml`, unless the project's owner has named another license by then.

**Reason:** the owner names the license; MIT is the license of the Temporal
server and of the Temporal Rust SDK.

**What would change it:** the owner's word.

## 2026-12-20: The live step of the first outcome is set aside

**Decision:** the first outcome is delivered as the runnable local integration
with a plain file as its dashboard target; the README is to record the
outstanding live step, and the example's result is to read live adoption as
`pending`.

**Reason:** the work that builds the runtime holds no live access to a factory
dashboard, and the runtime authorizes none of its own uses.

**What would change it:** the adopting factory's own check granting one live
target for a pinned release.

## 2026-12-20: A change of the tracker keeps its approval gate

**Decision:** the Mutation Gate of `docs/agents/issue-tracker.md` holds over
"Don't ask" in the section "Ownership and autonomy" of `AGENTS.md`, as that
file states it.

**Reason:** the gate is the narrower rule, and an issue is public text that an
edit does not take back.

**What would change it:** the owner's word.

## 2026-12-20: What "CI is green" means while no hosted check runs the project's checks

**Decision:** "CI is green" in `AGENTS.md` means three things at the pull
request's head: the checks the README names have passed, with each command and
its result in the pull request's body; a party other than the change's author
has run those checks at that head and recorded the result on the pull request;
and every hosted check reported on that head has passed. A passing secret scan
alone is not that.

**Reason:** no workflow in this tree runs the README's checks, so their
results come from runs at the head, which the pull request records.

**What would change it:** a hosted check that runs the README's checks on each
pull request.

## 2026-12-20: The spend record stands outside the repository

**Decision:** `docs/SPEND.md` holds the limit and the rule for a commitment.
The record of what is provisioned and of its cost stands with the project's
maintainers outside the repository, and this holds over the words
"in docs/SPEND.md" of the section "Ownership and autonomy" of `AGENTS.md`. An
agent reads the current total from the maintainers' record before it commits
to a cost, and commits to none while it cannot read that total.

**Reason:** every text of the repository is public, and a limit that nobody
can read binds nobody.

**What would change it:** the owner's word.

## 2026-12-20: Where the roadmap stands

**Decision:** until the repository holds a roadmap file, the entry
"The first increment and what waits behind it" and the entries that change it
are the roadmap that `AGENTS.md` names.

**Reason:** `AGENTS.md` names a roadmap among the records to keep current, and
the tree holds no file of that name.

**What would change it:** a roadmap file in the repository.

## 2026-12-20: A command is stopped at its attempt's timeout, and a stopped worker waits for its commands

**Decision:** the worker kills the process group of an applier or a verifier
that has run for its attempt's 60 seconds, and on SIGTERM or SIGINT it takes
no new task, waits for the activities it runs, reports them and ends at
status 0. Each command starts as the leader of a process group of its own.
The application keeps its one attempt, and the reply keeps no timeout of its
own. This changes the first increment's earlier statement that the runtime
stops no process.

**Reason:** a command that hung kept its activity slot of the worker until it
ended. The worker holds 100 slots by the SDK's default, and with none free it
starts no reply, so `request` waits with no end. A worker ended at the signal lost the outcome of an
application it had started, and the update failed at `application` behind a
target that the applier, left running, had changed. With the commands bounded,
a slot comes free by itself, so the reply needs no timeout, and one would
fail an update that waits for a worker.

**What would change it:** a milestone that counts attempts in the workflow by
a heartbeat, which can stop a command at the request's deadline as well, or a
command that needs a step of its own ahead of its end, which asks for SIGTERM
and a wait ahead of SIGKILL.

## 2026-12-20: A request has one form and one reader

**Decision:** wherever the runtime carries a request between its processes, it
carries the request file's absolute path and its text, as the file gave them:
the workflow's input and each activity's input. The command, the workflow and
each activity read that form by one reader, `Request::parse`, which states
every rule of a request's values once and reads no file, no clock and no
working directory. `Request::check` and the serde form of the accepted request
are gone. `Request::check_paths`, which resolves paths in the file system,
stays outside the reader, behind it in the command and in each activity.

**Reason:** with two forms, the accepted request's serde form carried no
`version` and a second copy of the rules held it, and a rule held by one copy
alone was lost to the other. The text keeps its `version`, so the version and
every rule travel with the request, and a replay reads what the first run read.
The price: the file's text stands in each payload of the workflow's history.

**What would change it:** a request whose text is too large to stand in each
payload of the history.
