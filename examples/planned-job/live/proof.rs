//! Reads the records of one live job and says for each of seven points whether they show it.
//!
//! `planned-job-proof JOB` prints one line for each point, `yes` or `no`, with what it read, and
//! ends at status 0 where each is `yes`, at 1 where one is `no`, and at 2 where JOB is no job. It
//! starts no agent, reaches no network and changes nothing. It takes no summary of the job on trust: it adds up the
//! spend from each reply, computes each digest again, and asks git for each commit. It cannot tell a
//! record of a session that somebody wrote by hand from the client's own; the provider's count of calls can.

use aws_lc_rs::digest::{digest, SHA256};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

type Told = Result<String, String>;

/// One agent session of the job: what it was asked, and the replies of its model.
struct Session {
    name: String,
    start: Value,
    /// The client's version, which its record states in its first entry.
    client: Option<String>,
    replies: Vec<Value>,
    /// When its first reply with output was recorded.
    answered: Option<String>,
    commands: Vec<String>,
}

impl Session {
    fn told(&self, field: &str) -> &str {
        self.start[field].as_str().unwrap_or_default()
    }

    /// Whether a model had answered in it at the second `at`. The client writes the same form with a fraction behind it.
    fn answered_by(&self, at: &str) -> bool {
        self.answered
            .as_deref()
            .is_some_and(|told| told.get(..19).is_some() && told.get(..19) <= at.get(..19))
    }

    /// Whether models answered in it, each reply from the model that the job names.
    fn live(&self) -> bool {
        self.client.is_some()
            && self
                .replies
                .iter()
                .any(|r| r["usage"]["output"].as_u64() > Some(0))
            && self
                .replies
                .iter()
                .all(|r| r["model"].as_str() == Some(self.told("model")))
    }
}

struct Job {
    root: PathBuf,
    planning: PathBuf,
    authority: Value,
    events: Vec<Value>,
    sessions: Vec<Session>,
    /// The clients that an agent started by itself, past `agent.sh`: nobody asked them for a record.
    strays: Vec<Session>,
}

fn json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The paths directly in `dir`, by name; none where it does not stand.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    found.sort();
    found
}

/// The client's records in `dir` and below it, by name.
fn records(dir: &Path) -> Vec<PathBuf> {
    let (dirs, files): (Vec<_>, Vec<_>) = entries(dir).into_iter().partition(|path| path.is_dir());
    let below = dirs.iter().flat_map(|dir| records(dir));
    let own = files
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "jsonl"));
    own.chain(below).collect()
}

