//! The edge of the fleet around a communication component: hosts that lag, campaigns that come later, releases that meet each other by another road
//! than an activation, and what is said of each.

use super::looked::{lacks, passes};
use super::*;

/// What release NAME of a component sends and hears. Each one reads and writes the same state here.
#[derive(Clone, Copy)]
pub struct One(pub &'static str, pub u64, pub [u64; 2]);

/// The new version of the messages by two releases: the second one hears both versions, and the third one sends the later one.
pub const FIRST: One = One("1", 1, [1, 1]);
pub const BOTH: One = One("2", 1, [1, 2]);
pub const LATER: One = One("3", 2, [1, 2]);

pub fn said(own: One, way: One) -> Value {
    let mut said = direct::said(1);
    (said["speaks"], said["hears"]) = (own.1.into(), json!(own.2));
    said["state"] = json!({"reads": [1, 9], "writes": 1});
    said["build"] = format!("build {}", own.0).into();
    said["recovery"] = json!({"speaks": way.1, "hears": way.2, "reads": [1, 9], "build": format!("build {}", way.0)});
    said
}

pub fn words(all: &[String]) -> Vec<&str> {
    all.iter().map(String::as_str).collect()
}

pub fn joined(out: &Output) -> String {
    text(&[&out.stdout[..], &out.stderr].concat())
}

impl Fleet {
    /// Ships the release of KIT that SAID describes, behind both roles.
    pub fn sends(&self, kit: &str, said: &Value) {
        let name = said["build"].as_str().unwrap().replace("build ", "");
        self.checked("channel", &self.component(kit, &name, said).words());
    }

    /// The words that activate what waits of KIT, with MORE.
    pub fn act(&self, kit: &str, more: &[&str]) -> Vec<String> {
        let n = &self.row_of(kit)["direct"]["installs"]["release"]["generation"];
        let mut all = self.activation(kit, &n.to_string());
        all.extend(more.iter().map(|word| (*word).to_owned()));
        all
    }

    /// Each host installs the release of KIT that SAID describes and takes it.
    #[track_caller]
    pub fn takes(&self, kit: &str, said: &Value) {
        self.sends(kit, said);
        self.round();
        self.checked("channel", &words(&self.act(kit, &[])));
        self.round();
    }

    pub fn stop(&self, kit: &str, n: &str) -> Output {
        self.call("stop", &[kit, n, "it loses rows"])
    }

    /// Host N reports in the next pass, which it does each ten minutes otherwise.
    pub fn reports(&self, n: u32) {
        let state = self.host.dir.join(format!("store-{n}/state.json"));
        change(&state, |state| state["reported"] = Value::Null);
        self.pass(n);
    }
}

/// Release 1 hears version 1 alone. The campaign on host 3 holds and host 5 is silent while the new version comes by two releases. Rejects an
/// activation that leaves both behind with no word, one that names a host which is not left behind, and an `advance` that calls it a hold as any other.
#[test]
fn a_campaign_that_does_not_hear_a_release_holds_it_up_or_stands_by_name_in_its_text() {
    let fleet = Fleet::new();
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.round();
    fleet.held(3);
    fleet.reports(3);
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    let four = || (1..=4).for_each(|n| drop(fleet.pass(n)));
    four();
    assert_eq!(fleet.runs(), [2, 2, 1, 2, 1]);
    fleet.sends("tool", &said(LATER, BOTH));
    four();
    fleet.shipped(61);
    let away = fleet.host.dir.join("channel/hosts/h5.json");
    change(&away, |report| report["at"] = ago(40).trim().into());
    let out = fleet.author(&words(&fleet.act("tool", &[])));
    let why = "tool release 1 hears 1 to 1, and tool release 3 speaks version 2";
    for host in [3, 5] {
        lacks(
            &out,
            &format!("h{host}/c{host}: it has tool release 1: {why}"),
        );
    }
    let three = ["--behind", "h3 a long run"];
    let out = fleet.author(&words(&fleet.act("tool", &three)));
    lacks(&out, "h5/c5: it has tool release 1");
    assert!(
        !joined(&out).contains("h3/c3: it has tool release 1"),
        "{out:?}"
    );
    let out = fleet.author(&words(
        &fleet.act("tool", &["--behind", "h1 for no reason"]),
    ));
    lacks(
        &out,
        "--behind h1: each report proves that it hears this release",
    );
    let both = [&three[..], &["--behind", "h5 it is away"]].concat();
    let act = fleet.act("tool", &both);
    let line = "it leaves behind h3/c3: it has tool release 1: tool release 1 hears 1 to 1, and tool release 3 speaks version 2. Its author says: a long run";
    let asked = fleet.asks("channel", &words(&act));
    assert!(asked.contains(line), "{asked}");
    fleet.checked("channel", &words(&act));
    four();
    let said = fleet.advance();
    assert!(
        said.contains("h3 has release 1 for c3: ")
            && said.contains(&format!(
                "No report proves that it hears the others since {}: it has tool release 1: {why}",
                fleet.row_of("tool")["direct"]["since"].as_str().unwrap()
            )),
        "{said}"
    );
    assert!(
        said.contains("the keeper of the channel acts by 20"),
        "{said}"
    );
}

/// The campaign on host 3 holds at a release from ahead of the class, which has no manifest and is in no `recovery`. Rejects an activation that takes that for a
/// release which hears everything.
#[test]
fn a_release_of_which_nothing_says_what_it_hears_holds_up_the_first_activation() {
    let fleet = Fleet::new();
    fleet.held(3);
    fleet.ship(2, "*");
    fleet.head_with("tool", |row| {
        row["stands"] = row["staged"]["release"].take();
        row.as_object_mut().unwrap().remove("staged");
    });
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 1, 2, 2]);
    fleet.sends("tool", &said(One("3", 1, [1, 2]), One("2", 1, [1, 2])));
    fleet.round();
    fleet.shipped(61);
    let out = fleet.author(&words(&fleet.act("tool", &[])));
    lacks(
        &out,
        "h3/c3: it has tool release 1: no manifest says which messages it sends and hears",
    );
    fleet.asks(
        "channel",
        &words(&fleet.act("tool", &["--behind", "h3 a long run"])),
    );
}

/// Tool names desk in `with`, and desk names nobody. Rejects an activation of desk that tool does not hear.
#[test]
fn a_component_meets_each_one_that_names_it() {
    let fleet = Fleet::new();
    fleet.desks();
    fleet.takes("desk", &said(One("2", 1, [1, 1]), FIRST));
    let mut tool = said(One("2", 1, [1, 1]), FIRST);
    tool["with"] = json!(["desk"]);
    fleet.takes("tool", &tool);
    let mut desk = said(One("3", 2, [1, 2]), One("2", 1, [1, 1]));
    desk["recovery"]["hears"] = json!([1, 1]);
    // Its own way back hears it here, so that nothing but tool speaks against it.
    let out = fleet.author(&fleet.component("desk", "3", &desk).words());
    lacks(&out, "its way back, release 2, hears 1 to 1");
    let both = One("3", 1, [1, 2]);
    fleet.takes("desk", &said(both, One("2", 1, [1, 1])));
    fleet.sends("desk", &said(One("4", 2, [1, 2]), both));
    fleet.round();
    let out = fleet.author(&words(&fleet.act("desk", &[])));
    lacks(
        &out,
        "tool release 2 hears 1 to 1, and desk release 4 speaks version 2",
    );
}

/// The campaign on host 2 holds desk at a release that hears version 1 alone. Rejects an activation of tool, which desk hears where it stands and not there, and
/// an `advance` that says nothing of that desk from then on.
#[test]
fn a_release_is_compared_with_what_each_campaign_has_of_the_other_component() {
    let fleet = Fleet::new();
    fleet.desks();
    fleet.sends("desk", &said(BOTH, FIRST));
    fleet.round();
    let hold = fleet.held(2);
    fleet.reports(2);
    fleet.checked("channel", &words(&fleet.act("desk", &[])));
    fleet.round();
    fleet.sends("desk", &said(One("3", 1, [1, 2]), BOTH));
    fleet.round();
    fleet.head_with("desk", |row| {
        row["direct"]["until"] = ago(61 - 24 * 60).into()
    });
    fleet.checked("channel", &words(&fleet.act("desk", &[])));
    fs::remove_file(hold).unwrap();
    // The desk of host 2 stays for another reason, and its tool goes on.
    let policy = "store-2/store/c2.desk/subscriptions/c2/desk/policy.json";
    let contract = |name: &'static str| {
        change(&fleet.host.dir.join(policy), |policy| {
            policy["contract"] = name.into()
        });
    };
    contract("v2");
    fleet.takes("tool", &said(BOTH, FIRST));
    let mut later = said(LATER, BOTH);
    later["with"] = json!(["desk"]);
    fleet.sends("tool", &later);
    fleet.round();
    let out = fleet.author(&words(&fleet.act("tool", &[])));
    let deaf =
        "it has desk release 1: desk release 1 hears 1 to 1, and tool release 3 speaks version 2";
    lacks(&out, &format!("h2/c2: {deaf}"));
    // From then on `advance` names that desk beside the tool too, since the desk that stands understands it.
    fleet.checked(
        "channel",
        &words(&fleet.act("tool", &["--behind", "h2/c2 its desk waits"])),
    );
    fleet.round();
    let said = fleet.advance();
    let line = "tool release 3 is active, and no report proves that it and desk at h2/c2 in ";
    let line = said.lines().find(|all| all.contains(line));
    assert!(line.is_some_and(|line| line.contains(deaf)), "{said}");
    contract("v1");
}

