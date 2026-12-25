//! `updates` on the stack (issue #191): the open updates of a namespace read from the engine's
//! own record, with a worker and with every worker stopped. The fixture's states are laid by the
//! runtime's own commands, and what each state's line holds is written here by hand.

use super::*;
use factory_runtime::update::rfc3339;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The fixture: a state's word, how many updates stand in it, and the seconds of its duty's
/// deadline and of its request's. The first seven are open: the owner's answer is awaited; the
/// successor's, behind the duty's deadline; another holder's, behind a transfer; the owner's,
/// behind an answer in another name; a transfer whose installs all failed; an application and a
/// verification that wait at the gate. The last two are closed: completed, and failed at the
/// assignment. The deadlines that no state waits for lie hours ahead.
const FIXTURE: [(&str, usize, u64, u64); 9] = [
    ("idle", 22, 14_400, 28_800),
    ("late", 8, 10, 28_800),
    ("moved", 6, 14_400, 28_800),
    ("wrong", 4, 14_400, 28_800),
    ("spent", 4, 14_400, 28_800),
    ("apply", 3, 14_400, 28_800),
    ("verify", 3, 14_400, 28_800),
    ("done", 4, 14_400, 28_800),
    ("fail", 2, 2, 4),
];

/// The two prefixes, which differ in `_` against `-` alone: `_` stands for any one character in
/// a store's comparison of texts.
const PREFIXES: [&str; 2] = ["north_", "north-"];

/// The limits of the namespace's allocation, whose run is open beside the updates and is none.
const LIMITS: &str = "{\"version\": 0, \"instructions\": \"leads\", \"limits\": [{\"scope\": \
    \"reports\", \"responsibility\": \"board\", \"leads_at_most\": 2, \"held_at_most\": 2, \
    \"spare_seconds\": 60}]}\n";

/// The made applier and verifier: the first fails each install of a `spent` update, and each
/// holds the updates of its own word at the gate, which the end of the case's directory opens.
const APPLIER: &str = "#!/bin/sh
case $(sed -n 's/^- request: //p' \"$1\") in
*spent*) exit 1 ;;
*apply*) while [ ! -e gate ] && [ -e apply.sh ]; do sleep 0.2; done ;;
esac
exec sh apply.sh \"$@\"
";
const VERIFIER: &str = "#!/bin/sh
case $(sed -n 's/^- request: //p' \"$1\") in
*verify*) while [ ! -e gate ] && [ -e verify.sh ]; do sleep 0.2; done ;;
esac
exec sh verify.sh \"$@\"
";

/// The ids of the updates of the state `state`, whose prefixes alternate.
fn ids(state: &str) -> Vec<String> {
    let (_, count, ..) = FIXTURE.iter().find(|row| row.0 == state).expect("a state");
    let id = |n: usize| format!("{}{state}-{n:02}", PREFIXES[n % 2]);
    (1..=*count).map(id).collect()
}

/// What one run of `updates` wrote: each update's line by its id, and the last line.
struct Read {
    lines: BTreeMap<String, Value>,
    last: Value,
}

/// The pending items of a line, each as its kind and whether a worker holds it.
fn pending(line: &Value) -> Vec<(&str, bool)> {
    let items = line["pending"].as_array().expect("a list").iter();
    items
        .map(|item| {
            let kind = item["kind"].as_str().expect("a kind");
            (kind, item["taken"].as_bool().expect("taken or not"))
        })
        .collect()
}

impl Case {
    /// Starts each command of `runs`, all at once, and holds that each ends at its status.
    async fn each(&self, runs: impl Iterator<Item = (Vec<String>, i32)>, until: Instant) {
        let started: Vec<(Process, i32)> = runs
            .map(|(args, ends)| {
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                (self.start(&format!("{}-{}", args[0], args[2]), &args), ends)
            })
            .collect();
        for (mut process, ends) in started {
            let status = process.wait(until).await;
            let said = self.log(&process.name);
            assert_eq!(
                status.code(),
                Some(ends),
                "{} ended with {status}: {said}",
                process.name
            );
        }
    }

    /// Runs `updates` with `args` once and reads its lines: it ends at status 0 with nothing on
    /// its standard error, inside the 15 seconds that each of its calls has, with one line an id,
    /// the latest acceptance first, as the engine lists them, and none of the engine's `names`.
    async fn updates(&self, args: &[&str], names: &[String]) -> Read {
        for log in ["updates.log", "updates.out.log"] {
            let _ = fs::remove_file(self.path(log));
        }
        let started = Instant::now();
        let mut process = self.start("updates", &[&["updates"], args].concat());
        let status = process.wait(started + Duration::from_secs(15)).await;
        let (said, text) = (self.log("updates"), self.out("updates"));
        assert_eq!((status.code(), said.as_str()), (Some(0), ""), "{text}");
        for name in names {
            assert!(!text.contains(name), "{name} stands in a line: {text}");
        }
        let read = |line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
        let mut lines: Vec<Value> = text.lines().map(read).collect();
        let last = lines.pop().expect("a last line");
        eprintln!("updates {args:?}: {last} in {:?}", started.elapsed());
        let accepted = |line: &Value| line["accepted_at"].as_str().expect("a moment").to_owned();
        assert!(
            lines.is_sorted_by(|a, b| accepted(a) >= accepted(b)),
            "{text}"
        );
        assert_eq!(last["updates"], lines.len(), "{text}");
        let id = |line: &Value| line["id"].as_str().expect("an id").to_owned();
        let by_id: BTreeMap<_, _> = lines.iter().map(|line| (id(line), line.clone())).collect();
        assert_eq!(
            by_id.len(),
            lines.len(),
            "an id stands in two lines: {text}"
        );
        Read { lines: by_id, last }
    }
}

