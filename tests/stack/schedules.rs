//! The two schedules of docs/VERIFICATION.md, "The two transitions", which states each order,
//! its expected end and the order record by which a case proves it. A schedule waits by the
//! engine, by a gate file, for a process's end, or for its worker's stop as the operating system
//! reports it, inside the request's deadline from its start, and takes no made delay.

use super::effect::{completed_once, entries, entry, OWN_WORKER};
use super::record::read_out;
use super::replay::reset;
use super::*;
use list::Entry;
use serde_json::Value;

/// The request's deadline of both cases, in seconds, the bound of every wait of a case and of
/// its made applier: past the application's heartbeat timeout of 30 seconds, at which the engine
/// ends the application of schedule 2's killed worker, with the read behind it inside the
/// deadline.
const DEADLINE: u64 = 60;

/// The moment `until` as a made applier's shell reads it: hundredths of a second of the host's
/// uptime, which no change of the wall clock moves.
fn uptime_at(until: Instant) -> u64 {
    let uptime = fs::read_to_string("/proc/uptime").expect("the host's uptime");
    let now: f64 = (uptime.split(' ').next())
        .and_then(|seconds| seconds.parse().ok())
        .expect("the uptime in seconds");
    let left = until.saturating_duration_since(Instant::now());
    ((now + left.as_secs_f64()) * 100.0) as u64
}