/// Tool sends version 2, and each release of desk that was compared with it hears that. Rejects a second `stop` that leads desk to one that does not, with
/// no word on the pair, and one that does not go through for it.
#[test]
fn a_stop_goes_through_and_names_the_pair_that_it_leaves() {
    let fleet = Fleet::new();
    fleet.desks();
    fleet.takes("desk", &said(BOTH, FIRST));
    let third = One("3", 1, [1, 2]);
    fleet.takes("desk", &said(third, BOTH));
    fleet.takes("tool", &said(BOTH, FIRST));
    let mut later = said(LATER, BOTH);
    later["with"] = json!(["desk"]);
    fleet.takes("tool", &later);
    let pair = "desk release 1 hears 1 to 1, and tool release 3 speaks version 2";
    let out = fleet.stop("desk", "3");
    passes(&out);
    assert!(!joined(&out).contains(pair), "{out:?}");
    assert!(!fleet.advance().contains(pair));
    let out = fleet.stop("desk", "2");
    passes(&out);
    assert!(joined(&out).contains(pair), "{out:?}");
    fleet.round();
    let row = fleet.row_of("desk");
    assert_eq!(row["stands"]["generation"], 1, "{row}");
    for said in [fleet.advance(), fleet.says()] {
        assert!(said.contains(pair), "{said}");
    }
}

/// Rejects a way back of one campaign, by a hand or by a word of its own, that leads past the way back of the manifest and says nothing of that.
#[test]
fn a_campaign_that_goes_back_alone_hears_whom_it_loses() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.takes("tool", &said(LATER, BOTH));
    let why = "tool release 1 hears 1 to 1, and tool release 3 speaks version 2";
    let out = fleet.on(1, &["go-back", "c1", "tool", "2", "it loses rows"]);
    assert!(!joined(&out).contains("do not understand"), "{out:?}");
    let out = fleet.on(2, &["go-back", "c2", "tool", "1", "it loses rows"]);
    let said = joined(&out);
    assert!(
        said.contains(why) && said.contains("Release 2 is the way back that release 3 names"),
        "{said}"
    );
    let hold = fleet.held(4);
    fs::rename(&hold, hold.with_file_name("KIT-STORE-HARM-it-loses-rows")).unwrap();
    fs::write(
        hold.with_file_name("KIT-STORE-HARM-it-loses-rows"),
        "back: tool 1\n",
    )
    .unwrap();
    open_all(&fleet.host.dir.join("said"));
    fleet.pass(4);
    let said = fleet.pass(4);
    assert!(said.contains(why), "{said}");
    assert_eq!(fleet.runs(), [2, 1, 3, 1, 3]);
    let said = fleet.advance();
    assert!(
        said.contains("h2 has release 1 for c2: ") && said.contains(why),
        "{said}"
    );
}

/// A campaign has no release that fits ahead of the activation, and four come behind it: one whose contract does not fit, one where the check fails, one that holds, and one ahead of its first pass.
/// Rejects a launcher that starts the campaign's own program there, a campaign without one that cannot join, and an `advance` that names none of them.
#[test]
fn a_campaign_that_comes_later_starts_no_program_of_its_own_and_is_named() {
    let fleet = Fleet::new();
    let nothing = |n: u32| {
        let out = fleet.starts(n);
        assert_eq!(
            (out.status.code(), text(&out.stdout)),
            (Some(127), String::new()),
            "h{n}: {out:?}"
        );
    };
    let come = |n: u32, word: &str, contract: &str, own: bool| {
        let tool = fleet.host.dir.join(format!("work-{n}/tool"));
        directory(tool.parent().unwrap()).unwrap();
        if own {
            script(&tool, "echo own \"$@\"");
        }
        let join = json!({"campaign": format!("c{n}"), "kit": "tool", "contract": contract, "checks": {"says": "says"},
            "programs": {tool.to_str().unwrap(): "bin/tool"}});
        let file = fleet.host.path(&format!("c{n}.json"));
        fs::write(&file, join.to_string()).unwrap();
        let out = match word {
            "enroll" => {
                fleet.on(n, &["setup", &fleet.host.path("channel.json")]);
                fleet.on(n, &["enroll", &file])
            }
            _ => fleet.on(n, &["setup", &fleet.host.path("channel.json"), &file]),
        };
        assert!(out.status.code().is_some_and(|code| code < 2), "{out:?}");
    };
    come(6, "setup", "v2", true);
    fleet.sends("tool", &said(BOTH, FIRST));
    (1..=6).for_each(|n| drop(fleet.pass(n)));
    assert_eq!(fleet.work(6, 1), "own x");
    fleet.shipped(61);
    // Both roles read ahead of it that the campaign starts nothing from then on.
    let out = fleet.author(&words(&fleet.act("tool", &[])));
    lacks(&out, "h6/c6: it has no release of tool. It starts its own program until its first pass behind an activation, and nothing from then on");
    fleet.checked(
        "channel",
        &words(&fleet.act("tool", &["--behind", "h6/c6 it is of another contract"])),
    );
    fleet.round();
    fleet.reports(6);
    nothing(6);
    come(7, "setup", "v2", true);
    fleet.pass(7);
    nothing(7);
    come(10, "enroll", "v1", true);
    nothing(10);
    // The former program lies beside it and comes back by no `leave`.
    fleet.pass(10);
    assert_eq!(fleet.work(10, 1), "release 2 x");
    come(8, "enroll", "v1", false);
    nothing(8);
    let check = fleet.host.dir.join("store-8/checks/c8/tool/own/says");
    write_program(&check, ">", b"#!/bin/sh\necho no database >&2\nexit 5\n");
    fleet.pass(8);
    nothing(8);
    come(9, "enroll", "v1", true);
    fleet.held(9);
    fleet.pass(9);
    nothing(9);
    let said = fleet.advance();
    for (n, why) in [
        (6, "it is made for contract v1, and the campaign has v2"),
        (7, "it is made for contract v1, and the campaign has v2"),
        (8, "no database"),
        (9, "KIT-STORE-HOLD"),
    ] {
        let start = format!("h{n} has no release of it for c{n}: ");
        let line = said.lines().find(|line| line.contains(&start));
        let state = "it starts nothing, since its launchers are closed";
        assert!(
            line.is_some_and(|line| line.contains(why) && line.contains(state)),
            "h{n}: {said}"
        );
    }
    assert!(!said.contains("h10 has no release"), "{said}");
    let said = text(&fleet.on(7, &["status"]).stdout);
    assert!(
        said.contains("starts nothing") && !said.contains("starts its own programs"),
        "{said}"
    );
    assert_ne!(fleet.effective(9, &[]).0, 0);
    // Behind the `stop` of the first direct release the launchers stay closed, and none is active.
    passes(&fleet.stop("tool", "2"));
    fleet.round();
    fleet.reports(9);
    nothing(9);
    let said = fleet.advance();
    let line = "tool release 1 stands again, and h9 has no release of it for c9: ";
    let line = said.lines().find(|all| all.contains(line));
    let state = "it starts nothing, since its launchers are closed";
    assert!(line.is_some_and(|line| line.contains(state)), "{said}");
}

/// Rejects a `leave` whose campaign cannot come back, since it has no program of its own any more, and one that leaves a launcher behind for it.
#[test]
fn a_campaign_that_left_a_component_comes_back_without_a_program() {
    let fleet = Fleet::new();
    let file = fleet.host.path("c1.json");
    // A kit that is no active component asks for the campaign's own program.
    let tool = fleet.launcher(1);
    passes(&fleet.on(1, &["leave", "c1", "tool"]));
    let away = fleet.host.dir.join("away");
    fs::rename(&tool, &away).unwrap();
    lacks(
        &fleet.on(1, &["enroll", &file]),
        "No such file or directory",
    );
    assert!(!tool.exists());
    fs::rename(&away, &tool).unwrap();
    passes(&fleet.on(1, &["enroll", &file]));
    fleet.pass(1);
    fleet.takes("tool", &said(BOTH, FIRST));
    for _ in 0..2 {
        passes(&fleet.on(1, &["leave", "c1", "tool"]));
        assert!(!tool.exists());
        passes(&fleet.on(1, &["enroll", &file]));
        assert_eq!(fleet.starts(1).status.code(), Some(127));
        fleet.pass(1);
        assert_eq!(fleet.work(1, 1), "release 2 x");
    }
    let said = joined(&fleet.on(1, &["leave", "c1", "tool"]));
    assert!(
        said.contains("is gone, and the campaign had no program there ahead of the store"),
        "{said}"
    );
}