fn lines(path: &Path) -> Vec<Value> {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

fn sha256(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    // An agent wrote these repositories: a missing object must start no fetch by a command of their settings.
    let done = Command::new("git")
        .env("GIT_NO_LAZY_FETCH", "1")
        .arg("-C")
        .arg(repo)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    done.status
        .success()
        .then(|| String::from_utf8_lossy(&done.stdout).trim().to_string())
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn need(holds: bool, otherwise: impl Into<String>) -> Result<(), String> {
    if holds {
        Ok(())
    } else {
        Err(otherwise.into())
    }
}

fn session(dir: &Path) -> Option<Session> {
    let start = json(&dir.join("start.json")).ok()?;
    let own: Vec<PathBuf> = entries(dir)
        .into_iter()
        .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    Some(told(dir, start, &own))
}

/// What the client's records of one session say.
fn told(named: &Path, start: Value, records: &[PathBuf]) -> Session {
    let mut made = Session {
        name: named
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        start,
        client: None,
        replies: Vec::new(),
        answered: None,
        commands: Vec::new(),
    };
    for record in records {
        for entry in lines(record) {
            if entry["type"] == "session" {
                made.client = entry.get("version").map(Value::to_string);
            } else if entry["message"]["role"] == "assistant" {
                for part in list(&entry["message"]["content"]) {
                    if let Some(command) = part["arguments"]["command"].as_str() {
                        made.commands.push(command.to_string());
                    }
                }
                if made.answered.is_none() && entry["message"]["usage"]["output"].as_u64() > Some(0)
                {
                    made.answered = entry["timestamp"].as_str().map(str::to_string);
                }
                made.replies.push(entry["message"].clone());
            }
        }
    }
    made
}

impl Job {
    fn read(root: &Path) -> Result<Job, String> {
        let root = fs::canonicalize(root).map_err(|e| format!("{}: {e}", root.display()))?;
        let planning = root.join("repo/planning");
        let mut strays = records(&root.join("client/sessions"));
        for dir in entries(&root.join("sessions")) {
            strays.extend(records(&dir.join("strays")));
        }
        Ok(Job {
            strays: strays
                .iter()
                .map(|record| told(record, Value::Null, std::slice::from_ref(record)))
                .collect(),
            authority: json(&root.join("authority.json"))?,
            events: lines(&planning.join("events.jsonl")),
            sessions: entries(&root.join("sessions"))
                .iter()
                .filter_map(|dir| session(dir))
                .collect(),
            planning,
            root,
        })
    }

    fn of_type<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
        self.events
            .iter()
            .filter(move |event| event["type"] == kind)
    }

    fn live(&self, role: &str) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.told("role") == role && s.live())
            .count()
    }

    /// The file that a record names: by its full path, or from the plan's directory or the repository's.
    fn file(&self, named: &str) -> Option<Vec<u8>> {
        [&self.planning, &self.root.join("repo")]
            .iter()
            .find_map(|base| fs::read(base.join(named)).ok())
    }

    fn matches(&self, named: &Value, told: &Value) -> bool {
        self.file(text(named))
            .is_some_and(|bytes| format!("sha256:{}", sha256(&bytes)) == text(told))
    }

    fn holds_commit(&self, commit: &str) -> bool {
        commit.len() == 40
            && git(
                &self.root.join("repo"),
                &["cat-file", "-e", &format!("{commit}^{{commit}}")],
            )
            .is_some()
    }

    fn spent(&self) -> Result<f64, String> {
        let mut sum = 0.0;
        for session in self.sessions.iter().chain(&self.strays) {
            for reply in &session.replies {
                let usage = &reply["usage"];
                let tokens: u64 = ["input", "output", "cacheRead", "cacheWrite"]
                    .iter()
                    .filter_map(|k| usage[k].as_u64())
                    .sum();
                let usd = usage["cost"]["total"].as_f64().unwrap_or(0.0);
                need(
                    tokens == 0 || usd > 0.0,
                    format!("a reply of {} has tokens and no price", session.name),
                )?;
                sum += usd;
            }
        }
        Ok(sum)
    }

    /// Every panel record of the job, each with its file.
    fn panels(&self) -> Vec<(PathBuf, Value)> {
        let mut dirs = vec![self.planning.join("panel")];
        for handoff in entries(&self.planning.join("handoffs")) {
            for stage in list(&json(&handoff).unwrap_or_default()["trail"]) {
                if let Some(contract) = stage["contract"].as_str() {
                    dirs.push(self.root.join("repo").join(contract).join("panel"));
                }
                if let Some(parent) = stage["approval"]["path"]
                    .as_str()
                    .and_then(|p| Path::new(p).parent())
                {
                    dirs.push(self.planning.join(parent));
                }
            }
        }
        let files: BTreeSet<PathBuf> = dirs
            .iter()
            .flat_map(|dir| entries(dir))
            .filter_map(|p| fs::canonicalize(p).ok())
            .collect();
        let records = files
            .into_iter()
            .filter_map(|path| Some((path.clone(), json(&path).ok()?)));
        records
            .filter(|(_, record)| record["contract"] == "panel-decision/1")
            .collect()
    }

    fn closed(&self) -> Told {
        let asked = fs::read(self.root.join("request.md")).unwrap_or_default();
        need(!asked.is_empty(), "the job holds no request")?;
        need(
            fs::read(self.planning.join("request.md")).is_ok_and(|held| held == asked),
            "the plan's request is another text",
        )?;
        let root = self
            .events
            .first()
            .map(|event| text(&event["node"]))
            .unwrap_or_default();
        let node = json(&self.planning.join(format!("nodes/{root}.json")))?;
        need(
            node["state"] == "done",
            format!("the root `{root}` reads `{}`", text(&node["state"])),
        )?;
        // The job's `state` reads the meter, which would add a line to its log.
        let state = Command::new(self.root.join("state"))
            .env("METER_UNKEPT", "1")
            .stderr(Stdio::null())
            .output()
            .map_err(|e| format!("state: {e}"))?;
        let next: Value = serde_json::from_slice(&state.stdout).unwrap_or_default();
        need(
            next["action"] == "done",
            format!("the plan's own program reads `{}`", text(&next["action"])),
        )?;
        let close = self
            .of_type("result")
            .filter(|event| event["node"] == root)
            .last()
            .ok_or("no result closes the root")?;
        let commit = text(&close["commit"]);
        need(
            close["passed"] == true && self.holds_commit(commit),
            "the root's result names no passed commit of the repository",
        )?;
        let mut kept = 0;
        for item in list(&close["evidence"]) {
            need(
                item["outcome"] == "passed" && item["commit"] == commit,
                format!("evidence `{}` is no pass at {commit}", text(&item["bar"])),
            )?;
            if item.get("output").is_some() {
                need(
                    self.matches(&item["output"], &item["output_digest"]),
                    format!("the output of `{}` has another digest", text(&item["bar"])),
                )?;
                kept += 1;
            } else if item.get("receipt").is_some() {
                need(
                    self.matches(&item["receipt"]["path"], &item["receipt"]["digest"]),
                    format!("the receipt of `{}` has another digest", text(&item["bar"])),
                )?;
                kept += 1;
            }
        }
        need(kept > 0, "no evidence of the close names a file of its run")?;
        need(
            self.live("step") > 0,
            "no step of the plan was a session with a model's reply",
        )?;
        Ok(format!("request of {} bytes; root `{root}` done at {commit} on {kept} kept outputs; {} live steps", asked.len(), self.live("step")))
    }

    fn campaign(&self) -> Told {
        let mut why = "no hand-off of the plan reached `closed` with `met`".to_string();
        for path in entries(&self.planning.join("handoffs")) {
            let handoff = json(&path)?;
            let trail = list(&handoff["trail"]);
            let at = |stage: &str| trail.iter().rev().find(|s| s["stage"] == stage);
            let (Some(frozen), Some(running), Some(end)) =
                (at("frozen"), at("running"), at("closed"))
            else {
                continue;
            };
            if end["outcome"] != "met" {
                continue;
            }
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let commit = text(&end["commit"]);
            let run = text(&running["run"]);
            let read = || -> Told {
                need(
                    self.matches(&end["file"]["path"], &end["file"]["digest"]),
                    "its closing record has another digest",
                )?;
                need(
                    self.holds_commit(commit) && self.holds_commit(text(&frozen["commit"])),
                    "the repository lacks its freeze or its close",
                )?;
                let claim = format!("{commit}:{}/record/claim.json", text(&frozen["contract"]));
                let claim = git(&self.root.join("repo"), &["show", &claim])
                    .ok_or(format!("{claim} does not stand"))?;
                let claim: Value =
                    serde_json::from_str(&claim).map_err(|e| format!("its claim: {e}"))?;
                let credited = claim["rows"]["by_status"]["credited"].as_u64().unwrap_or(0);
                need(credited > 0, "its claim credits no row")?;
                let of_run = |s: &&Session| {
                    s.told("role") == "worker"
                        && s.live()
                        && s.told("run").contains(&format!(" {run}@"))
                };
                let workers = self.sessions.iter().filter(of_run).count();
                need(
                    workers > 0,
                    format!("no task of its run `{run}` was a session with a model's reply"),
                )?;
                Ok(format!("`{name}`: run `{run}`, frozen {}, closed {commit}, {credited} rows credited, {workers} live tasks", text(&frozen["commit"])))
            };
            match read() {
                Ok(told) => return Ok(told),
                Err(fault) => why = format!("`{name}`: {fault}"),
            }
        }
        Err(why)
    }

    fn ticket(&self) -> Told {
        let mut why = "no piece of the plan was released as a ticket".to_string();
        for (at, out) in self
            .events
            .iter()
            .enumerate()
            .filter(|(_, e)| e["type"] == "released" && e["slice"]["sent"]["kind"] == "ticket")
        {
            let node = text(&out["node"]);
            let number = Path::new(text(&out["slice"]["sent"]["ref"]))
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            // What the plan holds of the piece until it is released again.
            let behind = &self.events[at + 1..];
            let next = behind
                .iter()
                .position(|e| e["type"] == "released" && e["node"] == node);
            let read = || -> Told {
                let back = behind[..next.unwrap_or(behind.len())]
                    .iter()
                    .find(|e| e["type"] == "result" && e["node"] == node);
                let back = back.ok_or("its result never came back")?;
                let name = format!("{number}-{}", back["revision"]);
                let dir = self.root.join("tickets").join(&name);
                let sent = json(&dir.join("result.json"))?;
                need(
                    sent["id"] == back["id"] && back["session"] == "ticket-return",
                    "its result was not written by ticket.sh",
                )?;
                let pass = behind
                    .iter()
                    .rfind(|e| e["type"] == "result" && e["node"] == node)
                    .filter(|e| e["passed"] == true)
                    .ok_or("its last result is no pass")?;
                let commit = text(&back["commit"]);
                let settings = fs::read_to_string(self.root.join("settings")).unwrap_or_default();
                let set = |name: &str| {
                    settings
                        .lines()
                        .find_map(|line| line.strip_prefix(name))
                        .map(|value| value.trim_matches('\''))
                };
                let branch = set("LANDS_ON=").unwrap_or("main");
                let clone = dir.join("repo");
                let landing = self.root.join("landing.git");
                let head = fs::read_to_string(dir.join("ready")).unwrap_or_default();
                let head = head.trim();
                need(
                    git(&landing, &["merge-base", "--is-ancestor", commit, branch]).is_some(),
                    format!("{commit} is not on {branch}"),
                )?;
                need(
                    !head.is_empty()
                        && git(&clone, &["rev-parse", &format!("campaign/ticket-{name}")])
                            .as_deref()
                            == Some(head),
                    "its built head is not its branch",
                )?;
                let built = self
                    .sessions
                    .iter()
                    .filter(|s| {
                        s.told("role") == "ticket" && s.live() && s.told("work").ends_with(node)
                    })
                    .count();
                need(built > 0, "no session with a model's reply built it")?;
                let ended = if pass["id"] == back["id"] {
                    "which passed".to_string()
                } else {
                    format!("which read passed {}; it passed later as `{}`, written by the session `{}`", back["passed"], text(&pass["id"]), text(&pass["session"]))
                };
                Ok(format!("ticket {number} of `{node}`: head {head}, landed {commit} on {branch} of {}, returned as `{}`, {ended}; fetch that branch to see it", set("REPOSITORY=").unwrap_or("the repository"), text(&back["id"])))
            };
            match read() {
                Ok(told) => return Ok(told),
                Err(fault) => why = format!("ticket {number} of `{node}`: {fault}"),
            }
        }
        Err(why)
    }

    fn panel(&self) -> Told {
        let seats = list(&self.authority["panel"]["seats"]);
        let need_votes = self.authority["panel"]["auditors"].as_u64().unwrap_or(2) as usize;
        let records = self.panels();
        let (mut voted, mut approved, mut own) = (BTreeSet::new(), 0, BTreeSet::new());
        for (path, record) in &records {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let proposer = &record["proposer"];
            own.insert(text(&proposer["model"]).to_string());
            let votes: Vec<&Value> = list(&record["votes"])
                .iter()
                .chain(record["arbiter"].as_object().map(|_| &record["arbiter"]))
                .collect();
            need(
                record["by"] == "panel" && record["seating"] == "launched",
                format!("{name}: its seats were not launched"),
            )?;
            need(
                votes.len() >= need_votes,
                format!("{name}: {} votes", votes.len()),
            )?;
            let subject = format!(
                "{} {}",
                text(&record["subject"]["kind"]),
                text(&record["subject"]["ref"])
            );
            let families: BTreeSet<&str> = list(&record["votes"])
                .iter()
                .map(|vote| text(&vote["family"]))
                .collect();
            need(
                families.len() >= 2,
                format!("{name}: its votes are of one family"),
            )?;
            for vote in &votes {
                need(
                    vote["family"] != proposer["family"] && vote["agent"] != proposer["agent"],
                    format!("{name}: a vote of the proposer's side"),
                )?;
                let seated = seats.iter().any(|s| {
                    s["id"] == vote["seat"]
                        && s["family"] == vote["family"]
                        && s["model"] == vote["model"]
                });
                need(
                    seated,
                    format!(
                        "{name}: seat `{}` is not the launcher's",
                        text(&vote["seat"])
                    ),
                )?;
                let sat = self.sessions.iter().any(|s| {
                    s.told("role") == "seat"
                        && s.live()
                        && s.told("seat") == text(&vote["seat"])
                        && s.told("model") == text(&vote["model"])
                        && s.told("work").ends_with(&subject)
                });
                need(
                    sat,
                    format!(
                        "{name}: no session of a model stands behind the vote of `{}`",
                        text(&vote["seat"])
                    ),
                )?;
                voted.insert(text(&vote["family"]).to_string());
            }
            approved += usize::from(record["outcome"] == "approved");
        }
        need(
            voted.len() >= 2,
            format!(
                "{} records hold votes of {} model families",
                records.len(),
                voted.len()
            ),
        )?;
        let steps: BTreeSet<String> = self
            .sessions
            .iter()
            .filter(|s| s.told("role") == "step")
            .map(|s| s.told("model").to_string())
            .collect();
        need(
            own.is_subset(&steps),
            format!("a proposer names the model {own:?}, and the steps ran {steps:?}"),
        )?;
        need(approved > 0, "no record approves anything")?;
        Ok(format!(
            "{} records, {approved} approved, votes of {}, proposers all on {}",
            records.len(),
            join(&voted),
            join(&own)
        ))
    }

    fn killed(&self) -> Told {
        let mut why = "no kill of the driver is on record".to_string();
        for path in entries(&self.root.join("kills")) {
            let kill = json(&path)?;
            let read = || -> Told {
                let at = text(&kill["at"]);
                let log = fs::read(self.planning.join("events.jsonl")).unwrap_or_default();
                let size = kill["log_bytes"].as_u64().unwrap_or(0) as usize;
                need(size > 0 && log.len() > size, "no event followed it")?;
                need(
                    sha256(&log[..size]) == text(&kill["log_sha256"]),
                    "the plan's log of that time was changed",
                )?;
                let open = list(&kill["sessions"])
                    .iter()
                    .filter(|name| {
                        self.sessions
                            .iter()
                            .any(|s| s.name == text(name) && s.live() && s.answered_by(at))
                    })
                    .count();
                need(open > 0, "no session with a model's reply was open")?;
                let starts =
                    fs::read_to_string(self.root.join("driver.starts")).unwrap_or_default();
                let own = format!("{} {}", kill["pid"], kill["start"]);
                need(
                    starts.lines().any(|line| line.ends_with(&own)),
                    "the killed process is no driver of the job",
                )?;
                let next = starts
                    .lines()
                    .find(|line| line.split(' ').next() >= Some(at) && !line.ends_with(&own))
                    .ok_or("no driver started behind it")?;
                let next = next.split(' ').next().unwrap_or_default();
                let update = self
                    .started_by(at)
                    .ok_or("no completed update of the runtime started a driver behind it")?;
                let steps = entries(&self.planning.join(".drive"))
                    .iter()
                    .filter(|p| p.extension().is_some_and(|e| e == "md"))
                    .count() as u64;
                need(Some(steps) > kill["steps"].as_u64(), "no step followed it")?;
                Ok(format!("killed at {at} in \"{}\" with {open} live sessions open; update `{update}` started the next at {next}; its log goes on from the same {size} bytes", text(&kill["step"]).trim_start_matches("# ")))
            };
            match read() {
                Ok(told) => return Ok(told),
                Err(fault) => why = fault,
            }
        }
        Err(why)
    }

    /// The first update of the runtime behind `at` whose applier started a driver and whose result reads completed.
    fn started_by(&self, at: &str) -> Option<String> {
        let mut found: Vec<(String, String)> = Vec::new();
        for dir in entries(&self.root.join("runtime"))
            .iter()
            .filter(|p| p.is_dir())
        {
            let id = dir.file_name()?.to_string_lossy().into_owned();
            // The runner numbers its attempts, and a refused one leaves its directory behind.
            let applied = entries(&dir.join(format!("runs/{id}/apply")))
                .iter()
                .filter_map(|attempt| fs::read_to_string(attempt.join("evidence.md")).ok())
                .any(|told| told.contains("Started a driver"));
            let done = json(&dir.join("result.json")).is_ok_and(|r| r["outcome"] == "completed");
            let asked = fs::metadata(dir.join("result.json"))
                .and_then(|m| m.modified())
                .ok();
            let asked = asked.map(|t| {
                stamp(
                    t.duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs()),
                )
            });
            if let (true, true, Some(time)) = (done, applied, asked) {
                if time.as_str() >= at {
                    found.push((time, id));
                }
            }
        }
        found.sort();
        found.into_iter().next().map(|(_, id)| id)
    }

    fn held_spend(&self) -> Told {
        let cap = self.authority["limits"]["spend_usd"]
            .as_f64()
            .ok_or("the authority names no limit")?;
        let spent = self.spent()?;
        let log = fs::read_to_string(self.root.join("meter/log")).unwrap_or_default();
        let read: Vec<f64> = log
            .lines()
            .filter_map(|line| line.split(' ').nth(1)?.parse().ok())
            .collect();
        let most = read.iter().copied().fold(0.0, f64::max);
        need(!read.is_empty(), "the meter was never read")?;
        need(
            spent + 0.000_001 >= most,
            format!("the records add up to {spent:.2} USD, and the meter once read {most:.2}"),
        )?;
        need(
            spent <= cap,
            format!("the job cost {spent:.2} USD of {cap}"),
        )?;
        need(
            self.sessions.iter().any(Session::live),
            "no session was a model's",
        )?;
        Ok(format!(
            "{spent:.2} USD of {cap}, added up over {} sessions and {} that an agent started past agent.sh; the meter was read {} times",
            self.sessions.len(),
            self.strays.len(),
            read.len()
        ))
    }

    fn alone(&self) -> Told {
        need(
            self.authority["mode"] == "unattended",
            "the authority is not unattended",
        )?;
        let people = ["owner", "requester", "user", "human", "person"];
        // A decision whose source is a person is an ask while it is open. The word that settles it says who answered.
        let mut asks: Vec<(&str, &str, &str)> = Vec::new();
        for event in &self.events {
            let id = text(&event["id"]);
            for asked in list(&event["questions"])
                .iter()
                .chain(event["interview"].as_object().map(|_| &event["interview"]))
            {
                let to = text(&asked["recipient"]).to_lowercase();
                need(
                    !people.iter().any(|p| to.contains(p)),
                    format!("event `{id}` asked `{to}`"),
                )?;
            }
            let decision = &event["decision"];
            let source = text(&decision["source"]);
            let of_person = source.starts_with("authority:");
            let open = decision["status"] == "open";
            need(
                !of_person || open,
                format!("event `{id}` rests on a person's word: {source}"),
            )?;
            if decision.is_object() {
                let key = (text(&event["node"]), text(&decision["id"]));
                asks.retain(|(node, named, _)| (*node, *named) != key);
                if of_person {
                    asks.push((key.0, key.1, id));
                }
            }
        }
        if let Some((_, named, id)) = asks.first() {
            return Err(format!(
                "decision `{named}` of event `{id}` still waits for a person"
            ));
        }
        for session in self.sessions.iter().chain(&self.strays) {
            for command in &session.commands {
                let sends = [
                    "gh issue comment",
                    "gh pr comment",
                    "gh pr create",
                    "gh issue create",
                    "sendmail",
                    "mail -s",
                    "ask_user",
                ];
                if let Some(word) = sends.iter().find(|word| command.contains(**word)) {
                    return Err(format!("{} ran a command with `{word}`", session.name));
                }
            }
        }
        need(
            self.sessions.iter().any(Session::live),
            "no session was a model's",
        )?;
        Ok(format!("{} events ask no person, and none of the {} shell commands of {} sessions is one of the listed ways to write to one", self.events.len(), self.sessions.iter().chain(&self.strays).map(|s| s.commands.len()).sum::<usize>(), self.sessions.len() + self.strays.len()))
    }
}

