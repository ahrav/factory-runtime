//! The meter, the agent's start and the ticket's return of a live job, `examples/planned-job/live`:
//! `spent.sh`, `agent.sh` and `ticket.sh` over a job of made records, with a made client, a made hold, a
//! made reader of ends and a made plan.
//! Every expected word and amount is written here by hand.

mod common;

use common::{tree, TempDir};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The client: it takes the next line of the file `script`, which is the word its reply ends with, and
/// writes one reply of 0.50 USD into its session's directory. It keeps its words in `asked`. At the word
/// `dear` its reply costs 5 USD, and it goes on for a minute.
const CLIENT: &str = r#"#!/bin/sh
top=$(dirname "$0")
echo "$*" >>"$top/asked"
while [ "$1" != --session-dir ]; do shift || exit 2; done
end=$(sed -n 1p "$top/script"); sed -i 1d "$top/script"
case $end in fine | dear) error=null ;; *) error="\"$end\"" ;; esac
[ "$end" = dear ] && usd=5 || usd=0.5
printf '{"type":"message","message":{"role":"assistant","errorMessage":%s,"usage":{"input":1,"cost":{"total":%s}}}}\n' \
    "$error" "$usd" >>"$2/made.jsonl"
[ "$end" != dear ] || sleep 60
"#;

/// The hold: it runs its command. The reader of ends takes the last line that is not blank as the word, up
/// to its first colon.
const HOLD: &str = "#!/bin/sh\nshift 2\nexec \"$@\"\n";
const ENDED: &str =
    "#!/bin/sh\nfor log; do :; done\ngrep -v '^$' \"$log\" | tail -n 1 | sed 's/:.*//'\n";

struct Job {
    _dir: TempDir,
    top: PathBuf,
}

impl Job {
    fn new() -> Job {
        let dir = TempDir::new();
        let top = dir.programs("job");
        let job = Job { _dir: dir, top };
        for (name, text) in [("client-program", CLIENT), ("hold", HOLD), ("ended", ENDED)] {
            job.write(name, text);
            fs::set_permissions(job.top.join(name), fs::Permissions::from_mode(0o755))
                .expect("its mode");
        }
        for name in ["sessions", "holds", "meter"] {
            fs::create_dir(job.top.join(name)).expect("a directory of the job");
        }
        let at = job.top.display();
        job.write(
            "settings",
            &format!(
                "LIMIT_USD=10\nRESERVE_USD=2\nCLIENT={at}/client-program\nHOLD={at}/hold\nENDED={at}/ended\nPROVIDER=made\n\
                 AGENT='fa ma high'\nWORKER='fa mw high'\nPAUSE_SECONDS=0\n\
                 NO_CREDENTIALS='no credentials'\nOUTAGE_SECONDS=600\n"
            ),
        );
        job.write("brief.md", "Do it.\n");
        job
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.top.join(name), text).expect("write a file of the job");
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.top.join(name)).unwrap_or_default()
    }

    /// Runs one script of the live job on this one. JOB_BOX says that the box stands already, so the
    /// case needs no sandbox.
    fn run(&self, script: &str, words: &[&str]) -> Output {
        Command::new("sh")
            .arg(tree().join("examples/planned-job/live").join(script))
            .arg(&self.top)
            .args(words)
            .env("JOB_BOX", "1")
            .env("PLANNING_ACTION", "decide")
            .env("PLANNING_NODE", "root")
            .env("PLANNING_BRIEF", self.top.join("brief.md"))
            .output()
            .expect("the script starts")
    }

    fn spent(&self) -> (bool, String) {
        let done = self.run("spent.sh", &[]);
        (
            done.status.success(),
            String::from_utf8_lossy(&done.stdout).trim().to_string(),
        )
    }

    fn session(&self, name: &str, text: &str) -> PathBuf {
        let dir = self.top.join("sessions").join(name);
        fs::create_dir_all(&dir).expect("a session's directory");
        fs::write(dir.join("r.jsonl"), text).expect("its record");
        dir
    }

    fn end(&self) -> serde_json::Value {
        let dirs = fs::read_dir(self.top.join("sessions")).expect("the sessions");
        let dirs: Vec<PathBuf> = dirs.map(|entry| entry.expect("a session").path()).collect();
        assert_eq!(dirs.len(), 1, "{dirs:?}");
        read_json(&dirs[0].join("end.json"))
    }
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).expect("read the file")).expect("it is JSON")
}

fn reply(usd: &str) -> String {
    format!(
        "{{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"usage\":{{\"input\":3,\"cost\":{{\"total\":{usd}}}}}}}}}\n"
    )
}