/// The store of host 3 is lost and comes back without its campaign, and nobody has a campaign of the name c9. Rejects an `advance` that says nothing of a
/// target which has no release.
#[test]
fn a_target_without_the_component_is_named_until_it_has_it() {
    let fleet = Fleet::new();
    let mut own = said(BOTH, FIRST);
    own["targets"]["hosts"] = json!({"h1": ["c1", "c9"], "h2": ["c2"], "h3": ["c3"], "h6": ["c6"]});
    let made = fleet.component("tool", "2", &own);
    lacks(&fleet.author(&made.words()), "h6: it has no report");
    let made = made.with(&["--fence", "h6 it comes tomorrow"]);
    let act = fleet.asks("channel", &made.words());
    assert!(
        act.contains("these hosts have the kit and are no target of the manifest, and they install it too: h4, h5\n"),
        "{act}"
    );
    fleet.checked("channel", &made.words());
    fleet.round();
    let out = fleet.author(&words(
        &fleet.act("tool", &["--behind", "h6 it comes tomorrow"]),
    ));
    lacks(&out, "h1/c9: it is a target and has no join of tool");
    let both = [
        "--behind",
        "h6 it comes tomorrow",
        "--behind",
        "h1/c9 it comes later",
    ];
    fleet.checked("channel", &words(&fleet.act("tool", &both)));
    fleet.round();
    passes(&fleet.on(3, &["leave", "c3", "tool"]));
    fleet.reports(3);
    let said = fleet.advance();
    for (host, campaign) in [(1, 9), (3, 3)] {
        let line = format!("h{host}/c{campaign}: it is a target and has no join of tool");
        assert!(said.contains(&line), "{said}");
    }
    assert!(!said.contains(", and h2"), "{said}");
    fs::remove_file(fleet.host.dir.join("channel/hosts/h2.json")).unwrap();
    let said = fleet.advance();
    assert!(
        said.contains("h2: it is a target and has no report"),
        "{said}"
    );
}

/// A process leaves its build in a receipt, as the guard does. The release ahead of the first direct one has no manifest. Rejects a `stop` behind which nobody can
/// say what is in force, neither the authority of a route nor a host that is asked for a process.
#[test]
fn the_release_ahead_of_the_first_direct_one_has_a_build_and_versions_as_long_as_it_stands() {
    let fleet = Fleet::new();
    let running = json!({"place": "running/v1", "build": "guard"});
    let with = |mut said: Value| {
        (said["running"], said["recovery"]["running"]) = (running.clone(), running.clone());
        said
    };
    let mut bare = with(said(BOTH, FIRST));
    bare["recovery"].as_object_mut().unwrap().remove("build");
    let out = fleet.author(&fleet.component("tool", "2", &bare).words());
    lacks(&out, "missing field `build`");
    let place = fleet.host.dir.join("running/v1");
    directory(&place).unwrap();
    let receipt = |build: &str| {
        let job = Command::new("sleep").arg("600").spawn().unwrap();
        facts::receipt(&place.join(format!("{}.json", job.id())), &job, build);
        job
    };
    let ask = |job: &Child| fleet.effective(1, &["--pid", &job.id().to_string()]).0;
    let published = |n: u32| {
        let report = json_at(&fleet.host.dir.join(format!("channel/hosts/h{n}.json")));
        let row = &report["components"][0]["published"]["active"];
        (
            row["release"].clone(),
            row["build"].clone(),
            row["speaks"].clone(),
            row["hears"].clone(),
        )
    };
    let first = (json!(1), json!("build 1"), json!(1), json!([1, 1]));
    fleet.sends("tool", &with(said(BOTH, FIRST)));
    fleet.round();
    let one = receipt("build 1");
    assert_eq!((ask(&one), published(1)), (0, first.clone()));
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    fleet.round();
    let two = receipt("build 2");
    assert_eq!((ask(&two), ask(&one)), (0, 1));
    let (_, why) = fleet.effective(1, &["--pid", &one.id().to_string()]);
    assert!(
        why["why"]
            .to_string()
            .contains("runs release 1, and release 2 is active"),
        "{why}"
    );
    passes(&fleet.stop("tool", "2"));
    fleet.round();
    assert_eq!((ask(&one), ask(&two), published(1)), (0, 1, first.clone()));
    // A host that comes now reads it by the manifest of the stopped release.
    fleet.add(6, "channel.json");
    fleet.pass(6);
    assert_eq!(published(6), first);
    // So does one that comes behind a change of the key.
    fleet.rotate("key", "next", &[]);
    fs::rename(fleet.host.dir.join("next"), fleet.host.dir.join("key")).unwrap();
    fleet.add(7, "channel.json");
    fleet.pass(7);
    assert_eq!(published(7), first);
    (1..=6).for_each(|n| drop(fleet.pass(n)));
    // The author of the next one says no other thing of it.
    let mut other = with(said(One("3", 1, [1, 2]), FIRST));
    other["recovery"]["build"] = "build one".into();
    let out = fleet.author(&fleet.component("tool", "3", &other).words());
    lacks(
        &out,
        "release 1 stands, and by its manifest it speaks version 1, hears 1 to 1",
    );
    fleet.sends("tool", &with(said(One("3", 1, [1, 2]), FIRST)));
    (1..=7).for_each(|n| drop(fleet.pass(n)));
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    fleet.round();
    assert_eq!((ask(&one), published(1).1), (1, json!("build 3")));
    for mut job in [one, two] {
        job.kill().unwrap();
        job.wait().unwrap();
    }
}

/// Rejects a fence for a host that installs the release and takes it all the same, and a text that says nothing of what the store of an earlier build does.
#[test]
fn a_fence_is_for_a_host_whose_store_does_not_read_the_manifest() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(BOTH, FIRST));
    let out = fleet.author(&made.with(&["--fence", "h3 it grades the final"]).words());
    lacks(&out, "--fence h3: the store there reads the manifest");
    fleet.no_reader(&[3]);
    let made = made.with(&["--fence", "h3 it grades the final"]);
    let act = fleet.asks("channel", &made.words());
    let line = "it goes without h3: it grades the final. Nobody waits for that host. A store of the present build there installs the release at its next pass and takes it once it is active. One of an earlier build takes it behind the `activate` alone";
    assert!(act.contains(line), "{act}");
    // The store is renewed while both roles look, and that voids nothing.
    let passed = fleet.pass_of(&act);
    fleet.reports(3);
    passes(&fleet.again(&made.words(), &passed));
    let act = fleet.asks(
        "channel",
        &words(&{
            fleet.round();
            fleet.act("tool", &[])
        }),
    );
    assert!(act.contains(line), "{act}");
}

/// Rejects a release with the name of a build that an earlier one has: the way back, and one that was stopped since.
#[test]
fn two_releases_name_no_common_build() {
    let fleet = Fleet::new();
    let named = |build: &str, name: &str| {
        let mut own = said(BOTH, FIRST);
        own["build"] = build.into();
        fleet.component("tool", name, &own)
    };
    lacks(
        &fleet.author(&named("build 1", "2").words()),
        "it names the build build 1, and so does release 1",
    );
    let two = named("build 2", "2");
    fleet.checked("channel", &two.words());
    passes(&fleet.stop("tool", "2"));
    lacks(
        &fleet.author(&named("build 2", "3").words()),
        "it names the build build 2, and so does release 2",
    );
    // The same tree is the same build.
    fleet.asks("channel", &two.words());
    // The release ahead of the first direct one has its name in a manifest of a later one alone.
    fleet.takes("tool", &said(BOTH, FIRST));
    let mut own = said(LATER, BOTH);
    own["build"] = "build 1".into();
    lacks(
        &fleet.author(&fleet.component("tool", "4", &own).words()),
        "it names the build build 1, and so does release 1",
    );
    own["build"] = "build 3".into();
    own["recovery"]["build"] = "build 1".into();
    lacks(
        &fleet.author(&fleet.component("tool", "4", &own).words()),
        "names the build build 2. `recovery` says otherwise",
    );
}