/// Fifty open updates in seven states and six closed at two ends, under two prefixes, in one
/// namespace, beside the namespace's allocation, an open run of another type that `allocate`
/// set. While a worker serves, `updates` gives one line for each open update with its acceptance
/// and for no closed one and no other run, names each held application and verification as
/// pending with a worker since behind the owner's answer, and nothing for any other, and a poll
/// behind the worker's start. With the worker killed and none other running it ends at status 0,
/// lists the same updates, names a task that no worker has taken, since behind the kill, for each
/// update whose verification the engine has ended, and names no poll behind the kill.
/// With `--prefix` it lists that prefix's updates alone. What becomes of the held applications
/// behind the kill rests on their heartbeat's bound, so the case asserts none of it. Rejects a
/// read that asks a worker, which has no answer here; a closed update listed as open; the
/// allocation's run listed as an update; a task that a worker holds read as one that none has
/// taken, and the reverse; and a prefix whose `_` takes a `-`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn updates_lists_what_is_open_and_what_no_worker_has_taken_with_every_worker_stopped() {
    let mut case = Case::without_worker(Some(&request("open-updates", 20, 30)), None).await;
    case.dir.write("made-apply.sh", APPLIER);
    case.dir.write("made-verify.sh", VERIFIER);
    case.dir.write("limits.json", LIMITS);
    fs::create_dir(case.path("out")).expect("make the results' directory");
    let until = Instant::now() + Duration::from_secs(60);
    let begun = rfc3339(SystemTime::now());
    let (apply, verify) = ("sh made-apply.sh", "sh made-verify.sh");
    let args = ["worker", "--apply", apply, "--verify", verify];
    case.worker = Some(case.start("worker", &args));

    // The updates go on behind their `request`, whose wait for a reply hours ahead the case ends.
    let mut requests = Vec::new();
    for (state, _, duty, deadline) in FIXTURE {
        for id in ids(state) {
            let result = format!("out/{id}.json");
            let text = request(&id, duty, deadline).replace("result.json", &result);
            case.dir.write(&format!("{id}.json"), &text);
            requests.push(case.start(&id, &["request", &format!("{id}.json")]));
        }
    }
    let stands = |to: &'static str| move |id: String| format!("out/assignments/{to}/{id}.md");
    let answer = |name: &'static str| {
        move |id: String| {
            ["answer", "--request", &id, "--as", name]
                .map(str::to_owned)
                .to_vec()
        }
    };
    let transfer = |id: String| {
        let args = ["transfer", "--request", &id, "--to", "kai", "--expect", "1"];
        args.map(str::to_owned).to_vec()
    };
    let of = |states: &[&str]| states.iter().flat_map(|s| ids(s)).collect::<Vec<_>>();
    let open = ["idle", "late", "moved", "wrong", "spent", "apply", "verify"];
    for file in of(&open).into_iter().chain(ids("done")).map(stands("ada")) {
        case.wait_for(&file, until).await;
    }
    let answered = rfc3339(SystemTime::now());
    let moves = of(&["moved", "spent"]).into_iter().map(transfer);
    let counted = of(&["apply", "verify", "done"])
        .into_iter()
        .map(answer("ada"));
    let refused = ids("wrong").into_iter().map(answer("zed"));
    let refused = refused.map(|args| (args, 1));
    let allocation = ["allocate", "--file", "limits.json", "--expect", "0"];
    let taken = moves
        .chain(counted)
        .chain([allocation.map(str::to_owned).to_vec()]);
    let taken = taken.map(|args| (args, 0));
    case.each(taken.chain(refused), until).await;
    let handed = ids("late").into_iter().map(stands("lin"));
    let moved = ids("moved").into_iter().map(stands("kai"));
    let closed = of(&["done", "fail"])
        .into_iter()
        .map(|id| format!("out/{id}.json"));
    let spent = ids("spent").into_iter();
    let spent = spent.map(|id| format!("out/runs/{id}/install/attempt-3/output.log"));
    for file in handed.chain(moved).chain(closed).chain(spent) {
        case.wait_for(&file, until).await;
    }
    drop(requests);

    let mut names = [TASK_QUEUE, "TargetUpdate", "Activities"]
        .map(str::to_owned)
        .to_vec();
    let mut accepted = BTreeMap::new();
    for id in of(&open) {
        let handle = case.client.get_workflow_handle::<TargetUpdate>(&id);
        let told = handle.describe(WorkflowDescribeOptions::default()).await;
        let told = told.expect("describe the update");
        accepted.insert(id, json!(rfc3339(told.start_time().expect("a start"))));
        names.push(told.run_id().to_owned());
    }
    let acceptances = |read: &Read| -> BTreeMap<String, Value> {
        let lines = read.lines.iter();
        lines
            .map(|(id, line)| (id.clone(), line["accepted_at"].clone()))
            .collect()
    };
    // What each open update has pending: the applications `held`, where given, the verifications
    // `verified`, and every other update nothing.
    let shows = |read: &Read, held: Option<(&str, bool)>, verified: (&str, bool)| {
        read.lines.iter().all(|(id, line)| match () {
            () if id.contains("apply") => held.is_none_or(|held| pending(line) == [held]),
            () if id.contains("verify") => pending(line) == [verified],
            () => pending(line).is_empty(),
        })
    };
    let since = |read: &Read, state: &str, from: &str| {
        for id in ids(state) {
            let at = read.lines[&id]["pending"][0]["at"]
                .as_str()
                .expect("a moment");
            let to = read.last["read_at"].as_str().expect("a moment");
            assert!(from <= at && at <= to, "{id}: {from}, {at}, {to}");
        }
    };

    let serving = loop {
        let read = case.updates(&[], &names).await;
        if shows(&read, Some(("apply", true)), ("verify", true)) {
            break read;
        }
        assert!(Instant::now() < until, "{:?}", read.lines);
        tokio::time::sleep(POLL).await;
    };
    assert_eq!(acceptances(&serving), accepted);
    since(&serving, "apply", &answered);
    since(&serving, "verify", &answered);
    let polled = |read: &Read| read.last["polled_at"].as_str().map(str::to_owned);
    assert!(polled(&serving) >= Some(begun), "{}", serving.last);

    let killing = rfc3339(SystemTime::now());
    drop(case.worker.take().expect("the case's worker"));
    let killed = rfc3339(SystemTime::now());
    let stopped = loop {
        let read = case.updates(&[], &names).await;
        if shows(&read, None, ("task", false)) {
            break read;
        }
        assert!(Instant::now() < until, "{:?}", read.lines);
        tokio::time::sleep(POLL).await;
    };
    assert_eq!(acceptances(&stopped), accepted);
    since(&stopped, "verify", &killing);
    assert!(
        polled(&stopped).is_some_and(|at| at <= killed),
        "{}",
        stopped.last
    );
    for prefix in PREFIXES {
        let read = case.updates(&["--prefix", prefix], &names).await;
        let begins = |(id, _): &(&String, &Value)| id.starts_with(prefix);
        let of_prefix = accepted.iter().filter(begins);
        let of_prefix = of_prefix.map(|(id, at)| (id.clone(), at.clone())).collect();
        assert_eq!(acceptances(&read), of_prefix, "{prefix}");
        assert_eq!(polled(&read), polled(&stopped), "{prefix}");
    }
}

