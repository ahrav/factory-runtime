//! The seven calls that the README's "Operating a worker", item 7, names for the engine's own view
//! (issue 274), each made by `curl` on the engine's HTTP interface as an operator makes it. What
//! each call answers is written here by hand from the pinned interface's definition, the messages
//! of `workflowservice/v1` at the server's version, and nothing of it is read from the README.

use super::allocation::limits;
use super::*;
use serde_json::{json, Value};

/// How far the port of the stack's HTTP interface stands above the port of its server.
const HTTP_ABOVE: u16 = 2;

/// Asks the engine for `path` under `/api/v1/namespaces` by `curl` with `args`, and returns the
/// JSON object that it answers; a call with no connection, or with a status outside the 200s,
/// fails the case.
fn engine(path: &str, args: &[&str], until: Instant) -> Value {
    let address = address();
    let (host, port) = address.rsplit_once(':').expect("a host and a port");
    let port = port.parse::<u16>().expect("a port") + HTTP_ABOVE;
    let url = format!("http://{host}:{port}/api/v1/namespaces{path}");
    let left = until.saturating_duration_since(Instant::now()).as_secs();
    let ran = Command::new("curl")
        .args(["--disable", "--silent", "--show-error", "--noproxy", "*"])
        .args(["--max-time", &left.max(1).to_string()])
        .args(["--write-out", "\n%{http_code}"])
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

/// Asks the engine for `path` until its answer holds what `shows` looks for, which it returns:
/// the list of workflows and the list of pollers each trail what they list.
async fn shown<T>(
    path: &str,
    args: &[&str],
    until: Instant,
    shows: impl Fn(&Value) -> Option<T>,
) -> T {
    loop {
        let answer = engine(path, args, until);
        if let Some(found) = shows(&answer) {
            return found;
        }
        assert!(Instant::now() < until, "{path} does not show it: {answer}");
        tokio::time::sleep(POLL).await;
    }
}

/// The engine's own view of one namespace, by the README's seven calls. Over an update open at its
/// awaited answer: its description holds its type, its queue and the running status; its history
/// begins with its start, and a page of it names the page behind; the list of what runs holds it,
/// beside the allocation under its own type, id and queue; the pollers of the updates' queue hold
/// the case's worker, by its process, with its last poll and the build id under test. A cancel
/// request answers `{}`, and the update ends as cancelled once the owner's answer counts. A
/// termination of a second update answers `{}`, and that update reads terminated. A third, which
/// ends by its reply of a failed result, reads completed. A further namespace is registered by its
/// name and a retention, and the engine describes it. Rejects a port other than two above the
/// server's, a server that lacks one of the seven calls, and a worker whose polls name another
/// build or none.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn each_call_that_the_readme_names_reads_or_ends_an_update_at_the_engine() {
    let id = "engine-reads";
    let case = Case::new(Some(&request(id, 60, 120)), None).await;
    let (_, deadline) = case.deadlines();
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

    let workflows = format!("/{}/workflows", case.namespace);
    let update = format!("{workflows}/{id}");
    let status = |path: &str| engine(path, &[], until)["workflowExecutionInfo"]["status"].clone();
    let open = &engine(&update, &[], until)["workflowExecutionInfo"];
    assert_eq!(open["type"]["name"], "TargetUpdate", "{open}");
    assert_eq!(open["taskQueue"], "factory-runtime-target-update", "{open}");
    assert_eq!(open["status"], "WORKFLOW_EXECUTION_STATUS_RUNNING");

    let begins = "EVENT_TYPE_WORKFLOW_EXECUTION_STARTED";
    let history = format!("{update}/history");
    let whole = engine(&history, &[], until);
    assert_eq!(whole["history"]["events"][0]["eventType"], begins);
    let one = ["--get", "--data-urlencode", "maximumPageSize=1"];
    let page = engine(&history, &one, until);
    let token = page["nextPageToken"].as_str().expect("a further page");
    let next = format!("nextPageToken={token}");
    let next = engine(&history, &["--get", "--data-urlencode", &next], until);
    let events = page["history"]["events"].as_array().expect("events");
    let behind = (events.len() + 1).to_string();
    assert_eq!(next["history"]["events"][0]["eventId"], behind);

    let runs = "query=ExecutionStatus=\"Running\"";
    let runs = ["--get", "--data-urlencode", runs];
    let run = |id: &str, kind: &str, queue: &str| {
        let status = "WORKFLOW_EXECUTION_STATUS_RUNNING";
        json!([id, kind, queue, status])
    };
    let mut expected = [
        run(id, "TargetUpdate", "factory-runtime-target-update"),
        run(
            "factory-runtime.allocation",
            "Allocation",
            "factory-runtime-allocation",
        ),
    ];
    expected.sort_by_key(Value::to_string);
    shown(&workflows, &runs, until, |answer| {
        let listed = answer["executions"].as_array()?.iter();
        let listed = listed.map(|run| {
            let id = &run["execution"]["workflowId"];
            json!([id, run["type"]["name"], run["taskQueue"], run["status"]])
        });
        let mut listed: Vec<Value> = listed.collect();
        listed.sort_by_key(Value::to_string);
        (listed == expected).then_some(())
    })
    .await;

    // The build id stands under `deploymentOptions`; the interface marks the other place that
    // holds it, `workerVersionCapabilities`, deprecated.
    let queue = format!(
        "/{}/task-queues/factory-runtime-target-update",
        case.namespace
    );
    let worker = case.worker.as_ref().expect("the case's worker");
    let process = format!("{}@", worker.child.id());
    let poller = shown(&queue, &[], until, |answer| {
        let mut pollers = answer["pollers"].as_array()?.iter();
        let ours = |poller: &&Value| {
            let identity = poller["identity"].as_str();
            identity.is_some_and(|identity| identity.starts_with(&process))
        };
        pollers.find(ours).cloned()
    })
    .await;
    assert_eq!(poller["deploymentOptions"]["buildId"], version().as_str());
    assert!(poller["lastAccessTime"].is_string(), "{poller}");

    let post = ["--request", "POST"];
    let cancelled = engine(&format!("{update}/cancel"), &post, until);
    assert_eq!(cancelled, json!({}));
    assert!(case.answer(id, "ada", until).await.success());
    assert_eq!(first.wait(until).await.code(), Some(3));
    assert_eq!(status(&update), "WORKFLOW_EXECUTION_STATUS_CANCELED");

    let id = "engine-ends";
    let text = request(id, 60, 120).replace("result.json", "second.json");
    case.dir.write("second-request.json", &text);
    let mut second = case.start("second", &["request", "second-request.json"]);
    case.accepted(id, until).await;
    let update = format!("{workflows}/{id}");
    let ended = engine(&format!("{update}/terminate"), &post, until);
    assert_eq!(ended, json!({}));
    assert_eq!(status(&update), "WORKFLOW_EXECUTION_STATUS_TERMINATED");
    assert_eq!(second.wait(until).await.code(), Some(3));

    let id = "engine-replies";
    let text = request(id, 2, 4).replace("result.json", "third.json");
    case.dir.write("third-request.json", &text);
    let mut third = case.start("third", &["request", "third-request.json"]);
    assert_eq!(third.wait(until).await.code(), Some(1));
    let replied = "WORKFLOW_EXECUTION_STATUS_COMPLETED";
    assert_eq!(status(&format!("{workflows}/{id}")), replied);

    let further = support::namespace("engine-further");
    let body = json!({"namespace": further, "workflowExecutionRetentionPeriod": "86400s"});
    let json = "Content-Type: application/json";
    let body = ["--header", json, "--data", &body.to_string()];
    engine("", &body, until);
    let described = engine(&format!("/{further}"), &[], until);
    assert_eq!(described["namespaceInfo"]["name"], further.as_str());
}