/// The checks fail at host 2, and then at three hosts. Rejects a text for both roles that has no word on such a host, and an activation where the checks
/// failed at half of the hosts that tried the release.
#[test]
fn a_host_where_the_checks_failed_stands_by_name_in_the_text_of_both_roles() {
    let fleet = Fleet::new();
    let fails = |n: u32| {
        let check = fleet
            .host
            .dir
            .join(format!("store-{n}/checks/c{n}/tool/own/says"));
        write_program(&check, ">", b"#!/bin/sh\necho no database >&2\nexit 5\n");
        change(
            &fleet.host.dir.join(format!("store-{n}/state.json")),
            |state| state["installed"] = json!({}),
        );
        fleet.reports(n);
    };
    let check = |n: u32| {
        fleet
            .host
            .dir
            .join(format!("store-{n}/checks/c{n}/tool/own/says"))
    };
    let whole = fs::read(check(2)).unwrap();
    fails(2);
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.round();
    fleet.shipped(61);
    let act = fleet.act("tool", &[]);
    let asked = fleet.asks("channel", &words(&act));
    assert!(
        asked.contains("its checks FAILED at h2, so it does not take the release"),
        "{asked}"
    );
    let passed = fleet.pass_of(&asked);
    // A host that fails since then voids what both roles passed.
    fails(3);
    lacks(
        &fleet.again(&words(&act), &passed),
        "the two results are on another act",
    );
    // One that is repaired since then voids nothing.
    let asked = fleet.asks("channel", &words(&act));
    assert!(asked.contains("its checks FAILED at h3, so"), "{asked}");
    let passed = fleet.pass_of(&asked);
    write_program(&check(3), ">", &whole);
    change(&fleet.host.dir.join("store-3/state.json"), |state| {
        state["installed"] = json!({})
    });
    fleet.reports(3);
    let head = fs::read(fleet.host.dir.join("channel/head.json")).unwrap();
    passes(&fleet.again(&words(&act), &passed));
    fs::write(fleet.host.dir.join("channel/head.json"), head).unwrap();
    for copy in fs::read_dir(&fleet.host.dir).unwrap().flatten() {
        if copy.file_name().to_string_lossy().starts_with("key.head.") {
            fs::remove_file(copy.path()).unwrap();
        }
    }
    fails(3);
    fails(4);
    lacks(&fleet.author(&words(&act)), "the checks of release 2 FAILED at 3 of the 5 hosts that tried it, which are half of them or more: h2, h3, h4");
    assert_eq!(fleet.runs(), [1; 5]);
    let said = fleet.advance();
    assert!(
        said.contains("tool release 2 is not installed at h2, since its checks FAILED there: c2: "),
        "{said}"
    );
}

/// The directory of the key takes no write as the head has gone out, as on a full disk. Rejects a call that says it failed while its release is in force, and
/// one that the same call does not finish.
#[test]
fn a_call_that_is_in_force_says_so_where_it_cannot_write_its_copy() {
    let fleet = Fleet::new();
    let keys = fleet.host.dir.join("keys");
    directory(&keys).unwrap();
    for file in fs::read_dir(&fleet.host.dir).unwrap().flatten() {
        let name = file.file_name().into_string().unwrap();
        if name == "key" || name.starts_with("key.") && file.path().is_file() {
            fs::copy(file.path(), keys.join(name)).unwrap();
        }
    }
    let key = fleet.host.path("keys/key");
    let serial = || {
        let files = fs::read_dir(&keys).unwrap().flatten();
        let copies =
            files.filter(|file| file.file_name().to_string_lossy().starts_with("key.head."));
        copies
            .map(|file| json_at(&file.path())["serial"].as_u64().unwrap())
            .max()
    };
    let shut = |words: &[&str]| {
        let passed = fleet.pass_of(&fleet.asks("channel", words));
        let mode = |mode| fs::set_permissions(&keys, Permissions::from_mode(mode)).unwrap();
        mode(0o555);
        let out = fleet.again(words, &passed);
        mode(0o755);
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        let said = text(&out.stderr);
        assert!(
            said.contains(
                "it is in force, and this is open: the copy beside the key is not written"
            ),
            "{said}"
        );
        let now = body(&fleet.host.dir.join("channel/head.json"))["serial"].as_u64();
        assert!(serial() < now, "{:?} {now:?}", serial());
        passes(&fleet.again(words, &passed));
        assert_eq!(serial(), now);
        text(&out.stdout)
    };
    let made = fleet.component("tool", "2", &said(BOTH, FIRST));
    let mut words = made.words();
    words[2] = &key;
    assert!(shut(&words).contains("tool release 2 is final"));
    fleet.round();
    let mut act = fleet.act("tool", &[]);
    act[2].clone_from(&key);
    assert!(shut(&act.iter().map(String::as_str).collect::<Vec<_>>())
        .contains("tool release 2 is active"));
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
}

/// The channel loses the manifest of the active release. Rejects a publisher that does not lay it again, one that holds up another component for it, and a `stop`
/// without any copy behind which a second one leads to a release that may not read what was left.
#[test]
fn a_manifest_that_is_gone_comes_back_from_the_publisher() {
    let fleet = Fleet::new();
    fleet.desks();
    fleet.takes("tool", &said(BOTH, FIRST));
    let third = One("3", 1, [1, 2]);
    fleet.takes("tool", &said(third, BOTH));
    let file = fleet.host.dir.join("channel/communication/tool/3.json");
    let whole = fs::read(&file).unwrap();
    for cut in [false, true] {
        match cut {
            true => fs::write(&file, &whole[..40]).unwrap(),
            false => fs::remove_file(&file).unwrap(),
        }
        let out = fleet.author(&fleet.component("desk", "2", &said(BOTH, FIRST)).words());
        lacks(&out, "This call takes the check by two roles");
        fleet.advance();
        assert!(fs::read(&file).unwrap() == whole);
    }
    // Another machine has no copy.
    fleet.no_copies();
    fs::remove_file(&file).unwrap();
    let said_ = fleet.advance();
    assert!(
        said_.contains(
            "tool: the manifest of release 3 is absent, and no copy of it lies beside the key"
        ),
        "{said_}"
    );
    let out = fleet.stop("tool", "3");
    passes(&out);
    assert!(joined(&out).contains("So no record has what release 3 sent and wrote, and a `stop` of release 2 freezes the kit"), "{out:?}");
    assert_eq!(fleet.row_of("tool")["direct"]["left"]["lost"], 3);
    lacks(&fleet.stop("tool", "2"), "The manifest of release 3 did not read as that one was stopped, so nothing says whether release 1 reads what it left");
    fleet.publish("lift", &["tool"]);
    fleet.sends("tool", &said(One("4", 1, [1, 2]), BOTH));
    fleet.round();
    let act = fleet.act("tool", &[]);
    let asked = fleet.asks("channel", &words(&act));
    assert!(
        asked.contains("the manifest of release 3 did not read as that one was stopped"),
        "{asked}"
    );
    fleet.checked("channel", &words(&act));
    assert_eq!(fleet.row_of("tool")["direct"]["left"]["lost"], 3);
    // A further cure does not hide it: two `stop` later the way leads past the lost release again.
    fleet.round();
    fleet.takes("tool", &said(One("5", 1, [1, 2]), One("4", 1, [1, 2])));
    assert_eq!(fleet.row_of("tool")["direct"]["left"]["lost"], 3);
    let stands = || fleet.row_of("tool")["stands"]["generation"].to_string();
    passes(&fleet.stop("tool", &stands()));
    fleet.round();
    lacks(&fleet.stop("tool", &stands()), "The manifest of release 3 did not read as that one was stopped, so nothing says whether release 1 reads what it left");
}

/// Rejects a `stop` of the first direct release, ahead of its activation, behind which the kit stays a component and an earlier publisher signs nothing.
#[test]
fn a_kit_is_a_component_from_its_first_activation_on() {
    let fleet = Fleet::new();
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.round();
    let tree = fleet.draft_of("stages");
    let stages =
        |stages: &str| fleet.call("ship", &["tool", "v1", &tree, "says", "--stages", stages]);
    lacks(&stages("h1 / *"), "goes by `ship --direct`");
    let said_ = joined(&fleet.stop("tool", "2"));
    assert!(
        said_.contains("so it goes by its stages again until the next `ship --direct`"),
        "{said_}"
    );
    assert!(fleet.row_of("tool").get("direct").is_none());
    fleet.round();
    passes(&stages("h1 / *"));
    let n = fleet.row_of("tool")["staged"]["release"]["generation"].to_string();
    passes(&fleet.stop("tool", &n));
    fleet.takes("tool", &said(One("4", 1, [1, 2]), FIRST));
    let n = fleet.row_of("tool")["stands"]["generation"].to_string();
    passes(&fleet.stop("tool", &n));
    lacks(&stages("h1 / *"), "goes by `ship --direct`");
    fleet.round();
    // Its launchers stay closed, since the way back is a release too.
    fs::rename(
        fleet.host.dir.join("store-1/program"),
        fleet.host.dir.join("away"),
    )
    .unwrap();
    assert_eq!(fleet.starts(1).status.code(), Some(127));
}

/// Release 3 sent version 2 and is stopped. Release 2 hears that, and release 1 does not. Rejects a second `stop` that leads to release 1.
#[test]
fn a_second_stop_leads_to_no_release_that_does_not_hear_what_the_first_one_sent() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.takes("tool", &said(LATER, BOTH));
    passes(&fleet.stop("tool", "3"));
    fleet.round();
    lacks(
        &fleet.stop("tool", "2"),
        "A message of version 2 can lie at a host from a release that was stopped, and release 1 hears 1 to 1",
    );
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
}

/// Release 3 left state that release 1 does not read, and is stopped. The manifest of release 2 is gone with each copy. Rejects a `stop` that takes that for
/// a word that nothing was left.
#[test]
fn a_stop_with_no_manifest_leads_nowhere_where_an_earlier_release_left_something() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.takes("tool", &said(LATER, BOTH));
    passes(&fleet.stop("tool", "3"));
    fleet.round();
    fs::remove_file(fleet.host.dir.join("channel/communication/tool/2.json")).unwrap();
    // The publisher's own copy says it as well.
    lacks(
        &fleet.stop("tool", "2"),
        "A message of version 2 can lie at a host",
    );
    fleet.publish("lift", &["tool"]);
    fs::remove_file(fleet.host.dir.join("channel/communication/tool/2.json")).ok();
    fleet.no_copies();
    lacks(
        &fleet.stop("tool", "2"),
        "So nothing says whether release 1 reads what an earlier release left, which was stopped",
    );
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    let frozen = body(&fleet.host.dir.join("channel/head.json"))["frozen"]["kits"].take();
    assert_eq!(frozen, json!(["tool", "tool 2"]));
}

