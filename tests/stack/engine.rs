//! The nine calls that the README's "Operating a worker", item 7, names for the engine's own view
//! (issue 274), each made by `curl` on the engine's HTTP interface as an operator makes it. Each
//! call, each word that the case sends with one and what each answers stand here by hand, from the
//! pinned interface's definition, the messages of `workflowservice/v1` at the server's version, and
//! nothing of them is read from the README: the README is held to them, by the test that reads its
//! item 7, so a call that the README names is one that the case makes on the stack. Item 10 of
//! that section, on a duty that passed to its successor, is held the same way to the case that
//! reads two such duties by its words.

use super::allocation::limits;
use super::*;
use factory_runtime::update::parse_rfc3339;
use serde_json::{json, Value};

/// How far the port of the stack's HTTP interface stands above the port of its server, and the
/// README's words for it.
const HTTP_ABOVE: u16 = 2;
const ABOVE: &str = "two ports above the server's address";

/// What `...` stands for in a call, with the namespace asked in the place of `<namespace>`.
const UNDER: &str = "/api/v1/namespaces/<namespace>";

/// The nine calls as item 7 names them, in its order: a method and a path, in which `<id>` stands
/// for an update's id. `EVERY_PART` is the pinned server's read of the pollers over every part of
/// the queue and both types of task, and `NAMESPACE` the namespace's description.
const DESCRIBE: &str = "GET .../workflows/<id>";
const HISTORY: &str = "GET .../workflows/<id>/history";
const RUNNING: &str = "GET .../workflows";
const POLLERS: &str = "GET .../task-queues/factory-runtime-target-update";
const EVERY_PART: &str = "GET .../task-queues/factory-runtime-target-update\
    ?apiMode=DESCRIBE_TASK_QUEUE_MODE_ENHANCED&reportPollers=true\
    &taskQueueTypes=TASK_QUEUE_TYPE_WORKFLOW&taskQueueTypes=TASK_QUEUE_TYPE_ACTIVITY";
const TERMINATE: &str = "POST .../workflows/<id>/terminate";
const CANCEL: &str = "POST .../workflows/<id>/cancel";
const REGISTER: &str = "POST /api/v1/namespaces";
const NAMESPACE: &str = "GET /api/v1/namespaces/<namespace>";

/// What the case sends with a call: the query of the workflows that run, the parameter that names
/// a history's next page, which an answer holds under the same name, and the body that registers
/// the namespace `<name>`.
const RUNS: &str = "ExecutionStatus=\"Running\"";
const NEXT: &str = "nextPageToken";
const BODY: &str = r#"{"namespace":"<name>","workflowExecutionRetentionPeriod":"86400s"}"#;

/// What the engine shows: the status of an open update and of one that ended by its reply, the
/// type and the queue of an update, and the id, the type and the queue of the allocation.
const OPEN: &str = "WORKFLOW_EXECUTION_STATUS_RUNNING";
const REPLIED: &str = "WORKFLOW_EXECUTION_STATUS_COMPLETED";
const UPDATE: [&str; 2] = ["TargetUpdate", "factory-runtime-target-update"];
const ALLOCATION: [&str; 3] = [
    "factory-runtime.allocation",
    "Allocation",
    "factory-runtime-allocation",
];

/// Makes `call`, a method and a path in the form of the nine above, of the namespace `namespace`
/// and the id `id`, by `curl` with `args`, and returns the JSON object that the engine answers; a
/// call with no connection, or with a status outside the 200s, fails the case.
fn engine(call: &str, namespace: &str, id: &str, args: &[&str], until: Instant) -> Value {
    let address = address();
    let (host, port) = address.rsplit_once(':').expect("a host and a port");
    let port = port.parse::<u16>().expect("a port") + HTTP_ABOVE;
    let (method, path) = call.split_once(' ').expect("a method and a path");
    let path = path.replace("...", UNDER).replace("<namespace>", namespace);
    let url = format!("http://{host}:{port}{}", path.replace("<id>", id));
    let left = until.saturating_duration_since(Instant::now()).as_secs();
    let ran = Command::new("curl")
        .args(["--disable", "--silent", "--show-error", "--noproxy", "*"])
        .args(["--max-time", &left.max(1).to_string()])
        .args(["--write-out", "\n%{http_code}"])
        .args(["--request", method])
        .args(args)
        .arg(&url)
        .output()
        .expect("curl, a prerequisite in the README, runs");
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "{url}: {}: {said}", ran.status);
    let answered = String::from_utf8(ran.stdout).expect("UTF-8 text");
    let (body, status) = answered.rsplit_once('\n').expect("the status behind it");
    assert!(
        status.len() == 3 && status.starts_with('2'),
        "{url}: {status}: {body}"
    );
    serde_json::from_str(body).unwrap_or_else(|e| panic!("{url}: {e}: {body}"))
}

