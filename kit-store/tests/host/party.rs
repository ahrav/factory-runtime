//! Whom an activation can leave without hearing. The fleet comes from a table: one party of each kind with each defect, and beside them those that hear. Each party
//! answers by its own program whether it hears the new version of the messages, so the table names no fault of the publisher.

use super::looked::passes;
use super::*;
use std::collections::BTreeSet;

/// A release as its program and its manifest have it: its name, the version that it sends, and those that it hears.
#[derive(Clone, Copy)]
struct One(&'static str, u64, [u64; 2]);

const FIRST: One = One("1", 1, [1, 1]);
const BOTH: One = One("2", 1, [1, 2]);
const LATER: One = One("3", 2, [1, 2]);

/// Its program ends `hear N` with 3 where it does not hear version N, and `wait` stays at work.
fn text_of(what: &str, hears: [u64; 2]) -> String {
    let [least, most] = hears;
    format!(
        "#!/bin/sh\ncase \"$1\" in\nhear) [ \"$2\" -ge {least} ] && [ \"$2\" -le {most} ] || exit 3 ;;\nwait) exec sleep 300 ;;\n*) echo {what} \"$@\" ;;\nesac\n"
    )
}

/// When a party gets its defect: ahead of the first release, behind that, behind release 2, and right ahead of the activation of release 3.
#[derive(Clone, Copy, PartialEq)]
enum When {
    First,
    One,
    Two,
    Now,
}

/// The kind of a party and its defect. No defect: it hears, and nobody names it.
#[derive(Clone, Copy, PartialEq)]
enum What {
    Sound,
    OldRelease,
    HoldsWithout,
    OtherContract,
    ChecksFail,
    OwnFiles,
    OldFiles,
    ChangedFile,
    OldProcess,
    OwnProcess,
    OldReceipt,
    StrangeReceipt,
    NoPlace,
    ChangedLauncher,
    TwoCampaigns,
    Silent,
    SilentWithoutTheKit,
    WithoutTheKit,
    Unreadable,
    NoReport,
    NoJoin,
    EarlierStore,
    TornJoin,
    Revised,
    KitsAlone,
}
use What::*;

/// The hosts from h1 on: what each one is, who stands in the refusal, and what is said of it.
const TABLE: [(What, &str, &str); 26] = [
    (Sound, "", ""),
    (
        OldRelease,
        "/c",
        "tool release 1 hears 1 to 1, and tool release 3 speaks version 2",
    ),
    (HoldsWithout, "/c", "it has no release of tool"),
    (OtherContract, "/c", "it has no release of tool"),
    (ChecksFail, "/c", "it has no release of tool"),
    (OwnFiles, "/c", "it goes on with its own files"),
    (
        OldFiles,
        "/c",
        "tool release 1 hears 1 to 1, and tool release 3 speaks version 2",
    ),
    (ChangedFile, "/c", "it has changed bin/tool"),
    (
        OldProcess,
        "/c",
        "a process of release 1 lives there: tool release 1 hears 1 to 1",
    ),
    (
        OwnProcess,
        "/c",
        "a process of no release that is known there lives",
    ),
    (
        OldReceipt,
        "/c",
        "a process of release 1 lives there: tool release 1 hears 1 to 1",
    ),
    (
        StrangeReceipt,
        "/c",
        "a process of no release that is known there lives",
    ),
    (
        NoPlace,
        "/c",
        "its report does not say which processes live",
    ),
    (ChangedLauncher, "/c", "was changed by hand"),
    (
        TwoCampaigns,
        "/d",
        "tool release 1 hears 1 to 1, and tool release 3 speaks version 2",
    ),
    (Silent, "", "no report since "),
    (SilentWithoutTheKit, "", "no report since "),
    (WithoutTheKit, "", ""),
    (Unreadable, "", "its report does not read"),
    (NoReport, "", "it is a target and has no report"),
    (NoJoin, "/c", "it is a target and has no join of tool"),
    (
        EarlierStore,
        "/c",
        "its report does not say which processes live",
    ),
    (Sound, "", ""),
    (TornJoin, "", "a record of a join there does not read"),
    (Revised, "/c", "it has a revision of its own"),
    (KitsAlone, "", "its report says nothing on the campaign"),
];

/// Whether the party runs something that this test can ask.
fn answers(what: What) -> bool {
    !matches!(
        what,
        StrangeReceipt
            | NoPlace
            | Silent
            | SilentWithoutTheKit
            | WithoutTheKit
            | Unreadable
            | NoReport
            | NoJoin
            | EarlierStore
            | TornJoin
            | KitsAlone
    )
}

struct Made {
    fleet: Fleet,
    jobs: Vec<Child>,
    /// The hosts of which a program said that it does not hear version 2, by what they run at the end.
    deaf: BTreeSet<u32>,
    /// The silent hosts are silent from now on.
    late: bool,
}

impl Drop for Made {
    fn drop(&mut self) {
        for job in &mut self.jobs {
            let _ = job.kill();
            let _ = job.wait();
        }
    }
}

fn rows() -> impl Iterator<Item = (u32, (What, &'static str, &'static str))> {
    (1..).zip(TABLE)
}

fn words(all: &[String]) -> Vec<&str> {
    all.iter().map(String::as_str).collect()
}

impl Made {
    fn new() -> Made {
        let mut made = Made {
            fleet: Fleet { host: Host::bare() },
            jobs: Vec::new(),
            deaf: BTreeSet::new(),
            late: false,
        };
        made.stage(When::First);
        let first = made.tree(FIRST);
        made.fleet.publish(
            "ship",
            &["tool", "v1", &first, "says", "--urgent", "the first"],
        );
        made.round();
        made.fleet.publish("sign", &["tool"]);
        made.stage(When::One);
        made.round();
        made.sends(BOTH, FIRST);
        made.fleet.checked("channel", &words(&made.act(&[])));
        made.round();
        made.stage(When::Two);
        made.sends(LATER, BOTH);
        made.stage(When::Now);
        made.late = true;
        made
    }

    fn dir(&self, name: &str) -> PathBuf {
        self.fleet.host.dir.join(name)
    }

    /// WORDS to host N, which has a home of its own.
    fn on(&self, n: u32, given: &[&str]) -> Output {
        let home = self.dir(&format!("home-{n}"));
        directory(&home).unwrap();
        let (store, name) = (self.fleet.host.path(&format!("store-{n}")), format!("h{n}"));
        let mut command = self.fleet.host.command();
        command
            .env("HOME", home)
            .args(["--no-units", "--top", &store, "--host", &name]);
        command.args(given).output().unwrap()
    }

    /// Two passes of each host that answers, each with a report.
    fn round(&self) {
        for (n, (what, _, _)) in rows() {
            let away = matches!(
                what,
                Silent | SilentWithoutTheKit | Unreadable | EarlierStore | KitsAlone
            );
            if what == NoReport || self.late && away {
                continue;
            }
            for _ in 0..2 {
                let state = self.dir(&format!("store-{n}/state.json"));
                if state.exists() {
                    change(&state, |state| state["reported"] = Value::Null);
                }
                self.on(n, &["pass"]);
            }
        }
    }

    fn tree(&self, one: One) -> String {
        let tree = self.dir(&format!("tree-{}", one.0));
        script(&tree.join("bin/tool"), "");
        write_program(
            &tree.join("bin/tool"),
            ">",
            text_of(&format!("release {}", one.0), one.2).as_bytes(),
        );
        self.fleet.host.mark(&tree);
        open_all(&tree);
        tree.to_str().unwrap().to_owned()
    }

    /// Ships ONE behind both roles, as the next release of WAY, and each host gets it an hour ago.
    fn sends(&self, one: One, way: One) {
        let mut said = direct::said(1);
        (said["speaks"], said["hears"]) = (one.1.into(), json!(one.2));
        said["state"] = json!({"reads": [1, 9], "writes": 1});
        said["build"] = format!("build {}", one.0).into();
        let running = json!({"place": "running/v1", "build": "guard"});
        said["running"] = running.clone();
        said["recovery"] = json!({"speaks": way.1, "hears": way.2, "reads": [1, 9], "build": format!("build {}", way.0), "running": running});
        let hosts =
            rows().filter(|(_, (what, _, _))| !matches!(what, SilentWithoutTheKit | WithoutTheKit));
        let hosts = hosts.map(|(n, _)| (format!("h{n}"), json!([format!("c{n}")])));
        said["targets"]["hosts"] = hosts.collect::<serde_json::Map<_, _>>().into();
        let draft = self.fleet.host.path(&format!("said-{}", one.0));
        fs::write(&draft, said.to_string()).unwrap();
        let [channel, key] = ["channel.json", "key"].map(|name| self.fleet.host.path(name));
        let tree = self.tree(one);
        let ship = [
            "ship", "--direct", &draft, &channel, &key, "tool", "v1", &tree, "says", "a cure",
        ];
        let ship: Vec<_> = ship.into_iter().map(str::to_owned).collect();
        // A host with no report installs nothing.
        let more = rows()
            .filter(|(_, (what, _, _))| *what == NoReport)
            .flat_map(|(n, _)| ["--fence".to_owned(), format!("h{n} it is new")]);
        self.fleet.checked(
            "channel",
            &words(&ship.into_iter().chain(more).collect::<Vec<_>>()),
        );
        self.round();
        self.fleet.shipped(61);
    }

    /// The words that activate what waits, which leave each host of BEHIND behind.
    fn act(&self, behind: &[u32]) -> Vec<String> {
        let n =
            self.fleet.row_of("tool")["direct"]["installs"]["release"]["generation"].to_string();
        let mut all = self.fleet.activation("tool", &n);
        let open = match behind.is_empty() {
            // Release 2 hears each version, and whoever is no campaign with a release goes by name.
            true if n == "2" => rows()
                .filter(|(_, (what, _, _))| !matches!(what, Sound | WithoutTheKit))
                .map(|(n, _)| n)
                .collect(),
            _ => behind.to_vec(),
        };
        // The build of 0.3.43 refuses a name that it does not ask for, and names each one that it does.
        if n == "2" {
            let mut own = all.clone();
            for n in open {
                own.extend(["--behind".to_owned(), format!("h{n} by its kind")]);
                let out = self.fleet.author(&words(&own));
                if text(&out.stderr).contains("--behind h") {
                    own.truncate(own.len() - 2);
                }
            }
            return own;
        }
        all.extend(
            open.iter()
                .flat_map(|n| ["--behind".to_owned(), format!("h{n} by its kind")]),
        );
        all
    }

    /// Whether the launcher of host N starts a program that does not hear version 2.
    fn is_deaf(&self, n: u32, tool: &Path) -> bool {
        let home = self.dir(&format!("home-{n}"));
        !Command::new(tool)
            .args(["hear", "2"])
            .env("HOME", home)
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|end| end.success())
    }

    /// What the launcher of host N starts: its status, and what it prints.
    fn start(&self, n: u32) -> (Option<i32>, String) {
        let mut start = Command::new(self.launcher(&format!("c{n}")));
        let out = start
            .arg("x")
            .env("HOME", self.dir(&format!("home-{n}")))
            .output()
            .unwrap();
        (out.status.code(), text(&out.stdout))
    }

    fn launcher(&self, name: &str) -> PathBuf {
        self.dir(&format!("work-{name}/tool"))
    }

    fn joins(&self, n: u32, campaign: &str, contract: &str, files: bool, own: bool) {
        let mut join = json!({"campaign": campaign, "kit": "tool", "contract": contract, "checks": {"says": "says"}});
        if files {
            let place = self.dir(&format!("files-{n}"));
            directory(&place).unwrap();
            if own {
                directory(place.join("bin")).unwrap();
                write_program(
                    &place.join("bin/tool"),
                    ">",
                    text_of("own", [1, 1]).as_bytes(),
                );
            }
            join["tree"] = place.to_str().unwrap().into();
        } else {
            let tool = self.launcher(campaign);
            script(&tool, "");
            write_program(&tool, ">", text_of("own", [1, 1]).as_bytes());
            join["programs"] = json!({tool.to_str().unwrap(): "bin/tool"});
        }
        let file = self.fleet.host.path(&format!("{campaign}.json"));
        fs::write(&file, join.to_string()).unwrap();
        let out = self.on(n, &["join", &file]);
        assert!(out.status.success(), "{out:?}");
    }

    fn holds(&self, n: u32, campaign: &str) {
        let said = self.dir("said");
        directory(said.join(campaign)).unwrap();
        fs::write(
            said.join(campaign).join("KIT-STORE-HOLD-owner-stop.md"),
            "the owner stopped it\n",
        )
        .unwrap();
        open_all(&said);
        let link = self.dir(&format!("store-{n}/words"));
        if !link.exists() {
            std::os::unix::fs::symlink(&said, link).unwrap();
        }
    }

    /// Host N leaves the receipt of a process that lives, as a session of BUILD.
    fn receipt(&mut self, n: u32, build: &str) {
        let place = self.dir(&format!("home-{n}/running/v1"));
        directory(&place).unwrap();
        let job = Command::new("sleep").arg("300").spawn().unwrap();
        facts::receipt(&place.join("one.json"), &job, build);
        self.jobs.push(job);
    }

    fn stage(&mut self, when: When) {
        for (n, (what, _, _)) in rows() {
            let own = format!("c{n}");
            let files = matches!(what, OwnFiles | OldFiles | ChangedFile);
            if when == When::First && what != NoReport {
                self.on(n, &["setup", &self.fleet.host.path("channel.json")]);
                if !matches!(what, SilentWithoutTheKit | WithoutTheKit | NoJoin) {
                    let contract = if what == OtherContract { "v2" } else { "v1" };
                    self.joins(n, &own, contract, files, what == OwnFiles);
                }
            }
            let tool = self.launcher(&own);
            match (when, what) {
                (When::First, HoldsWithout | OwnFiles) => self.holds(n, &own),
                (When::First, ChecksFail) => {
                    let check = self.dir(&format!("store-{n}/checks/{own}/tool/own/says"));
                    write_program(&check, ">", b"#!/bin/sh\necho no database >&2\nexit 5\n");
                }
                (When::First, OwnProcess) | (When::One, OldProcess) => {
                    if self.is_deaf(n, &tool) {
                        self.deaf.insert(n);
                    }
                    self.jobs.push(
                        Command::new(&tool)
                            .arg("wait")
                            .stdout(Stdio::null())
                            .spawn()
                            .unwrap(),
                    );
                }
                (When::First, TwoCampaigns) => self.joins(n, &format!("d{n}"), "v1", false, true),
                (When::One, OldRelease | OldFiles) => self.holds(n, &own),
                (When::One, TwoCampaigns) => self.holds(n, &format!("d{n}")),
                (When::One, OldReceipt) => {
                    self.receipt(n, "build 1");
                    self.deaf.insert(n);
                }
                (When::One, StrangeReceipt) => self.receipt(n, "a build of nobody"),
                (When::Two, NoPlace) => {
                    directory(self.dir(&format!("home-{n}/running"))).unwrap();
                    fs::write(self.dir(&format!("home-{n}/running/v1")), "no directory").unwrap();
                }
                (When::Two, ChangedFile) => {
                    let file = self.dir(&format!("files-{n}/bin/tool"));
                    write_program(&file, ">", text_of("the campaign's own", [1, 1]).as_bytes());
                    change(&self.dir(&format!("store-{n}/state.json")), |state| {
                        state["read_at"] = Value::Null
                    });
                }
                (When::Two, TornJoin) => {
                    fs::write(self.dir(&format!("store-{n}/joins/{own}.tool.json")), "{").unwrap()
                }
                (When::Two, Revised) => {
                    let one = One("a revision", 1, [1, 1]);
                    let out = self.on(n, &["revise", &own, "tool", &self.tree(one)]);
                    assert!(out.status.success(), "{out:?}");
                }
                (When::Two, ChangedLauncher) => {
                    write_program(&tool, ">", text_of("own", [1, 1]).as_bytes())
                }
                (When::Now, Silent | SilentWithoutTheKit) => {
                    change(&self.dir(&format!("channel/hosts/h{n}.json")), |report| {
                        report["at"] = ago(40).trim().into()
                    })
                }
                (When::Now, Unreadable) => {
                    fs::write(self.dir(&format!("channel/hosts/h{n}.json")), "{").unwrap()
                }
                (When::Now, KitsAlone) => {
                    change(&self.dir(&format!("channel/hosts/h{n}.json")), |report| {
                        let report = report.as_object_mut().unwrap();
                        for name in ["campaigns", "components", "directories"] {
                            report.remove(name);
                        }
                        report.insert("kits".into(), json!(["tool"]));
                    })
                }
                (When::Now, EarlierStore) => {
                    change(&self.dir(&format!("channel/hosts/h{n}.json")), |report| {
                        let report = report.as_object_mut().unwrap();
                        report.remove("communication");
                        report.remove("components");
                    })
                }
                _ => {}
            }
            // What the next start of each one gets says whether it hears.
            if when == When::Now && answers(what) {
                let tool = match (files, what) {
                    (true, _) => self.dir(&format!("files-{n}/bin/tool")),
                    (_, TwoCampaigns) => self.launcher(&format!("d{n}")),
                    _ => tool,
                };
                if self.is_deaf(n, &tool) {
                    self.deaf.insert(n);
                }
            }
        }
    }
}

