//! The meter and the agent's start of a live job, `examples/planned-job/live`: `spent.sh` and
//! `agent.sh` over a job of made records, with a made client, a made hold and a made reader of ends.
//! Every expected word and amount is written here by hand.

mod common;

use common::{tree, TempDir};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The client: it takes the next line of the file `script`, which is the word its reply ends with, and
/// writes one reply of 0.50 USD into its session's directory. It keeps its words in `asked`.
const CLIENT: &str = r#"#!/bin/sh
top=$(dirname "$0")
echo "$*" >>"$top/asked"
while [ "$1" != --session-dir ]; do shift; done
end=$(sed -n 1p "$top/script"); sed -i 1d "$top/script"
[ "$end" = fine ] && error=null || error="\"$end\""
printf '{"type":"message","message":{"role":"assistant","errorMessage":%s,"usage":{"input":1,"cost":{"total":0.5}}}}\n' \
    "$error" >>"$2/made.jsonl"
"#;

/// The hold: it runs its command. The reader of ends takes the last line that is not blank as the word.
const HOLD: &str = "#!/bin/sh\nshift 2\nexec \"$@\"\n";
const ENDED: &str = "#!/bin/sh\nfor log; do :; done\ngrep -v '^$' \"$log\" | tail -n 1\n";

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
                 AGENT='fa ma high'\nWORKER='fa mw high'\nPAUSE_SECONDS=0\n"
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
