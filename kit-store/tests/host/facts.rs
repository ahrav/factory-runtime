//! `effective`: what is known of a component at one host, each fact by its own observation.

use super::*;
use std::collections::BTreeMap;

impl Fleet {
    /// The answer of host N on its component, with the status of the call.
    pub fn effective(&self, n: u32, more: &[&str]) -> (i32, Value) {
        let campaign = format!("c{n}");
        let out = self.on(
            n,
            &[&["effective", &campaign, "tool", "--json"], more].concat(),
        );
        let said = serde_json::from_slice(&out.stdout);
        (
            out.status.code().unwrap(),
            said.unwrap_or_else(|_| panic!("{out:?}")),
        )
    }

    /// A job of the campaign on host N that goes on until it is ended.
    pub fn job(&self, n: u32) -> Child {
        let tool = self.host.dir.join(format!("work-{n}/tool"));
        let mut job = Command::new(tool);
        let job = job.arg("wait").stdout(Stdio::null()).spawn().unwrap();
        // The launcher becomes the program of the release under the same id.
        let line = format!("/proc/{}/cmdline", job.id());
        let runs = |line: &String| fs::read(line).is_ok_and(|text| text.starts_with(b"sleep"));
        for _ in 0..1000 {
            if runs(&line) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(runs(&line));
        job
    }

    /// Release N of the component, whose program waits where its caller says so.
    fn waiting(&self, n: u64) -> direct::Made {
        let mut said = direct::said(2);
        said["build"] = format!("build {n}").into();
        if n > 2 {
            said["recovery"] =
                json!({"speaks": 2, "hears": [1, 2], "reads": [1, 2], "build": "build 2"});
        }
        let made = self.component("tool", &n.to_string(), &said);
        let tool = Path::new(made.words()[5]).join("bin/tool");
        write_program(
            &tool,
            ">",
            format!("#!/bin/sh\n[ \"$1\" != wait ] || exec sleep 600\necho release {n} \"$@\"\n")
                .as_bytes(),
        );
        self.checked("channel", &made.words());
        made
    }

    /// Activates what is installed.
    fn active(&self) {
        let n = &self.row_of("tool")["direct"]["installs"]["release"]["generation"];
        self.activate(&n.to_string());
    }
}

/// The start of the process PID in ticks of this boot.
pub fn ticks(pid: u32) -> u64 {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let mut rest = text.rsplit(") ").next().unwrap().split(' ');
    rest.nth(19).unwrap().parse().unwrap()
}

/// What JOB leaves in FILE at its start, as a build of the name BUILD.
pub fn receipt(file: &Path, job: &Child, build: &str) {
    let row =
        json!({"pid": job.id(), "start_ticks": ticks(job.id()), "guard": build, "at": ago(0)});
    fs::write(file, row.to_string()).unwrap();
}

fn end(mut job: Child) {
    job.kill().unwrap();
    job.wait().unwrap();
}

/// Rejects a fact that is taken from another one: a use that nobody saw, a release that lies here and counts as the one that runs, and a process
/// that counts as one of the active release since that is selected.
#[test]
fn each_fact_on_a_component_is_an_observation_of_its_own() {
    let fleet = Fleet::new();
    fleet.waiting(2);
    fleet.round();
    let (status, said) = fleet.effective(1, &[]);
    assert_eq!(status, 0, "{said}");
    assert_eq!(said["published"]["active"]["release"], 1);
    assert_eq!(said["published"]["waits"]["release"], 2);
    // The authority of a route asks a worker for this name.
    assert_eq!(said["published"]["waits"]["build"], "build 2");
    assert_eq!(said["selected"]["release"], 1);
    let rows = said["installed"].as_array().unwrap();
    let rows: Vec<_> = rows
        .iter()
        .map(|row| (row["release"].as_u64().unwrap(), row["ready"] == true))
        .collect();
    assert_eq!(rows, [(1, true), (2, true)]);
    assert_eq!(
        (&said["loaded"], &said["used"]),
        (&json!([]), &json!("unknown"))
    );
    fleet.work(1, 1);
    let (_, said) = fleet.effective(1, &[]);
    // Nothing says how that start ended.
    assert_eq!(
        (&said["used"], &said["ended"]),
        (&json!("unknown"), &json!(1))
    );

    fleet.active();
    fleet.round();
    let job = fleet.job(2);
    let pid = job.id().to_string();
    let (status, said) = fleet.effective(2, &["--pid", &pid]);
    assert_eq!(status, 0, "{said}");
    assert_eq!(said["selected"]["release"], 2);
    // This one goes on.
    assert!(said["ended"].is_null(), "{said}");
    assert_eq!(
        (&said["loaded"][0]["pid"], &said["loaded"][0]["release"]),
        (&json!(job.id()), &json!(2))
    );
    // It has begun and not ended, so no use of release 2 is known.
    assert_eq!(said["used"], "unknown");
    // Release 3 is active, and that process goes on with release 2.
    fleet.waiting(3);
    fleet.round();
    fleet.active();
    fleet.round();
    let (status, said) = fleet.effective(2, &["--pid", &pid]);
    let why = said["why"].to_string();
    assert!(
        status == 1
            && why.contains(&format!(
                "process {pid} runs release 2, and release 3 is active"
            )),
        "{status} {said}"
    );
    assert_eq!(said["selected"]["release"], 3);
    // Without a process the question is on the next start alone.
    assert_eq!(fleet.effective(2, &[]).0, 0);
    end(job);
    let (status, said) = fleet.effective(2, &["--pid", &pid]);
    assert_eq!((status, &said["loaded"]), (2, &json!([])), "{said}");
}

/// Rejects a yes on a host that keeps an earlier release, on a head that says nothing any more, and on a process that nobody knows.
#[test]
fn a_host_that_does_not_know_says_so_and_one_that_lags_says_why() {
    let fleet = Fleet::new();
    fleet.waiting(2);
    fleet.round();
    let words = fleet.host.dir.join("said/c3");
    directory(&words).unwrap();
    open_all(&fleet.host.dir.join("said"));
    fs::write(words.join("KIT-STORE-HOLD"), "a long run\n").unwrap();
    open_all(&fleet.host.dir.join("said"));
    std::os::unix::fs::symlink(
        fleet.host.dir.join("said"),
        fleet.host.dir.join("store-3/words"),
    )
    .unwrap();
    fleet.active();
    fleet.round();
    let (status, said) = fleet.effective(3, &[]);
    let why = said["why"].to_string();
    assert!(
        status == 1 && why.contains("release 1 is selected, and release 2 is active"),
        "{status} {said}"
    );
    assert!(
        said["holds"].to_string().contains("KIT-STORE-HOLD"),
        "{said}"
    );
    let other = std::process::id().to_string();
    let (status, said) = fleet.effective(4, &["--pid", &other]);
    assert!(
        status == 2 && said["why"].to_string().contains("no word on process"),
        "{status} {said}"
    );
    // The timer of host 4 rests, so a stop can have come since.
    let state = fleet.host.dir.join("store-4/state.json");
    let known = |state: &mut Value| state["known"]["c4/tool"]["read"] = ago(21).into();
    change(&state, known);
    let (status, said) = fleet.effective(4, &[]);
    assert!(
        status == 2 && said["why"].to_string().contains("has read no head since"),
        "{status} {said}"
    );
    // A campaign that started its own program runs no release at all.
    let store = fleet.host.dir.join("store-5/store/c5.tool");
    let uses = store.join("subscriptions/c5/tool/uses.jsonl");
    let job = Command::new("sleep").arg("600").spawn().unwrap();
    let note = |at: String| {
        let start = json!({"at": at, "pid": job.id(), "program": "bin/tool", "generation": null, "digest": null, "fallback": "no such release"});
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&uses)
            .unwrap();
        file.write_all(format!("{start}\n").as_bytes()).unwrap();
    };
    let own = job.id().to_string();
    // An earlier process had this number.
    note(ago(10));
    let (status, said) = fleet.effective(5, &["--pid", &own]);
    assert!(
        status == 2 && said["loaded"] == json!([]),
        "{status} {said}"
    );
    note(ago(0));
    let (status, said) = fleet.effective(5, &["--pid", &own]);
    assert!(
        status == 1
            && said["why"]
                .to_string()
                .contains("runs the campaign's own program"),
        "{status} {said}"
    );
    end(job);
}