/// Rejects an activation that leaves a party behind which does not hear, or of which no report says that it does, and one that holds up a party which hears. Each
/// one stands by name in the refusal, and in the text of both roles where it goes behind. `advance` names each one from then on.
#[test]
fn an_activation_names_each_party_of_which_no_report_says_that_it_hears() {
    let made = Made::new();
    let sound = |what: What| matches!(what, Sound | WithoutTheKit);
    for (n, (what, _, _)) in rows().filter(|(_, (what, _, _))| answers(*what)) {
        assert_eq!(
            made.deaf.contains(&n),
            !sound(what),
            "h{n} answers otherwise than its row in the table says"
        );
    }
    let out = made.fleet.author(&words(&made.act(&[])));
    let said = text(&out.stderr);
    let mut wrong = Vec::new();
    let named = |n: u32, who: &str| match who.is_empty() {
        true => format!("h{n}: "),
        false => format!("h{n}{who}{n}: "),
    };
    // A refusal is one line, with its parties apart.
    let lines = |said: &str, name: &str, why: &str| {
        let mut all = said.lines().flat_map(|line| line.split(" | "));
        all.any(|line| line.contains(name) && line.contains(why))
    };
    for (n, (what, who, why)) in rows() {
        match sound(what) {
            true if said.contains(&format!("h{n}/")) || said.contains(&format!("h{n}: ")) => {
                wrong.push(format!("h{n} hears, and it is refused"))
            }
            false if !lines(&said, &named(n, who), why) => {
                wrong.push(format!("h{n} is not refused: {why}"))
            }
            _ => {}
        }
    }
    assert!(
        out.status.code() == Some(1) && wrong.is_empty(),
        "{wrong:#?}\n{said}"
    );
    let behind: Vec<_> = rows()
        .filter(|(_, (what, _, _))| !sound(*what))
        .map(|(n, _)| n)
        .collect();
    // One name less, and the call refuses for that one alone.
    for left in &behind {
        let but: Vec<_> = behind.iter().copied().filter(|n| n != left).collect();
        let said = text(&made.fleet.author(&words(&made.act(&but))).stderr);
        let (_, who, why) = TABLE[*left as usize - 1];
        assert!(lines(&said, &named(*left, who), why), "h{left}: {said}");
    }
    let act = made.act(&behind);
    let asked = made.fleet.asks("channel", &words(&act));
    for (n, (what, who, why)) in rows().filter(|(_, (what, _, _))| !sound(*what)) {
        let _ = what;
        assert!(lines(&asked, &named(n, who), why), "h{n}: {asked}");
    }
    made.fleet.checked("channel", &words(&act));
    made.round();
    // The state of each one now, and what is said of it.
    let after = |what: What, stopped: bool| match what {
        Sound | WithoutTheKit => None,
        HoldsWithout | OtherContract | ChecksFail => {
            Some("it starts nothing, since its launchers are closed")
        }
        // Release 2 stands again then, which hears what each of these sends and sends what they hear.
        OldRelease | OldFiles | OldProcess | OldReceipt | TwoCampaigns if stopped => None,
        other => rows()
            .find(|(_, (what, _, _))| *what == other)
            .map(|(_, (_, _, why))| why),
    };
    let check = |stopped: bool| {
        let said = made.fleet.advance();
        for (n, (what, who, _)) in rows() {
            let of = |line: &&str| {
                line.contains(&format!("h{n} has "))
                    && line.contains(&format!("for {}{n}", who.trim_start_matches('/')))
            };
            let whole = |line: &&str| {
                line.contains(&format!(", and h{n}: ")) || line.contains(&format!(", and h{n}/"))
            };
            let mine: Vec<_> = said
                .lines()
                .filter(|line| {
                    if who.is_empty() {
                        whole(line)
                    } else {
                        of(line) || whole(line)
                    }
                })
                .collect();
            let Some(why) = after(what, stopped) else {
                assert!(stopped || mine.is_empty(), "h{n}: {mine:?}");
                assert!(
                    !mine.iter().any(|line| line.contains("No report proves")),
                    "h{n}: {mine:?}"
                );
                continue;
            };
            // A fence has a line of its own.
            if what == NoReport && !stopped {
                assert!(
                    said.contains(&format!("tool goes without h{n}: ")),
                    "{said}"
                );
                continue;
            }
            assert!(
                mine.iter().any(|line| line.contains(why)),
                "h{n}, {why}: {said}"
            );
            assert!(
                mine.iter()
                    .all(|line| line.contains("the keeper of the channel names its hand")),
                "h{n} has no clock: {mine:?}"
            );
        }
        // Each of these starts nothing in truth.
        for (n, _) in rows()
            .filter(|(_, (what, _, _))| matches!(what, HoldsWithout | OtherContract | ChecksFail))
        {
            assert_eq!(made.start(n), (Some(127), String::new()), "h{n}");
            let status = text(&made.on(n, &["status"]).stdout);
            assert!(
                status.contains("starts nothing") && !status.contains("starts its own programs"),
                "{status}"
            );
        }
        assert_eq!(made.start(1).0, Some(0));
    };
    check(false);
    passes(&made.fleet.call("stop", &["tool", "3", "it loses rows"]));
    made.round();
    check(true);
}