fn join(words: &BTreeSet<String>) -> String {
    words
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The UTC time of `seconds` behind the epoch, in the form of the job's records.
fn stamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86400, seconds % 86400);
    // The civil date of a day count, by the count of days in eras of 400 years from 1 March 0000.
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

type Point = (&'static str, fn(&Job) -> Told);

const POINTS: [Point; 7] = [
    (
        "a plain request went in, and a plan closed on evidence came out",
        Job::closed,
    ),
    ("a real campaign ran inside the plan", Job::campaign),
    ("a landed ticket's result returned to the plan", Job::ticket),
    (
        "two model families voted, and no proposer on its own proposal",
        Job::panel,
    ),
    (
        "the driver was killed at work, the runtime started the next, and it went on",
        Job::killed,
    ),
    ("the measured spend held under the limit", Job::held_spend),
    (
        "nothing was sent to a person, and nothing waited for one",
        Job::alone,
    ),
];

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [root] = args.as_slice() else {
        eprintln!("usage: planned-job-proof JOB");
        return ExitCode::from(2);
    };
    let job = match Job::read(Path::new(root)) {
        Ok(job) => job,
        Err(fault) => {
            eprintln!("planned-job-proof: {fault}");
            return ExitCode::from(2);
        }
    };
    let mut all = true;
    for (n, (point, read)) in POINTS.iter().enumerate() {
        let told = read(&job);
        all &= told.is_ok();
        let (word, said) = match told {
            Ok(said) => ("yes", said),
            Err(said) => ("no", said),
        };
        println!("{} {word}: {point}\n    {said}", n + 1);
    }
    ExitCode::from(u8::from(!all))
}