#[test]
fn a_component_that_waits_for_its_first_lay_names_a_policy_that_does_not_read() {
    let fleet = Fleet::new();
    fleet.takes("tool", &edge::said(edge::BOTH, edge::FIRST));
    let dir = &fleet.host.dir;
    let words = dir.join("said/c9");
    directory(&words).unwrap();
    fs::write(words.join("KIT-STORE-HOLD"), "a long run\n").unwrap();
    std::os::unix::fs::symlink(dir.join("said"), dir.join("store-1/words")).unwrap();
    directory(dir.join("files")).unwrap();
    let join = json!({"campaign": "c9", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "tree": fleet.host.path("files/tool")});
    let file = fleet.host.path("c9.json");
    fs::write(&file, join.to_string()).unwrap();
    let out = fleet.on(1, &["join", &file]);
    assert!(out.status.success(), "{out:?}");
    let answers = |status: i32, why: &str| {
        let out = fleet.on(1, &["effective", "c9", "tool"]);
        assert_eq!(out.status.code(), Some(status), "{out:?}");
        assert!(text(&out.stdout).contains(why), "{out:?}");
    };
    answers(1, "no release is selected, and release 2 is active");
    let policy = "store-1/store/c9.tool/subscriptions/c9/tool/policy.json";
    fs::write(dir.join(policy), "{").unwrap();
    let both = "no release is selected, and release 2 is active. policy.json: ";
    answers(1, both);
    let passed = fleet.on(1, &["pass"]);
    assert!(passed.status.success(), "{passed:?}");
    answers(1, both);
}