/// The clock of host 1 was five days ahead as it read the head. Rejects a yes on that word for as long as those days last.
#[test]
fn a_head_that_was_read_ahead_of_the_clock_says_nothing() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    let state = fleet.host.dir.join("store-1/state.json");
    let read = |minutes: i64| {
        let at = ago(minutes);
        change(&state, |state| {
            state["known"]["c1/tool"]["read"] = at.trim().into()
        });
        fleet.effective(1, &[])
    };
    assert_eq!(read(1).0, 0);
    let (status, said) = read(-5 * 24 * 60);
    assert!(
        status == 2
            && said["why"]
                .to_string()
                .contains("which is ahead of its clock"),
        "{status} {said}"
    );
}

/// A job of release 2 lives while its launcher starts others until the file of the starts was turned twice, and the clock of the host jumped. Rejects an
/// `effective` that forgets the job, one that goes by the clock, and one that takes a process of an earlier boot for it.
#[test]
fn a_process_is_known_by_its_start_for_as_long_as_it_lives() {
    let fleet = Fleet::new();
    let mut own = said(BOTH, FIRST);
    own["with"] = json!([]);
    let made = fleet.component("tool", "2", &own);
    let tool = Path::new(made.words()[5]).join("bin/tool");
    write_program(
        &tool,
        ">",
        b"#!/bin/sh\n[ \"$1\" != wait ] || exec sleep 600\necho release 2 \"$@\"\n",
    );
    fleet.checked("channel", &made.words());
    fleet.round();
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    fleet.round();
    let mut job = fleet.job(1);
    let pid = job.id().to_string();
    let ask = || fleet.effective(1, &["--pid", &pid]).0;
    assert_eq!(ask(), 0);
    let uses = fleet
        .host
        .dir
        .join("store-1/store/c1.tool/subscriptions/c1/tool/uses.jsonl");
    let line = fs::read_to_string(&uses)
        .unwrap()
        .lines()
        .last()
        .unwrap()
        .to_owned();
    let start: Value = serde_json::from_str(&line).unwrap();
    // The turn of the file comes with a start, once it has more than two million bytes.
    for _ in 0..3 {
        let mut gone = start.clone();
        gone["pid"] = json!(4_000_001);
        let many = format!("{gone}\n").repeat(2 * 1024 * 1024 / line.len() + 2);
        let mut file = fs::OpenOptions::new().append(true).open(&uses).unwrap();
        file.write_all(many.as_bytes()).unwrap();
        fleet.work(1, 1);
        assert_eq!(ask(), 0);
    }
    let write = |change: &dyn Fn(&mut Value)| {
        let mut own = start.clone();
        change(&mut own);
        fs::write(&uses, format!("{own}\n")).unwrap();
        fs::remove_file(uses.with_file_name("uses.1.jsonl")).ok();
        ask()
    };
    assert_eq!(write(&|own| own["at"] = ago(600).trim().into()), 0);
    assert_eq!(write(&|own| own["boot"] = "another".into()), 2);
    assert_eq!(write(&|own| own["start_ticks"] = 1.into()), 2);
    job.kill().unwrap();
    job.wait().unwrap();
    assert_eq!(write(&|_| {}), 2);
}

/// More receipts lie in the place than one look reads, and their processes are gone. Rejects a look that meets those first, and a store that never takes them
/// away or takes one of a process that lives, one of today, or a file that is none.
#[test]
fn the_receipts_of_processes_that_are_gone_hide_none_that_lives() {
    let fleet = Fleet::new();
    let mut own = said(BOTH, FIRST);
    own["running"] = json!({"place": "running/v1", "build": "guard"});
    fleet.takes("tool", &own);
    let place = fleet.host.dir.join("running/v1");
    directory(&place).unwrap();
    let day = std::time::SystemTime::now() - Duration::from_secs(25 * 3600);
    let old = |name: &str, text: &str| {
        let file = place.join(name);
        fs::write(&file, text).unwrap();
        fs::File::open(&file).unwrap().set_modified(day).unwrap();
    };
    let mut job = Command::new("sleep").arg("600").spawn().unwrap();
    let live = place.join("live.json");
    facts::receipt(&live, &job, "build 2");
    let gone = json!({"pid": 4_000_001, "start_ticks": 7, "guard": "build 2"}).to_string();
    for n in 0..10_050 {
        old(&format!("a-{n}.json"), &gone);
    }
    old("notes.json", "{\"by\": \"a hand\"}");
    fs::write(place.join("today.json"), &gone).unwrap();
    let hours = std::time::SystemTime::now() - Duration::from_secs(23 * 3600);
    fs::File::open(place.join("today.json"))
        .unwrap()
        .set_modified(hours)
        .unwrap();
    let ask = || fleet.effective(1, &["--pid", &job.id().to_string()]).0;
    assert_eq!(ask(), 0);
    let text = fs::read_to_string(&live).unwrap();
    old("live.json", &text);
    fleet.pass(1);
    let names: std::collections::BTreeSet<_> = fs::read_dir(&place)
        .unwrap()
        .flatten()
        .map(|file| file.file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        names,
        ["live.json", "notes.json", "today.json"]
            .map(str::to_owned)
            .into()
    );
    assert_eq!(ask(), 0);
    job.kill().unwrap();
    job.wait().unwrap();
}

/// The kit is laid as files, and a hand changed one of them. The lay carries that along, so the release is in force. Rejects a `no`, which gives that host no work and which
/// nothing there ends, and an answer that does not name the file.
#[test]
fn a_component_whose_files_a_hand_changed_is_active_and_names_them() {
    let fleet = pages(&[&["one"], &["two"]]);
    let tree = |n: u32| {
        let tree = fleet.host.dir.join(format!("tree-{n}"));
        directory(&tree).unwrap();
        fs::write(tree.join("PAGE.md"), format!("page {n}")).unwrap();
        fleet.host.mark(&tree);
        open_all(&tree);
        tree.to_str().unwrap().to_owned()
    };
    let both = || (1..=2).for_each(|n| drop(fleet.pass(n)));
    fleet.publish(
        "ship",
        &["page", "v1", &tree(1), "reads", "--stages", "h1 / *"],
    );
    fleet.head_with("page", |row| {
        let staged = row.as_object_mut().unwrap().remove("staged").unwrap();
        row["stands"] = staged["release"].clone();
    });
    both();
    let mut own = said(BOTH, FIRST);
    own["targets"]["hosts"] = json!({"h1": ["one"], "h2": ["two"]});
    let draft = fleet.host.path("said-page");
    fs::write(&draft, own.to_string()).unwrap();
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    fleet.checked(
        "channel",
        &[
            "ship",
            "--direct",
            &draft,
            &channel,
            &key,
            "page",
            "v1",
            &tree(2),
            "reads",
            "a cure",
        ],
    );
    both();
    let act = fleet.act("page", &[]);
    let asked = fleet.asks("channel", &words(&act));
    passes(&fleet.again(&words(&act), &fleet.pass_of(&asked)));
    both();
    let ask = || {
        let out = fleet.on(1, &["effective", "one", "page", "--json"]);
        (out.status.code(), text(&out.stdout))
    };
    assert_eq!((ask().0, fleet.page("one")), (Some(0), "page 2".into()));
    // No report counts its processes, and both roles read that ahead of the activation.
    let why = "nothing counts the processes of page release 1, 2, since these leave no receipts. So one of them can live at each host unseen";
    assert!(asked.contains(why), "{asked}");
    let said = fleet.advance();
    assert!(
        said.contains(&format!(
            "{why}. This goes once the last 32 releases here all leave receipts"
        )),
        "{said}"
    );
    fs::write(
        fleet.host.dir.join("text/one/page/PAGE.md"),
        "a hand wrote this",
    )
    .unwrap();
    change(&fleet.host.dir.join("store-1/state.json"), |state| {
        state["read_at"] = Value::Null
    });
    fleet.pass(1);
    let (status, said) = ask();
    assert!(
        status == Some(0) && said.contains("PAGE.md was changed here by the look of 20"),
        "{status:?} {said}"
    );
}