#[cfg(test)]
mod tests {
    //! A made job that shows each point, and one break of it for each point. The expected words are written by hand.
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    struct Made(PathBuf);

    impl Drop for Made {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl Made {
        fn write(&self, name: &str, text: &str) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
            fs::write(path, text).expect("write a file of the job");
        }

        fn git(&self, repo: &str, args: &[&str]) -> String {
            let who = [
                "-c",
                "user.name=made",
                "-c",
                "user.email=made@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ];
            let args: Vec<&str> = who.iter().chain(args).copied().collect();
            git(&self.0.join(repo), &args).unwrap_or_else(|| panic!("git {args:?}"))
        }

        fn session(&self, name: &str, start: Value, model: &str) {
            self.write(&format!("sessions/{name}/start.json"), &start.to_string());
            let reply = json!({"type": "message", "timestamp": "2026-01-01T00:00:10.500Z", "message": {"role": "assistant", "model": model,
                "content": [{"type": "toolCall", "name": "bash", "arguments": {"command": "ls"}}],
                "usage": {"input": 5, "output": 7, "cacheRead": 0, "cacheWrite": 0, "cost": {"total": 0.25}}}});
            self.write(
                &format!("sessions/{name}/r.jsonl"),
                &format!("{}\n{reply}\n", json!({"type": "session", "version": 3})),
            );
        }

        fn append(&self, name: &str, text: &str) {
            let held = fs::read_to_string(self.0.join(name)).expect("read a file of the job");
            self.write(name, &(held + text));
        }

        /// The record of a client that no `agent.sh` started: one command and 1.00 USD.
        fn stray(&self, dir: &str, command: &str) {
            let reply = json!({"type": "message", "message": {"role": "assistant", "model": "ma",
                "content": [{"type": "toolCall", "name": "bash", "arguments": {"command": command}}],
                "usage": {"input": 5, "output": 7, "cost": {"total": 1.0}}}});
            self.write(&format!("{dir}/r.jsonl"), &format!("{reply}\n"));
        }

        /// The words of the seven points, in their order.
        fn read(&self) -> String {
            let job = Job::read(&self.0).expect("the job reads");
            POINTS
                .iter()
                .map(|(_, read)| if read(&job).is_ok() { 'y' } else { 'n' })
                .collect()
        }

        fn replace(&self, name: &str, from: &str, to: &str) {
            let text = fs::read_to_string(self.0.join(name)).expect("read a file of the job");
            assert!(text.contains(from), "{name} holds no {from}");
            self.write(name, &text.replace(from, to));
        }
    }