/// Asks the engine by `ask` until its answer holds what `shows` looks for, which it returns: the
/// list of workflows and the list of pollers each trail what they list.
async fn shown<T>(
    ask: impl Fn() -> Value,
    until: Instant,
    shows: impl Fn(&Value) -> Option<T>,
) -> T {
    loop {
        let answer = ask();
        if let Some(found) = shows(&answer) {
            return found;
        }
        assert!(
            Instant::now() < until,
            "the engine does not show it: {answer}"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// Item 7 of the README's "Operating a worker", its lines joined: the words between backquotes,
/// and the text whole.
fn item_7() -> (Vec<String>, String) {
    let readme = fs::read_to_string(tree().join("README.md")).expect("read the README");
    let (_, item) = readme
        .split_once("\n7. **The engine's own view.**")
        .expect("the README's item 7");
    let (item, _) = item.split_once("\n8. **").expect("the item behind it");
    let item = item.split_whitespace().collect::<Vec<_>>().join(" ");
    let named = item.split('`').skip(1).step_by(2).map(str::to_owned);
    (named.collect(), item)
}

/// Item 7 of the README names the nine calls in the forms that the case makes, in its order, and
/// no call beside them; and it names, between backquotes, each word that the case sends with a
/// call or holds of an answer, and says how far above the server's port the engine answers.
/// Rejects a README whose call, query, parameter, body, status or name is another than the one
/// that the case runs on the stack, and one that names a call that the case does not make. A call
/// is each word between backquotes that holds a `/` or `...`, whatever its method and wherever
/// that stands, but for the three words of the item that hold one and are no call.
#[test]
fn item_7_of_the_readme_names_the_calls_and_the_words_that_the_case_runs() {
    let (named, item) = item_7();
    let no_call = [UNDER, "...", "./check.sh stack"];
    let calls = named
        .iter()
        .map(String::as_str)
        .filter(|word| (word.contains('/') || word.contains("...")) && !no_call.contains(word));
    let calls: Vec<&str> = calls.collect();
    let made = [
        DESCRIBE, HISTORY, RUNNING, POLLERS, EVERY_PART, TERMINATE, CANCEL, REGISTER, NAMESPACE,
    ];
    assert_eq!(calls, made, "the calls that item 7 names");
    let words = [UNDER, "query", RUNS, NEXT, BODY, "{}", OPEN, REPLIED];
    for word in words.into_iter().chain(UPDATE).chain(ALLOCATION) {
        let names = named.iter().any(|named| named == word);
        assert!(names, "item 7 names no `{word}`: {named:?}");
    }
    assert!(item.contains(ABOVE), "item 7 does not say: {ABOVE}");
}

/// The engine's own view of one namespace, by the README's nine calls. Over an update open at its
/// awaited answer, which its history shows by the completed task behind the laying's end: its
/// description holds its type, its queue and the running status; its history begins with its
/// start, and a page of it names the page behind; the list of what runs holds it, beside the
/// allocation under its own type, id and queue, and no other; the pollers of the updates' queue
/// hold the case's worker, by its identity, which is its process id and the host's name, with its
/// last poll and the build id under test, and the read over every part of that queue holds it for
/// workflow tasks, under the member `"1"`, and for activities, under `"2"`. The namespace's
/// description shows the server's key for a worker's stop, which the tree's stack sets, as the
/// capability `workerPollCompleteOnShutdown`, which reads `true`. A cancel request answers `{}`,
/// and the update takes it as
/// its request's deadline: ahead of the duty's deadline and with no answer it fails at its
/// assignment and ends by its reply, `request` ends at status 1, and the engine reads the update
/// completed. A termination of a second update answers `{}`, and
/// that update reads terminated. A third, which ends by its reply of a failed result, reads
/// completed, and the list of what runs then holds the allocation alone. A further namespace is
/// registered by its name and a retention, and the engine describes it. Rejects a port other than
/// two above the server's, a server that lacks one of the nine calls or lists a workflow that
/// has ended among those that run, a read over every part that lists the worker for one type of
/// task alone, a stack whose server holds no key, a cancel request that ends the update with no
/// reply or leaves
/// it to a deadline, and a worker whose polls name another build or none, or whose
/// identity is another than its process id and the host's name.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn each_call_that_the_readme_names_reads_or_ends_an_update_at_the_engine() {
    let id = "engine-reads";
    let case = Case::new(Some(&request(id, 60, 120)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut first, started, _) = case.request();
    let until = started + deadline;
    case.dir.write("limits.json", &limits("engine", (2, 2, 60)));
    let allocate = ["allocate", "--file", "limits.json", "--expect", "0"];
    assert!(case
        .start("allocate", &allocate)
        .wait(until)
        .await
        .success());
    let instruction = format!("assignments/ada/{id}.md");
    case.wait_for(&instruction, until).await;

    let ask = |call: &str, id: &str, args: &[&str]| engine(call, &case.namespace, id, args, until);
    let status = |id: &str| ask(DESCRIBE, id, &[])["workflowExecutionInfo"]["status"].clone();
    let open = &ask(DESCRIBE, id, &[])["workflowExecutionInfo"];
    assert_eq!(open["type"]["name"], UPDATE[0], "{open}");
    assert_eq!(open["taskQueue"], UPDATE[1], "{open}");
    assert_eq!(open["status"], OPEN);

    // The update awaits its answer alone once the task behind the laying's end has completed, and
    // the worker's report of the laying trails the instruction's file. A cancel request that came
    // ahead of that task would fail the assignment as well, over a laying that is still open.
    let begins = "EVENT_TYPE_WORKFLOW_EXECUTION_STARTED";
    let settled = |answer: &Value| {
        let events = answer["history"]["events"].as_array()?;
        let kind = |event: &Value| event["eventType"].clone();
        let laid = events
            .iter()
            .map(kind)
            .any(|kind| kind == "EVENT_TYPE_ACTIVITY_TASK_COMPLETED");
        let read = kind(events.last()?) == "EVENT_TYPE_WORKFLOW_TASK_COMPLETED";
        (laid && read).then(|| kind(&events[0]))
    };
    let first_event = shown(|| ask(HISTORY, id, &[]), until, settled).await;
    assert_eq!(first_event, begins);
    let one = ["--get", "--data-urlencode", "maximumPageSize=1"];
    let page = ask(HISTORY, id, &one);
    let token = page[NEXT].as_str().expect("a further page");
    let next = format!("{NEXT}={token}");
    let next = ask(HISTORY, id, &["--get", "--data-urlencode", &next]);
    let events = page["history"]["events"].as_array().expect("events");
    let behind = (events.len() + 1).to_string();
    assert_eq!(next["history"]["events"][0]["eventId"], behind);

    let runs = format!("query={RUNS}");
    let runs = ["--get", "--data-urlencode", &runs];
    let run = |id: &str, kind: &str, queue: &str| json!([id, kind, queue, OPEN]);
    let [allocation, kind, queue] = ALLOCATION;
    let allocation = run(allocation, kind, queue);
    let mut expected = [run(id, UPDATE[0], UPDATE[1]), allocation.clone()];
    expected.sort_by_key(Value::to_string);
    let listed = |answer: &Value| {
        let listed = answer["executions"].as_array()?.iter();
        let listed = listed.map(|run| {
            let id = &run["execution"]["workflowId"];
            json!([id, run["type"]["name"], run["taskQueue"], run["status"]])
        });
        let mut listed: Vec<Value> = listed.collect();
        listed.sort_by_key(Value::to_string);
        Some(listed)
    };
    let both = |answer: &Value| (listed(answer)? == expected).then_some(());
    shown(|| ask(RUNNING, "", &runs), until, both).await;

    // The build id stands under `deploymentOptions`; the interface marks the other place that
    // holds it, `workerVersionCapabilities`, deprecated.
    let worker = case.worker.as_ref().expect("the case's worker");
    let host = fs::read_to_string("/proc/sys/kernel/hostname").expect("the host's name");
    let identity = format!("{}@{}", worker.child.id(), host.trim_end());
    let poller = shown(
        || ask(POLLERS, "", &[]),
        until,
        |answer| {
            let mut pollers = answer["pollers"].as_array()?.iter();
            let ours = |poller: &&Value| poller["identity"] == identity.as_str();
            pollers.find(ours).cloned()
        },
    )
    .await;
    assert_eq!(poller["deploymentOptions"]["buildId"], version().as_str());
    assert!(poller["lastAccessTime"].is_string(), "{poller}");
    let polls = |answer: &Value, kind: &str| {
        let versions = answer["versionsInfo"].as_object()?;
        let lists = |version: &Value| {
            let pollers = version["typesInfo"][kind]["pollers"].as_array();
            let ours = |poller: &Value| poller["identity"] == identity.as_str();
            pollers.is_some_and(|pollers| pollers.iter().any(ours))
        };
        versions.values().any(lists).then_some(())
    };
    let each_type = |answer: &Value| polls(answer, "1").and(polls(answer, "2"));
    shown(|| ask(EVERY_PART, "", &[]), until, each_type).await;
    let capabilities = &ask(NAMESPACE, "", &[])["namespaceInfo"]["capabilities"];
    assert_eq!(capabilities["workerPollCompleteOnShutdown"], true);

    let cancelled = ask(CANCEL, id, &[]);
    assert_eq!(cancelled, json!({}));
    assert_eq!(first.wait(started + duty).await.code(), Some(1));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(status(id), REPLIED);

    let id = "engine-ends";
    let text = request(id, 60, 120).replace("result.json", "second.json");
    case.dir.write("second-request.json", &text);
    let mut second = case.start("second", &["request", "second-request.json"]);
    case.accepted(id, until).await;
    let ended = ask(TERMINATE, id, &[]);
    assert_eq!(ended, json!({}));
    assert_eq!(status(id), "WORKFLOW_EXECUTION_STATUS_TERMINATED");
    assert_eq!(second.wait(until).await.code(), Some(3));

    let id = "engine-replies";
    let text = request(id, 2, 4).replace("result.json", "third.json");
    case.dir.write("third-request.json", &text);
    let mut third = case.start("third", &["request", "third-request.json"]);
    assert_eq!(third.wait(until).await.code(), Some(1));
    assert_eq!(status(id), REPLIED);
    let alone = |answer: &Value| (listed(answer)? == [allocation.clone()]).then_some(());
    shown(|| ask(RUNNING, "", &runs), until, alone).await;

    let further = support::namespace("engine-further");
    let body = BODY.replace("<name>", &further);
    let json = "Content-Type: application/json";
    ask(REGISTER, "", &["--header", json, "--data", &body]);
    let described = engine(NAMESPACE, &further, "", &[], until);
    assert_eq!(described["namespaceInfo"]["name"], further.as_str());
}

/// What the README's "Operating a worker", item 10, reads a passed duty by, written here by hand:
/// the line of `request`, with `<id>`, `<name>` and `<owner>` where the id and the two names
/// stand; the first line of the former holder's notice and the reason of its refused answer; and
/// the members of the record, of the request and of the event by which the server took an answer,
/// each list in the order in which the case below reads it.
const MOVED: &str =
    "request <id>: <name>'s answer counted, and the request's owner is <owner>, so \
                     the duty moved on; `factory-runtime record --request <id> --out -` shows each \
                     version with its cause";
const NOTICE: &str = "# Assignment moved on";
const REASON: &str = "the duty is <successor>'s";
const VERSIONS: [&str; 4] = ["versions", "cause", "deadline", "at"];
const ANSWERS: [&str; 4] = ["answers", "verdict", "refused", "reason"];
const DUE: [&str; 2] = ["accepted_at", "duty_deadline_seconds"];
const TOOK: [&str; 7] = [
    "eventType",
    "EVENT_TYPE_WORKFLOW_EXECUTION_SIGNALED",
    "workflowExecutionSignaledEventAttributes",
    "signalName",
    "answer",
    "input",
    "eventTime",
];

/// Item 10 of the README names, between backquotes, the line of `request`, the call of the
/// update's history and each word by which the case below reads a passed duty. Rejects a README
/// whose line, call, event or member is another than the one that the case reads on the stack.
#[test]
fn item_10_of_the_readme_names_the_line_the_call_and_the_words_that_the_case_reads() {
    let readme = fs::read_to_string(tree().join("README.md")).expect("read the README");
    let (_, item) = readme
        .split_once("\n10. **Why a duty passed to its successor.**")
        .expect("the README's item 10");
    let (item, _) = item.split_once("\n## ").expect("the section behind it");
    let item = item.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = format!("`factory-runtime: {MOVED}`");
    let words = [
        line.as_str(),
        NOTICE,
        REASON,
        HISTORY,
        "answered_by",
        "owner",
    ];
    let lists = VERSIONS.iter().chain(&ANSWERS).chain(&DUE).chain(&TOOK);
    for word in words.iter().chain(lists) {
        assert!(
            item.contains(&format!("`{word}`")),
            "item 10 names no {word}"
        );
    }
}

/// Item 9 of the README holds a lasting server whole, ahead of item 10: the dump, its load and
/// what the server then brings back. Rejects a README in which another item stands inside item
/// 9, as a merge of two changes of the list can leave it, so that the load reads as that item's.
#[test]
fn item_9_of_the_readme_holds_the_dump_and_its_load_ahead_of_item_10() {
    let readme = fs::read_to_string(tree().join("README.md")).expect("read the README");
    let (_, item) = readme
        .split_once("\n9. **A server that lasts.**")
        .expect("the README's item 9");
    let (item, _) = item.split_once("\n10. **").expect("item 10 behind it");
    for words in [
        "stack/keep.sh dump ",
        "Take a dump each hour",
        "stack/keep.sh load ",
        "What the server brings back is the hour of the dump.",
    ] {
        assert!(item.contains(words), "item 9 holds no {words:?}");
    }
}

/// A moment in milliseconds since 1970, of the record's form or of the engine's, whose fraction
/// of a second holds any count of digits, cut here to three.
fn millis(moment: &Value) -> u128 {
    let text = moment.as_str().expect("a moment").trim_end_matches('Z');
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let at = parse_rfc3339(&format!("{whole}.{fraction:0<3.3}Z")).expect("a moment's form");
    let since = at.duration_since(SystemTime::UNIX_EPOCH);
    since.expect("a moment behind 1970").as_millis()
}

/// What item 10 reads of the passed duty `id`, whose request is `file` and whose `request` wrote
/// its standard error to the log `log`, in milliseconds: the due moment, the `at` of the version
/// that the deadline took, the `at` of the former holder's answer in the record, and the
/// `eventTime` of the event by which the server took that answer. On the way it holds what the
/// item says of each passed duty: the one line of `request`, the result's `answered_by`, one
/// version by the deadline, and the former holder's one answer, refused with its reason.
async fn passed(case: &Case, id: &str, file: &str, log: &str, until: Instant) -> [u128; 4] {
    let json = |text: String| serde_json::from_str::<Value>(&text).expect("JSON");
    let read = |file: &str| json(fs::read_to_string(case.path(file)).expect("read the file"));
    let request = read(file);
    let name = |field: &str| request[field].as_str().expect("a name").to_owned();
    let (owner, successor) = (name("owner"), name("successor"));
    let line = MOVED.replace("<id>", id).replace("<name>", &successor);
    let line = format!("factory-runtime: {}\n", line.replace("<owner>", &owner));
    let said = case.log(log);
    assert!(said.ends_with(&line), "{said}");
    assert_eq!(said.matches("so the duty moved on; ").count(), 1, "{said}");
    assert_eq!(read(&name("result"))["answered_by"], successor.as_str());

    let reads = format!("record-{id}");
    let record = ["record", "--request", id, "--out", "-"];
    assert!(case.start(&reads, &record).wait(until).await.success());
    let record = json(case.out(&reads));
    let [versions, cause, deadline, at] = VERSIONS;
    let taken = record[versions].as_array().expect("the versions").iter();
    let taken: Vec<&Value> = taken.filter(|version| version[cause] == deadline).collect();
    let [second] = taken[..] else {
        panic!("one version by the deadline: {record}");
    };
    let [answers, verdict, refused, reason] = ANSWERS;
    let answers = record[answers].as_array().expect("the answers").iter();
    let named: Vec<&Value> = answers
        .filter(|answer| answer["name"] == owner.as_str())
        .collect();
    let [refusal] = named[..] else {
        panic!("one answer of the former holder: {record}");
    };
    assert_eq!(refusal[verdict], refused, "{record}");
    assert_eq!(refusal[reason], REASON.replace("<successor>", &successor));

    let [accepted, seconds] = DUE;
    let due = millis(&record[accepted]) + 1000 * u128::from(request[seconds].as_u64().unwrap());
    let history = engine(HISTORY, &case.namespace, id, &[], until);
    let [kind, signaled, of, signal, answer, input, time] = TOOK;
    let events = history["history"]["events"].as_array().expect("the events");
    let named = |event: &&Value| {
        let of = &event[of];
        event[kind] == signaled && of[signal] == answer && of[input][0]["name"] == owner.as_str()
    };
    let took = events.iter().find(named).expect("the event of the answer");
    [
        due,
        millis(&second[at]),
        millis(&refusal[at]),
        millis(&took[time]),
    ]
}

/// Two duties that passed to their successor on one worker, each read as item 10 of the README
/// reads it, by `record --out -` and the history's call. For the first the worker runs, and the
/// owner answers once the successor's instruction stands, behind the duty's deadline. For the
/// second the owner's instruction stands, the worker is stopped, the owner answers ahead of the
/// deadline, and a worker starts a second behind it; the owner's file is then a notice, which the
/// case waits for ahead of the successor's answer. Both records read alike: one version by the
/// deadline, and the owner's answer refused at a moment behind the due one. The event's
/// time tells them apart: behind the due moment and behind the handoff for the first, a holder
/// that answered late; ahead of the due moment for the second, whose handoff came as late as the
/// worker was away. Each side of each comparison is the case's own course: when it answered, and
/// how long it kept the worker away. Rejects a reading that gives the same verdict for both
/// courses, as one by the answer's `at`, the time of the task, does; the README's words are held
/// to this case's by the plain test above, and their sense by no test.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_passed_duty_reads_as_a_late_holder_or_as_an_answer_that_a_task_read_late() {
    let (late, unread) = ("passed-late-holder", "passed-late-task");
    let (short, long, away) = (2, 8, Duration::from_secs(1));
    let mut case = Case::new(Some(&request(late, short, 60)), None).await;
    let text = request(unread, long, 60).replace("result.json", "second.json");
    case.dir.write("second-request.json", &text);
    let (mut first, started, _) = case.request();
    let until = started + Duration::from_secs(60);
    let instruction = |name: &str, id: &str| format!("assignments/{name}/{id}.md");
    case.wait_for(&instruction("lin", late), until).await;
    assert_eq!(case.answer(late, "ada", until).await.code(), Some(1));
    let said = case.log("answer-ada");
    let stale = format!("factory-runtime: request {late}: stale: ");
    assert!(said.starts_with(&stale), "{said}");
    assert!(case.answer(late, "lin", until).await.success());
    assert!(first.wait(until).await.success());

    let started = Instant::now();
    let until = started + Duration::from_secs(60);
    let mut second = case.start("second", &["request", "second-request.json"]);
    case.wait_for(&instruction("ada", unread), until).await;
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    assert!(worker.wait(until).await.success());
    // The command would wait 15 seconds for a worker's task, past the duty's deadline.
    case.send_answer(unread, "ada", None).await;
    let in_time = started.elapsed() < Duration::from_secs(long);
    assert!(
        in_time,
        "the owner's answer went out behind the duty's deadline"
    );
    let behind = Duration::from_secs(long) + away;
    case.sleep_behind_start(unread, behind, until).await;
    case.start_worker();
    case.wait_for(&instruction("lin", unread), until).await;
    let notice = case.path(&instruction("ada", unread));
    while !fs::read_to_string(&notice).is_ok_and(|laid| laid.starts_with(NOTICE)) {
        assert!(
            Instant::now() < until,
            "the owner's file is no notice in time"
        );
        tokio::time::sleep(POLL).await;
    }
    assert!(case.answer(unread, "lin", until).await.success());
    assert!(second.wait(until).await.success());

    let [due, handed, read, took] = passed(&case, late, "request.json", "request", until).await;
    let holder = [due <= handed, handed < took, took <= read];
    assert_eq!(holder, [true; 3], "{due} {handed} {took} {read}");
    let read = passed(&case, unread, "second-request.json", "second", until);
    let [due, handed, read, took] = read.await;
    let task = [took < due, due + away.as_millis() <= handed, handed <= read];
    assert_eq!(task, [true; 3], "{took} {due} {handed} {read}");
}
