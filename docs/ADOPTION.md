# Adoption

The runtime authorizes none of its own uses: an adopting factory's own check decides each one.
This document states which evidence a release supplies and who supplies the rest, and no reading
of a factory's check.

## The uses

In order, each with the kinds of evidence it rests on:

1. The existing factory alone: none.
2. Observe: local checks, recovery, rollback and budgets.
3. One live target: observation, the rollback rehearsal and target authorization.
4. Wider use: a live update, a steward's acceptance and target compatibility.

## The kinds of evidence

| Kind | Who supplies it | Its record for v0.1.0 |
|---|---|---|
| local checks | this repository | no record yet (issue 97): one run of the clean checkout's build and check of `docs/RELEASING.md` at the commit of the tag `v0.1.0`, from an anonymous clone, written once that tag stands |
| recovery | this repository | no record yet (issue 97): the stack's cases of that run, by their tests' names, in which the owner does not answer, a worker starts late or a worker is stopped |
| rollback | this repository | no record yet (issue 38) |
| budgets | this repository | no record yet (issue 15) |
| rollback rehearsal | this repository | no record yet (issue 98) |
| observation | the factory | `pending`: it needs a live target and the factory's own acts |
| target authorization | the factory | `pending`: it needs a live target and the factory's own acts |
| a live update | the factory | `pending`: it needs a live target and the factory's own acts |
| a steward's acceptance | the factory | `pending`: it needs a live target and the factory's own acts |
| target compatibility | this repository | `pending`: it needs the adapter, a later increment |

A kind's record is a file under `release/evidence/v<version>/`, named by its row in that
directory's table; the table above then gives its path, the commit of its runs and whether that
commit is the release's. For local checks and recovery a stranger runs the clean checkout's build
and check of `docs/RELEASING.md` at the commit the record names: a clone with no credential, a
detached checkout of that commit, a new and empty `CARGO_TARGET_DIR`, `cargo build --locked` and
`./check.sh`, on the README's prerequisites; the statuses and the counts are the record's. What
rests on the record alone: the
platform of its run, that its clone was anonymous, and, for local checks, the clean checkout's
build that it restates from the release's issue. The table, `records.tsv`, is tab-separated under
a first line of its column names, a row a record: `kind`, one of the five kinds whose records this
repository writes (local checks, recovery, rollback, budgets and rollback rehearsal); `version`,
the release's; `commit`, the 40 hex digits of the commit the commands ran at; `platform`, the
kernel's name and the architecture; and `record`, the file's name. It holds no time of a check and
no pass or fail: a status stands in its record.

## Steps a factory can remove

Each row is a step that a factory does by hand today, the capability of the runtime that takes
it, and the kind of record that shows it. A factory's own check decides whether a step goes. A
step goes at wider use; at one live target a factory keeps it for the rollback.

| Step | The capability that takes it | Use | Record |
|---|---|---|---|
| A table of duties and their holders | an update's record: the duty's present holder once one is named, its authority version and, for each version, its holder and its cause. A duty has at most one holder at every moment, and it changes hands in one step of one record: of the answers of two parties that each believe they hold the duty, one counts, and one application opens, under one authority version; an application open when the duty moves is left to run with its entry `unknown`, and the next holder's answer opens another under the new version | wider use | local checks |
| The holder of each run, looked up by hand | a request addressed by scope and responsibility, resolved from a holders file | wider use | local checks |
| The fields of an incident | an update's record: its `open`, `answers` and `actions`; and a failed result's `failed_stage`. Who holds a duty, since when, by which cause, and what the update still waits for is one record, which the `record` command writes out while a worker runs, during the update and after it; `record` writes nothing where the read-out passes its size cap | wider use | local checks |
| A handoff typed by hand | the duty's deadline hands the duty to the successor; a transfer by one command: a holder answers with the version its instruction states, and an answer under any other number is kept in the record as refused, with the reason; a checkpoint at a safe pause is no part of `main` (issues 40 and 51) | wider use | recovery; local checks |
| A watch kept by hand on a deadline | the engine's timers, counted from the request's acceptance: the moment from which a silent holder's duty goes to its successor is set when the request is accepted, lies ahead of the request's own deadline, and is moved by no transfer; the handoff itself happens in the first workflow task at or behind that moment while the assignment is open, so it needs a worker that runs ahead of the request's deadline | wider use | recovery |
| A look at the target by hand ahead of a retry | a read of the target ahead of a retry, no part of `main` (issue 30) | wider use | none yet |
| A check by hand that a former holder's late action did nothing | the refusal at the target: the target admits by version, and an action under a lower version than the one it stored ends refused there, with the target left as it was | wider use | local checks |
