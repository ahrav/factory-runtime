# Adoption

The runtime authorizes none of its own uses: an adopting factory's own check decides each one.
This document states which evidence a release supplies and who supplies the rest, and no reading
of a factory's check.

## The uses

In order, each with the kinds of evidence it rests on:

1. The existing factory alone: none.
2. Observe: local checks, recovery, rollback and budgets.
3. One live target: observation, rollback rehearsal and target authorization.
4. Wider use: a live update, a steward's acceptance and target compatibility.

What a factory does in each, what the runtime touches, and which kinds its acts yield:

- The existing factory alone: the factory works its own path and runs no part of the runtime,
  which touches nothing; its acts yield no kind, and the kinds of observe are this repository's
  records.
- Observe: the factory runs the runtime on a local stack, the stack that `./check.sh` starts,
  beside its own path, which keeps each live target; the runtime touches that stack alone, and
  the factory's acts yield observation and target authorization for one live target. A factory
  that observes through the workshop adapter ([adapter/README.md](../adapter/README.md)) rests on
  local checks of the pinned runtime and of the adapter: the adapter's cases run in the same
  `cargo test` and `./check.sh` as the runtime's, so a record of local checks made at a commit that
  holds the adapter shows both, by cases that run that commit's own build or a stand-in under the
  pin's name; the whole path on a binary built from the tag was run by hand, as pull request 237
  shows. The record of v0.1.0 was made ahead of the adapter.
- One live target: the runtime updates one live target that the factory authorized; its acts
  yield a live update and a steward's acceptance for wider use.
- Wider use: the runtime updates more than one target; its acts yield no kind, since no use
  stands behind it.

Where a factory's own result names a capability, a runtime version, an adapter version and a
target, the adapter's version is the one at the head of `adapter/workshop.sh`, which
`sh adapter/workshop.sh version` prints with its pin.

A use rests on every kind of the uses ahead of it as well, and a use whose kinds are not all
recorded for a version is not reached for that version.

A reader holds a use to the kinds whose records this repository writes by the check that
`docs/RELEASING.md` gives under "The status", asked for the kinds of that use and of each use
ahead of it:

- the existing factory alone: `sh release/status.sh <version> <commit>`;
- observe: `sh release/status.sh <version> <commit> 'local checks' recovery rollback budgets`;
- one live target and wider use: the same with `'rollback rehearsal'` behind `budgets`.

The check ends at status 0 only where the project has not withdrawn the release and each kind
asked for has a record that stands, was made at the pinned commit and states no failed command. It
reads no line of a budget: one that reads over is the factory's to weigh.
It takes the five kinds alone whose records this repository writes. A factory holds the kinds that
it supplies to its own records, target compatibility has no record of this repository yet, and a
kind left out of the call is not met by that. For v0.1.0 the check ends at status 1 with
`mismatched` from observe on: the records of rollback, of budgets and of rollback rehearsal were
made at later commits of `main`, whose trees are not the release's. By that check v0.1.0 reaches
no use above the first, and a release reaches a further one only where each record that it rests on
was made at the commit that the release's tag names and states no failed command.

## The kinds of evidence