/// The meter adds up every reply of every session, also beside a line that is still being written, and
/// puts the reserve of 2 USD on top. Rejects one that reads the last reply alone or one session.
#[test]
fn the_meter_adds_up_each_reply_of_each_session_with_the_reserve() {
    let job = Job::new();
    assert_eq!(job.spent(), (true, "2.0000".to_string()));
    job.session("a", &(reply("0.25") + &reply("0.5")));
    job.session("b", &(reply("1.0") + "{\"type\":\"message\",\"mess"));
    assert_eq!(job.spent(), (true, "3.7500".to_string()));
}

/// A reading fails where the bill is not known: a reply with tokens and no price, and a sum below an
/// earlier one. Rejects a meter by which a model without a price is free, and one by which an agent
/// that removes its record gives the job its money back.
#[test]
fn the_meter_fails_on_a_reply_without_a_price_and_on_a_record_that_is_gone() {
    let job = Job::new();
    job.session("a", &reply("0"));
    assert!(!job.spent().0);

    let job = Job::new();
    let gone = job.session("a", &reply("1.5"));
    job.session("b", &reply("1.0"));
    assert_eq!(job.spent(), (true, "4.5000".to_string()));
    fs::remove_dir_all(gone).expect("remove the record");
    assert!(!job.spent().0);
}

/// A busy provider is waited for in the same session, and any other end is taken as it is. Rejects a
/// start that asks a provider again behind a stop, and one that gives a step up at the first throttle.
#[test]
fn a_busy_provider_is_asked_again_in_the_same_session_and_a_stop_is_not() {
    let job = Job::new();
    job.write("script", "transient\ntransient\nfine\n");
    assert!(job.run("agent.sh", &["step"]).status.success());
    let asked = job.read("asked");
    let asked: Vec<&str> = asked.lines().collect();
    assert_eq!(asked.len(), 3);
    assert!(
        !asked[0].contains("--continue") && asked[0].contains("--model made/ma --thinking high"),
        "{}",
        asked[0]
    );
    assert!(asked[1].contains("--continue") && asked[2].contains("--continue"));
    assert_eq!(
        (&job.end()["status"], &job.end()["waits"]),
        (&0.into(), &2.into())
    );

    let job = Job::new();
    job.write("script", "stop\nfine\n");
    let done = job.run("agent.sh", &["step"]);
    assert_eq!(done.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&done.stdout).ends_with("\nstop\n"));
    assert_eq!(job.read("asked").lines().count(), 1);
    assert_eq!(job.end()["error"], "stop");
}

/// A host that gives no credentials is waited for in the same session, longer than a busy provider is, and
/// the log holds where the outage began and ended. Rejects a start that fails its step at the first such call, and one
/// that counts the outage among the four waits for a busy provider.
#[test]
fn a_call_without_credentials_waits_and_goes_on_in_the_same_session() {
    let job = Job::new();
    job.write(
        "script",
        &("other: no credentials\n".repeat(6) + "transient\nfine\n"),
    );
    let done = job.run("agent.sh", &["step"]);
    assert!(done.status.success(), "{done:?}");
    let asked = job.read("asked");
    let asked: Vec<&str> = asked.lines().collect();
    assert_eq!(asked.len(), 8);
    assert!(asked[1..7]
        .iter()
        .all(|line| line.contains("--continue") && line.contains("no credentials for the model")));
    assert!(asked[7].contains("The provider was busy."));
    let end = job.end();
    assert_eq!((&end["status"], &end["waits"]), (&0.into(), &7.into()));
    assert!(end["without_credentials"].is_u64(), "{end}");
    let log = job.read("outages.log");
    let log: Vec<&str> = log.lines().collect();
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(log[0].ends_with(": no credentials for the model: other: no credentials"));
    assert!(log[1].contains(": the model answers again; there were no credentials from 20"));
}

/// An outage has an end: behind OUTAGE_SECONDS the session ends at its own status, with the outage's minutes as the
/// last line, which the driver takes into the stop. Rejects a session that waits for ever.
#[test]
fn an_outage_past_its_time_ends_the_session() {
    let job = Job::new();
    job.write("script", &"other: no credentials\n".repeat(50));
    let settings = job.read("settings") + "OUTAGE_SECONDS=2\nPAUSE_SECONDS=1\n";
    job.write("settings", &settings);
    let done = job.run("agent.sh", &["step"]);
    assert_eq!(done.status.code(), Some(69));
    let said = String::from_utf8_lossy(&done.stdout).to_string();
    let said = said.lines().last().expect("a last line");
    assert!(
        said.starts_with("agent.sh: no credentials for the model from 20")
            && said.ends_with(", so this session ends: other: no credentials"),
        "{said}"
    );
    assert!((2..=3).contains(&job.read("asked").lines().count()));
    assert_eq!(job.read("outages.log").lines().count(), 2);
    let end = job.end();
    assert_eq!(end["status"], 69);
    assert!(end["without_credentials"].as_u64() >= Some(2), "{end}");
}

