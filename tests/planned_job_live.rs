//! The meter, the agent's start and the ticket's return of a live job, `examples/planned-job/live`:
//! `spent.sh`, `agent.sh` and `ticket.sh` over a job of made records, with a made client, a made hold, a
//! made reader of ends and a made plan.
//! Every expected word and amount is written here by hand.

mod common;

use common::{tree, TempDir};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The client: it takes the next line of the file `script`, which is the word its reply ends with, and
/// writes one reply of 0.50 USD into its session's directory. It keeps its words in `asked`. At the word
/// `dear` its reply costs 5 USD, and it goes on for a minute. Where the file `act` stands, it runs that first, as
/// the agent's own commands. It lists the models `ma`, `mb`, `mc` and `mw`.
const CLIENT: &str = r#"#!/bin/sh
top=$(dirname "$0")
case $* in *--list-models*) printf 'made ma\nmade mb\nmade mc\nmade mw\n'; exit ;; esac
echo "$*" >>"$top/asked"
if [ -f "$top/act" ]; then sh "$top/act"; fi
while [ "$1" != --session-dir ]; do shift || exit 2; done
end=$(sed -n 1p "$top/script"); sed -i 1d "$top/script"
case $end in fine | dear) error=null ;; *) error="\"$end\"" ;; esac
[ "$end" = dear ] && usd=5 || usd=0.5
printf '{"type":"message","message":{"role":"assistant","errorMessage":%s,"usage":{"input":1,"cost":{"total":%s}}}}\n' \
    "$error" "$usd" >>"$2/made.jsonl"
[ "$end" != dear ] || sleep 60
"#;

/// The sandbox: it takes the words of `bwrap` that box.sh uses, sets the variables and runs the command.
const BWRAP: &str = r#"#!/bin/sh
echo "$*" >>"$(dirname "$0")/boxes"
while :; do
    case $1 in
    --setenv) export "$2=$3"; shift 3 ;;
    --bind | --ro-bind) shift 3 ;;
    --dev | --proc | --tmpfs) shift 2 ;;
    --chdir) cd "$2"; shift 2 ;;
    --die-with-parent) shift ;;
    *) exec "$@" ;;
    esac
done
"#;

/// The hold: it runs its command. The reader of ends takes the last line that is not blank as the word, up
/// to its first colon.
const HOLD: &str = "#!/bin/sh\nshift 2\nexec \"$@\"\n";
const ENDED: &str =
    "#!/bin/sh\nfor log; do :; done\ngrep -v '^$' \"$log\" | tail -n 1 | sed 's/:.*//'\n";

/// Names the shell that the scripts run under; without it the host's own `sh`.
const SHELL: &str = "LIVE_SHELL";

struct Job {
    _dir: TempDir,
    top: PathBuf,
}