| Kind | Who supplies it | Its record for v0.1.0 |
|---|---|---|
| local checks | this repository | Its record shows the documented build and `./check.sh` at the release's commit, with their statuses and counts: `release/evidence/v0.1.0/checks.md`, from one run at 521b75be2114ac6b7b60acac5163492b9ddc075e, the release's commit, which the tag `v0.1.0` names: the clean checkout's line of `docs/RELEASING.md`, from an anonymous clone. A stranger runs that line again as the record's `Run it again` has it, and compares each status, the counts and, on the record's platform with its two compilers, the binary's sum. On the record alone rest the platform of its run, that its clone was anonymous, and the clean checkout's record that it restates from issue 45 |
| recovery | this repository | Its record shows how an update ends behind a silent owner, a late worker and a stopped one: `release/evidence/v0.1.0/recovery.md`, from the same run at 521b75be2114ac6b7b60acac5163492b9ddc075e, the release's commit: three of the stack's cases, by their tests' names, in which the owner does not answer, a worker starts late and a worker is stopped, each with its end. A stranger runs the same line again, and reads the three cases' lines in its output and their source at that commit. On the record alone rest the platform of its run and that its clone was anonymous |
| rollback | this repository | Its record shows the replay's stage carrying one update between two builds of the runtime, each way, with its history replayed, once for a commit of `main` with its first parent and once for that commit with the release's build: `release/evidence/v0.1.0/rollback.md`, from two runs of `./check.sh` at d02db250bcf01ad2d94ece084b13c55b9a2998bf, a commit of `main` behind the tag and not the release's. A stranger runs both commands again at that commit as the record's `Run it again` has it, and compares each status, the counts and the replay case's line; the section "Replay across two builds" of `docs/VERIFICATION.md` says what a pass shows. On the record alone rest the platform of its runs and that its clone was anonymous |
| budgets | this repository | Its record shows the workload's figures read against the budget of `docs/PERFORMANCE.md`, each line within or over its working value, and no figure; one line reads over, the worker's CPU time for each verified completion, in each of the 5 runs: `release/evidence/v0.1.0/budgets.md`, from one run each of `./bench.sh` and `./bench.sh --scenario idle` at d02db250bcf01ad2d94ece084b13c55b9a2998bf, a commit of `main` behind the tag and not the release's. A stranger runs both commands again at that commit on a host of 16 cores as the record's `Run it again` has it, and compares each status, the counts and its own figures with the budget's lines. On the record alone rest the platform of its runs, that its clone was anonymous and the readings of its own figures, whose reports stand in the body of pull request 164 |
| rollback rehearsal | this repository | Its record shows one update moved between two builds' workers by a transfer, each way, with one change of the target and a former holder's late action refused there: `release/evidence/v0.1.0/rehearsal.md`, from a run of `./check.sh` at b9bd833e5e53551408383d580d0f9691551472d4, a commit behind the tag and not the release's; no build of v0.1.0 is in its pair, and the two builds' sources are equal. The record states a first run beside it, which failed by a timed case of the workload's tests with this kind's case passed. A stranger runs the command again at that commit as the record's `Run it again` has it, and compares its status, the counts, the stage's line on equal sources and the case's line; the section "The cutover and the rollback rehearsed" of `docs/VERIFICATION.md` says what a pass shows. On the record alone rest the platform of its runs and the first run |
| observation | the factory | `pending`: it needs a live target and the factory's own acts, those of observe |
| target authorization | the factory | `pending`: it needs a live target and the factory's own acts, those of observe |
| a live update | the factory | `pending`: it needs a live target and the factory's own acts, those of one live target |
| a steward's acceptance | the factory | `pending`: it needs a live target and the factory's own acts, those of one live target |
| target compatibility | this repository | `pending`: the adapter stands in the tree, `adapter/workshop.sh`; the adapter of version 0.1.0 is pinned to `v0.1.0`, and `sh adapter/workshop.sh version` prints the pin of the tree at hand. A record of this kind still waits for a live target |