/// A stop of a provider stays a stop where its text also speaks of credentials, and another failure is no outage.
/// Rejects a start that asks again on the client's words alone.
#[test]
fn a_stop_that_speaks_of_credentials_is_never_asked_again() {
    for end in ["stop: no credentials", "other: the disk is full"] {
        let job = Job::new();
        job.write("script", &format!("{end}\nfine\n"));
        assert_eq!(job.run("agent.sh", &["step"]).status.code(), Some(1));
        assert_eq!(job.read("asked").lines().count(), 1, "{end}");
        assert_eq!(job.read("outages.log"), "", "{end}");
    }
}

/// A box binds each path of WRITE, and a rename onto a bound file fails. A credential helper that replaces its cache
/// then fails once the cache is old, so no job is laid with a file there.
#[test]
fn no_job_is_laid_with_a_file_to_write() {
    let job = Job::new();
    let at = job.top.display();
    let settings = |write: &str, step: u32| {
        job.read("settings")
            + &format!(
                "REQUEST={at}/brief.md\nMODELS={at}/brief.md\nPANEL=\nSTEP_SECONDS={step}\nWRITE='{write}'\n"
            )
    };
    let lay = |write: &str, step: u32| {
        job.write("new-settings", &settings(write, step));
        let done = Command::new("sh")
            .arg(tree().join("examples/planned-job/live/lay.sh"))
            .args([job.top.join("new-settings"), job.top.join("laid")])
            .output()
            .expect("the script starts");
        assert!(!done.status.success());
        String::from_utf8_lossy(&done.stderr).to_string()
    };
    let said = lay(&format!("{at}/sessions {at}/brief.md"), 900);
    assert!(
        said.contains(&format!("WRITE names the file {at}/brief.md")),
        "{said}"
    );
    // A directory passes, and the next rule refuses the wait: it is no shorter than the session.
    let said = lay(&format!("{at}/sessions"), 600);
    assert!(
        said.contains("OUTAGE_SECONDS 600 is not below STEP_SECONDS 600"),
        "{said}"
    );
    assert!(!job.top.join("laid").exists());
}

/// No session starts once the spend with its reserve reaches the limit: 8 USD spent and 2 in reserve
/// reach 10. Rejects a start that reads the limit against the bare sum.
#[test]
fn no_session_starts_at_the_limit() {
    let job = Job::new();
    job.write("script", "fine\nfine\n");
    job.session("a", &reply("7.9"));
    assert!(job.run("agent.sh", &["step"]).status.success());
    let done = job.run("agent.sh", &["step"]);
    assert_eq!(done.status.code(), Some(75));
    assert_eq!(job.read("asked").lines().count(), 1);
}

fn git(dir: &Path, words: &[&str]) -> String {
    let done = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=made",
            "-c",
            "user.email=made@example.invalid",
        ])
        .args(words)
        .output()
        .expect("git starts");
    assert!(done.status.success(), "{words:?}: {done:?}");
    String::from_utf8_lossy(&done.stdout).trim().to_string()
}