impl Job {
    fn new() -> Job {
        let dir = TempDir::new();
        let top = dir.programs("job");
        let job = Job { _dir: dir, top };
        for (name, text) in [
            ("client-program", CLIENT),
            ("hold", HOLD),
            ("ended", ENDED),
            ("bwrap", BWRAP),
        ] {
            job.write(name, text);
            fs::set_permissions(job.top.join(name), fs::Permissions::from_mode(0o755))
                .expect("its mode");
        }
        if let Some(shell) = std::env::var_os(SHELL) {
            std::os::unix::fs::symlink(shell, job.top.join("sh")).expect("the shell of this run");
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
                 NO_MODEL='no credentials'\nOUTAGE_SECONDS=600\nREAD=''\nWRITE=''\nPLAN='sh {at}/plan'\n"
            ),
        );
        job.write("brief.md", "Do it.\n");
        // The plan's program keeps the last event it was given.
        job.write(
            "plan",
            "#!/bin/sh\ncp \"$3\" \"$(dirname \"$0\")/applied\"\n",
        );
        fs::create_dir(job.top.join("repo")).expect("the plan's repository");
        job
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.top.join(name), text).expect("write a file of the job");
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.top.join(name)).unwrap_or_default()
    }

    /// Runs one script of the live job on this one, with the made sandbox ahead of the host's.
    fn run(&self, script: &str, words: &[&str]) -> Output {
        Command::new("sh")
            .arg(tree().join("examples/planned-job/live").join(script))
            .arg(&self.top)
            .args(words)
            .env("PATH", self.path())
            .env("PLANNING_ACTION", "decide")
            .env("PLANNING_NODE", "root")
            .env("PLANNING_BRIEF", self.top.join("brief.md"))
            .output()
            .expect("the script starts")
    }

    fn path(&self) -> String {
        let host = std::env::var("PATH").expect("a PATH");
        format!("{}:{host}", self.top.display())
    }

    /// Adds lines to the job's settings. A later line of one name holds.
    fn set(&self, lines: &str) {
        self.write("settings", &(self.read("settings") + lines));
    }

    /// Puts a program ahead of the host's own of that name.
    fn program(&self, name: &str, text: &str) {
        self.write(name, text);
        fs::set_permissions(self.top.join(name), fs::Permissions::from_mode(0o755))
            .expect("its mode");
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

/// The host's program of that name, by its PATH.
fn host(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let mut places = std::env::split_paths(&path).map(|dir| dir.join(name));
    places.find(|place| place.is_file())
}

/// The host's `sh` is dash on one system and bash on another, and each has words that the other refuses or
/// reads its own way. Every other case of this file runs once more under each of the two that the host has.
#[test]
fn every_case_holds_under_dash_and_under_bash() {
    let shells: Vec<PathBuf> = ["dash", "bash"].into_iter().filter_map(host).collect();
    assert!(!shells.is_empty(), "the host has neither shell");
    for shell in shells {
        let done = Command::new(std::env::current_exe().expect("this program"))
            .args(["--skip", "every_case_holds_under_dash_and_under_bash"])
            .env(SHELL, &shell)
            .output()
            .expect("the cases start");
        let said = String::from_utf8_lossy(&done.stdout);
        assert!(done.status.success(), "{}:\n{said}", shell.display());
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

/// The meter compares its earlier sum in the digits that its log holds. Rejects one that rounds it, by which a second
/// reading of the same records calls one of them gone.
#[test]
fn a_second_reading_of_the_same_records_is_no_lost_record() {
    let job = Job::new();
    job.session("a", &reply("12.3456789"));
    assert_eq!(job.spent(), (true, "14.3457".to_string()));
    assert_eq!(job.spent(), (true, "14.3457".to_string()));
}

/// Two calls of the meter overlap: another reply comes and a second call keeps its higher sum, while the first is at the
/// records. Rejects a meter that then calls a record gone, one that forgets the higher sum behind a slower
/// call's lower one, and one that passes the records that it could read.
#[test]
fn two_calls_of_the_meter_at_once_are_no_lost_record() {
    let job = Job::new();
    job.session("a", &reply("1"));
    let find = host("find").expect("a find");
    let (at, find) = (job.top.display(), find.display());
    job.program(
        "find",
        &format!(
            "#!/bin/sh\n{find} \"$@\"\nmkdir -p {at}/sessions/b\ncp {at}/sessions/a/r.jsonl {at}/sessions/b/\n\
             echo '2026-12-25T00:00:00Z 2' >>{at}/meter/log\n"
        ),
    );
    assert_eq!(job.spent(), (true, "3.0000".to_string()));
    fs::remove_file(job.top.join("find")).expect("the made find");
    assert_eq!(job.spent(), (true, "4.0000".to_string()));

    job.write(
        "meter/log",
        "2026-12-25T00:00:00Z 2\n2026-12-25T00:00:00Z 1\n",
    );
    fs::remove_dir_all(job.top.join("sessions/b")).expect("a session of the job");
    assert!(!job.spent().0);

    job.write("meter/log", "");
    job.program("find", &format!("#!/bin/sh\n{find} \"$@\"\nexit 1\n"));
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

/// A model that no call reaches is waited for in the same session, longer than a busy provider is, and
/// the log holds where the outage began and ended. Rejects a start that fails its step at the first such call, and one
/// that counts the outage among the four waits for a busy provider.
#[test]
fn a_call_without_model_waits_and_goes_on_in_the_same_session() {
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
        .all(|line| line.contains("--continue") && line.contains("No model was reached.")));
    assert!(asked[7].contains("The provider was busy."));
    let end = job.end();
    assert_eq!((&end["status"], &end["waits"]), (&0.into(), &7.into()));
    assert!(end["without_model"].is_u64(), "{end}");
    let log = job.read("outages.log");
    let log: Vec<&str> = log.lines().collect();
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(log[0].ends_with(": no model was reached: other: no credentials"));
    assert!(log[1].contains(": a model answers again; none was reached from 20"));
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
        said.starts_with("agent.sh: no model was reached from 20")
            && said.ends_with(", so this session ends: other: no credentials"),
        "{said}"
    );
    assert!((2..=3).contains(&job.read("asked").lines().count()));
    assert_eq!(job.read("outages.log").lines().count(), 2);
    let end = job.end();
    assert_eq!(end["status"], 69);
    assert!(end["without_model"].as_u64() >= Some(2), "{end}");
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
                "REQUEST={at}/brief.md\nMODELS={at}/brief.md\nPANEL=\nOWNER=ada\nSUCCESSOR=ben\nSTEP_SECONDS={step}\nWRITE='{write}'\n"
            )
    };
    let lay = |write: &str, step: u32| {
        job.write("new-settings", &settings(write, step));
        let done = Command::new("sh")
            .arg(tree().join("examples/planned-job/live/lay.sh"))
            .args([job.top.join("new-settings"), job.top.join("laid")])
            .env("PATH", job.path())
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
    /// A job whose plan has the piece `piece` out as the ticket 7 at revision 2.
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
        git(&job.top, &["clone", "-q", "--bare", "repo", "landing.git"]);
        job.write("repo/planning/nodes/piece.json", r#"{"state": "released"}"#);
        job.write(
            "repo/planning/slices/piece.json",
            r#"{"revision": 2, "sent": {"kind": "ticket", "ref": "tickets/7.md"}}"#,
        );
        job.write("repo/planning/tickets/7.md", "Repair it.\n");
        let at = job.top.display();
        let commit = git(&repo, &["rev-parse", "HEAD"]);
        let settings = job.read("settings")
            + &format!(
                "REPOSITORY={at}/repo\nCOMMIT={commit}\nLANDS_ON=main\nLANDED_CHECK=true\nLANDING_SECONDS=60\nSTEP_SECONDS=600\n\
                 AGENT_PATH=\"$PATH\"\nAGENT_ENV='LANG=C'\nLOOK_SECONDS=1\nSPENT_SECONDS=0\nGRACE_SECONDS=1\n"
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

/// A session that ended by itself during a look keeps its own status: in the watcher's pause, over which the time passed its
/// limit, and while the watcher read the meter, which then reached its own. Rejects a watcher that throws away what
/// such a session committed.
#[test]
fn a_session_that_ended_ahead_of_the_look_keeps_its_work() {
    for (slow, settings, spent) in [
        ("sleep", "STEP_SECONDS=1\nSPENT_SECONDS=600\n", "0.1"),
        ("find", "", "7.7"),
    ] {
        let job = Job::with_ticket();
        job.set(settings);
        job.session("a", &reply(spent));
        job.write("script", "fine\n");
        // The program lasts until the session's end is on record, and 2 seconds more. The session goes on only once it runs.
        let at = job.top.display();
        let pause = host("sleep").expect("a sleep").display().to_string();
        let program = host(slow).expect("the program").display().to_string();
        job.write(
            "act",
            &format!(
                "n=0\nuntil [ -e {at}/looks ] || [ $n -gt 600 ]; do {pause} 0.05; n=$((n + 1)); done\n\
                 git -c user.name=made -c user.email=made@example.invalid commit -q --allow-empty -m 'Repair it'\n"
            ),
        );
        job.program(
            slow,
            &format!(
                "#!/bin/sh\nrunning() {{ ls {at}/sessions/*-ticket-*/start.json >/dev/null 2>&1; }}\n\
                 case $1 in [0-9]*) ;; */sessions) running || exec {program} \"$@\" ;; *) exec {program} \"$@\" ;; esac\n\
                 : >{at}/looks\nn=0\n\
                 until ls {at}/sessions/*/end.json >/dev/null 2>&1 || [ $n -gt 600 ]; do {pause} 0.05; n=$((n + 1)); done\n{pause} 2\n\
                 exec {program} \"$@\"\n"
            ),
        );
        let said = job.ticket();
        assert!(said.contains("ticket 7: built at"), "{slow}: {said}");
        let log = job.read("tickets/7-2/build.log");
        assert!(!log.contains("the session was ended"), "{slow}: {log}");
    }
}

/// A landing is late by the last reading of the branch. Here another ticket's session runs behind that reading, and
/// the head lands in time meanwhile. Rejects a stop of a piece whose landing nobody had looked for.
#[test]
fn a_landing_that_was_not_read_yet_is_not_late() {
    let job = Job::with_ticket();
    job.rows(&[]);
    job.built();
    job.write("repo/planning/nodes/early.json", r#"{"state": "released"}"#);
    job.write(
        "repo/planning/slices/early.json",
        r#"{"revision": 1, "sent": {"kind": "ticket", "ref": "tickets/6.md"}}"#,
    );
    job.write("repo/planning/tickets/6.md", "Repair the other.\n");
    job.write("script", "fine\n");
    let at = job.top.display();
    job.write(
        "act",
        &format!(
            "sleep 1\ngit -C {at}/repo fetch -q ../tickets/7-2/repo campaign/ticket-7-2\ngit -C {at}/repo merge -q --ff-only FETCH_HEAD\n\
             date -u +%Y-%m-%dT%H:%M:%SZ >{at}/tickets/7-2/land-by\n"
        ),
    );
    job.ticket();
    assert_eq!(job.read("applied"), "");
    job.write("script", "fine\n");
    job.write("act", "");
    job.ticket();
    assert!(job.top.join("tickets/7-2/returned").exists());
    let event = read_json(&job.top.join("tickets/7-2/result.json"));
    assert_eq!(event["passed"], true, "{event}");
}

/// An outage that outlasts its time is a stop of the ticket's piece at once, with the outage in its reason.
/// Rejects a second session that waits again, and a failed result, which would count as a fault of the work.
#[test]
fn a_ticket_without_model_becomes_a_stop_of_its_piece() {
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
        reason.starts_with("agent.sh: no model was reached from 20"),
        "{reason}"
    );
    assert_eq!(job.read("asked").lines().count(), 1);
    assert!(job.top.join("tickets/7-2/returned").exists());
}

/// A client that an agent started by itself stands in the bill as it runs: at the client's own place, and at the one
/// that agent.sh gives it. Rejects a meter that reads the sessions of agent.sh alone.
#[test]
fn the_meter_counts_a_client_that_an_agent_started_by_itself() {
    let job = Job::new();
    job.session("a", &reply("0.25"));
    job.session("a/strays/--work--", &reply("1.5"));
    job.session("../client/sessions/--work--", &reply("2.0"));
    assert_eq!(job.spent(), (true, "5.7500".to_string()));
}

/// A stop of a provider in such a client ends the session with that stop as the last line, where the hold reads
/// it, also where the session itself ended well. Rejects a start by which the work goes on behind that stop.
#[test]
fn a_stop_in_a_client_of_the_agents_own_reaches_the_hold() {
    let stray = |end: &str| {
        let job = Job::new();
        job.write("script", "fine\n");
        job.write(
            "act",
            &format!(
                "mkdir -p \"$PI_CODING_AGENT_SESSION_DIR/w\"\n\
                 echo '{{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"errorMessage\":\"{end}\"}}}}' >\"$PI_CODING_AGENT_SESSION_DIR/w/r.jsonl\"\n"
            ),
        );
        let done = job.run("agent.sh", &["step"]);
        let said = String::from_utf8_lossy(&done.stdout).trim_end().to_string();
        (done.status.code(), said)
    };
    let (code, said) = stray("stop: a filter ended it");
    assert_eq!(code, Some(1));
    assert!(said.ends_with("\nstop: a filter ended it"), "{said}");
    assert_eq!(stray("other: the disk is full").0, Some(0));
}

/// An agent starts another one through agent.sh, under the hold, the limit and the meter, with tools that change
/// nothing. Rejects a way that leaves the reader's session without a record or lets it start at the limit.
#[test]
fn an_agent_starts_a_fresh_reader_through_the_hold_and_the_limit() {
    let job = Job::new();
    job.write("script", "fine\nfine\n");
    assert!(job.run("agent.sh", &["step"]).status.success());
    let told = job.read("asked");
    let way = format!(
        "sh '{}/examples/planned-job/live/agent.sh' '{}' fresh FILE",
        tree().display(),
        job.top.display()
    );
    assert!(told.contains(&way), "{told}");

    let brief = job.top.join("brief.md");
    let brief = brief.to_string_lossy();
    assert!(job.run("agent.sh", &["fresh", &brief]).status.success());
    let asked = job.read("asked");
    let asked = asked.lines().last().expect("the reader's words");
    assert!(
        asked.contains("--tools read,grep,find,ls --") && asked.contains("--model made/mw"),
        "{asked}"
    );
    job.set("LIMIT_USD=3\n");
    let refused = job.run("agent.sh", &["fresh", &brief]);
    assert_eq!(refused.status.code(), Some(75));
}

/// A step that reached no model says so in the plan's log, which the driver compares to tell a session that
/// changed nothing. Rejects one that leaves the log as it was, by which two outages stop a piece, and an event of a
/// session that reached its model.
#[test]
fn a_step_that_reached_no_model_leaves_an_event_that_changes_nothing() {
    let job = Job::new();
    job.set("OUTAGE_SECONDS=0\n");
    job.write("script", "other: no credentials\nother: the disk is full\n");
    let done = job.run("agent.sh", &["step"]);
    assert_eq!(done.status.code(), Some(69));
    let event = read_json(&job.top.join("applied"));
    assert_eq!(
        (&event["type"], &event["node"], &event["changes"]),
        (&"refined".into(), &"root".into(), &serde_json::json!({}))
    );
    let note = event["note"].as_str().expect("a note");
    assert!(
        note.contains("no model was reached from 20") && note.contains("`decide root`"),
        "{note}"
    );
    fs::remove_file(job.top.join("applied")).expect("the event");
    assert_eq!(job.run("agent.sh", &["step"]).status.code(), Some(1));
    assert!(!job.top.join("applied").exists());
}

/// The words of lay.sh on a panel whose first two seats vote, by the names of their families and of the arbiter's,
/// and the job that it laid.
fn laid(families: [&str; 3], settings: &str) -> (Job, String) {
    laid_as("laid", families, settings)
}

/// The same for a job's directory of another name.
fn laid_as(name: &str, families: [&str; 3], settings: &str) -> (Job, String) {
    let job = Job::with_ticket();
    let at = job.top.display();
    let [a, b, c] = families;
    let base = job.read("settings");
    job.write(
        "new-settings",
        &format!(
            "{base}REQUEST={at}/brief.md\nMODELS={at}/brief.md\nLIMIT_FROM=made\nAUDITORS=2\nROUNDS=3\nSEAT_SECONDS=60\nOUTAGE_SECONDS=60\nDRIVE=true\n\
             OWNER=ada\nSUCCESSOR=ben\nINTERVAL=0\n\
             PANEL='a1 {a} ma high\nb1 {b} mb high\nc1 {c} mc high'\n{settings}"
        ),
    );
    let done = Command::new("sh")
        .arg(tree().join("examples/planned-job/live/lay.sh"))
        .args([job.top.join("new-settings"), job.top.join(name)])
        .env("PATH", job.path())
        .output()
        .expect("the script starts");
    let said = String::from_utf8_lossy(&done.stderr).to_string();
    assert_eq!(done.status.success(), said.is_empty(), "{done:?}");
    (job, said)
}

/// The clock asks under the name of the job's directory, for the duty's two holders, and the runtime takes ASCII letters,
/// digits, `-` and `_` alone, and 200 bytes. The job's programs hold its path between quotes. Rejects a launcher that lays
/// a job whose every ask is refused.
#[test]
fn no_job_is_laid_under_a_name_that_the_runtime_refuses() {
    let long = "a".repeat(191);
    for (name, settings, told) in [
        ("job.2026-12-25", "", "directory is \"job.2026-12-25\""),
        ("jöb", "", "directory is \"jöb\""),
        (&long, "", "directory is longer than 190 bytes"),
        ("a b/job", "", "holds a blank"),
        ("job", "OWNER=ada.l\n", "OWNER is \"ada.l\""),
        ("job", "SUCCESSOR=\n", "SUCCESSOR is \"\""),
        ("job", "SUCCESSOR=ada\n", "are both ada"),
    ] {
        let (job, said) = laid_as(name, ["fb", "fc", "fd"], settings);
        assert!(said.contains(told), "{name}: {said}");
        assert!(!job.top.join(name).exists(), "{name}");
    }
    let (job, said) = laid_as("Job_2026-12-25", ["fb", "fc", "fd"], "");
    assert_eq!(said, "");
    assert!(job.top.join("Job_2026-12-25/driver").exists());
}

/// The first two seats vote, and the third is asked at a split alone. Rejects a launcher that counts the arbiter's
/// family among those that vote.
#[test]
fn no_job_is_laid_whose_two_votes_are_of_one_family() {
    let (job, said) = laid(["fb", "fb", "fc"], "ARBITER_SHARES='made'\n");
    assert!(
        said.contains("each of the first 2 seats, which vote, is of the family fb"),
        "{said}"
    );
    assert!(!job.top.join("laid/driver").exists());
}

/// The arbiter settles a split between two votes, so it is of neither family. A host without a third one says so.
/// Rejects a launcher that seats an arbiter beside a vote of its own family without a word.
#[test]
fn an_arbiter_of_a_voting_family_takes_a_reason() {
    let (job, said) = laid(["fb", "fc", "fd"], "");
    assert_eq!(said, "");
    assert!(job.top.join("laid/landing.git/HEAD").exists());
    let (_job, said) = laid(["fb", "fc", "fb"], "");
    assert!(
        said.contains("the arbiter c1 is of the family fb, which votes already"),
        "{said}"
    );
    let (job, said) = laid(
        ["fb", "fc", "fb"],
        "ARBITER_SHARES='the client reaches no third family'\n",
    );
    assert_eq!(said, "");
    assert!(job.read("laid/settings").contains("ARBITER_SHARES="));
}

/// The runtime: at a request it runs the job's driver and asks the job's state, as the applier and the verifier do, and
/// the second request finds the plan done.
const RUNTIME: &str = r#"#!/bin/sh
[ "$1" = request ] || exit 0
id=$(jq -r .id "$2") job=$(jq -r .target "$2") owner=$(jq -r .owner "$2")
mkdir -p "$id/assignments/$owner"
echo '- authority: 1' >"$id/assignments/$owner/$id.md"
if [ -s "$job/driver.starts" ]; then plan=done; else "$job/driver" && plan=$("$job/state" | jq -r .action); fi
printf -- '- driver: none\n- plan: %s\n' "$plan" >"$id/evidence.md"
printf '{"evidence": "%s/evidence.md"}\n' "$id" >"$id/result.json"
"#;

/// The clock asks until the plan is done, over the two programs that lay.sh wrote. The kill waits for a session at
/// work with a reply of its own, records what stood, and ends the driver alone. Rejects a script of the two that a shell of the
/// host does not take, and a kill that comes ahead of the reply.
#[test]
fn the_clock_ends_with_the_plan_and_the_kill_ends_the_driver() {
    let (job, said) = laid(["fb", "fc", "fd"], "");
    assert_eq!(said, "");
    job.program("factory-runtime", RUNTIME);
    let live = tree().join("examples/planned-job/live");
    let run = |script: &str, words: &[&str]| {
        Command::new("sh")
            .arg(live.join(script))
            .arg(job.top.join("laid"))
            .args(words)
            .env("PATH", job.path())
            .output()
            .expect("the script starts")
    };
    let done = run("keep.sh", &[]);
    assert!(done.status.success(), "{done:?}");
    let log = job.read("laid/keep.log");
    let told: Vec<_> = log
        .lines()
        .filter_map(|line| line.split_once(' '))
        .collect();
    assert_eq!(told.len(), 2, "{log}");
    assert_eq!(told[0].1, "laid-1 driver none plan size");
    assert_eq!(told[1].1, "laid-2 driver none plan done");

    let mut driver = Command::new("sleep").arg("60").spawn().expect("a driver");
    let pid = driver.id();
    let start = common::start_of(rustix::process::Pid::from_child(&driver)).expect("its start");
    let drive = job.top.join("laid/repo/planning/.drive");
    fs::create_dir_all(&drive).expect("the driver's directory");
    job.write("laid/driver.starts", &format!("made 0 {pid} {start}\n"));
    job.write("laid/repo/planning/events.jsonl", "ok\n");
    job.write("laid/repo/planning/.drive/session.json", "{}");
    job.write(
        "laid/repo/planning/.drive/step-001.md",
        "# Planning step 1: campaign suite\n",
    );
    // Each of the four lacks one thing: a reply, one with output, one of its own model, or a process that runs.
    job.write("agent.sh", "read -r _\n");
    let mut agents: Vec<_> = (0..3)
        .map(|_| {
            let mut agent = Command::new("sh");
            agent.arg(job.top.join("agent.sh")).stdin(Stdio::piped());
            agent.spawn().expect("an agent")
        })
        .collect();
    let mut names: Vec<_> = agents
        .iter()
        .map(|agent| format!("1-worker-{}", agent.id()))
        .collect();
    names.push("1-worker-4194305".to_string());
    let answer = r#"{"type":"message","message":{"role":"assistant","usage":{"output":7}}}"#;
    let error = r#"{"type":"message","message":{"role":"assistant","usage":{"output":0}}}"#;
    let records = ["", "r.jsonl", "strays/r.jsonl", "r.jsonl"];
    for ((name, record), text) in names.iter().zip(records).zip(["", error, answer, answer]) {
        let dir = format!("laid/sessions/{name}");
        fs::create_dir_all(job.top.join(&dir).join("strays")).expect("a session's directory");
        job.write(&format!("{dir}/start.json"), "{}");
        if !record.is_empty() {
            job.write(&format!("{dir}/{record}"), &format!("{text}\n"));
        }
    }
    // The first look comes ahead of the answer, which `sleep` writes.
    job.program(
        "sleep",
        &format!(
            "#!/bin/sh\necho '{answer}' >'{}/laid/sessions/{}/r.jsonl'\n",
            job.top.display(),
            names[0]
        ),
    );
    let done = run("kill.sh", &["campaign", "worker"]);
    assert!(done.status.success(), "{done:?}");
    for agent in &mut agents {
        drop(agent.stdin.take());
        agent.wait().expect("an agent's end");
    }
    let ended = driver.wait().expect("its end");
    assert_eq!(
        std::os::unix::process::ExitStatusExt::signal(&ended),
        Some(9)
    );
    let kill = read_json(&job.top.join("laid/kills/1.json"));
    assert_eq!((&kill["pid"], &kill["steps"]), (&pid.into(), &1.into()));
    assert_eq!(kill["sessions"], serde_json::json!([names[0]]));
    // The digest that `printf 'ok\n' | sha256sum` gives.
    let ok = "dc51b8c96c2d745df3bd5590d990230a482fd247123599548e0632fdbf97fc22";
    assert_eq!(
        (&kill["log_bytes"], &kill["log_sha256"]),
        (&3.into(), &ok.into())
    );
}

/// A job whose repository asks for a review by a skill is laid where that skill stands.
#[test]
fn no_job_is_laid_without_a_file_that_its_gates_need() {
    let (_job, said) = laid(["fb", "fc", "fd"], "NEEDS=/nowhere/fresh-review/SKILL.md\n");
    assert!(
        said.contains("/nowhere/fresh-review/SKILL.md is absent or empty"),
        "{said}"
    );
}

impl Job {
    /// The branch of the ticket 7 with one commit, built and in time to land. Its head.
    fn built(&self) -> String {
        let dir = self.top.join("tickets/7-2");
        fs::create_dir(&dir).expect("the ticket's directory");
        let clone = dir.join("repo");
        git(
            &self.top,
            &["clone", "-q", "repo", &clone.to_string_lossy()],
        );
        let landing = self.top.join("landing.git");
        git(
            &clone,
            &["remote", "set-url", "origin", &landing.to_string_lossy()],
        );
        git(&clone, &["checkout", "-q", "-b", "campaign/ticket-7-2"]);
        git(
            &clone,
            &["commit", "-q", "--allow-empty", "-m", "Repair it"],
        );
        let head = git(&clone, &["rev-parse", "HEAD"]);
        self.write("tickets/7-2/ready", &format!("{head}\n"));
        self.write("tickets/7-2/land-by", "2999-01-01T00:00:00Z\n");
        head
    }

    /// Lands the ticket's branch by the words of `git merge`, and gives the commit that `main` then holds.
    fn land(&self, words: &[&str]) -> String {
        let repo = self.top.join("repo");
        git(
            &repo,
            &["fetch", "-q", "../tickets/7-2/repo", "campaign/ticket-7-2"],
        );
        let merge = [&["merge", "-q"], words, &["FETCH_HEAD"]].concat();
        git(&repo, &merge);
        git(&repo, &["rev-parse", "HEAD"])
    }

    /// The plan's scope: one row for each check, by its bar.
    fn rows(&self, checks: &[(&str, &str)]) {
        let bars: serde_json::Map<_, _> = checks
            .iter()
            .map(|(bar, check)| {
                let entry = serde_json::json!({"revision": 1, "bar": {"id": bar, "kind": "failing-check", "check": check}});
                (bar.to_string(), entry)
            })
            .collect();
        let closure: Vec<_> = checks
            .iter()
            .map(|(bar, _)| serde_json::json!({"obligation": bar, "bar": bar, "target": "the tree", "work_item": "piece"}))
            .collect();
        fs::create_dir_all(self.top.join("repo/planning/scope")).expect("the scopes");
        self.write(
            "repo/planning/scope/root.json",
            &serde_json::json!({"node": "root", "closure": closure, "disciplines": bars})
                .to_string(),
        );
    }

    fn evidence(&self, name: &str) -> String {
        self.read(&format!("repo/planning/evidence/ticket-7-2/{name}.log"))
    }

    fn commit(&self, message: &str) {
        let repo = self.top.join("repo");
        git(&repo, &["commit", "-q", "--allow-empty", "-m", message]);
    }
}

/// The landed commit is the one by which `main` first held the head: the merge where it came by one, also under later
/// merges, and the head itself where `main` moved on to it. Rejects a return that checks the branch's own head behind a merge,
/// and one that takes a later commit.
#[test]
fn a_landing_is_checked_at_the_commit_that_brought_it_in() {
    for merged in [true, false] {
        let job = Job::with_ticket();
        job.set("LANDED_CHECK='git rev-parse HEAD'\n");
        job.rows(&[]);
        let head = job.built();
        let landed = if merged {
            job.commit("Another change");
            let merge = job.land(&["--no-ff", "-m", "Land it"]);
            assert_ne!(merge, head);
            merge
        } else {
            job.land(&["--ff-only"])
        };
        job.commit("A later change");
        let repo = job.top.join("repo");
        git(&repo, &["checkout", "-q", "-b", "side", "HEAD~1"]);
        job.commit("A side");
        git(&repo, &["checkout", "-q", "main"]);
        git(
            &repo,
            &["merge", "-q", "--no-ff", "-m", "A later merge", "side"],
        );

        job.ticket();
        let event = read_json(&job.top.join("applied"));
        assert_eq!(event["commit"], landed.as_str(), "merged: {merged}");
        assert_eq!(job.evidence("landed-check").trim(), landed);
    }
}

/// The checks that a plan names are an agent's words, and so is the landed tree that LANDED_CHECK runs in. They run in
/// the box, as does a hook that the ticket's session left in its clone. Rejects a return that runs one of them as the login
/// itself.
#[test]
fn what_an_agent_wrote_runs_in_the_box() {
    let job = Job::with_ticket();
    let mark = "echo \"box ${JOB_BOX:-none}\"";
    job.set(&format!("LANDED_CHECK='{mark}'\n"));
    job.rows(&[("a", mark)]);
    job.built();
    job.land(&["--ff-only"]);
    job.ticket();
    assert_eq!(job.evidence("landed-check"), "box 1\n");
    assert_eq!(
        job.evidence("1-a"),
        format!("row 1, a of root: {mark}\nbox 1\n")
    );

    let job = Job::with_ticket();
    job.write("script", "fine\n");
    let hooked = job.top.join("hooked");
    job.write(
        "act",
        &format!(
            "git -c user.name=made -c user.email=made@example.invalid commit -q --allow-empty -m 'Repair it'\n\
             printf '#!/bin/sh\\necho \"box ${{JOB_BOX:-none}}\" >{}\\n' >.git/hooks/pre-push\nchmod 755 .git/hooks/pre-push\n",
            hooked.display()
        ),
    );
    job.ticket();
    assert!(job.top.join("tickets/7-2/ready").exists());
    assert_eq!(job.read("hooked"), "box 1\n");
}

/// A row whose check is a procedure in words comes back open: no verdict, no evidence, its name in the note. A
/// check that ran fails the piece at each status above 0, also at the two of a shell that starts no program: a check can
/// end at them by a program that it misses. Rejects a return that runs the procedure, one that drops its row without a
/// word, and one that takes 126 or 127 of a check as no verdict.
#[test]
fn a_check_that_is_a_procedure_comes_back_open() {
    let words = "On the closing tree run check.sh, which passes; touch ran";
    for (last, exit) in [
        ("true", 0),
        ("false", 1),
        ("sh -c 'exit 127'", 127),
        ("exit 126", 126),
        ("./absent.sh", 127),
    ] {
        let passed = exit == 0;
        let job = Job::with_ticket();
        job.rows(&[("a", "test -d ."), ("b", words), ("c", last)]);
        job.built();
        job.land(&["--ff-only"]);
        let said = job.ticket();
        let event = read_json(&job.top.join("applied"));
        assert_eq!(event["passed"], passed);
        let bars: Vec<_> = event["evidence"]
            .as_array()
            .expect("the evidence")
            .iter()
            .map(|row| {
                (
                    row["bar"].as_str().unwrap(),
                    row["outcome"].as_str().unwrap(),
                )
            })
            .collect();
        let third = if passed { "passed" } else { "failed" };
        assert_eq!(bars, [("a", "passed"), ("c", third)], "{last}");
        assert_eq!(event["evidence"][1]["exit"], exit, "{last}");
        let note = event["note"].as_str().expect("a note");
        let open = "Open, since its check is no command: b.";
        assert!(note.contains(open) && said.contains(open), "{note}\n{said}");
        assert!(!job.top.join("tickets/7-2/landed-tree/ran").exists());
    }
}

/// Rows of two scopes and of one can name their bars alike, and a name can hold a `/`. Each row runs the check of its own
/// obligation and keeps an output of its own, which no other row's equals: the plan takes two alike for one run. Rejects a
/// log that a later row writes over, the first check of a name for each row of it, and a row with no log that reads open.
#[test]
fn each_row_keeps_an_output_of_its_own() {
    let job = Job::with_ticket();
    fs::create_dir_all(job.top.join("repo/planning/scope")).expect("the scopes");
    let entry = |bar: &str, check: &str| serde_json::json!({"revision": 1, "bar": {"id": bar, "kind": "failing-check", "check": check}});
    let row = |obligation: &str, bar: &str| serde_json::json!({"obligation": obligation, "bar": bar, "target": "t", "work_item": "piece"});
    for (scope, closure, disciplines) in [
        (
            "one",
            vec![
                row("tests.unit", "tests"),
                row("tests.integration", "tests"),
                row("function", "a/../b c"),
            ],
            serde_json::json!({"tests": {"unit": entry("tests", "echo unit"), "integration": entry("tests", "echo whole")},
                "function": entry("a/../b c", "false")}),
        ),
        (
            "two",
            vec![
                row("tests.unit", "tests"),
                row("function", "quiet"),
                row("chaos", "quiet"),
            ],
            serde_json::json!({"tests": {"unit": entry("tests", "echo other")},
                "function": entry("quiet", "true"), "chaos": entry("quiet", "true")}),
        ),
    ] {
        let text =
            serde_json::json!({"node": scope, "closure": closure, "disciplines": disciplines});
        job.write(
            &format!("repo/planning/scope/{scope}.json"),
            &text.to_string(),
        );
    }
    job.built();
    job.land(&["--ff-only"]);
    job.ticket();
    let event = read_json(&job.top.join("applied"));
    assert_eq!(event["passed"], false);
    let rows = event["evidence"].as_array().expect("the evidence");
    let told: Vec<_> = rows
        .iter()
        .map(|row| {
            let output = row["output"].as_str().expect("an output");
            let text = job.read(&format!("repo/planning/{output}"));
            let sum = Command::new("sha256sum")
                .arg(job.top.join("repo/planning").join(output))
                .output()
                .expect("a sum");
            let sum = String::from_utf8_lossy(&sum.stdout)[..64].to_string();
            assert_eq!(row["output_digest"], format!("sha256:{sum}"), "{output}");
            let name = output.rsplit('/').next().unwrap_or_default().to_string();
            (name, row["exit"].as_i64(), text)
        })
        .collect();
    let expected = [
        (
            "1-tests.log",
            0,
            "row 1, tests.unit of one: echo unit\nunit\n",
        ),
        (
            "2-tests.log",
            0,
            "row 2, tests.integration of one: echo whole\nwhole\n",
        ),
        ("3-a-..-b-c.log", 1, "row 3, function of one: false\n"),
        (
            "4-tests.log",
            0,
            "row 4, tests.unit of two: echo other\nother\n",
        ),
        ("5-quiet.log", 0, "row 5, function of two: true\n"),
        ("6-quiet.log", 0, "row 6, chaos of two: true\n"),
    ]
    .map(|(name, exit, text)| (name.to_string(), Some(exit), text.to_string()));
    assert_eq!(told, expected);
}

/// What a landing owes stands in the plan's scopes. While one does not read, or a row of it names no bar with a check, the
/// result waits, and once it reads the ticket returns. Rejects a return that passes on the rows it could read.
#[test]
fn a_scope_that_does_not_read_holds_the_result_back() {
    let other = "repo/planning/scope/z.json";
    let row =
        r#""closure": [{"obligation": "o", "bar": "z", "target": "t", "work_item": "piece"}]"#;
    for (name, text) in [
        ("cut", r#"{"node": "z", "closure": ["#.to_string()),
        ("empty", String::new()),
        (
            "no bar",
            format!(r#"{{"node": "z", {row}, "disciplines": {{}}}}"#),
        ),
        (
            "no check",
            format!(
                r#"{{"node": "z", {row}, "disciplines": {{"o": {{"bar": {{"id": "z", "kind": "failing-check"}}}}}}}}"#
            ),
        ),
    ] {
        let job = Job::with_ticket();
        job.rows(&[("a", "true")]);
        job.write(other, &text);
        job.built();
        job.land(&["--ff-only"]);
        let said = job.ticket();
        assert!(
            said.contains("its result waits, since the plan does not say what it owes"),
            "{name}: {said}"
        );
        assert_eq!(job.read("applied"), "", "{name}");
        job.write(other, r#"{"node": "z", "closure": [], "disciplines": {}}"#);
        job.ticket();
        let event = read_json(&job.top.join("applied"));
        assert_eq!(event["passed"], true, "{name}");
        assert_eq!(event["evidence"][0]["bar"], "a", "{name}");
    }
}

/// The words of the plan's program stand in the log as it said them. Rejects an `echo` of them, which
/// works out a backslash under dash and ends the line at `\c`.
#[test]
fn a_refusal_of_the_plan_is_told_word_for_word() {
    let job = Job::with_ticket();
    job.rows(&[]);
    job.write("plan", "printf '%s\\n' 'no \\bar \\c of it'\nexit 1\n");
    job.built();
    job.land(&["--ff-only"]);
    let said = job.ticket();
    assert!(
        said.ends_with("the plan refused its result: no \\bar \\c of it\n"),
        "{said}"
    );
}

/// A review gate that did not pass goes with the branch: into the log, ahead of the text for the pull request, and into
/// the plan's note. A session that says nothing of its gates counts as blocked. Rejects a return that reads the exit status alone.
#[test]
fn a_blocked_review_gate_goes_with_the_branch() {
    let build = |gates: &str| {
        let job = Job::with_ticket();
        job.write("script", "fine\n");
        job.write(
            "act",
            &format!("git -c user.name=made -c user.email=made@example.invalid commit -q --allow-empty -m 'Repair it'\n{gates}"),
        );
        let said = job.ticket();
        assert!(job.read("asked").contains("tickets/7-2/gates"));
        (job, said)
    };
    let (job, said) = build(
        "printf 'passed a-review\\nblocked b-review: its skill is absent\\n' >\"$TICKET_GATES\"\n",
    );
    assert!(
        said.contains(
            "with a review gate that did not pass (blocked b-review: its skill is absent)"
        ),
        "{said}"
    );
    assert!(job.read("tickets/7-2/pull-request.md").starts_with(
        "## Review gates that did not pass\n\n- blocked b-review: its skill is absent\n"
    ));
    job.rows(&[]);
    job.land(&["--ff-only"]);
    job.ticket();
    let event = read_json(&job.top.join("applied"));
    let note = event["note"].as_str().expect("a note");
    assert!(
        note.ends_with(
            "A review gate did not pass at the build: blocked b-review: its skill is absent."
        ),
        "{note}"
    );

    let (_job, said) = build("");
    assert!(
        said.contains("the session stated no result of a review gate"),
        "{said}"
    );
    for gates in ["passed a-review", "none"] {
        let (job, said) = build(&format!("echo '{gates}' >\"$TICKET_GATES\"\n"));
        assert!(!said.contains("did not pass"), "{said}");
        assert!(!job
            .read("tickets/7-2/pull-request.md")
            .contains("## Review gates"));
    }
}

/// Where the repository cannot be read, no ticket is judged: a landing that nobody saw is no missing one.
#[test]
fn a_repository_that_cannot_be_read_ends_no_ticket() {
    let job = Job::with_ticket();
    job.built();
    job.write("tickets/7-2/land-by", "2026-12-25T00:00:00Z\n");
    job.set("REPOSITORY=/nowhere\n");
    let said = job.ticket();
    assert!(said.contains("could not be read"), "{said}");
    assert!(!job.top.join("applied").exists());
}