/// The shell's wait of a made applier for `condition` to succeed, inside the request's
/// deadline: the case writes the moment that deadline passes to the file `until` of its
/// directory ([`Case::bound`]), and a wait that reaches that moment, or reads none, as behind
/// the directory's removal, ends the applier at status 1.
fn wait_for(condition: &str) -> String {
    format!(
        "until {condition}; do
    read -r up rest </proc/uptime
    [ \"${{up%.*}}${{up#*.}}\" -lt \"$(cat until)\" ] || exit 1
    sleep 0.1
done
"
    )
}

/// The bound of [`wait_for`]: a wait whose condition never holds ends at status 1 at the moment
/// the case wrote, and at once where the case wrote none. Rejects a wait that counts a budget
/// of its own from its start, which would run on for [`DEADLINE`] seconds here.
#[test]
fn a_made_appliers_wait_ends_at_the_moment_the_case_wrote() {
    let dir = TempDir::new();
    let script = format!("{}echo met\n", wait_for("[ -e never ]"));
    let wait = || {
        let started = Instant::now();
        let shell = std::process::Command::new("sh")
            .args(["-c", &script])
            .current_dir(dir.path())
            .output()
            .expect("run the wait");
        (shell.status.code(), shell.stdout, started.elapsed())
    };
    let (status, said, took) = wait();
    assert_eq!((status, said.as_slice()), (Some(1), &b""[..]), "no moment");
    assert!(took < Duration::from_secs(1), "no moment: {took:?}");
    let bound = Duration::from_millis(500);
    let until = uptime_at(Instant::now() + bound);
    dir.write("until", &format!("{until}\n"));
    let (status, said, took) = wait();
    assert_eq!((status, said.as_slice()), (Some(1), &b""[..]), "a moment");
    assert!(
        took >= bound - POLL && took < bound + Duration::from_secs(2),
        "the wait took {took:?} against {bound:?}"
    );
}

/// A made applier: it notes in the order record that it runs under its instruction's kind and
/// version, waits for the case's gate of that kind and version, runs the shipped applier and
/// notes how it ended. So an install waits ahead of the shipped applier's lock, compare and
/// store.
fn gated() -> String {
    let gate = wait_for("[ -e \"gate-$kind-$version\" ]");
    format!(
        "#!/bin/sh
set -u
version=$(sed -n 's/^- authority: //p' \"$1\")
kind=apply
[ -n \"$(sed -n 's/^- change: //p' \"$1\")\" ] || kind=install
echo \"$kind $version waits\" >>order
{gate}status=0
sh apply.sh \"$@\" || status=$?
echo \"$kind $version ended $status\" >>order
exit \"$status\"
"
    )
}

/// A made applier: it records its process id, appends the line with no look, writes its
/// evidence and notes it, then, once, stops its worker (SIGSTOP) by [`OWN_WORKER`],
/// waits until each of the worker's threads reads stopped, notes it and ends. Without that wait
/// the worker could still see its applier end, since kill(2) returns ahead of the stop.
fn stopping() -> String {
    let stop = wait_for("stopped");
    format!(
        "#!/bin/sh
set -eu
echo \"$$\" >applier.pid
field() {{ sed -n \"s/^- $1: //p\" \"$2\"; }}
printf -- '- %s (request %s)\\n' \"$(field change \"$1\")\" \"$(field request \"$1\")\" \\
    >>\"$(field target \"$1\")/dashboard.md\"
printf '# Application\\n\\nAppended the line.\\n' >\"$2\"
echo \"apply $(field authority \"$1\") appended\" >>order
[ ! -e stopped ] || exit 0
{OWN_WORKER}own_worker
: >stopped
kill -STOP \"$worker\"
stopped() {{
    for stat in /proc/\"$worker\"/task/*/stat; do
        case $(sed 's/^.*) //' \"$stat\") in T*) ;; *) return 1 ;; esac
    done
}}
{stop}echo \"apply stopped its worker\" >>order
"
    )
}

/// Schedule 1's order: the owner's application waits ahead of its write; a transfer moves the
/// duty; the install of version 2 waits ahead of its compare and store; the application writes
/// under version 1; the install stores and returns.
const FORMER_WRITE: [&str; 7] = [
    "apply 1 waits",
    "transfer",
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
    /// Writes for the made applier the moment `until` passes, which bounds each wait of its
    /// shell ([`wait_for`]).
    fn bound(&self, until: Instant) {
        self.dir.write("until", &format!("{}\n", uptime_at(until)));
    }

    /// Writes `line` to the order record, in one write.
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

    /// Waits until the order record holds as many whole lines as `expected`, and holds that
    /// they are `expected`: another order fails as "order not held", and fewer lines at `until`
    /// as a gate not met.
    async fn order(&self, expected: &[&str], until: Instant) {
        loop {
            let text = fs::read_to_string(self.path("order")).unwrap_or_default();
            let whole = &text[..text.rfind('\n').map_or(0, |end| end + 1)];
            let read: Vec<&str> = whole.lines().collect();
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

    /// Holds that the list of the history of `id`, read inside `until`, holds `named` in this
    /// order, with other entries between them; another order fails as "order not held".
    async fn listed(&self, id: &str, named: &[Entry], until: Instant) {
        let history = within("the history", until, driver::history(self, id)).await;
        let rows = list::rows(&history);
        let read = list::list(&rows).unwrap_or_else(|broken| panic!("{broken}"));
        let mut rest = read.iter();
        let held = named.iter().all(|entry| rest.any(|listed| listed == entry));
        assert!(
            held,
            "order not held: the list holds no {named:?} in this order: {read:?}"
        );
    }
}

/// Awaits `call`, an answer of the engine that the schedule asks for, inside the request's
/// deadline: one that has not come at `until` fails the case as a gate not met, by `name`.
async fn within<T>(name: &str, until: Instant, call: impl std::future::Future<Output = T>) -> T {
    let until = tokio::time::Instant::from_std(until);
    match tokio::time::timeout_at(until, call).await {
        Ok(answer) => answer,
        Err(_) => panic!("a gate not met: {name} did not come inside the request's deadline"),
    }
}

/// The bound of [`within`]: an answer that never comes fails as a gate not met at the deadline,
/// and the wait ends there. Rejects a schedule that awaits the engine with no bound.
#[tokio::test]
#[should_panic(expected = "a gate not met: the history did not come inside the request's deadline")]
async fn an_answer_of_the_engine_that_does_not_come_fails_at_the_deadline() {
    let until = Instant::now() + POLL;
    let never = within("the history", until, std::future::pending::<()>());
    // A wait with no bound ends here, behind the deadline, with no failure of its own.
    let _ = tokio::time::timeout(POLL * 20, never).await;
}

/// Waits until the operating system states that the process `pid` has ended: no process stands
/// at the id, or a zombie that its parent has not reaped. Another error of the read is read
/// again.
async fn ended(pid: &str, until: Instant) {
    loop {
        match fs::read_to_string(format!("/proc/{pid}/stat")) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Ok(stat)
                if stat
                    .rsplit_once(") ")
                    .is_some_and(|(_, s)| s.starts_with('Z')) =>
            {
                return
            }
            _ => {}
        }
        assert!(
            Instant::now() < until,
            "a gate not met: the process {pid} runs on"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// The list's entry of the schedule of the workflow's activity `activity`.
fn activity<A: ActivityDefinition>(activity: A) -> Entry {
    Entry::Activity(ActivityDefinition::name(&activity).to_string())
}

/// Holds, in `events`, a history, that the successor's work waits for the install of
/// `version`, the one the transfer took: behind the accepted update `update`, an install of
/// that version scheduled there returns, by its first attempt or by a later one, ahead of
/// every laying under that version and every read of the history, those scheduled ahead of
/// the acceptance among them, and the history holds a read: schedule 1 starts no read ahead
/// of its transfer. A laying or an install whose input names another version is neither:
/// a former holder's laying may stand behind the acceptance. Another order fails as "order
/// not held".
fn behind_the_install(events: &[HistoryEvent], update: &str, version: u64) -> Result<(), String> {
    // Whether `event` schedules `activity`, with the version its input names where it names one.
    let under = |event: &HistoryEvent, activity: &str| match &event.attributes {
        Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled))
            if (scheduled.activity_type.as_ref()).is_some_and(|kind| kind.name == activity) =>
        {
            let input = scheduled.input.as_ref().and_then(|i| i.payloads.first());
            let input = input.and_then(|i| serde_json::from_slice::<Value>(&i.data).ok());
            Some(input.and_then(|i| i["version"].as_u64()))
        }
        _ => None,
    };
    let named = |event: &HistoryEvent, activity: &str| under(event, activity).is_some();
    let versioned =
        |event: &HistoryEvent, activity: &str| under(event, activity) == Some(Some(version));
    let [lay, install, verify] = [
        ActivityDefinition::name(&Activities::assign),
        ActivityDefinition::name(&Activities::install),
        ActivityDefinition::name(&Activities::verify),
    ]
    .map(|name| name.to_string());
    let accepted = events.iter().find(|e| match &e.attributes {
        Some(Attributes::WorkflowExecutionUpdateAcceptedEventAttributes(accepted)) => {
            let meta = accepted
                .accepted_request
                .as_ref()
                .and_then(|r| r.meta.as_ref());
            meta.is_some_and(|meta| meta.update_id == update)
        }
        _ => false,
    });
    let accepted = accepted.ok_or(format!("order not held: no accepted update {update}"))?;
    let behind: Vec<&HistoryEvent> = (events.iter())
        .filter(|e| e.event_id > accepted.event_id)
        .collect();
    let installs: Vec<i64> = (behind.iter())
        .filter(|e| versioned(e, &install))
        .map(|e| e.event_id)
        .collect();
    if installs.is_empty() {
        return Err("order not held: no install behind the transfer".to_owned());
    }
    let returned = events.iter().find(|e| match &e.attributes {
        Some(Attributes::ActivityTaskCompletedEventAttributes(completed)) => {
            installs.contains(&completed.scheduled_event_id)
        }
        _ => false,
    });
    let returned = returned.ok_or("order not held: the install did not return")?;
    let work: Vec<&HistoryEvent> = (events.iter())
        .filter(|e| versioned(e, &lay) || named(e, &verify))
        .collect();
    if !work.iter().any(|e| named(e, &verify)) {
        return Err("order not held: no read in the history".to_owned());
    }
    match work.iter().all(|e| e.event_id > returned.event_id) {
        true => Ok(()),
        false => Err("order not held: a laying or a read ahead of the install's return".to_owned()),
    }
}

/// The events of a history written by hand, for the rule of [`behind_the_install`]: an accepted
/// update, an activity's schedule and an activity's completion, each with its event id.
mod written {
    use super::*;
    use temporalio_common::protos::temporal::api::common::v1::{ActivityType, Payload, Payloads};
    use temporalio_common::protos::temporal::api::history::v1::{
        ActivityTaskCompletedEventAttributes, ActivityTaskScheduledEventAttributes,
        WorkflowExecutionUpdateAcceptedEventAttributes,
    };
    use temporalio_common::protos::temporal::api::update::v1::{Meta, Request};

    fn event(event_id: i64, kind: EventType, attributes: Attributes) -> HistoryEvent {
        HistoryEvent {
            event_id,
            event_type: kind as i32,
            attributes: Some(attributes),
            ..Default::default()
        }
    }

    pub fn accepted(event_id: i64, update: &str) -> HistoryEvent {
        let meta = Meta {
            update_id: update.to_owned(),
            ..Default::default()
        };
        let accepted = WorkflowExecutionUpdateAcceptedEventAttributes {
            accepted_request: Some(Request {
                meta: Some(meta),
                ..Default::default()
            }),
            ..Default::default()
        };
        let attributes = Attributes::WorkflowExecutionUpdateAcceptedEventAttributes(accepted);
        event(
            event_id,
            EventType::WorkflowExecutionUpdateAccepted,
            attributes,
        )
    }

    pub fn scheduled(event_id: i64, activity: &str) -> HistoryEvent {
        schedule(event_id, activity, None)
    }

    /// The schedule of `activity` whose input names `version`.
    pub fn under(event_id: i64, activity: &str, version: u64) -> HistoryEvent {
        let input = serde_json::json!({ "version": version }).to_string();
        let payload = Payload {
            data: input.into_bytes(),
            ..Default::default()
        };
        let input = Payloads {
            payloads: vec![payload],
        };
        schedule(event_id, activity, Some(input))
    }

    fn schedule(event_id: i64, activity: &str, input: Option<Payloads>) -> HistoryEvent {
        let scheduled = ActivityTaskScheduledEventAttributes {
            activity_type: Some(ActivityType {
                name: format!("Activities::{activity}"),
            }),
            input,
            ..Default::default()
        };
        let attributes = Attributes::ActivityTaskScheduledEventAttributes(scheduled);
        event(event_id, EventType::ActivityTaskScheduled, attributes)
    }

    pub fn completed(event_id: i64, scheduled_event_id: i64) -> HistoryEvent {
        let completed = ActivityTaskCompletedEventAttributes {
            scheduled_event_id,
            ..Default::default()
        };
        let attributes = Attributes::ActivityTaskCompletedEventAttributes(completed);
        event(event_id, EventType::ActivityTaskCompleted, attributes)
    }
}

/// The rule of [`behind_the_install`] on histories written by hand, each with the end it
/// expects, word for word. Rejects a driver that dispatches the read, or the successor's
/// laying, between the install's schedule and its return; a check that asks one item of the
/// successor's work behind the return in place of every item; a check that takes another
/// activity's completion for the install's; a check that refuses an install whose first
/// attempt did not return and whose later one did (D4), or admits a read ahead of that return;
/// and a check that takes a laying or an install by its activity's name alone, which refuses a
/// former holder's laying behind the acceptance and admits a read behind another version's
/// install; and a check that reads the work behind the acceptance alone, which admits a read
/// or the successor's laying dispatched ahead of it.
#[test]
fn a_read_dispatched_ahead_of_the_installs_return_is_no_order_held() {
    use written::{accepted, completed, scheduled, under};
    let transfer = "transfer-1-kai";
    let early = "order not held: a laying or a read ahead of the install's return";
    let histories: [(&str, Vec<HistoryEvent>, Result<(), &str>); 14] = [
        (
            "a read ahead of the transfer's acceptance, then the order held",
            vec![
                scheduled(3, "verify"),
                accepted(5, transfer),
                under(6, "install", 2),
                completed(7, 6),
                under(8, "assign", 2),
                scheduled(9, "verify"),
            ],
            Err(early),
        ),
        (
            "a laying under the new version ahead of the transfer's acceptance",
            vec![
                under(3, "assign", 2),
                accepted(5, transfer),
                under(6, "install", 2),
                completed(7, 6),
                scheduled(8, "verify"),
            ],
            Err(early),
        ),
        (
            "the owner's laying under version 1 behind the acceptance, ahead of the return",
            vec![
                accepted(5, transfer),
                under(6, "assign", 1),
                under(7, "install", 2),
                completed(8, 7),
                under(9, "assign", 2),
                scheduled(10, "verify"),
            ],
            Ok(()),
        ),
        (
            "a read behind another version's install's return and ahead of the new version's",
            vec![
                accepted(5, transfer),
                under(6, "install", 3),
                under(7, "install", 2),
                completed(8, 6),
                scheduled(9, "verify"),
                completed(10, 7),
            ],
            Err(early),
        ),
        (
            "an install that returned by its second attempt, the work behind that return",
            vec![
                accepted(5, transfer),
                under(6, "install", 2),
                under(8, "install", 2),
                completed(9, 8),
                under(10, "assign", 2),
                scheduled(11, "verify"),
            ],
            Ok(()),
        ),
        (
            "a read between an install's first attempt and the return of its second",
            vec![
                accepted(5, transfer),
                under(6, "install", 2),
                scheduled(7, "verify"),
                under(8, "install", 2),
                completed(9, 8),
                under(10, "assign", 2),
            ],
            Err(early),
        ),
        (
            "the order held",
            vec![
                scheduled(3, "apply"),
                accepted(5, transfer),
                under(6, "install", 2),
                completed(7, 6),
                under(8, "assign", 2),
                scheduled(9, "verify"),
            ],
            Ok(()),
        ),
        (
            "a read dispatched ahead of the return, the laying behind it",
            vec![
                accepted(5, transfer),
                under(6, "install", 2),
                scheduled(7, "verify"),
                completed(8, 6),
                completed(9, 7),
                under(10, "assign", 2),
            ],
            Err(early),
        ),
        (
            "a laying dispatched ahead of the return, the read behind it",
            vec![
                accepted(5, transfer),
                under(6, "install", 2),
                under(7, "assign", 2),
                completed(8, 6),
                scheduled(9, "verify"),
            ],
            Err(early),
        ),
        (
            "a read behind the application's completion and ahead of the install's",
            vec![
                scheduled(3, "apply"),
                accepted(5, transfer),
                under(6, "install", 2),
                completed(7, 3),
                scheduled(8, "verify"),
                completed(9, 6),
            ],
            Err(early),
        ),
        (
            "no read",
            vec![
                accepted(5, transfer),
                under(6, "install", 2),
                completed(7, 6),
                under(8, "assign", 2),
            ],
            Err("order not held: no read in the history"),
        ),
        (
            "an install that did not return",
            vec![
                accepted(5, transfer),
                under(6, "install", 2),
                scheduled(7, "verify"),
            ],
            Err("order not held: the install did not return"),
        ),
        (
            "no install",
            vec![accepted(5, transfer), scheduled(6, "verify")],
            Err("order not held: no install behind the transfer"),
        ),
        (
            "another update",
            vec![
                accepted(5, "transfer-2-lin"),
                under(6, "install", 2),
                completed(7, 6),
                scheduled(8, "verify"),
            ],
            Err("order not held: no accepted update transfer-1-kai"),
        ),
    ];
    for (label, history, expected) in histories {
        let held = behind_the_install(&history, transfer, 2);
        assert_eq!(held, expected.map_err(str::to_owned), "{label}");
    }
}

/// Schedule 1, a former holder's write between a transfer and the install's store, in the order
/// of [`FORMER_WRITE`]. Expected, by the read ahead of a retry: `kai`'s instruction only behind
/// the install's return, one read that finds the change, no application under version 2,
/// `completed` in the owner's name with the line once, the first application's entry `unknown`
/// with its effect read as applied, and version 2 stored. Rejects a version the target learns
/// from the successor's first action, under which `kai`'s instruction comes with no install,
/// and a retry with no read.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_former_holders_write_between_a_transfer_and_the_installs_store_counts_once() {
    let id = "former-write";
    let case = Case::new(Some(&request(id, 20, DEADLINE)), Some(&gated())).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.bound(until);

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
        entry("apply", "unknown", "present"),
        entry("install", "completed", ""),
        entry("verify", "completed", "present"),
    ];
    assert_eq!(entries(&closed), ran, "{closed}");
    let actions = closed["actions"].as_array().expect("the actions");
    let versions: Vec<&Value> = actions.iter().map(|a| &a["version"]).collect();
    assert_eq!(versions, [1, 2, 2], "{closed}");
    let returned = &actions[1]["ended_at"];
    let laid = |i: &&Value| i["to"] == "kai" && i["at"].as_str() < returned.as_str();
    let early = closed["instructions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(laid);
    assert!(
        early.is_none(),
        "kai's instruction ahead of the install's return: {closed}"
    );
    let accepted = Entry::Event(EventType::WorkflowExecutionUpdateAccepted);
    let named = [
        activity(Activities::apply),
        accepted,
        activity(Activities::install),
        activity(Activities::verify),
    ];
    case.listed(id, &named, until).await;
    let history = within("the history", until, driver::history(&case, id)).await;
    behind_the_install(&history, "transfer-1-kai", 2).unwrap_or_else(|broken| panic!("{broken}"));
}

/// Schedule 2, the worker killed between an effect's end and its acknowledgement, with no
/// applier or verifier running, in the order of [`KILLED`]. Expected: one application, of
/// unknown end, a read that found the change, no second application, and `completed` with the
/// line once. Rejects a retry with no read, the engine's or the workflow's, which leaves the
/// line twice.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_worker_killed_between_an_effects_end_and_its_acknowledgement_reads_once() {
    let id = "killed-between";
    let mut case = Case::new(Some(&request(id, 20, DEADLINE)), Some(&stopping())).await;
    case.record_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.bound(until);

    case.instruction(id, "ada", until).await;
    case.send_answer(id, "ada", Some(1)).await;
    case.signalled("stopped", until).await;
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
    within("the sticky queue's reset", until, reset(&case, id)).await;
    case.note(KILLED[4]);
    case.start_worker();
    case.note(KILLED[5]);

    completed_once(&case, id, &mut request, until).await;
    case.order(&KILLED, until).await;
    let named = [
        activity(Activities::apply),
        Entry::Event(EventType::ActivityTaskTimedOut),
        activity(Activities::verify),
    ];
    case.listed(id, &named, until).await;
}