impl Job {
    /// A job whose plan has the piece `piece` out as the ticket 7 at revision 2. The plan's program keeps
    /// the last event it was given as `applied`.
    fn with_ticket() -> Job {
        let job = Job::new();
        let repo = job.top.join("repo");
        for dir in ["nodes", "slices", "tickets"] {
            fs::create_dir_all(repo.join("planning").join(dir)).expect("a directory of the plan");
        }
        fs::create_dir(job.top.join("tickets")).expect("the tickets of the job");
        git(&repo, &["init", "-q", "-b", "main"]);
        git(
            &repo,
            &[
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "Start the repository",
            ],
        );
        git(&job.top, &["init", "-q", "--bare", "published.git"]);
        job.write("repo/planning/nodes/piece.json", r#"{"state": "released"}"#);
        job.write(
            "repo/planning/slices/piece.json",
            r#"{"revision": 2, "sent": {"kind": "ticket", "ref": "tickets/7.md"}}"#,
        );
        job.write("repo/planning/tickets/7.md", "Repair it.\n");
        job.write(
            "plan",
            "#!/bin/sh\ncp \"$3\" \"$(dirname \"$0\")/applied\"\n",
        );
        let at = job.top.display();
        let commit = git(&repo, &["rev-parse", "HEAD"]);
        let settings = job.read("settings")
            + &format!(
                "REPOSITORY={at}/repo\nCOMMIT={commit}\nLANDS_ON=main\nLANDED_CHECK=true\nLANDING_SECONDS=60\nSTEP_SECONDS=600\n\
                 PLAN='sh {at}/plan'\nAGENT_PATH=\"$PATH\"\nAGENT_ENV='JOB_BOX=1'\nLOOK_SECONDS=1\nSPENT_SECONDS=0\nGRACE_SECONDS=1\n"
            );
        job.write("settings", &settings);
        job
    }

    fn ticket(&self) -> String {
        let done = self.run("ticket.sh", &[]);
        assert!(done.status.success(), "{done:?}");
        String::from_utf8_lossy(&done.stdout).to_string()
    }
}

/// A built branch that has not landed is waited for until its time, and then its piece is a stop of the
/// plan with the branch in its reason. Rejects a clock that ends the job and leaves the plan waiting.
#[test]
fn a_ticket_that_does_not_land_in_time_becomes_a_stop_of_the_plan() {
    let job = Job::with_ticket();
    job.write("script", "fine\n");
    let dir = job.top.join("tickets/7-2");
    fs::create_dir(&dir).expect("the ticket's directory");
    let (repo, clone) = (job.top.join("repo"), dir.join("repo"));
    git(&repo, &["clone", "-q", ".", &clone.to_string_lossy()]);
    git(&clone, &["checkout", "-q", "-b", "campaign/ticket-7-2"]);
    git(
        &clone,
        &["commit", "-q", "--allow-empty", "-m", "Repair it"],
    );
    let head = git(&clone, &["rev-parse", "HEAD"]);
    job.write("tickets/7-2/ready", &format!("{head}\n"));
    job.write("tickets/7-2/land-by", "2999-01-01T00:00:00Z\n");
    job.ticket();
    assert_eq!(job.read("applied"), "");

    job.write("tickets/7-2/land-by", "2026-12-25T00:00:00Z\n");
    job.ticket();
    let event = read_json(&job.top.join("applied"));
    assert_eq!(
        (&event["type"], &event["node"]),
        (&"stopped".into(), &"piece".into())
    );
    assert_eq!(
        event["reason"],
        format!("campaign/ticket-7-2 at {head} did not land on main by 2026-12-25T00:00:00Z.")
    );
    assert!(event["needs"]
        .as_str()
        .is_some_and(|needs| !needs.is_empty()));

    // A head that landed ahead of the reading counts, also behind its time.
    fs::remove_file(job.top.join("applied")).expect("the event");
    git(&repo, &["fetch", "-q", &clone.to_string_lossy(), &head]);
    git(&repo, &["merge", "-q", "--ff-only", &head]);
    fs::create_dir(repo.join("planning/scope")).expect("the scopes");
    job.write(
        "repo/planning/scope/root.json",
        r#"{"node": "root", "closure": [], "disciplines": {}}"#,
    );
    job.ticket();
    let event = read_json(&job.top.join("applied"));
    assert_eq!(
        (&event["type"], &event["commit"]),
        (&"result".into(), &head.into())
    );
}

/// No driver watches a ticket's session, so ticket.sh reads the meter for it: 3 USD with 2 in reserve let
/// it start, and its reply of 5 reaches the limit of 10. Rejects a session that runs past the limit.
#[test]
fn a_tickets_session_ends_once_the_spend_reaches_the_limit() {
    let job = Job::with_ticket();
    job.session("a", &reply("3"));
    job.write("script", "dear\n");
    let begun = std::time::Instant::now();
    let said = job.ticket();
    assert!(said.contains("its session ended at status 124"), "{said}");
    assert!(begun.elapsed().as_secs() < 40, "{:?}", begun.elapsed());
    assert!(job
        .read("tickets/7-2/build.log")
        .ends_with("the session was ended: the spend reached the limit or cannot be read\n"));
    assert!(!job.top.join("tickets/7-2/ready").exists());
}

/// An outage that outlasts its time is a stop of the ticket's piece at once, with the outage in its reason.
/// Rejects a second session that waits again, and a failed result, which would count as a fault of the work.
#[test]
fn a_ticket_without_credentials_becomes_a_stop_of_its_piece() {
    let job = Job::with_ticket();
    job.write("script", "other: no credentials\nfine\n");
    let settings = job.read("settings") + "OUTAGE_SECONDS=0\n";
    job.write("settings", &settings);
    job.ticket();
    let event = read_json(&job.top.join("applied"));
    assert_eq!(
        (&event["type"], &event["node"]),
        (&"stopped".into(), &"piece".into())
    );
    let reason = event["reason"].as_str().expect("a reason");
    assert!(
        reason.starts_with("agent.sh: no credentials for the model from 20"),
        "{reason}"
    );
    assert_eq!(job.read("asked").lines().count(), 1);
    assert!(job.top.join("tickets/7-2/returned").exists());
}
