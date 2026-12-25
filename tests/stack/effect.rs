//! The uncertain effect on the stack (the parent specification's D5 and D6, E1 and E2): a reply
//! that comes late behind a missed heartbeat, a worker killed behind the effect and ahead of its
//! acknowledgement, and the control, the request's deadline over an applier that writes later.
//! Each made applier appends its line with no look, so a second application leaves the line
//! twice. Every expectation comes from D5 and D6 and from what a case reads at the target, in
//! the result file and in the record; the cases read the result and the record as JSON.

use super::record::read_out;
use super::*;
use factory_runtime::update::rfc3339;
use serde_json::{json, Value};

/// The part of a made applier that names its worker: `own_worker` sets `worker` to the id in
/// `worker.pid` where that id and the start beside it, as [`Case::record_worker`] writes them, are
/// those of the process that started this applier and still runs at the
/// read; no shell closes the moment from that read to the signal. Where it is another, it
/// says so in `unsent`, on which [`Case::signalled`] fails, and ends the applier. The worker starts
/// an applier with no process between, and `/proc` names the parent that runs now, where a shell
/// keeps `$PPID` behind its parent's end.
pub(super) const OWN_WORKER: &str = r#"own_worker() {
    read -r worker began <worker.pid
    started=$(cut -d' ' -f22 "/proc/$worker/stat") parent=$(sed -n 's/^PPid:[[:space:]]*//p' "/proc/$$/status")
    [ "$worker $began" = "$parent $started" ] || {
        echo "no signal: worker.pid names $worker of start $began, not $started, and the applier's parent is $parent" >unsent
        exit 1
    }
}
"#;