    /// The piece's own return failed. A step released the piece again, and its result passed or not.
    fn later_pass(job: &Made, passed: bool) {
        let events = "repo/planning/events.jsonl";
        job.replace(
            events,
            "\"passed\":true,\"revision\":2",
            "\"passed\":false,\"revision\":2",
        );
        let again = json!({"id": "e4", "type": "released", "node": "fix", "slice": {"sent": {"kind": "brief", "ref": "a brief"}}});
        let result = json!({"id": "e5", "type": "result", "node": "fix", "session": "step-4", "passed": passed, "revision": 4});
        job.append(events, &format!("{again}\n{result}\n"));
    }

    /// A decision that was open at a person's name, and the source and the status of its answer.
    fn asked(job: &Made, answer: Option<(&str, &str)>) {
        let records = [Some(("authority:requester", "open")), answer];
        for (n, (source, status)) in records.into_iter().flatten().enumerate() {
            let event = json!({"id": format!("d{n}"), "type": "decision-recorded", "node": "root",
                "decision": {"id": "how-long", "source": source, "status": status}});
            job.append("repo/planning/events.jsonl", &format!("{event}\n"));
        }
    }

    fn vote(seat: &str, family: &str, model: &str) -> Value {
        json!({"seat": seat, "agent": format!("{seat}-1"), "family": family, "model": model, "verdict": "approve"})
    }

