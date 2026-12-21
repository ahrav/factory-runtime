//! The two schedules of docs/VERIFICATION.md, "The two transitions": the two orders of events
//! that no unit's case holds, each a named order with its expected end, held by gates and no
//! made delay. A schedule waits by the engine, by a gate file or for a process's end, inside the
//! request's deadline from its start.
//!
//! Each case keeps its own order record, the file `order` of its directory: the case writes each
//! gate it opens and each end it reads, and its made applier each step it takes, one line each,
//! in the order they happen. The case proves its order by that record and, beside it, by its
//! history's list (issue 38's reader), which holds the engine's events and no write at the
//! target, no compare or store and no process's end. Either one that holds another order fails
//! the case as "order not held"; a gate not met fails it inside its bound. Every other
//! expectation comes from the duty contract's D4 and D5 and from what a case reads at the
//! target, in the result file and in the record.

use super::record::read_out;
use super::replay::reset;
use super::*;
use list::Entry;
use serde_json::Value;

/// A made applier: it notes in the order record that it runs under its instruction's kind and
/// version, waits for the case's gate of that kind and version, runs the shipped applier and
/// notes how it ended. So an install waits ahead of the shipped applier's lock, compare and
/// store. A gate not met in 30 seconds, the cases' request deadline, ends it at status 1.
const GATED: &str = r#"#!/bin/sh
set -u
version=$(sed -n 's/^- authority: //p' "$1")
kind=apply
[ -n "$(sed -n 's/^- change: //p' "$1")" ] || kind=install
echo "$kind $version waits" >>order
tenths=0
until [ -e "gate-$kind-$version" ]; do
    tenths=$((tenths + 1))
    [ "$tenths" -le 300 ] || exit 1
    sleep 0.1
done
status=0
sh apply.sh "$@" || status=$?
echo "$kind $version ended $status" >>order
exit "$status"
"#;

/// A made applier: it records its process id, appends the line with no look, writes its
/// evidence and notes it, then, once, stops its worker (SIGSTOP) by the id the case recorded,
/// waits until each of the worker's threads reads stopped, notes it and ends.
const STOPPING: &str = r#"#!/bin/sh
set -eu
echo "$$" >applier.pid
field() { sed -n "s/^- $1: //p" "$2"; }
printf -- '- %s (request %s)\n' "$(field change "$1")" "$(field request "$1")" \
    >>"$(field target "$1")/dashboard.md"