/// The guard is laid as files, so its processes leave receipts. Rejects a receipt whose process has ended and whose number another one has now,
/// and a build that the manifest of no release here names.
#[test]
fn a_component_that_is_laid_as_files_is_loaded_by_its_receipts() {
    let fleet = Fleet::new();
    let mut said = direct::said(2);
    said["running"] = json!({"place": "running/v1", "build": "guard"});
    let made = fleet.component("tool", "2", &said);
    fleet.checked("channel", &made.words());
    fleet.round();
    fleet.active();
    fleet.round();
    let place = fleet.host.dir.join("running/v1");
    directory(&place).unwrap();
    let jobs = [0; 3].map(|_| Command::new("sleep").arg("600").spawn().unwrap());
    for (job, (build, less)) in jobs
        .iter()
        .zip([("build 2", 0), ("build 7", 0), ("build 2", 1)])
    {
        let receipt = json!({"pid": job.id(), "start_ticks": ticks(job.id()) - less, "guard": build, "at": ago(0)});
        fs::write(
            place.join(format!("{}.json", job.id())),
            receipt.to_string(),
        )
        .unwrap();
    }
    fs::write(place.join("half.json"), "{").unwrap();
    let (status, said) = fleet.effective(1, &[]);
    assert_eq!(status, 0, "{said}");
    let rows = said["loaded"].as_array().unwrap();
    let rows: BTreeMap<_, _> = rows
        .iter()
        .map(|row| (row["pid"].as_u64().unwrap(), row["release"].clone()))
        .collect();
    let [one, two, _] = [0, 1, 2].map(|n| u64::from(jobs[n].id()));
    assert_eq!(rows, BTreeMap::from([(one, json!(2)), (two, Value::Null)]));
    let with = |pid: u64| fleet.effective(1, &["--pid", &pid.to_string()]);
    assert_eq!(with(one).0, 0);
    let (status, said) = with(two);
    assert!(
        status == 1 && said["why"].to_string().contains("runs the build build 7"),
        "{status} {said}"
    );
    // A pipe in that place holds up nobody who looks there. Its writer comes behind half a minute, and it is still on its way behind each look.
    let pipe = place.join("pipe.json");
    assert!(Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap()
        .success());
    let mut later = Command::new("sh");
    let later = later.args(["-c", "sleep 30; : > \"$0\""]).arg(&pipe);
    let mut later = later.spawn().unwrap();
    assert_eq!(with(one).0, 0);
    assert!(
        later.try_wait().unwrap().is_none(),
        "`effective` read the pipe"
    );
    fleet.pass(1);
    assert!(later.try_wait().unwrap().is_none(), "a pass read the pipe");
    end(later);
    // A session outlives many releases, and each of them is known by its number for as long.
    let row = || {
        change(&fleet.host.dir.join("store-1/state.json"), |state| {
            state["reported"] = Value::Null
        });
        fleet.pass(1);
        let report = json_at(&fleet.host.dir.join("channel/hosts/h1.json"));
        report["components"][0]["loaded"].clone()
    };
    fs::remove_file(&pipe).unwrap();
    fs::remove_file(place.join("half.json")).unwrap();
    // The build of the second session is of no release.
    fs::remove_file(place.join(format!("{two}.json"))).unwrap();
    for n in 3..=7 {
        let mut said = direct::said(2);
        said["running"] = json!({"place": "running/v1", "build": "guard"});
        said["build"] = format!("build of {n}").into();
        said["recovery"] = json!({"speaks": 2, "hears": [1, 2], "reads": [1, 2], "running": said["running"],
            "build": if n == 3 { "build 2".into() } else { format!("build of {}", n - 1) }});
        fleet.checked(
            "channel",
            &fleet.component("tool", &n.to_string(), &said).words(),
        );
        fleet.round();
        fleet.activate(&n.to_string());
        fleet.round();
    }
    // The words of 32 releases stay.
    let state = fleet.host.dir.join("store-1/state.json");
    change(&state, |state| {
        let known = state["known"].as_object_mut().unwrap();
        let (_, known) = known.iter_mut().next().unwrap();
        let briefs = known["briefs"].as_object_mut().unwrap();
        let one = briefs["2"].clone();
        for n in 100..140 {
            briefs.insert(n.to_string(), one.clone());
        }
    });
    row();
    let state = json_at(&state);
    let known = state["known"].as_object().unwrap().values().next().unwrap();
    assert_eq!(known["briefs"].as_object().unwrap().len(), 32, "{known}");
    jobs.into_iter().for_each(end);
}