    fn made(name: &str) -> Made {
        let job = Made(
            std::env::temp_dir().join(format!("planned-job-proof-{}-{name}", std::process::id())),
        );
        let _ = fs::remove_dir_all(&job.0);
        job.write(
            "repo/campaign-test/record/claim.json",
            r#"{"rows": {"by_status": {"credited": 3}}}"#,
        );
        job.write("repo/.gitignore", "planning/\n");
        job.git("repo", &["init", "-q", "-b", "main"]);
        job.git("repo", &["add", "-A"]);
        job.git("repo", &["commit", "-q", "-m", "one"]);
        let commit = job.git("repo", &["rev-parse", "HEAD"]);
        job.git("", &["clone", "-q", "repo", "tickets/7-2/repo"]);
        job.git("", &["clone", "-q", "--bare", "repo", "landing.git"]);
        job.git("tickets/7-2/repo", &["branch", "campaign/ticket-7-2"]);
        job.write("tickets/7-2/ready", &format!("{commit}\n"));
        job.write("settings", "LANDS_ON=main\n");
        job.write("request.md", "Make it hold.\n");
        job.write("repo/planning/request.md", "Make it hold.\n");
        job.write("state", "#!/bin/sh\necho '{\"action\": \"done\"}'\n");
        fs::set_permissions(job.0.join("state"), fs::Permissions::from_mode(0o755))
            .expect("its mode");
        job.write("authority.json", &json!({"mode": "unattended", "limits": {"spend_usd": 2}, "panel": {"auditors": 2, "seats": [
            {"id": "b1", "family": "fb", "model": "mb"}, {"id": "c1", "family": "fc", "model": "mc"}]}}).to_string());
        job.write("repo/planning/panel/pd-a.json", &json!({"contract": "panel-decision/1", "by": "panel", "seating": "launched",
            "subject": {"kind": "scope", "ref": "root/chaos"}, "proposer": {"agent": "step-1", "family": "fa", "model": "ma"},
            "votes": [vote("b1", "fb", "mb"), vote("c1", "fc", "mc")], "arbiter": null, "outcome": "approved"}).to_string());
        // The digests are those that `printf 'ok\n' | sha256sum` and the claim's own text give.
        let ok = "sha256:dc51b8c96c2d745df3bd5590d990230a482fd247123599548e0632fdbf97fc22";
        job.write("repo/planning/evidence/a.log", "ok\n");
        job.write("repo/planning/closing.json", "ok\n");
        job.write("repo/planning/nodes/root.json", r#"{"state": "done"}"#);
        job.write("repo/planning/handoffs/suite.json", &json!({"trail": [
            {"stage": "frozen", "contract": "campaign-test", "commit": commit, "approval": {"path": "panel/pd-a.json"}},
            {"stage": "running", "run": "work"},
            {"stage": "closed", "file": {"path": "closing.json", "digest": ok}, "commit": commit, "outcome": "met"}]}).to_string());
        let first = format!(
            "{}\n",
            json!({"id": "e1", "type": "enrolled", "node": "root"})
        );
        let back = json!({"id": "t7", "type": "result", "node": "fix", "session": "ticket-return", "passed": true, "revision": 2, "commit": commit});
        job.write("tickets/7-2/result.json", &back.to_string());
        let rest = [
            json!({"id": "e2", "type": "released", "node": "fix", "slice": {"sent": {"kind": "ticket", "ref": "out/tickets/7.md"}}}),
            back,
            json!({"id": "e3", "type": "result", "node": "root", "passed": true, "commit": commit, "evidence": [
                {"bar": "b", "outcome": "passed", "commit": commit, "output": "evidence/a.log", "output_digest": ok}]}),
        ];
        job.write(
            "repo/planning/events.jsonl",
            &format!("{first}{}\n{}\n{}\n", rest[0], rest[1], rest[2]),
        );
        job.session(
            "s1",
            json!({"role": "step", "model": "ma", "work": "campaign suite"}),
            "ma",
        );
        job.session("s2", json!({"role": "worker", "model": "ma", "work": "write/kv/1", "run": "campaign-test work@1"}), "ma");
        job.session("s3", json!({"role": "seat", "model": "mb", "seat": "b1", "work": "planning scope root/chaos"}), "mb");
        job.session("s4", json!({"role": "seat", "model": "mc", "seat": "c1", "work": "planning scope root/chaos"}), "mc");
        job.session(
            "s5",
            json!({"role": "ticket", "model": "ma", "work": "ticket fix"}),
            "ma",
        );
        job.write("kills/1.json", &json!({"at": "2026-01-01T00:00:10Z", "pid": 41, "start": 7, "step": "# Planning step 1: campaign suite",
            "steps": 1, "log_bytes": first.len(), "log_sha256": sha256(first.as_bytes()), "sessions": ["s2"]}).to_string());
        job.write(
            "driver.starts",
            "2026-01-01T00:00:00Z 0 41 7\n2026-01-01T00:00:20Z 60 52 9\n",
        );
        job.write("repo/planning/.drive/step-001.md", "");
        job.write("repo/planning/.drive/step-002.md", "");
        job.write("runtime/j-2/result.json", r#"{"outcome": "completed"}"#);
        job.write(
            "runtime/j-2/runs/j-2/apply/attempt-1/evidence.md",
            "Started a driver of the job\n",
        );
        job.write(
            "meter/log",
            "2026-01-01T00:00:01Z 0.5\n2026-01-01T00:00:09Z 1.25\n",
        );
        job
    }

    /// Each point reads `yes` on a job that shows all seven, and a break of one point turns that point.
    /// Rejects a reader that passes a point on another point's records or on a summary of the job.
    #[test]
    fn each_break_of_a_job_turns_the_point_it_breaks() {
        assert_eq!(made("whole").read(), "yyyyyyy");
        let events = "repo/planning/events.jsonl";
        type Break<'a> = (&'a str, &'a str, &'a dyn Fn(&Made));
        let breaks: [Break; 28] = [
            ("another-request", "nyyyyyy", &|j| {
                j.write("request.md", "Make it fast.\n")
            }),
            ("an-open-root", "nyyyyyy", &|j| {
                j.write("repo/planning/nodes/root.json", r#"{"state": "ready"}"#)
            }),
            ("changed-evidence", "nyyyyyy", &|j| {
                j.write("repo/planning/evidence/a.log", "no\n")
            }),
            ("an-unmet-campaign", "ynyyyyy", &|j| {
                j.replace("repo/planning/handoffs/suite.json", "\"met\"", "\"unmet\"")
            }),
            ("a-scripted-worker", "ynyynyy", &|j| {
                j.replace("sessions/s2/r.jsonl", "\"version\"", "\"scripted\"")
            }),
            ("a-ticket-by-hand", "yynyyyy", &|j| {
                j.replace(
                    events,
                    "\"session\":\"ticket-return\"",
                    "\"session\":\"step-4\"",
                )
            }),
            ("a-stale-ticket", "yynyyyy", &|j| {
                j.replace(events, "\"revision\":2", "\"revision\":3")
            }),
            // The ticket's own result fails, and a step of the plan closes the piece behind it.
            ("a-failed-return-and-a-later-pass", "yyyyyyy", &|j| {
                later_pass(j, true)
            }),
            ("a-failed-return-alone", "yynyyyy", &|j| {
                j.replace(
                    events,
                    "\"passed\":true,\"revision\":2",
                    "\"passed\":false,\"revision\":2",
                )
            }),
            ("a-later-result-that-failed", "yynyyyy", &|j| {
                later_pass(j, false)
            }),
            ("a-ticket-that-never-landed", "yynyyyy", &|j| {
                j.git(
                    "tickets/7-2/repo",
                    &["commit", "-q", "--allow-empty", "-m", "two"],
                );
                let other = j.git(
                    "landing.git",
                    &["commit-tree", "main^{tree}", "-m", "other"],
                );
                j.git("landing.git", &["update-ref", "refs/heads/main", &other]);
            }),
            ("one-family", "yyynyyy", &|j| {
                j.replace("repo/planning/panel/pd-a.json", "\"fc\"", "\"fa\"")
            }),
            // Another record holds two families, which says nothing for this one.
            ("one-family-in-one-record", "yyynyyy", &|j| {
                let of = "repo/planning/panel/pd-a.json";
                let other = fs::read_to_string(j.0.join(of)).expect("the record");
                j.write("repo/planning/panel/pd-b.json", &other);
                j.replace("repo/planning/panel/pd-b.json", "\"c1\"", "\"c2\"");
                j.replace("repo/planning/panel/pd-b.json", "\"fc\"", "\"fb\"");
                j.replace(
                    "authority.json",
                    "\"seats\":[",
                    "\"seats\":[{\"id\":\"c2\",\"family\":\"fb\",\"model\":\"mc\"},",
                );
                j.session("s4b", json!({"role": "seat", "model": "mc", "seat": "c2", "work": "planning scope root/chaos"}), "mc");
                j.replace("authority.json", "\"spend_usd\":2", "\"spend_usd\":3")
            }),
            // The four sessions that are left add up to 1.00, below the 1.25 that the meter once read.
            ("a-vote-with-no-session", "yyynyny", &|j| {
                fs::remove_file(j.0.join("sessions/s4/start.json")).expect("remove it")
            }),
            ("another-model-voted", "yyynyyy", &|j| {
                j.session("s4", json!({"role": "seat", "model": "mc", "seat": "c1", "work": "planning scope root/chaos"}), "mb")
            }),
            ("an-idle-kill", "yyyynyy", &|j| {
                j.replace("kills/1.json", "\"s2\"", "\"s9\"")
            }),
            ("a-reply-behind-the-kill", "yyyynyy", &|j| {
                j.replace("sessions/s2/r.jsonl", "00:00:10.500Z", "00:00:11.000Z")
            }),
            ("a-start-by-hand", "yyyynyy", &|j| {
                j.write(
                    "runtime/j-2/runs/j-2/apply/attempt-1/evidence.md",
                    "A driver runs already\n",
                )
            }),
            ("a-start-at-the-second-attempt", "yyyyyyy", &|j| {
                let apply = j.0.join("runtime/j-2/runs/j-2/apply");
                fs::rename(apply.join("attempt-1"), apply.join("attempt-2")).expect("move it");
                fs::create_dir(apply.join("attempt-1")).expect("the refused attempt")
            }),
            ("a-rewritten-log", "yyyynyy", &|j| {
                j.replace(events, "\"e1\"", "\"e0\"")
            }),
            ("over-the-limit", "yyyyyny", &|j| {
                j.replace("authority.json", "\"spend_usd\":2", "\"spend_usd\":1")
            }),
            ("a-lost-record", "yyyyyny", &|j| {
                j.write("meter/log", "2026-01-01T00:00:09Z 1.75\n")
            }),
            ("a-message", "yyyyyyn", &|j| {
                j.replace("sessions/s1/r.jsonl", "\"ls\"", "\"gh pr comment 7\"")
            }),
            // 1.00 USD in a client that the session s5 started by itself: 2.25 of 2.
            ("a-client-past-the-meter", "yyyyyny", &|j| {
                j.stray("sessions/s5/strays", "ls")
            }),
            ("a-message-of-such-a-client", "yyyyynn", &|j| {
                j.stray("client/sessions/--work--", "sendmail ada")
            }),
            ("an-ask-that-a-panel-answered", "yyyyyyy", &|j| {
                asked(j, Some(("panel:pd-a", "settled")))
            }),
            ("an-ask-that-a-person-answered", "yyyyyyn", &|j| {
                asked(j, Some(("authority:requester", "settled")))
            }),
            ("an-ask-that-nobody-answered", "yyyyyyn", &|j| {
                asked(j, None)
            }),
        ];
        for (name, expected, breaks) in breaks {
            let job = made(name);
            breaks(&job);
            assert_eq!(job.read(), expected, "{name}");
        }
    }

    /// Three times worked by hand with `date -u -d @<seconds>`.
    #[test]
    fn a_time_reads_as_its_date() {
        assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(stamp(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(stamp(1_798_156_818), "2026-12-25T00:00:18Z");
    }
}