printf '# Application\n\nAppended the line.\n' >"$2"
echo "apply $(field authority "$1") appended" >>order
[ ! -e stopped ] || exit 0
: >stopped
worker=$(cat worker.pid)
kill -STOP "$worker"
stopped() {
    for stat in /proc/"$worker"/task/*/stat; do
        case $(sed 's/^.*) //' "$stat") in T*) ;; *) return 1 ;; esac
    done
}
tenths=0
until stopped; do
    tenths=$((tenths + 1))
    [ "$tenths" -le 300 ] || exit 1
    sleep 0.1
done
echo "apply stopped its worker" >>order
"#;

/// Schedule 1's order: the owner's application waits ahead of its write; a transfer moves the
/// duty; the install of version 2 waits ahead of its compare and store; the application writes
/// under version 1; the install stores and returns.
const FORMER_WRITE: [&str; 7] = [
    "apply 1 waits",
    "gate transfer",
    "install 2 waits",
    "gate apply 1",
    "apply 1 ended 0",
    "gate install 2",
    "install 2 ended 0",
];

/// Schedule 2's order: the application appends and stops its worker; the case reads that the
/// applier's process has ended, kills the worker, reads that it is gone, resets the sticky task
/// queue and starts a second worker.
const KILLED: [&str; 6] = [
    "apply 1 appended",
    "apply stopped its worker",
    "the applier ended",
    "the worker gone",
    "the sticky queue reset",
    "a second worker started",
];

impl Case {
    /// Writes `line` to the order record.
    fn note(&self, line: &str) {
        let mut file = (fs::OpenOptions::new().create(true).append(true))
            .open(self.path("order"))
            .expect("open the order record");
        std::io::Write::write_all(&mut file, format!("{line}\n").as_bytes()).expect("note");
    }

    /// Notes the gate `name` and opens it.
    fn open_gate(&self, name: &str) {
        self.note(&format!("gate {name}"));
        self.dir
            .write(&format!("gate-{}", name.replace(' ', "-")), "");
    }

    /// Waits until the order record holds as many lines as `expected`, and holds that they are
    /// `expected`: another order fails as "order not held", and fewer lines at `until` as a gate
    /// not met.
    async fn order(&self, expected: &[&str], until: Instant) {
        loop {
            let text = fs::read_to_string(self.path("order")).unwrap_or_default();
            let read: Vec<&str> = text.lines().collect();
            if read.len() >= expected.len() {
                assert_eq!(read, expected, "order not held");
                return;
            }
            assert!(
                Instant::now() < until,
                "a gate not met: the order record holds {read:?}"
            );
            tokio::time::sleep(POLL).await;
        }
    }

    /// Holds that the list of the history of `id` holds `named` in this order, with other
    /// entries between them; another order fails as "order not held".
    async fn listed(&self, id: &str, named: &[Entry]) {
        let rows = list::rows(&driver::history(self, id).await);
        let read = list::list(&rows).unwrap_or_else(|broken| panic!("{broken}"));
        let mut rest = read.iter();
        let held = named.iter().all(|entry| rest.any(|listed| listed == entry));
        assert!(
            held,
            "order not held: the list holds no {named:?} in this order: {read:?}"
        );
    }
}

/// Waits until the operating system states that the process `pid` has ended: no process stands
/// at the id, or a zombie that its parent has not reaped.
async fn ended(pid: &str, until: Instant) {
    loop {
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return;
        };
        if stat
            .rsplit_once(") ")
            .is_some_and(|(_, state)| state.starts_with('Z'))
        {
            return;
        }
        assert!(
            Instant::now() < until,
            "a gate not met: the process {pid} runs on"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// The actions of a read-out as `(kind, version, outcome, found)`, `found` empty where it states
/// none.
fn actions(out: &Value) -> Vec<(String, u64, String, String)> {
    let text = |entry: &Value, name: &str| entry[name].as_str().unwrap_or_default().to_owned();
    (out["actions"].as_array().into_iter().flatten())
        .map(|a| {
            let version = a["version"].as_u64().unwrap_or_default();
            (
                text(a, "kind"),
                version,
                text(a, "outcome"),
                text(a, "found"),
            )
        })
        .collect()
}

fn action(kind: &str, version: u64, outcome: &str, found: &str) -> (String, u64, String, String) {
    (
        kind.to_owned(),
        version,
        outcome.to_owned(),
        found.to_owned(),
    )
}

/// The list's entry of the schedule of the workflow's activity `name`.
fn activity(name: &str) -> Entry {
    Entry::Activity(format!("Activities::{name}"))
}

/// Schedule 1, a former holder's write between a transfer and the install's store: the owner
/// answers, and its application waits ahead of its write; `transfer` moves the duty to `kai`; the
/// install of version 2 waits ahead of its compare and store, outside the target's lock; the
/// application writes, admitted under version 1; the install stores and returns. Expected, by the
/// read ahead of a retry: `kai`'s instruction only behind the install's return, one read that
/// finds the change, no application under version 2, `completed` in the owner's name with the
/// line once, the first application's entry `unknown` with its effect read as applied, and
/// version 2 stored. Rejects a version the target learns from the successor's first action,
/// under which `kai`'s instruction comes with no install, and a retry with no read.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_former_holders_write_between_a_transfer_and_the_installs_store_counts_once() {
    let id = "former-write";
    let case = Case::new(Some(&request(id, 20, 30)), Some(GATED)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    case.answer_as(id, "ada", 1, until).await;
    case.order(&FORMER_WRITE[..1], until).await;
    case.note(FORMER_WRITE[1]);
    let status = case.transfer(id, "kai", 1).wait(until).await;
    let said = case.said("kai");
    assert!(status.success(), "transfer ended with {status}: {said}");
    case.order(&FORMER_WRITE[..3], until).await;
    case.open_gate("apply 1");
    case.order(&FORMER_WRITE[..5], until).await;
    let kai = case.path(&format!("assignments/kai/{id}.md"));
    assert!(
        !kai.exists(),
        "kai's instruction stands ahead of the install's return"
    );
    case.open_gate("install 2");
    case.order(&FORMER_WRITE, until).await;

    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    case.order(&FORMER_WRITE, until).await;
    let install = case.path(&format!("runs/{id}/install/attempt-1/evidence.md"));
    let time = |path: &Path| fs::metadata(path).and_then(|m| m.modified()).ok();
    assert!(
        time(&kai).is_none_or(|laid| Some(laid) >= time(&install)),
        "kai's instruction stands ahead of the install's evidence"
    );
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let stored = fs::read_to_string(case.path(&format!("dashboard/{id}.authority")));
    assert_eq!(
        stored.ok().as_deref(),
        Some("2\n"),
        "the target stores another version"
    );
    let evidence = case.path(&format!("runs/{id}/apply/attempt-1/evidence.md"));
    let written = fs::read_to_string(evidence).unwrap_or_default();
    assert!(
        written.contains("Appended this line"),
        "no write under version 1: {written}"
    );
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let ran = [
        action("apply", 1, "unknown", "present"),
        action("install", 2, "completed", ""),
        action("verify", 2, "completed", "present"),
    ];
    assert_eq!(actions(&closed), ran, "{closed}");
    let accepted = Entry::Event(EventType::WorkflowExecutionUpdateAccepted);
    let named = [
        activity("apply"),
        accepted,
        activity("install"),
        activity("verify"),
    ];
    case.listed(id, &named).await;
}

/// Schedule 2, the worker killed between an effect's end and its acknowledgement, with no
/// applier or verifier running: the made applier appends the line with no look, writes its
/// evidence, stops its worker and ends; the case reads from the operating system that the
/// applier's process has ended, kills the worker, reads that it is gone, resets the sticky task
/// queue and starts a second worker. Expected: one application, of unknown end, a read that
/// found the change, no second application, and `completed` with the line once. Rejects a retry
/// with no read, the engine's or the workflow's, which leaves the line twice.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_worker_killed_between_an_effects_end_and_its_acknowledgement_reads_once() {
    let id = "killed-between";
    let mut case = Case::new(Some(&request(id, 20, 30)), Some(STOPPING)).await;
    let worker = case.worker.as_ref().expect("a worker runs").child.id();
    case.dir.write("worker.pid", &worker.to_string());
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    case.answer_as(id, "ada", 1, until).await;
    case.order(&KILLED[..2], until).await;
    let applier = fs::read_to_string(case.path("applier.pid")).expect("the applier's id");
    ended(applier.trim(), until).await;
    case.note(KILLED[2]);
    let verify = case.path(&format!("runs/{id}/verify"));
    assert!(!verify.exists(), "a read started ahead of the kill");
    let mut stopped = case.worker.take().expect("a worker runs");
    stopped.child.kill().expect("kill the worker");
    let status = stopped.wait(until).await;
    assert!(!status.success(), "the worker ended with {status}");
    case.note(KILLED[3]);
    reset(&case, id).await;
    case.note(KILLED[4]);
    case.start_worker();
    case.note(KILLED[5]);

    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    case.order(&KILLED, until).await;
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let ran = [
        action("apply", 1, "unknown", "present"),
        action("verify", 1, "completed", "present"),
    ];
    assert_eq!(actions(&closed), ran, "{closed}");
    let named = [
        activity("apply"),
        Entry::Event(EventType::ActivityTaskTimedOut),
        activity("verify"),
    ];
    case.listed(id, &named).await;
}