/// A made applier: it appends the line with no look, writes its evidence, and then sends its
/// worker the signal `signal` once, by [`OWN_WORKER`].
fn signalling(signal: &str) -> String {
    format!(
        "#!/bin/sh
set -eu
field() {{ sed -n \"s/^- $1: //p\" \"$2\"; }}
target=$(field target \"$1\")
printf -- '- %s (request %s)\\n' \"$(field change \"$1\")\" \"$(field request \"$1\")\" \\
    >>\"$target/dashboard.md\"
printf '# Application\\n\\nAppended the line.\\n' >\"$2\"
{OWN_WORKER}[ -e signalled ] || {{ own_worker; : >signalled; kill -{signal} \"$worker\"; }}
"
    )
}

/// The control's one made delay: its applier waits this long ahead of an application's write.
const LATE: Duration = Duration::from_secs(17);

/// A made applier: it waits [`LATE`] ahead of an application, and then, under the lock of the
/// example's applier, compares the instruction's version with the stored one, refuses a lower
/// one at status 3, stores a higher one and appends the line with no look; an instruction with
/// no change is an install, which it runs at once.
fn late_applier() -> String {
    format!(
        "#!/bin/sh
set -eu
field() {{ sed -n \"s/^- $1: //p\" \"$2\"; }}
id=$(field request \"$1\") target=$(field target \"$1\")
change=$(field change \"$1\") authority=$(field authority \"$1\")
[ -z \"$change\" ] || sleep {late}
exec 9>>\"$target/dashboard.lock\"
flock 9
stored=$(cat \"$target/$id.authority\" 2>/dev/null || echo 0)
if [ \"$authority\" -lt \"$stored\" ]; then
    printf '# Refused\\n\\n- stated: %s\\n- stored: %s\\n' \"$authority\" \"$stored\" >\"$2\"
    exit 3
fi
printf '%s\\n' \"$authority\" >\"$target/$id.authority\"
[ -z \"$change\" ] || printf -- '- %s (request %s)\\n' \"$change\" \"$id\" >>\"$target/dashboard.md\"
printf '# Done\\n\\nUnder version %s.\\n' \"$authority\" >\"$2\"
",
        late = LATE.as_secs()
    )
}

/// How long the delayed reply's case holds its worker stopped: past the application's heartbeat
/// timeout of 30 seconds.
const RESUME_AFTER: Duration = Duration::from_secs(33);

impl Case {
    /// Writes the worker's process id and its start where the made appliers read them, by
    /// [`OWN_WORKER`].
    pub(super) fn record_worker(&self) {
        let worker = self.worker.as_ref().expect("a worker runs");
        self.dir.write("worker.pid", &worker.recorded());
    }

    /// Waits for `mark`, which a made applier makes ahead of its worker's signal, and fails the
    /// case at `until`, or by the applier's line where it sent none.
    pub(super) async fn signalled(&self, mark: &str, until: Instant) {
        while !self.path(mark).is_file() {
            let unsent = fs::read_to_string(self.path("unsent")).unwrap_or_default();
            assert_eq!(unsent, "", "the applier signalled no worker");
            assert!(Instant::now() < until, "{mark} is not there in time");
            tokio::time::sleep(POLL).await;
        }
    }
}

/// The actions of a read-out as `(kind, outcome, found)`, `found` empty where it states none.
pub(super) fn entries(out: &Value) -> Vec<[String; 3]> {
    let entries = out["actions"].as_array().map_or(&[][..], Vec::as_slice);
    let text = |entry: &Value, name: &str| entry[name].as_str().unwrap_or_default().to_owned();
    (entries.iter())
        .map(|a| ["kind", "outcome", "found"].map(|name| text(a, name)))
        .collect()
}

pub(super) fn entry(kind: &str, outcome: &str, found: &str) -> [String; 3] {
    [kind, outcome, found].map(str::to_owned)
}

/// The record's actions behind an application of unknown end that a read found present.
fn read_present() -> [[String; 3]; 2] {
    [
        entry("apply", "unknown", "present"),
        entry("verify", "completed", "present"),
    ]
}

/// Each install, application and read that the history of `id` scheduled, in order, by its kind
/// with the options it was scheduled under: `close` for one attempt inside 5 seconds from its
/// schedule, `action` for one attempt of 60 seconds from its start and none inside 5 seconds,
/// each under its heartbeat timeout, 30 seconds for an application and 3 for an install and a
/// read, and `other` for any other options.
async fn scheduled(case: &Case, id: &str) -> Vec<(&'static str, &'static str)> {
    let kinds = [
        ("install", ActivityDefinition::name(&Activities::install)),
        ("apply", ActivityDefinition::name(&Activities::apply)),
        ("verify", ActivityDefinition::name(&Activities::verify)),
    ];
    let options = |event: &HistoryEvent| {
        let (kind, _) = kinds.iter().find(|(_, name)| schedules(event, name))?;
        let Some(Attributes::ActivityTaskScheduledEventAttributes(s)) = &event.attributes else {
            return None;
        };
        let timeouts = [&s.schedule_to_close_timeout, &s.start_to_close_timeout];
        let [close, start] = timeouts.map(|t| t.as_ref().map(|t| t.seconds));
        let heartbeat = s.heartbeat_timeout.as_ref().map(|t| t.seconds);
        let beat = if *kind == "apply" { 30 } else { 3 };
        let once = heartbeat == Some(beat)
            && s.retry_policy.as_ref().map(|p| p.maximum_attempts) == Some(1);
        let bound = match (close, start) {
            (Some(5), _) if once => "close",
            (_, Some(60)) if once => "action",
            _ => "other",
        };
        Some((*kind, bound))
    };
    let events = super::driver::history(case, id).await;
    events.iter().filter_map(options).collect()
}

/// Holds that the update `id`, whose `request` ended at `until` at the latest, completed in the
/// owner's name with the line once and one result, and that its record holds one application of
/// unknown end and a read that found the change, whose evidence the result names; returns the
/// closed record.
pub(super) async fn completed_once(
    case: &Case,
    id: &str,
    request: &mut Process,
    until: Instant,
) -> Value {
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let closed = read_out(case, id, |out| out["state"] == "closed", until).await;
    assert_eq!(entries(&closed), read_present(), "{closed}");
    let evidence = closed["actions"][1]["evidence"].as_str().map(PathBuf::from);
    assert_eq!(result.evidence, evidence, "the result names another read");
    closed
}

/// Group 3, a delayed reply: the made applier appends the line, writes its evidence and stops
/// the worker's own process once; the case resumes it past the heartbeat timeout, so the
/// applier's report comes late. The application's entry ends `unknown` by its missed
/// heartbeat, as the record states it, the next action on the target is a read, which finds the
/// change present, and the update completes with the line once and one result. Rejects a retry
/// with no read, which leaves the line twice, and a heartbeat timeout that is not set, under
/// which the report comes back counted.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_delayed_reply_is_read_before_a_retry_and_completes_once() {
    let id = "delayed-reply";
    let case = Case::new(Some(&request(id, 20, 60)), Some(&signalling("STOP"))).await;
    case.record_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.signalled("signalled", until).await;
    tokio::time::sleep(RESUME_AFTER).await;
    let worker = case.worker.as_ref().expect("a worker runs");
    worker.signal(Signal::CONT);

    let closed = completed_once(&case, id, &mut request, until).await;
    assert_eq!(closed["actions"][0]["reason"], "it missed its heartbeat");
}

/// Group 4, the crash behind the effect: the made applier appends the line, writes its evidence
/// and kills its worker once, ahead of the application's acknowledgement, and a worker starts
/// again. The record holds one application, of unknown end, and a read that found the change,
/// and the update completes with the line once and one result. Rejects a retry with no read,
/// the engine's or the workflow's, which leaves the line twice.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_crash_behind_the_effect_is_read_before_a_retry_and_completes_once() {
    let id = "crash-behind-effect";
    let mut case = Case::new(Some(&request(id, 20, 60)), Some(&signalling("KILL"))).await;
    case.record_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.signalled("signalled", until).await;
    let worker = case.worker.as_mut().expect("a worker runs");
    let killed = worker.wait(until).await;
    assert!(!killed.success(), "the worker ended with {killed}");
    case.start_worker();

    completed_once(&case, id, &mut request, until).await;
}

/// Group 5, the control: the request's deadline of 6 seconds comes over an application whose
/// made applier waits [`LATE`] ahead of its write, behind the deadline and the close's two
/// bounds. The close takes the next version with no holder, installs it, reads the target and
/// replies: the update fails at `application` with `effect` `absent` and the evidence of the
/// close's read. The late applier is refused at its write, and the dashboard and the result
/// stand unchanged behind its end. The expectation holds where the close's install returned
/// ahead of the applier's write, which the case reads from the record and from the applier's
/// evidence; where the close's install returned behind that write, the case reports it and does
/// not count it for `absent`, and it still holds what either order gives: the update failed at
/// `application`, the close's read behind its returned install, and `applied` with the line
/// once, `absent` with the dashboard unchanged, or `unread`. A reply with no close or no install
/// returned fails it. The close's install and read are scheduled for one attempt inside 5
/// seconds, the application outside it for one attempt of 60, each under the heartbeat timeout.
/// Rejects a reply at the timer with no install, behind which the late
/// write lands, a read with no install, and options that ignore the close.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_deadline_over_a_late_applier_closes_and_states_the_effect_absent() {
    let id = "late-applier";
    let case = Case::new(Some(&request(id, 5, 6)), Some(&late_applier())).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + LATE;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    assert!(!status.success(), "request ended with {status}");
    let replied = fs::read_to_string(case.path("result.json")).expect("read the result");
    let late = format!("runs/{id}/apply/attempt-1/evidence.md");
    case.wait_for(&late, until).await;
    let late = case.path(&late);

    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let written = fs::metadata(&late).and_then(|m| m.modified());
    let written = rfc3339(written.expect("the late write's time"));
    let close = &closed["versions"][1];
    assert_eq!(
        close["cause"], "close",
        "no close ahead of the reply: {closed}"
    );
    assert!(
        close.get("holder").is_none(),
        "a name holds the close: {closed}"
    );
    let installed = close["installed_at"].as_str().unwrap_or_default();
    assert!(
        !installed.is_empty(),
        "the close's install did not return: {closed}"
    );
    let result: Value = serde_json::from_str(&replied).expect("the result is JSON");
    let failed = ["outcome", "failed_stage"].map(|name| result[name].clone());
    assert_eq!(failed, ["failed", "application"], "{result}");
    let steps = entries(&closed);
    let close_read = steps.len() == 3 && steps[1][..2] == ["install", "completed"];
    assert!(
        close_read && steps[2][0] == "verify",
        "no read of the close: {closed}"
    );
    let options = [
        ("apply", "action"),
        ("install", "close"),
        ("verify", "close"),
    ];
    assert_eq!(scheduled(&case, id).await, options, "{closed}");
    if installed > written.as_str() {
        eprintln!("the close's install returned behind the late write: not counted for absent");
        let target = match result["effect"].as_str() {
            Some("applied") => format!("{DASHBOARD}{}\n", line(id)),
            Some("absent") => DASHBOARD.to_owned(),
            effect => {
                assert_eq!(effect, Some("unread"), "{result}");
                case.dashboard()
            }
        };
        assert_eq!(
            case.dashboard(),
            target,
            "the target and the effect: {result}"
        );
        return;
    }
    assert_eq!(result["effect"], "absent", "{result}");
    let read = [
        entry("apply", "unknown", "absent"),
        entry("install", "completed", ""),
        entry("verify", "failed", "absent"),
    ];
    assert_eq!(entries(&closed), read, "{closed}");
    assert_eq!(result["evidence"], closed["actions"][2]["evidence"]);
    let refused = fs::read_to_string(&late).expect("read the late evidence");
    assert!(refused.contains("- stored: 2\n"), "{refused}");
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the late write changed the target"
    );
    let behind = fs::read_to_string(case.path("result.json")).expect("read the result");
    assert_eq!(behind, replied, "the result changed behind the late write");
    let read_at = closed["actions"][2]["ended_at"]
        .as_str()
        .unwrap_or_default();
    let taken = close["at"].as_str().unwrap_or_default();
    eprintln!("the close of {id}: taken at {taken}, installed at {installed}, read at {read_at}");
}

/// The made delay of an application that outlives its heartbeat timeout of 30 seconds.
const OUTLIVES: Duration = Duration::from_secs(32);

/// The most that two heartbeats of an application may stand apart in its case: the activity
/// heartbeats each second, where the SDK with no throttle of the worker's would hold each back
/// toward the timeout.
const BEATS_WITHIN: Duration = Duration::from_secs(2);

/// The moments at which the server recorded a heartbeat of an application of the update `id`,
/// each once and in order, read from the update's pending activities while `request` runs.
async fn heartbeats(case: &Case, id: &str, request: &mut Process) -> Vec<Duration> {
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
    let apply = ActivityDefinition::name(&Activities::apply);
    let mut beats: Vec<Duration> = Vec::new();
    while request.child.try_wait().expect("look at request").is_none() {
        let described = handle.describe(WorkflowDescribeOptions::default()).await;
        let pending = described.map(|d| d.raw_description.pending_activities);
        for activity in pending.unwrap_or_default() {
            let applies = activity
                .activity_type
                .is_some_and(|kind| kind.name == apply);
            let beat = activity.last_heartbeat_time.filter(|_| applies).map(|at| {
                let nanos = u32::try_from(at.nanos).expect("a time's nanoseconds");
                Duration::new(u64::try_from(at.seconds).expect("a time"), nanos)
            });
            beats.extend(beat.filter(|beat| !beats.contains(beat)));
        }
        tokio::time::sleep(POLL).await;
    }
    beats
}

/// An application whose process runs past the heartbeat timeout, on a worker that keeps
/// running: the activity heartbeats while the process runs, so the attempt completes, its entry
/// reads `completed`, and the verification completes the update with the change once. While the
/// application runs the server records heartbeats of it, two of them one behind the other at
/// most [`BEATS_WITHIN`] apart. Rejects a heartbeat that stops ahead of the process's end,
/// which ends the attempt `unknown`, and a worker that holds each heartbeat back toward the
/// timeout, as the SDK does where the worker sets no throttle.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_application_past_the_heartbeat_timeout_completes_while_it_heartbeats() {
    let id = "long-application";
    let slow = format!(
        "#!/bin/sh\n[ -z \"$(sed -n 's/^- change: //p' \"$1\")\" ] || sleep {}\nexec sh apply.sh \"$@\"\n",
        OUTLIVES.as_secs()
    );
    let case = Case::new(Some(&request(id, 20, 60)), Some(&slow)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let beats = heartbeats(&case, id, &mut request).await;
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    let close = |pair: &[Duration]| pair[1].saturating_sub(pair[0]) <= BEATS_WITHIN;
    assert!(
        beats.windows(2).any(close),
        "no two heartbeats within {BEATS_WITHIN:?}: {beats:?}"
    );
    let gaps: Vec<Duration> = (beats.windows(2))
        .map(|pair| pair[1].saturating_sub(pair[0]))
        .collect();
    eprintln!("the heartbeats of {id} as the case read them: {gaps:?} apart");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let ran = [
        entry("apply", "completed", "present"),
        entry("verify", "completed", "present"),
    ];
    assert_eq!(entries(&closed), ran, "{closed}");
}

/// A made applier that marks nothing: each application appends `line` to the dashboard, where it
/// holds one, with no request's id, and ends at status 1 with no evidence.
fn unmarked_applier(line: &str) -> String {
    let write = match line {
        "" => String::new(),
        line => format!("echo '{line}' >>dashboard/dashboard.md\n"),
    };
    format!("#!/bin/sh\n{write}exit 1\n")
}

/// A verifier made for that applier's target, which keeps its instruction: it passes with
/// `- found: present` where one line is the change as it knows it, and for every other count it
/// states no finding and ends at status 1. A failed look ends it with no evidence.
const UNMARKED_VERIFIER: &str = "#!/bin/sh
set -eu
field() { sed -n \"s/^- $1: //p\" \"$2\"; }
dashboard=$(field target \"$1\")/dashboard.md
count=$(grep -cxF -- \"- $(field change \"$1\")\" \"$dashboard\" || [ $? = 1 ])
printf '# Verification\\n\\nLines that are the change: %s\\n' \"$count\" >\"$2\"
[ \"$count\" = 1 ] || exit 1
printf '\\n- found: present\\n' >>\"$2\"
";

/// A target whose applier marks no line (issue 133), behind an application that failed. Where
/// the change landed in a form that the verifier does not know, four reads state no finding up to
/// the request's deadline of 12 seconds, no
/// second application starts on their word, and the update fails at `application` with `effect`
/// `unread` and no evidence. Where it landed as the verifier knows it, or an equal line stood
/// ahead of the request, the first read finds it once and completes the update on that one
/// application. Each read is handed the words on a target that marks nothing. Rejects the
/// instruction without them, and a verifier that takes the lack of a line that it knows for
/// `absent`: a second application starts, and the target holds the change again.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn reads_with_no_finding_over_a_target_that_marks_no_line_start_no_second_application() {
    let (known, other) = (format!("- {CHANGE}"), format!("* {CHANGE}"));
    for (id, seconds, stood, lands, found) in [
        ("unmarked-unread", (10, 12), "", other.as_str(), false),
        ("unmarked-present", (20, 60), "", known.as_str(), true),
        ("unmarked-stood", (20, 60), known.as_str(), "", true),
    ] {
        let (duty, deadline) = seconds;
        let made = unmarked_applier(lands);
        let case = Case::new(Some(&request(id, duty, deadline)), Some(&made)).await;
        case.dir.write("verify.sh", UNMARKED_VERIFIER);
        let line = |text: &str| {
            if text.is_empty() {
                String::new()
            } else {
                format!("{text}\n")
            }
        };
        let laid = format!("{DASHBOARD}{}", line(stood));
        case.dir.write("dashboard/dashboard.md", &laid);
        let (_, deadline) = case.deadlines();
        let (mut request, started, _) = case.request();
        let until = started + deadline + Duration::from_secs(15);
        case.wait_for(&format!("assignments/ada/{id}.md"), until)
            .await;
        assert!(case.answer(id, "ada", until).await.success());
        let status = request.wait(until).await;

        let evidence = |n: usize| case.path(&format!("runs/{id}/verify/attempt-{n}/evidence.md"));
        let (reads, stated, outcome, effect, named) = if found {
            let read = entry("verify", "completed", "present");
            (
                vec![read],
                "present",
                Outcome::Completed,
                None,
                Some(evidence(1)),
            )
        } else {
            let failed = Outcome::Failed(Stage::Application);
            let reads = vec![entry("verify", "failed", ""); 4];
            (reads, "", failed, Some(Effect::Unread), None)
        };
        let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
        let actions = [vec![entry("apply", "failed", stated)], reads.clone()].concat();
        assert_eq!(entries(&closed), actions, "{closed}");
        assert_eq!(status.success(), found, "request ended with {status}");
        let result = case.result(id);
        assert_eq!((result.outcome, result.effect), (outcome, effect));
        assert_eq!(result.evidence, named);
        assert_eq!(case.dashboard(), format!("{laid}{}", line(lands)));
        for n in 1..=reads.len() {
            let read = fs::read_to_string(evidence(n)).expect("the read's evidence");
            let count = format!("the change: {}\n", u8::from(found));
            assert!(read.contains(&count), "{read}");
            assert_eq!(read.contains("- found: "), found, "{read}");
            let handed = evidence(n).with_file_name("instruction.md");
            let handed = fs::read_to_string(handed).expect("the read's instruction");
            let words = "marks nothing that your read can find, state no finding and end above";
            assert!(handed.contains(words), "{handed}");
        }
    }
}

/// A made applier: it appends the line with no look and writes its evidence; an instruction with
/// no change is an install, which it takes at once.
const BLIND: &str = "#!/bin/sh
set -eu
field() { sed -n \"s/^- $1: //p\" \"$2\"; }
change=$(field change \"$1\")
[ -z \"$change\" ] || printf -- '- %s (request %s)\\n' \"$change\" \"$(field request \"$1\")\" \\
    >>\"$(field target \"$1\")/dashboard.md\"
printf '# Done\\n' >\"$2\"
";

/// The most whole seconds the case's verifier waits on its first run for the case's release, so
/// a case that fails ends.
const RELEASE_WITHIN: u64 = 20;

/// A transfer taken while the verifier runs: the owner's application completes, the first read
/// marks its start and waits for the case's release, and meanwhile `transfer` moves the duty to
/// `kai`, behind whose success the case releases the read. That read's entry ends
/// `unknown`; behind the install of version 2 the target is read again under version 2, and
/// the update completes in the owner's name with the change once, with no second answer and no
/// second application, and the reply names the evidence of the read under version 2. The made
/// applier [`BLIND`] has no look. Rejects a transfer that sends a completed change back to the
/// assignment, whose second application would leave the change twice, and a
/// read of the former version that closes the duty ahead of the new version's install. Each
/// install, application and read is scheduled for one attempt of 60 seconds under the heartbeat
/// timeout.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_while_the_verifier_runs_reads_again_with_no_second_application() {
    let id = "transfer-over-verification";
    let mut case = Case::without_worker(Some(&request(id, 20, 30)), Some(BLIND)).await;
    fs::rename(case.path("verify.sh"), case.path("shipped-verify.sh")).expect("keep the verifier");
    let waiting = format!("#!/bin/sh\n[ -e verifying ] || {{ : >verifying; n=0; while [ ! -e released ] && [ $n -lt {RELEASE_WITHIN} ]; do sleep 1; n=$((n + 1)); done; }}\nexec sh shipped-verify.sh \"$@\"\n");
    case.dir.write("verify.sh", &waiting);
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("verifying", until).await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(
        status.success(),
        "transfer ended with {status}: {}",
        case.said("kai")
    );
    let asked = format!(
        "request {id}: version 2, moving to kai in the namespace {}; the record reads moving until \
         the install has returned, and kai is asked nothing: the verification that is open goes \
         on\n",
        case.namespace
    );
    assert_eq!(
        case.out("transfer-kai"),
        asked,
        "the taken line over a verification"
    );
    case.dir.write("released", "");
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let ran = [
        entry("apply", "completed", "present"),
        entry("verify", "unknown", ""),
        entry("install", "completed", ""),
        entry("verify", "completed", "present"),
    ];
    assert_eq!(entries(&closed), ran, "{closed}");
    let versions: Vec<&Value> = (closed["actions"].as_array().expect("the actions").iter())
        .map(|entry| &entry["version"])
        .collect();
    assert_eq!(
        versions,
        [&json!(1), &json!(1), &json!(2), &json!(2)],
        "{closed}"
    );
    let options = ["apply", "verify", "install", "verify"].map(|kind| (kind, "action"));
    assert_eq!(scheduled(&case, id).await, options, "{closed}");
    let read = closed["actions"][3]["evidence"].as_str().map(PathBuf::from);
    let second = format!("runs/{id}/verify/attempt-2/evidence.md");
    assert_eq!(read, Some(case.path(&second)), "{closed}");
    assert_eq!(
        result.evidence, read,
        "the reply names another read: {closed}"
    );
}