/// A `request` that no worker serves: with no worker in its namespace it waits out its request's
/// deadline of 2 seconds and 12 more and ends at status 3. Its standard output holds the one
/// line of an end that the wait did not see, as it read before, and its standard error closes
/// with the line that names the command which asks the engine alone, each written here by hand; that
/// command then shows the update's first task, which no worker has taken, and no poll of the
/// namespace. Rejects a `request` that ends with no step, one that writes the step into the
/// standard output's line, and a step that names a command which shows nothing with no worker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_request_that_no_worker_serves_ends_on_the_command_that_asks_the_engine_alone() {
    let id = "no-worker-serves";
    let case = Case::without_worker(Some(&request(id, 1, 2)), None).await;
    let (mut requester, started, _) = case.request();
    let status = requester.wait(started + Duration::from_secs(30)).await;
    let (out, said) = (case.out("request"), case.log("request"));
    assert_eq!(status.code(), Some(3), "{out}{said}");
    let unseen = format!(
        "request {id}: started, and it may still be running: its end was not seen inside its \
         wait of 14 seconds; its result will stand at {}\n",
        case.path("result.json").display()
    );
    assert_eq!(out, unseen, "the standard output");
    let step = format!(
        "factory-runtime: request {id}: `factory-runtime updates --prefix {id}` shows, with no \
         worker, what the update waits on and when a worker of the namespace last polled"
    );
    assert_eq!(said.lines().last(), Some(&*step), "{said}");
    let read = case.updates(&["--prefix", id], &[]).await;
    assert_eq!(pending(&read.lines[id]), [("task", false)], "{}", read.last);
    assert_eq!(
        read.last.get("polled_at"),
        Some(&Value::Null),
        "{}",
        read.last
    );
}