A kind's record is a file under `release/evidence/v<version>/`, named by its row in that
directory's table; the table above then gives its path, the commit of its runs and whether that
commit is the release's. Each kind's command, with what decides it, stands in
`docs/RELEASING.md` under "Each kind's command". For local checks and recovery it is the clean
checkout's line ("Behind the landing", step 1, whole): a stranger runs it again at the record's
commit, on the README's prerequisites at the commit the record names, and compares its own statuses,
counts and binary's sum with the record's. A release's records name their database's major, which
can be another than the one that `main` asks for today; how a host that holds another major takes
it stands in `docs/VERSIONS.md` under "The PostgreSQL major". What rests on the record alone: the
platform of the record's own run, that
its clone was anonymous, and that run's statuses. The table, `records.tsv`, is tab-separated under
a first line of its column names, a row a record: `kind`, one of the five kinds whose records this
repository writes (local checks, recovery, rollback, budgets and rollback rehearsal); `version`,
the release's; `commit`, the 40 hex digits of the commit the commands ran at; `platform`, the
two words that `uname -s` and `uname -m` print on the run's host, one space between, as
`Linux aarch64` for Linux on arm64 and `Linux x86_64` for Linux on amd64, the two platforms that
the README, the notes and `docs/VERSIONS.md` name so (`linux_arm64` and `linux_amd64` in the
server's archives); and `record`, the file's name. It holds no time of a check and
no pass or fail: a status stands in its record, under `Commands` in the form `docs/RELEASING.md`
states. The table above is of the newest release whose records stand. A kind has a record for that
release only where the version's `records.tsv` holds its row and this
document's row of that kind names that record's path; where one is missing or the two name
different paths, a reader takes the kind as having no record. For an earlier release a kind has a
record where that release's `records.tsv` on `main` names it, and the reader's check that
`docs/RELEASING.md` gives under "The status" is the word on it.

A record and its row state a run at a commit, and nothing of a later day. What the project states
of a release today, `current` or `withdrawn`, stands on `main` in `release/status.tsv`, and is read
there behind a fetch by the check that `docs/RELEASING.md` gives under "The status", asked for the
kinds the use rests on, by its call under "The uses".

## Steps a factory can remove

Each row is a step that a factory does by hand today, the capability of the runtime that takes
it, and the kind of record that shows it. A factory's own check decides whether a step goes. A
step goes at wider use; at one live target a factory keeps it for its own rollback, the factory's
move back to its existing path, which the kind rollback does not show.

| Step | The capability that takes it | Use | Record |
|---|---|---|---|
| A table of duties and their holders | an update's record: the duty's present holder once one is named, its authority version and, for each version, its holder where it has one and its cause. A duty has at most one holder at every moment, and it changes hands in one step of one record: of the answers of two parties that each believe they hold the duty, one counts under one authority version, and the other opens no application. An application open when the duty moves is left to run with its entry `unknown`. In the release v0.1.0 the next holder's answer then opens another under the new version, and one application opens under one version. On `main` behind the tag (issue 30) the verifier reads the target behind the new version's install, an application opens behind one of failed or unknown end only where a read found the change absent (`tests/stack/transfer.rs`, the case of a transfer in one task with the application's end), and the version that an update's close takes has the cause `close` and no holder | wider use | local checks, `release/evidence/v0.1.0/checks.md` |
| The holder of each run, looked up by hand | a request with no pair, addressed by scope and responsibility and resolved from the worker's holders file; a pair the request names comes first and holds the duty at the acceptance, whatever a holders file says | wider use | local checks, `release/evidence/v0.1.0/checks.md` |
| The fields of an incident | an update's record: its `open`, `answers` and `actions`; and a failed result's `failed_stage`. Who holds a duty, since when, by which cause, and what the update still waits for is one record, which the `record` command writes out while a worker runs, during the update and after it; `record` writes nothing where the read-out passes its size cap | wider use | local checks, `release/evidence/v0.1.0/checks.md` |
| A handoff typed by hand | the duty's deadline hands the duty to the successor where the first workflow task at or behind it finds the assignment open under another holder than the successor, as the row below states; a transfer by one command: a holder answers with the version its instruction states, and an answer under any other number is refused, and the record keeps the last 3 such of its holder's name with the reason; and a checkpoint at a safe pause, which the release v0.1.0 does not hold and `main` holds behind the tag (issues 40 and 51): `export` writes a duty's record and the files it names as one checkpoint where the duty stands at a safe pause and refuses it elsewhere, and `next` names the next safe action of a checkpoint, as `docs/MIGRATION.md` states both (`tests/stack/export.rs`, the case of an export at each safe pause) | wider use | recovery, `release/evidence/v0.1.0/recovery.md`; local checks, `release/evidence/v0.1.0/checks.md`; of the checkpoint, none of v0.1.0 |
| A watch kept by hand on a deadline | the engine's timers, counted from the request's acceptance: the moment from which a silent holder's duty goes to its successor is set when the request is accepted, lies ahead of the request's own deadline, and is moved by no transfer. That deadline is read once, by the first workflow task at or behind it that finds the duty assigned, which hands the duty to the successor only where it finds the assignment open under another holder than the successor; where it finds an application or a verification open, the deadline hands nothing on afterwards, a transfer's new assignment included (the transitions' walk in `tests/transitions.rs`), and the request's own deadline still ends the update: in the release v0.1.0 by failing the stage that is open; on `main` behind the tag (issue 30) at once where no application started, and else, where the update ends over an open action or behind one whose end no read has settled, through the update's close, which takes a further version that no name holds, installs it at the target, reads the target and replies, the install and the read each in one attempt inside 5 seconds. So the handoff needs a worker that runs ahead of the request's deadline | wider use | recovery, `release/evidence/v0.1.0/recovery.md` |
| A look at the target by hand ahead of a retry | a read of the target ahead of a retry, which the release v0.1.0 does not hold and `main` holds behind the tag (issue 30): behind an application that failed or whose end is unknown, the verifier reads the target ahead of any further application, for a verifier that states `- found: present` or `- found: absent`, as the shipped example's does. A read that finds the change present completes the update with no second application, one that finds it absent alone lets a further application start, and one that finds neither is read again; a result that failed at `application` or `verification` states in `effect` what a read found, `applied` or `absent`, or `unread` (`tests/stack/effect.rs`, the cases of a delayed reply and of a crash behind the effect) | wider use | none of v0.1.0; of a change found present, behind the tag, rollback rehearsal, `release/evidence/v0.1.0/rehearsal.md` |
| A check by hand that a former holder's late action did nothing | the refusal at the target, for an applier that keeps the admitted version at the target and compares it with the stated one under the write's own lock, as the shipped example's `apply.sh` does: the runtime states the version in the holder's assignment and in the applier's instructions, of an application and of an install, and in none of the verifier's, and reads status 3 as a refusal, and an action under a lower version than the one stored ends refused there, with the target left as it was (`tests/stack/refusal.rs`, the case of a former holder's late action). A former version's application that was open when the duty moved and reached the target ahead of the new version's install reads `unknown` in the record. In the release v0.1.0 it is the factory's to look at. On `main` behind the tag (issue 30) the verifier reads the target behind that install, and a change it finds present completes the update with no second application; a result whose `effect` reads `unread` says nothing of the target, which is then the factory's to look at | wider use | local checks, `release/evidence/v0.1.0/checks.md` |