/// A unit starts the component, and each job of release 2 fails while its check passes. Rejects a host that counts such a job as work that ended, a `no` of `effective`,
/// by which that host gets no job that could end well, and an `advance` that says nothing of it. A job that ends well behind that ends the word, and so does the next release.
#[test]
fn a_release_whose_jobs_fail_is_named_where_they_do() {
    let fleet = Fleet::new();
    fleet.with_unit();
    fleet.desk_stands();
    let pass = || {
        change(&fleet.host.dir.join("store-1/state.json"), |state| {
            state["reported"] = Value::Null
        });
        fleet.under_units(&["pass"]);
        fleet.under_units(&["status"])
    };
    pass();
    let mut own = said(BOTH, FIRST);
    own["targets"]["hosts"] = json!({"h1": ["c1"]});
    fleet.checked("channel", &fleet.component("desk", "2", &own).words());
    pass();
    fleet.checked("channel", &words(&fleet.act("desk", &[])));
    pass();
    let ends = |result: &str| {
        let mut job = fleet.unit_starts().stdout(Stdio::null()).spawn().unwrap();
        job.wait().unwrap();
        fs::write(
            fleet.host.dir.join("ended"),
            format!("ExecMainPID={}\nResult={result}\n", job.id()),
        )
        .unwrap();
        let status = pass();
        let said = fleet.under_units(&["effective", "c1", "desk", "--json"]);
        (
            status,
            serde_json::from_str::<Value>(&said).unwrap(),
            fleet.advance(),
        )
    };
    for _ in 0..2 {
        let (status, said, advance) = ends("exit-code");
        let why = "made.service ended with the result exit-code";
        assert!(
            said["answer"] == "yes" && said["beside"].to_string().contains(why),
            "{said}"
        );
        assert_eq!(said["used"]["count"], 0);
        assert!(
            status.contains(&format!(
                "c1 desk: the last work on release 2 FAILED: {why}"
            )),
            "{status}"
        );
        assert!(
            advance.contains(&format!("its work FAILED at h1 for c1: {why}")),
            "{advance}"
        );
        assert!(
            advance.contains("Work has ended on it at no host"),
            "{advance}"
        );
    }
    // The unit is at its next job, which says nothing on the last one.
    fs::write(
        fleet.host.dir.join("ended"),
        format!("ExecMainPID={}\nResult=success\n", std::process::id()),
    )
    .unwrap();
    pass();
    let said = fleet.under_units(&["effective", "c1", "desk", "--json"]);
    assert!(
        said.contains("made.service ended with the result exit-code"),
        "{said}"
    );
    let (status, said, advance) = ends("success");
    assert_eq!(
        (&said["answer"], &said["used"]["count"]),
        (&json!("yes"), &json!(1)),
        "{said}"
    );
    assert!(!status.contains("FAILED"), "{status}");
    assert!(advance.contains("Work has ended on it at h1"), "{advance}");
    // Each earlier start of the unit was a job of its own, and nobody says that one of them ended unseen.
    assert!(said["ended"].is_null(), "{said}");
    // A job that failed on release 2 says nothing on release 3.
    ends("exit-code");
    let mut own = self::said(LATER, BOTH);
    own["targets"]["hosts"] = json!({"h1": ["c1"]});
    fleet.checked("channel", &fleet.component("desk", "3", &own).words());
    pass();
    fleet.checked("channel", &words(&fleet.act("desk", &[])));
    let status = pass();
    let said = fleet.under_units(&["effective", "c1", "desk", "--json"]);
    let said: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(said["selected"]["release"], 3, "{said}");
    assert_eq!(
        (&said["answer"], &said["used"]),
        (&json!("yes"), &json!("unknown")),
        "{said}"
    );
    assert!(!status.contains("FAILED"), "{status}");
    // The campaign has given its unit another command since the join.
    let manager = fleet.host.dir.join("bin/systemctl");
    let text = fs::read_to_string(&manager).unwrap();
    write_program(&manager, ">", text.replace(" now'", " later'").as_bytes());
    pass();
    let said = fleet.advance();
    let line = "and at h1 for c1: made.service has another command since the join; join again to take it. Whoever keeps that host mends it by ";
    assert!(said.contains(line), "{said}");
}

/// The component is in two channels, as `ks` names both in each call. Release 2 is active in the first one and waits in the second. Rejects a `stop` that takes the
/// waiting one alone, and one without a number that says nothing of it.
#[test]
fn one_stop_ends_a_release_that_is_active_in_one_channel_and_waits_in_the_other() {
    let (fleet, files) = gate::two_channels_with("echo release 1 \"$@\"");
    let key = fleet.host.path("key");
    let both = || (1..=2).for_each(|n| drop(fleet.pass(n)));
    let row = |channel: &str| {
        body(&fleet.host.dir.join(channel).join("head.json"))["kits"]["tool"].take()
    };
    let sends = |own: One, way: One| {
        for (channel, host, campaign) in [("channel", "h1", "c1"), ("other", "h2", "c2")] {
            let mut own = said(own, way);
            own["targets"]["hosts"] = json!({host: [campaign]});
            let made = fleet.component("tool", own["build"].as_str().unwrap(), &own);
            let file = fleet.host.path(&format!("{channel}.json"));
            let mut words = made.words();
            words[1] = &file;
            fleet.checked(channel, &words);
        }
        both();
    };
    let act = |first: &str, second: &str| {
        let n = row(first)["direct"]["installs"]["release"]["generation"].to_string();
        let mut all = fleet.activation("tool", &n);
        all[1] = [first, second]
            .map(|name| fleet.host.path(&format!("{name}.json")))
            .join(",");
        all
    };
    both();
    // One tree in both, as an author ships it.
    let tree = fleet.component("tool", "2", &said(BOTH, FIRST)).words()[5].to_owned();
    for (channel, host, campaign) in [("channel", "h1", "c1"), ("other", "h2", "c2")] {
        let mut own = said(BOTH, FIRST);
        own["targets"]["hosts"] = json!({host: [campaign]});
        let made = fleet.component("tool", "2", &own);
        let file = fleet.host.path(&format!("{channel}.json"));
        let mut words = made.words();
        (words[1], words[5]) = (&file, &tree);
        fleet.checked(channel, &words);
    }
    both();
    lacks(
        &fleet.author(&["stop", &files, &key, "tool", "it loses rows"]),
        "Release 2 waits for its `activate`, and a `stop` with its number ends it",
    );
    fleet.checked("channel", &words(&act("channel", "other")));
    both();
    assert_eq!(fleet.work(1, 1), "release 2 x");
    let out = fleet.author(&["stop", &files, &key, "tool", "2", "it loses rows"]);
    passes(&out);
    for channel in ["channel", "other"] {
        let row = row(channel);
        assert!(
            row["stands"]["generation"] == 1
                && row["direct"]["installs"].is_null()
                && row["direct"]["active"].is_null(),
            "{row}"
        );
    }
    both();
    // A new version of the messages takes one release more here, since a `stop` in either channel leads to the way back.
    sends(One("4", 1, [1, 2]), FIRST);
    fleet.checked("channel", &words(&act("channel", "other")));
    fleet.checked("other", &words(&act("other", "channel")));
    both();
    sends(One("5", 2, [1, 2]), One("4", 1, [1, 2]));
    let out = fleet.author(&words(&act("channel", "other")));
    lacks(&out, "tool release 1 hears 1 to 1, and tool release ");
    lacks(
        &out,
        "With more than one channel a new version of the messages takes three releases: ",
    );
}

/// A `stop` ended the waiting release 2 in the second channel alone, and its tree is active in the first one or goes out there once more. Rejects a
/// text for both roles that says nothing of that `stop`. Two channels can also have two releases that do not understand each other, since an `activate`
/// is compared with the channels of its call alone. Rejects a `fleet` that names no such pair.
#[test]
fn what_the_other_channel_has_stands_in_the_texts_and_in_the_fleet() {
    let (fleet, files) = gate::two_channels_with("echo release 1 \"$@\"");
    let key = fleet.host.path("key");
    let both = || (1..=2).for_each(|n| drop(fleet.pass(n)));
    both();
    let mut tree = String::new();
    let mut sends = |channel: &str, own: One, way: One, host: &str, campaign: &str| {
        let mut own = said(own, way);
        own["targets"]["hosts"] = json!({host: [campaign]});
        let made = fleet.component("tool", own["build"].as_str().unwrap(), &own);
        let file = fleet.host.path(&format!("{channel}.json"));
        let mut words = made.words();
        words[1] = &file;
        if tree.is_empty() {
            words[5].clone_into(&mut tree);
        }
        words[5] = &tree;
        let asked = fleet.asks(channel, &words);
        passes(&fleet.again(&words, &fleet.pass_of(&asked)));
        both();
        asked
    };
    let ended = "a `stop` ended this very tree in ";
    assert!(!sends("other", BOTH, FIRST, "h2", "c2").contains(ended));
    let far = fleet.host.path("other.json");
    passes(&fleet.author(&["stop", &far, &key, "tool", "2", "it loses rows"]));
    let asked = sends("channel", BOTH, FIRST, "h1", "c1");
    assert!(
        asked.contains(ended) && asked.contains("it loses rows"),
        "{asked}"
    );
    // The second channel gets another release, so this one is compared with what it says of its messages.
    let mut own = said(One("6", 1, [1, 2]), FIRST);
    own["targets"]["hosts"] = json!({"h2": ["c2"]});
    let made = fleet.component("tool", "6", &own);
    let mut ship = made.words();
    ship[1] = &far;
    fleet.checked("other", &ship);
    both();
    let mut act = fleet.activation("tool", "2");
    act[1].clone_from(&files);
    let asked = fleet.asks("channel", &words(&act));
    assert!(asked.contains(ended), "{asked}");
    passes(&fleet.again(&words(&act), &fleet.pass_of(&asked)));
    both();
    let head = body(&fleet.host.dir.join("other/head.json"));
    let waits = head["kits"]["tool"]["direct"]["installs"]["release"]["generation"].to_string();
    passes(&fleet.author(&["stop", &far, &key, "tool", &waits, "it loses rows"]));
    // One release here does not hear what this other channel sends from then on, and each call comes from a machine that never read the other channel.
    let goes = |channel: &str, own: One, way: One, host: &str, campaign: &str| {
        let mut own = said(own, way);
        own["targets"]["hosts"] = json!({host: [campaign]});
        let made = fleet.component("tool", own["build"].as_str().unwrap(), &own);
        let file = fleet.host.path(&format!("{channel}.json"));
        let mut words = made.words();
        words[1] = &file;
        fleet.checked(channel, &words);
        both();
        fleet.never_read(if channel == "other" {
            "channel"
        } else {
            "other"
        });
        let head = body(&fleet.host.dir.join(channel).join("head.json"));
        let waits = &head["kits"]["tool"]["direct"]["installs"]["release"]["generation"];
        let act = [
            "activate",
            &file,
            &key,
            "tool",
            &waits.to_string(),
            "a cure",
        ];
        fleet.checked(channel, &act);
        both();
    };
    goes("other", One("7", 1, [1, 1]), FIRST, "h2", "c2");
    goes("channel", LATER, BOTH, "h1", "c1");
    let said = text(&fleet.author(&["fleet", &files]).stdout);
    let pair = "hears 1 to 1, and tool release 3 speaks version 2";
    assert!(said.contains(pair), "{said}");
}

/// The second channel has the kit by its stages alone, and its trial of the tree that is active in the first one is stopped. Rejects an `advance` that
/// ends the active release by that: a trial can fail for a reason of its one host.
#[test]
fn a_trial_that_is_stopped_ends_no_active_release_of_the_other_channel() {
    let (fleet, files) = gate::two_channels_with("echo release 1 \"$@\"");
    let key = fleet.host.path("key");
    let far = fleet.host.path("other.json");
    let both = || (1..=2).for_each(|n| drop(fleet.pass(n)));
    both();
    let mut own = said(BOTH, FIRST);
    own["targets"]["hosts"] = json!({"h1": ["c1"]});
    let made = fleet.component("tool", "2", &own);
    fleet.checked("channel", &made.words());
    both();
    fleet.never_read("other");
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    both();
    let tree = made.words()[5].to_owned();
    let out = fleet.author(&[
        "ship", &far, &key, "tool", "v1", &tree, "says", "a try", "--stages", "h2",
    ]);
    passes(&out);
    passes(&fleet.author(&["stop", &far, &key, "tool", "2", "a full disk"]));
    let out = fleet.author(&["advance", &files, &key]);
    let row = fleet.row_of("tool");
    assert_eq!(
        row["direct"]["active"]["release"]["generation"], 2,
        "{out:?}"
    );
}

/// Release 3 sent version 2 and was stopped. The cure behind it does not hear that version, which both roles read. Rejects an `activate` that keeps
/// the word on it: each later `stop` that leads to this cure would find no way back.
#[test]
fn an_activation_that_both_roles_passed_ends_the_word_on_what_it_does_not_hear() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.takes("tool", &said(LATER, BOTH));
    passes(&fleet.stop("tool", "3"));
    fleet.round();
    assert_eq!(fleet.row_of("tool")["direct"]["left"]["sent"], json!([2]));
    let cure = One("4", 1, [1, 1]);
    fleet.sends("tool", &said(cure, BOTH));
    fleet.round();
    let act = fleet.act("tool", &[]);
    let asked = fleet.asks("channel", &words(&act));
    assert!(asked.contains("a message of version 2 can lie at a host from a release that was stopped, and this one does not hear it"), "{asked}");
    passes(&fleet.again(&words(&act), &fleet.pass_of(&asked)));
    fleet.round();
    fleet.takes("tool", &said(One("5", 1, [1, 1]), cure));
    let n = fleet.row_of("tool")["stands"]["generation"].to_string();
    passes(&fleet.stop("tool", &n));
}

/// `sites` names files that a host has beside the release, and nothing compares them there yet. Rejects a `ship --direct` that takes the word of
/// its author for it.
#[test]
fn a_manifest_with_sites_goes_out_once_something_compares_them() {
    let fleet = Fleet::new();
    let mut own = said(BOTH, FIRST);
    own["sites"] = json!({"bin/tool": format!("sha256:{}", "0".repeat(64))});
    lacks(
        &fleet.author(&fleet.component("tool", "2", &own).words()),
        "it names `sites`, and nothing compares these with the files at a host yet",
    );
}

/// One of two hosts cannot pass the checks. Rejects an activation that its file KIT-STORE-HOLD does not free, and a refusal that names no such road.
#[test]
fn a_hold_at_a_host_where_the_checks_fail_lets_the_others_go_on() {
    let fleet = Fleet::new();
    for n in 3..=5 {
        passes(&fleet.on(n, &["leave", &format!("c{n}"), "tool"]));
        fleet.reports(n);
    }
    let check = fleet.host.dir.join("store-2/checks/c2/tool/own/says");
    write_program(&check, ">", b"#!/bin/sh\necho no database >&2\nexit 5\n");
    let mut own = said(BOTH, FIRST);
    own["targets"]["hosts"] = json!({"h1": ["c1"], "h2": ["c2"]});
    fleet.sends("tool", &own);
    fleet.round();
    (1..=2).for_each(|n| fleet.reports(n));
    fleet.shipped(61);
    let out = fleet.author(&words(&fleet.act("tool", &[])));
    lacks(
        &out,
        "a file KIT-STORE-HOLD of its campaign keeps what that one has",
    );
    fleet.held(2);
    fleet.reports(2);
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    fleet.round();
    let said = fleet.advance();
    assert!(
        said.contains("h2 has release 1 for c2: ") && said.contains("KIT-STORE-HOLD"),
        "{said}"
    );
    // A day later the next role has it, and a day behind that the one behind it.
    for (hours, role) in [
        (25, "the keeper of the channel"),
        (49, "the second keeper"),
        (73, "the keeper of the channel"),
    ] {
        let day = |row: &mut Value| row["direct"]["since"] = ago(hours * 60).into();
        fleet.head_with("tool", day);
        let said = fleet.advance();
        let line = said.lines().find(|line| line.contains("h2 has release 1"));
        let next = "The time for that ended at ";
        let role = format!(", so {role} acts by {}", &ago(-23 * 60).trim()[..16]);
        let line = line.unwrap_or_else(|| panic!("{said}"));
        assert!(line.contains(next) && line.contains(&role), "{line}");
        // The word of a campaign is its own agent's.
        let hands = "hands this line to the agent that holds that campaign, or starts one, and that agent decides";
        assert!(line.contains(hands) && !line.contains("itself"), "{line}");
    }
}

/// Host 3 holds, and its author leaves it behind. Rejects results that end as that campaign takes the release that it needs, and results that stand
/// where one more thing is left behind at that host.
#[test]
fn a_party_that_goes_voids_no_look_and_one_that_comes_does() {
    let fleet = Fleet::new();
    let hold = fleet.held(3);
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.round();
    fleet.shipped(61);
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    fleet.round();
    fleet.sends("tool", &said(LATER, BOTH));
    fleet.round();
    (1..=5).for_each(|n| fleet.reports(n));
    fleet.shipped(61);
    let act = fleet.act("tool", &["--behind", "h3 a long run"]);
    let asked = fleet.asks("channel", &words(&act));
    assert!(
        asked.contains("it leaves behind h3/c3: it has tool release 1: "),
        "{asked}"
    );
    let passed = fleet.pass_of(&asked);
    let report = fleet.host.dir.join("channel/hosts/h3.json");
    let kept = fs::read(&report).unwrap();
    change(&report, |report| report["components"] = Value::Null);
    lacks(
        &fleet.again(&words(&act), &passed),
        "the two results are on another act",
    );
    fs::write(&report, kept).unwrap();
    fs::remove_file(hold).unwrap();
    fleet.reports(3);
    fleet.reports(3);
    assert_eq!(fleet.work(3, 1), "release 2 x");
    passes(&fleet.again(&words(&act), &passed));
}

/// Every campaign has left the desk, whose last release does not hear the new version. Rejects an activation of the tool that waits for it.
#[test]
fn a_component_that_nobody_has_any_more_holds_up_nothing() {
    let fleet = Fleet::new();
    fleet.desks();
    fleet.takes("tool", &said(BOTH, FIRST));
    let mut own = said(One("2", 1, [1, 1]), FIRST);
    own["with"] = json!(["tool"]);
    fleet.takes("desk", &own);
    fleet.sends("tool", &said(LATER, BOTH));
    fleet.round();
    let act = fleet.act("tool", &[]);
    lacks(&fleet.author(&words(&act)), "desk release 2 hears 1 to 1");
    for n in 1..=5 {
        passes(&fleet.on(n, &["leave", &format!("c{n}"), "desk"]));
        fleet.reports(n);
    }
    let asked = fleet.asks("channel", &words(&act));
    assert!(
        asked.contains("no host has desk any more, so nobody is met there"),
        "{asked}"
    );
    passes(&fleet.again(&words(&act), &fleet.pass_of(&asked)));
}

/// Release 2 is active in two channels, and a later release was active and stopped in the second one alone. A `stop` of release 2 names the first channel alone, and
/// no `stop` leads back in the second, since the way back does not hear what the later one sent. Rejects an `advance` that finishes that `stop` by a freeze there: it
/// would take back each `lift`, so no cure could go out.
#[test]
fn advance_finishes_no_stop_that_leads_nowhere_in_the_second_channel() {
    let (fleet, files) = gate::two_channels_with("echo release 1 \"$@\"");
    let key = fleet.host.path("key");
    let both = || (1..=2).for_each(|n| drop(fleet.pass(n)));
    let head = || body(&fleet.host.dir.join("other/head.json"));
    let ship = |channel: &str, tree: &str, own: One, way: One| {
        let mut own = said(own, way);
        let (host, campaign) = [("h1", "c1"), ("h2", "c2")][usize::from(channel == "other")];
        own["targets"]["hosts"] = json!({host: [campaign]});
        let made = fleet.component("tool", own["build"].as_str().unwrap(), &own);
        let file = fleet.host.path(&format!("{channel}.json"));
        let mut call = made.words();
        call[1] = &file;
        if !tree.is_empty() {
            call[5] = tree;
        }
        fleet.checked(channel, &call);
        both();
        let row = body(&fleet.host.dir.join(channel).join("head.json"))["kits"]["tool"].take();
        let n = row["direct"]["installs"]["release"]["generation"].to_string();
        let mut act = fleet.activation("tool", &n);
        act[1] = file.clone();
        fleet.never_read(if channel == "other" {
            "channel"
        } else {
            "other"
        });
        fleet.checked(channel, &words(&act));
        both();
        n
    };
    both();
    let tree = fleet.component("tool", "2", &said(BOTH, FIRST)).words()[5].to_owned();
    ship("channel", &tree, BOTH, FIRST);
    ship("other", &tree, BOTH, FIRST);
    let later = ship("other", "", LATER, BOTH);
    let [first, second] = ["channel.json", "other.json"].map(|name| fleet.host.path(name));
    passes(&fleet.author(&["stop", &second, &key, "tool", &later, "it loses rows"]));
    both();
    assert_eq!(fleet.work(2, 1), "release 2 x");
    passes(&fleet.author(&["stop", &first, &key, "tool", "2", "it loses more"]));
    for _ in 0..2 {
        let out = fleet.author(&["advance", &files, &key]);
        let said = text(&out.stdout);
        assert!(
            said.contains(
                "A message of version 2 can lie at a host from a release that was stopped"
            ) && said.contains("So `advance` leaves it"),
            "{out:?}"
        );
        assert_eq!(head()["frozen"], Value::Null, "{out:?}");
    }
}

/// Rejects one session that hands in both results under two spellings of its name, or that looks at its own act so.
#[test]
fn a_session_is_one_in_each_spelling_of_its_name() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(BOTH, FIRST));
    let act = fleet.asks("channel", &made.words());
    let look = |session: &str, role: &str| {
        let out = fleet.finds(
            session,
            &act,
            role,
            "passed",
            &format!("{role} by {session}"),
        );
        let file = fleet
            .host
            .path(&format!("{role}-{session}").replace(' ', "-"));
        fs::write(&file, &out.stdout).unwrap();
        (out, file)
    };
    let with = |one: &str, two: &str| {
        let passed = ["--looked", one, "--looked", two].map(str::to_owned);
        fleet.again(&made.words(), &passed)
    };
    let [one, same, other] = [("s1", "proof"), ("S1", "break"), ("s2", "break")]
        .map(|(session, role)| look(session, role).1);
    lacks(&with(&one, &same), "one session gave both results");
    lacks(
        &look("The Author", "proof").0,
        "this session asked for the check",
    );
    passes(&with(&one, &other));
}

/// The check of the release says much where it fails. Rejects a report that has all of it for each campaign, which a publisher does not read.
#[test]
fn the_reason_of_a_failed_install_is_cut_in_the_report() {
    let fleet = Fleet::new();
    let check = fleet.host.dir.join("store-1/checks/c1/tool/own/says");
    write_program(&check, ">", b"#!/bin/sh\nfor n in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do echo 'no database here, and much more on that' >&2; done\nexit 5\n");
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.pass(1);
    let report = json_at(&fleet.host.dir.join("channel/hosts/h1.json"));
    let why = report["installed"][0]["why"].as_str().unwrap();
    assert!(
        why.contains("kit exercise failed") && why.chars().count() == 301,
        "{why}"
    );
}

/// The head is lost with the copy beside the key. Rejects a new head under which the component goes by its stages.
#[test]
fn a_component_stays_one_behind_a_lost_head() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    let manifest = fleet.row_of("tool")["direct"]["active"]["manifest"].take();
    for file in fs::read_dir(&fleet.host.dir).unwrap().flatten() {
        if file.file_name().to_string_lossy().starts_with("key.head") {
            fs::remove_file(file.path()).unwrap();
        }
    }
    fs::remove_file(fleet.host.dir.join("channel/head.json")).unwrap();
    fleet.publish("sign", &[]);
    let tree = fleet.draft_of("stages");
    let stages = || fleet.call("ship", &["tool", "v1", &tree, "says", "--stages", "h1 / *"]);
    lacks(
        &stages(),
        "goes by `ship --direct`, once `sign` with the name tool has put it into the head again",
    );
    fleet.publish("sign", &["tool"]);
    assert_eq!(
        fleet.row_of("tool")["direct"]["active"]["manifest"],
        manifest
    );
    lacks(&stages(), "goes by `ship --direct`");
    fleet.sends("tool", &said(LATER, BOTH));
}

/// One channel of a `stop` over two does not answer, and the same call comes again. Rejects a release that waited for its `activate` until that first call and counts
/// as a trial from then on: the one that is active in the other channel then goes on behind each later call.
#[test]
fn a_stop_that_reached_the_waiting_release_alone_ends_the_active_one_the_next_time() {
    let (fleet, files) = both_channels_have_it();
    let key = fleet.host.path("key");
    let stop = ["stop", &files, &key, "tool", "2", "it loses rows"];
    let [first, away] = ["channel", "away"].map(|name| fleet.host.dir.join(name));
    fs::rename(&first, &away).unwrap();
    assert_eq!(fleet.author(&stop).status.code(), Some(1));
    fs::rename(&away, &first).unwrap();
    let again = fleet.author(&stop);
    assert!(again.status.success(), "{again:?}");
    let row = &body(&first.join("head.json"))["kits"]["tool"];
    assert_eq!(
        (&row["stands"]["generation"], &row["direct"]["active"]),
        (&1.into(), &Value::Null)
    );
}

/// A `stop` names the first channel alone. Rejects an `advance` that leaves the stopped tree to wait for its `activate` in the second one, and names the sound
/// release that stands there as the one to stop.
#[test]
fn advance_ends_a_stopped_tree_that_waits_in_the_second_channel() {
    let (fleet, files) = both_channels_have_it();
    let [file, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    let stopped = fleet.author(&["stop", &file, &key, "tool", "2", "it loses rows"]);
    assert!(stopped.status.success(), "{stopped:?}");
    let said = fleet.author(&["advance", &files, &key]);
    let said = text(&said.stdout);
    assert!(said.contains("It ended first in "), "{said}");
    assert!(!said.contains("release 1 stands here"), "{said}");
    let row = body(&fleet.host.dir.join("other/head.json"))["kits"]["tool"].take();
    assert_eq!(row["direct"], Value::Null, "{row}");
}

/// Release 2 is active in the first of two channels and waits for its `activate` in the second one. The second value names both files.
pub fn both_channels_have_it() -> (Fleet, String) {
    let (fleet, files) = gate::two_channels_with("echo release 1 \"$@\"");
    (1..=2).for_each(|n| drop(fleet.pass(n)));
    let mut tree = String::new();
    for (channel, hosts) in [
        ("channel", json!({"h1": ["c1"]})),
        ("other", json!({"h2": ["c2"]})),
    ] {
        let mut own = said(BOTH, FIRST);
        own["targets"]["hosts"] = hosts;
        let made = fleet.component("tool", "2", &own);
        let mut words = made.words();
        let file = fleet.host.path(&format!("{channel}.json"));
        words[1] = &file;
        if tree.is_empty() {
            tree = words[5].to_owned();
        }
        words[5] = &tree;
        fleet.checked(channel, &words);
        (1..=2).for_each(|n| drop(fleet.pass(n)));
    }
    let mut all = fleet.activation("tool", "2");
    all[1].clone_from(&files);
    fleet.checked("channel", &words(&all));
    (fleet, files)
}
