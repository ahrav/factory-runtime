//! `activate` lets an installed direct release stand at every host, and `stop` leads back from it.

use super::looked::{lacks, passes};
use super::*;

/// The reason of each call here.
const WHY: &str = "the guard needs it";

impl Fleet {
    /// The words that activate release N of KIT.
    pub fn activation(&self, kit: &str, n: &str) -> Vec<String> {
        let [channel, key] = ["channel.json", "key"].map(|name| self.host.path(name));
        ["activate", &channel, &key, kit, n, WHY]
            .map(str::to_owned)
            .to_vec()
    }

    /// Release N of tool becomes active behind both roles, and what the call says.
    #[track_caller]
    pub fn activate(&self, n: &str) -> String {
        let words = self.activation("tool", n);
        self.checked("channel", &refs(&words))
    }

    /// The same, which leaves each of BEHIND behind.
    #[track_caller]
    pub fn activate_without(&self, n: &str, behind: &[&str]) -> String {
        let mut words = self.activation("tool", n);
        words.extend(
            behind
                .iter()
                .flat_map(|own| ["--behind", own])
                .map(str::to_owned),
        );
        self.checked("channel", &refs(&words))
    }

    /// Ships release N of the component, which both roles passed, and each host installs it.
    pub fn installs_all(&self, n: u64) {
        let made = self.component("tool", &n.to_string(), &direct::said(n));
        self.checked("channel", &made.words());
        self.round();
    }

    /// Lets the release that waits have been shipped MINUTES ago.
    pub fn shipped(&self, minutes: i64) {
        self.head_with("tool", |row| {
            row["direct"]["until"] = ago(minutes - 24 * 60).into()
        });
    }

    /// Takes the publisher's copies of the manifests away, as at a machine that has another key or shipped none of them.
    pub fn no_copies(&self) {
        for file in fs::read_dir(&self.host.dir).unwrap().flatten() {
            let name = file.file_name();
            if name.to_string_lossy().starts_with("key.manifests.") {
                fs::remove_dir_all(file.path()).unwrap();
            }
        }
    }

    /// Gives each campaign the kit desk, whose release 1 stands.
    pub fn desks(&self) {
        for n in 1..=5 {
            let own = format!("work-{n}/desk");
            script(&self.host.dir.join(&own), "echo own desk");
            let join = json!({"campaign": format!("c{n}"), "kit": "desk", "contract": "v1", "checks": {"says": "says"},
                "programs": {self.host.path(&own): "bin/tool"}});
            let file = self.host.dir.join(format!("desk-{n}.json"));
            fs::write(&file, join.to_string()).unwrap();
            self.on(n, &["join", file.to_str().unwrap()]);
        }
        self.desk_stands();
        self.round();
    }

    /// The campaign on host N holds each lay. The answer is that file.
    pub fn held(&self, n: u32) -> PathBuf {
        let said = self.host.dir.join("said");
        let words = said.join(format!("c{n}"));
        directory(&words).unwrap();
        let file = words.join("KIT-STORE-HOLD");
        fs::write(&file, "a long run\n").unwrap();
        open_all(&said);
        std::os::unix::fs::symlink(&said, self.host.dir.join(format!("store-{n}/words"))).unwrap();
        file
    }
}

fn refs(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

/// Rejects an activation that begins a trial, that waits for a count of uses, that needs the channel at each host, or that a `stop` cannot take
/// back at each of them.
#[test]
fn an_activation_lets_a_release_stand_at_every_host_and_a_stop_leads_back() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    let words = fleet.activation("tool", "2");
    let act = fleet.asks("channel", &refs(&words));
    for line in [
        "activate tool release 2: each host that has installed it lets it stand",
        "it speaks version 2, hears 1 to 2, and writes the state in form 2",
        "the way back is release 1, which speaks version 1, hears 1 to 2 and reads the state in form 1 to 2",
        "for: the guard needs it",
    ] {
        assert!(act.contains(line), "{line}: {act}");
    }
    assert_eq!(fleet.runs(), [1; 5]);
    let passed = fleet.pass_of(&act);
    let out = fleet.again(&refs(&words), &passed);
    passes(&out);
    let said = text(&out.stdout);
    assert!(
        said.contains("tool release 2 is active. Each host takes it at its next pass")
            && said.contains("Its author reads these lines for the first 24 hours, or the keeper of the channel does"),
        "{said}"
    );
    assert!(
        said.contains("nothing holds a lay at h1/c1, h2/c2, h3/c3, h4/c4, h5/c5"),
        "{said}"
    );
    let row = fleet.row_of("tool");
    assert_eq!(
        (
            &row["stands"]["generation"],
            &row["direct"]["active"]["release"]["generation"]
        ),
        (&json!(2), &json!(2))
    );
    assert!(
        row["direct"]["installs"].is_null() && row["staged"].is_null(),
        "{row}"
    );
    assert_eq!(fleet.latest(), 2);
    // Each host has the tree, so the channel can lose the archive now.
    let archives = fleet.host.dir.join("channel/tool/archives");
    let release = body(&fleet.host.dir.join("channel/tool/releases/2.json"));
    fs::remove_file(archives.join(format!("{}.tar.zst", release["archive"].as_str().unwrap())))
        .unwrap();
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    for n in 1..=5 {
        let report = json_at(&fleet.host.dir.join(format!("channel/hosts/h{n}.json")));
        assert_eq!(
            (&report["trials"], &report["installed"]),
            (&json!([]), &json!([])),
            "h{n}"
        );
    }
    let said = fleet.says();
    assert!(said.contains("The next start gets it at h1, h2, h3, h4, h5. A live process runs it at no host. Work has ended on it at no host"), "{said}");
    fleet.work(3, 1);
    // The report of a host is ten minutes old at most, and this one is due.
    change(&fleet.host.dir.join("store-3/state.json"), |state| {
        state["reported"] = Value::Null
    });
    fleet.pass(3);
    // No launcher leaves a word on how its program ended, so nobody calls that a work done.
    let said = fleet.says();
    assert!(
        said.contains("and a start has ended at h3, and nobody knows how")
            && said.contains("Work has ended on it at no host"),
        "{said}"
    );
    // The same call again changes nothing.
    let head = fs::read(fleet.host.dir.join("channel/head.json")).unwrap();
    passes(&fleet.author(&refs(&words)));
    assert_eq!(
        fs::read(fleet.host.dir.join("channel/head.json")).unwrap(),
        head
    );

    let said = fleet.publish("stop", &["tool", "2", "it loses rows"]);
    assert!(
        said.contains("Release 1, which stood ahead of it, is in force again"),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    let row = fleet.row_of("tool");
    assert!(
        row["direct"].is_object() && row["direct"]["active"].is_null(),
        "{row}"
    );
    // The old results do not bring it back, and it stays a component.
    lacks(
        &fleet.again(&refs(&words), &passed),
        "release 2 waits for no activation. Release 2 was stopped at ",
    );
    let tree = fleet.draft_of("7");
    let ship = [
        "ship", &words[1], &words[2], "tool", "v1", &tree, "says", "--urgent", "at once",
    ];
    lacks(&fleet.author(&ship), "goes by `ship --direct`");
}

/// The state is one line for each job, with the form of the release that wrote it. Rejects a way back ahead of the activation, right behind it or
/// behind the first new write that loses a line, or that leads to a release which cannot read one.
#[test]
fn the_way_back_reads_what_each_side_wrote_at_every_moment() {
    for moment in ["ahead", "behind", "written"] {
        let fleet = Fleet::new();
        let state = fleet.host.dir.join("state");
        let program = |form: u64| {
            // Release 1 reads the forms 1 and 2, as its manifest says.
            format!("#!/bin/sh\ngrep -qv '^form [12]$' '{0}' 2>/dev/null && exit 9\n[ \"$1\" != x ] || echo 'form {form}' >>'{0}'\necho release {form} \"$@\"\n", state.display())
        };
        let draft = fleet.draft_of("one");
        write_program(
            &Path::new(&draft).join("bin/tool"),
            ">",
            program(1).as_bytes(),
        );
        fleet.publish("ship", &["tool", "v1", &draft, "says", "--urgent", "made"]);
        fleet.settle();
        let mut own = direct::said(3);
        own["state"] = json!({"reads": [1, 2], "writes": 2});
        own["recovery"] =
            json!({"speaks": 1, "hears": [1, 3], "reads": [1, 2], "build": "build 1"});
        let made = fleet.component("tool", "3", &own);
        write_program(
            &Path::new(made.words()[5]).join("bin/tool"),
            ">",
            program(2).as_bytes(),
        );
        fleet.checked("channel", &made.words());
        fleet.round();
        fs::write(&state, "form 1\n").unwrap();
        let mut lines = vec!["form 1"];
        if moment != "ahead" {
            fleet.activate("3");
            fleet.round();
        }
        if moment == "written" {
            assert_eq!(fleet.work(4, 1), "release 2 x");
            lines.push("form 2");
        }
        fleet.publish("stop", &["tool", "3", "it loses rows"]);
        fleet.round();
        for n in 1..=5 {
            assert_eq!(fleet.work(n, 1), "release 1 x", "{moment}");
            lines.push("form 1");
        }
        let now = fs::read_to_string(&state).unwrap();
        assert_eq!(now.lines().collect::<Vec<_>>(), lines, "{moment}");
    }
}

/// Host 4 cannot install the release, and the report of host 5 has ended. Rejects an activation that leaves them out without a word, one that waits
/// for them for ever, and an `advance` that forgets them.
#[test]
fn a_host_that_has_not_installed_it_holds_an_activation_for_one_hour() {
    let fleet = Fleet::new();
    let policy = "store-4/store/c4.tool/subscriptions/c4/tool/policy.json";
    change(&fleet.host.dir.join(policy), |policy| {
        policy["contract"] = "v2".into()
    });
    let made = fleet.component("tool", "2", &direct::said(2));
    fleet.checked("channel", &made.words());
    let words = fleet.activation("tool", "2");
    let words = refs(&words);
    let none = "release 2 is not installed at 5 of 5 hosts. Once one host has it, an `activate` goes through";
    lacks(&fleet.author(&words), none);
    fleet.shipped(61);
    lacks(&fleet.author(&words), none);
    fleet.shipped(-1);
    (1..=4).for_each(|n| drop(fleet.pass(n)));
    let out = fleet.author(&words);
    lacks(&out, "release 2 is not installed at 2 of 5 hosts. From ");
    lacks(&out, "h4: c4: it is made for contract v1, and the campaign has v2; h5: no report since the `ship`");
    fleet.shipped(61);
    let report = fleet.host.dir.join("channel/hosts/h5.json");
    change(&report, |report| report["at"] = ago(62).into());
    lacks(&fleet.author(&words), "h5: no report since ");
    let words = [&words[..], &["--behind", "h5 it is away"]].concat();
    let out = fleet.author(&words);
    lacks(&out, "This call takes the check by two roles");
    lacks(
        &out,
        "tool release 2 goes on without h4: c4: it is made for contract v1",
    );
    let said = fleet.activate_without("2", &["h5 it is away"]);
    assert!(
        said.contains("goes on without h5: no report since the `ship`"),
        "{said}"
    );
    (1..=4).for_each(|n| drop(fleet.pass(n)));
    assert_eq!(fleet.runs(), [2, 2, 2, 1, 1]);
    let said = fleet.advance();
    assert!(
        said.contains("tool release 2 is active, and h4 has release 1 for c4: "),
        "{said}"
    );
    assert!(said.contains("h5: no report since "), "{said}");
    // Host 5 comes back behind the first day, and takes the release at once.
    fleet.pass(5);
    assert_eq!(fleet.runs(), [2, 2, 2, 1, 2]);
}

/// Rejects an activation that takes a campaign out of its hold, one that says nothing of the hold, and one that is forgotten once the hold ends.
#[test]
fn a_campaign_that_holds_keeps_what_it_runs_and_is_named_until_it_takes_the_release() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    let hold = fleet.held(3);
    // Its report names the hold.
    fleet.pass(3);
    let said = fleet.activate("2");
    assert!(
        said.contains("nothing holds a lay at h1/c1, h2/c2, h4/c4, h5/c5"),
        "{said}"
    );
    assert!(
        said.contains(
            "h3/c3 does not take release 2 now: the campaign's own word holds each lay: "
        ),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 1, 2, 2]);
    assert_eq!(fleet.work(3, 1), "release 1 x");
    let line = "tool release 2 is active, and h3 has release 1 for c3: ";
    let said = fleet.advance();
    assert!(
        said.contains(line) && said.contains("KIT-STORE-HOLD"),
        "{said}"
    );
    fs::remove_file(hold).unwrap();
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    assert!(!fleet.advance().contains(line));
}

/// Rejects an activation under a freeze, behind a stop, behind the time of the release, by results for another text, and by one session.
#[test]
fn an_activation_goes_by_what_both_roles_saw() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    let words = fleet.activation("tool", "2");
    let words = refs(&words);
    let passed = fleet.pass_of(&fleet.asks("channel", &words));
    fleet.publish("freeze", &["a bad week", "tool"]);
    lacks(
        &fleet.again(&words, &passed),
        "`lift` with the name tool first, and then activate this one",
    );
    fleet.publish("lift", &[]);
    let other = [&words[..5], &["another reason"]].concat();
    lacks(
        &fleet.again(&other, &passed),
        "the two results are on another act",
    );
    fleet.shipped(24 * 60 + 1);
    lacks(
        &fleet.again(&words, &passed),
        "the time of release 2 ended at ",
    );
    fleet.shipped(5);
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    lacks(
        &fleet.again(&words, &passed),
        "release 2 waits for no activation. Release 2 was stopped at ",
    );
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
}

/// The head cannot be written at the end of the call. Rejects a release that comes into force by a later call of another act, and a same call that
/// does not finish.
#[test]
fn an_activation_that_failed_comes_into_force_by_the_same_call_alone() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    let words = fleet.activation("tool", "2");
    let words = refs(&words);
    let passed = fleet.pass_of(&fleet.asks("channel", &words));
    let channel = fleet.host.dir.join("channel");
    directory(channel.join("checks")).unwrap();
    directory(channel.join("tool/stood")).unwrap();
    let mode = |mode| fs::set_permissions(&channel, Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let out = fleet.again(&words, &passed);
    mode(0o755);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    // Its word on what stood ahead is there, and says nothing by itself.
    assert!(channel.join("tool/stood/2.json").exists());
    fleet.publish("freeze", &["a bad week", "tool"]);
    fleet.publish("lift", &[]);
    fleet.advance();
    fleet.round();
    assert_eq!((fleet.runs(), fleet.latest()), ([1; 5], 1));
    assert_eq!(fleet.row_of("tool")["stands"]["generation"], 1);
    passes(&fleet.again(&words, &passed));
    fleet.round();
    assert_eq!((fleet.runs(), fleet.latest()), ([2; 5], 2));
}

/// Two components exchange messages. Rejects an activation that lets one of them speak what the other one, or its way back, does not hear, and one
/// where nothing says what the other one hears.
#[test]
fn an_activation_is_heard_by_each_component_that_it_meets_and_by_its_way_back() {
    let fleet = Fleet::new();
    fleet.desks();
    let mut own = direct::said(2);
    own["with"] = json!(["desk"]);
    let made = fleet.component("tool", "2", &own);
    fleet.checked("channel", &made.words());
    fleet.round();
    let words = fleet.activation("tool", "2");
    let words = refs(&words);
    lacks(&fleet.author(&words), "nothing says which messages desk reads, since no direct release of it is installed or active");
    // What stands of desk hears version 1 alone.
    let desk = |name: &str, hears: Value, way: Value| {
        let mut said = direct::said(1);
        said["build"] = name.into();
        said["hears"] = hears;
        said["recovery"]["hears"] = way;
        if name == "desk 3" {
            said["recovery"]["build"] = "desk 2".into();
        }
        fleet.component("desk", name, &said)
    };
    fleet.checked(
        "channel",
        &desk("desk 2", json!([1, 2]), json!([1, 1])).words(),
    );
    fleet.round();
    lacks(
        &fleet.author(&words),
        "desk release 1 hears 1 to 1, and tool release 2 speaks version 2",
    );
    let active = fleet.activation("desk", "2");
    fleet.checked("channel", &refs(&active));
    // Desk 2 hears it, and a `stop` of desk 2 would lead to one that does not.
    lacks(
        &fleet.author(&words),
        "desk release 1 hears 1 to 1, and tool release 2 speaks version 2",
    );
    fleet.checked(
        "channel",
        &desk("desk 3", json!([1, 2]), json!([1, 2])).words(),
    );
    fleet.round();
    let active = fleet.activation("desk", "3");
    fleet.checked("channel", &refs(&active));
    let act = fleet.asks("channel", &words);
    assert!(act.contains("it meets desk release 3, which speaks version 1 and hears 1 to 2, and desk release 2, which"), "{act}");
    fleet.activate("2");
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
}

/// Release 3 follows release 2 by the same road. Rejects an author who says of the active release what its manifest does not say, a `stop` of release
/// 3 that leaves release 2 without its manifest, and a second `stop` that goes past it, also behind a change of the key.
#[test]
fn each_release_of_a_component_is_the_way_back_of_the_next_one() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    fleet.activate("2");
    fleet.round();
    // By its manifest release 2 speaks version 2.
    let made = fleet.component("tool", "3", &direct::said(3));
    lacks(&fleet.author(&made.words()), "release 2 stands, and by its manifest it speaks version 2, hears 1 to 2, reads the state in form 1 to 2 and names the build build 2");
    let mut own = direct::said(2);
    own["build"] = "build 3".into();
    own["recovery"] = json!({"speaks": 2, "hears": [1, 2], "reads": [1, 2], "build": "build 2"});
    let mut blind = own.clone();
    blind["state"] = json!({"reads": [1, 1], "writes": 1});
    let made = fleet.component("tool", "3", &blind);
    lacks(
        &fleet.author(&made.words()),
        "release 2 is active and writes the state in form 2, and this one reads 1 to 1",
    );
    let made = fleet.component("tool", "3", &own);
    fleet.checked("channel", &made.words());
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    fleet.activate("3");
    fleet.round();
    assert_eq!(fleet.runs(), [3; 5]);
    fleet.rotate("key", "next", &[]);
    fs::rename(fleet.host.dir.join("next"), fleet.host.dir.join("key")).unwrap();
    fleet.no_copies();
    fleet.round();
    let made = fleet.component("tool", "4", &direct::said(3));
    lacks(
        &fleet.author(&made.words()),
        "release 3 stands, and by its manifest it speaks version 2",
    );
    fleet.publish("stop", &["tool", "3", "it loses rows"]);
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    let row = fleet.row_of("tool");
    assert_eq!(row["direct"]["active"]["release"]["generation"], 2, "{row}");
    // The next one reads the manifest of release 2 under the new key.
    let made = fleet.component("tool", "5", &direct::said(3));
    lacks(
        &fleet.author(&made.words()),
        "release 2 stands, and by its manifest it speaks version 2",
    );
    fleet.publish("stop", &["tool", "2", "this one too"]);
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    assert!(fleet.row_of("tool")["direct"]["active"].is_null());
}

/// Release 3 wrote its state in form 3 and is stopped. Release 2 reads that and has a way back that does not. Rejects a second `stop` that leads the
/// hosts to release 1, one that leaves the harm of release 2 to a new host, and an activation that says nothing of such a state.
#[test]
fn a_second_stop_leads_to_no_release_that_cannot_read_what_the_first_one_left() {
    let fleet = Fleet::new();
    let mut two = direct::said(2);
    two["state"] = json!({"reads": [1, 3], "writes": 2});
    fleet.checked("channel", &fleet.component("tool", "2", &two).words());
    fleet.round();
    fleet.activate("2");
    fleet.round();
    let mut three = direct::said(2);
    three["build"] = "build 3".into();
    three["state"] = json!({"reads": [1, 3], "writes": 3});
    three["recovery"] = json!({"speaks": 2, "hears": [1, 2], "reads": [1, 3], "build": "build 2"});
    fleet.checked("channel", &fleet.component("tool", "3", &three).words());
    fleet.round();
    fleet.activate("3");
    fleet.round();
    fleet.publish("stop", &["tool", "3", "it loses rows"]);
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    let out = fleet.author(&["stop", &channel, &key, "tool", "2", "this one too"]);
    lacks(
        &out,
        "A host can have state in form 3 of a release that was stopped, and release 1 reads 1 to 2",
    );
    lacks(&out, "no new host takes it, since the kit is frozen since ");
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    // The next one does not read that form, and both roles hear of it.
    fleet.publish("lift", &["tool"]);
    let mut next = direct::said(2);
    next["build"] = "build 4".into();
    next["recovery"] = json!({"speaks": 2, "hears": [1, 2], "reads": [1, 3], "build": "build 2"});
    let made = fleet.component("tool", "4", &next);
    fleet.checked("channel", &made.words());
    fleet.round();
    let n = fleet.row_of("tool")["direct"]["installs"]["release"]["generation"].to_string();
    let act = fleet.asks("channel", &refs(&fleet.activation("tool", &n)));
    assert!(act.contains("a host can have state in form 3 of a release that was stopped, and this one does not read it"), "{act}");
    let frozen = || body(&fleet.host.dir.join("channel/head.json"))["frozen"].take();
    assert_eq!(frozen()["kits"], json!(["tool 2"]));
    fleet.activate(&n);
    assert_eq!(frozen(), Value::Null);
    assert!(fleet.row_of("tool")["direct"]["left"]
        .get("wrote")
        .is_none_or(|all| all == &json!([])));
}

/// The component is in two channels, whose hosts send each other messages. Rejects an activation in the first one that a release in the second one
/// does not hear, and one that goes on where nothing says what that one hears.
#[test]
fn an_activation_is_compared_with_each_channel_that_has_the_component() {
    let (fleet, files) = gate::two_channels_with("echo release 1 \"$@\"");
    let tool = |channel: &str, tree: &str, said: &Value| {
        let mut said = said.clone();
        said["targets"]["hosts"] = match channel {
            "channel" => json!({"h1": ["c1"]}),
            _ => json!({"h2": ["c2"]}),
        };
        let made = fleet.component("tool", tree, &said);
        let mut words: Vec<_> = made.words().into_iter().map(str::to_owned).collect();
        words[1] = fleet.host.path(&format!("{channel}.json"));
        words
    };
    let both = || (1..=2).for_each(|n| drop(fleet.pass(n)));
    let install = |channel: &str, tree: &str, said: &Value| {
        fleet.checked(channel, &refs(&tool(channel, tree, said)));
        both();
    };
    both();
    install("channel", "2", &direct::said(2));
    let mut words = fleet.activation("tool", "2");
    words[1] = files.clone();
    let source = fleet.host.path("other");
    lacks(
        &fleet.author(&refs(&words)),
        &format!("{source}: nothing says which messages tool reads"),
    );
    let mut deaf = direct::said(1);
    deaf["build"] = "build 3".into();
    deaf["recovery"]["hears"] = json!([1, 1]);
    install("other", "3", &deaf);
    lacks(
        &fleet.author(&refs(&words)),
        &format!("{source}: tool release 1 hears 1 to 1, and tool release 2 speaks version 2"),
    );
    fleet.host.ok(&[
        "stop",
        &fleet.host.path("other.json"),
        &words[2],
        "tool",
        "2",
        "a wrong word",
    ]);
    // That one hears this release, and does not hear the one that a `stop` of this one leads to.
    let mut late = direct::said(2);
    late["build"] = "build 4".into();
    late["hears"] = json!([2, 2]);
    late["recovery"] = json!({"speaks": 2, "hears": [2, 2], "reads": [1, 2], "build": "build 1"});
    install("other", "4", &late);
    lacks(
        &fleet.author(&refs(&words)),
        &format!("{source}: tool release 1 hears 2 to 2, and tool release 1 speaks version 1"),
    );
    fleet.host.ok(&[
        "stop",
        &fleet.host.path("other.json"),
        &words[2],
        "tool",
        "4",
        "a wrong word",
    ]);
    install("other", "2", &direct::said(2));
    let act = fleet.asks("channel", &refs(&words));
    assert!(
        act.contains(&format!("it is compared with what stands in {source} too")),
        "{act}"
    );
    fleet.checked("channel", &refs(&words));
    both();
    assert_eq!(fleet.work(1, 1), "release 2 x");
    let other = body(&fleet.host.dir.join("other/head.json"));
    assert_eq!(other["kits"]["tool"]["stands"]["generation"], 1);
}

/// Another session writes a head while the call waits for the turn of the key. Rejects an activation by results that nobody compared since.
#[test]
fn an_activation_is_compared_again_under_the_turn_of_the_key() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    let words = fleet.activation("tool", "2");
    let passed = fleet.pass_of(&fleet.asks("channel", &refs(&words)));
    let turn = fs::File::open(fleet.host.dir.join("key")).unwrap();
    turn.lock().unwrap();
    let mut out = None;
    std::thread::scope(|scope| {
        let call = scope.spawn(|| fleet.again(&refs(&words), &passed));
        // A call that waits for a lock has a line of its own in this file.
        let waits = || {
            let locks = fs::read_to_string("/proc/locks").unwrap();
            let node = format!(
                ":{} ",
                std::os::unix::fs::MetadataExt::ino(&turn.metadata().unwrap())
            );
            locks
                .lines()
                .any(|line| line.contains("-> FLOCK") && line.contains(&node))
        };
        for _ in 0..2000 {
            if waits() || call.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(waits());
        fleet.head_with("tool", |row| {
            row["direct"]["fenced"] = json!({"h9": "it is gone"})
        });
        turn.unlock().unwrap();
        out = Some(call.join().unwrap());
    });
    lacks(&out.unwrap(), "the two results are on another act");
    assert_eq!(fleet.row_of("tool")["stands"]["generation"], 1);
}

/// Release 2 stood ahead of release 3, which waits, and is stopped meanwhile. Rejects an activation whose `stop` would lead back to release 2.
#[test]
fn an_activation_has_the_way_back_that_its_manifest_names() {
    let fleet = Fleet::new();
    fleet.publish(
        "ship",
        &[
            "tool",
            "v1",
            &fleet.draft_of("2"),
            "says",
            "--urgent",
            "made",
        ],
    );
    fleet.settle();
    fleet.installs_all(3);
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    let words = fleet.activation("tool", "3");
    lacks(
        &fleet.author(&refs(&words)),
        "release 2 stands no more, and it is the way back of release 3. Ship it again",
    );
}

/// Rejects a direct release, or its activation, from which a `stop` would lead past what stands: that tree lost rows on a later trial.
#[test]
fn a_direct_release_has_a_way_back_that_a_stop_takes() {
    let fleet = Fleet::new();
    let two = fleet.draft_of("2");
    fleet.publish("ship", &["tool", "v1", &two, "says", "--urgent", "made"]);
    fleet.settle();
    let revision = "0".repeat(64);
    fleet.publish(
        "ship",
        &[
            "tool", "v1", &two, "says", "", &revision, "--stages", "h1 / *",
        ],
    );
    fleet.publish("stop", &["tool", "3", "it loses rows"]);
    let made = fleet.component("tool", "4", &direct::said(4));
    lacks(&fleet.author(&made.words()), "a `stop` would lead past release 2, which stands, since release 3 has its tree. Release 3 was stopped at ");
}

/// The store of host 5 reads no manifest, and takes each release that stands. Rejects a fence that calls it a host without the release then, one that
/// ends while the launcher of that store still starts the campaign's own program, and one that is left over behind a `stop`.
#[test]
fn a_fence_ends_with_the_store_that_reads_no_manifest() {
    let fleet = Fleet::new();
    fleet.no_reader(&[3, 4, 5]);
    let made = fleet.component("tool", "2", &direct::said(2));
    let fences =
        ["h3", "h4", "h5"].map(|host| ["--fence".to_owned(), format!("{host} an earlier store")]);
    let made = made.with(
        &fences
            .as_flattened()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    fleet.checked("channel", &made.words());
    // The store of host 3 is renewed ahead of the activation, and its next report says so.
    change(&fleet.host.dir.join("store-3/state.json"), |state| {
        state["reported"] = Value::Null
    });
    (1..=3).for_each(|n| drop(fleet.pass(n)));
    let said = fleet.advance();
    assert!(
        said.contains("tool: h3 reads the manifest now, so its fence ends and it gets release 2 as each other host"),
        "{said}"
    );
    let fenced = || fleet.row_of("tool")["direct"]["fenced"].take();
    assert_eq!(
        fenced(),
        json!({"h4": "an earlier store", "h5": "an earlier store"})
    );
    // Such a store says nothing on the processes there, so no report proves that they hear.
    lacks(
        &fleet.author(&refs(&fleet.activation("tool", "2"))),
        "h5/c5: its report does not say which processes live there",
    );
    fleet.activate_without("2", &["h4 an earlier store", "h5 an earlier store"]);
    for n in [1, 2, 3, 5] {
        fleet.pass(n);
    }
    fleet.no_reader(&[5]);
    let said = fleet.advance();
    assert!(
        said.contains("tool: h5 has release 2 by a store that reads no manifest, whose launcher still starts the campaign's own program where the store starts none: an earlier store. Whoever keeps that host renews its store by ")
            && said.contains("tool goes without h4: "),
        "{said}"
    );
    assert!(
        said.contains("The next start gets it at h1, h2, h3, h5."),
        "{said}"
    );
    assert_eq!(
        fenced(),
        json!({"h4": "an earlier store", "h5": "an earlier store"})
    );
    fleet.head_with("tool", |row| row["direct"]["until"] = ago(1).into());
    let said = fleet.advance();
    let line = said
        .lines()
        .find(|line| line.contains("tool: h5 has release 2 by a store"));
    assert!(
        line.is_some_and(|line| line.contains("so the keeper of the channel acts by 20")),
        "{said}"
    );
    change(&fleet.host.dir.join("store-5/state.json"), |state| {
        state["reported"] = Value::Null
    });
    fleet.pass(5);
    let said = fleet.advance();
    assert!(
        said.contains("tool: h5 reads the manifest now, so its fence ends"),
        "{said}"
    );
    assert_eq!(fenced(), json!({"h4": "an earlier store"}));
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    assert_eq!(fenced(), Value::Null);
}

/// Rejects a fence that nobody hears of behind its time, and a release that waits for it.
#[test]
fn a_fence_has_a_time_and_then_another_role() {
    let fleet = Fleet::new();
    fs::remove_file(fleet.host.dir.join("channel/hosts/h5.json")).unwrap();
    let made = fleet.component("tool", "2", &direct::said(2));
    let made = made.with(&["--fence", "h5 it sends no report"]);
    let act = fleet.asks("channel", &made.words());
    assert!(
        act.contains("it goes without h5: it sends no report"),
        "{act}"
    );
    fleet.checked("channel", &made.words());
    (1..=4).for_each(|n| drop(fleet.pass(n)));
    let said = fleet.advance();
    assert!(
        said.contains(
            "tool goes without h5: it sends no report. Whoever keeps that host repairs it by "
        ),
        "{said}"
    );
    fleet.activate_without("2", &["h5 it sends no report"]);
    fleet.head_with("tool", |row| row["direct"]["until"] = ago(1).into());
    let said = fleet.advance();
    assert!(
        said.contains("tool goes without h5, whose time ended at ")
            && said.contains("Whoever keeps that host repairs it, and it gets the release by itself then. The time for that is over, so the keeper of the channel acts by 20")
            && said.contains(", or calls `forget` for a host that is gone"),
        "{said}"
    );
    (1..=4).for_each(|n| drop(fleet.pass(n)));
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 1]);
    fleet.pass(5);
    assert_eq!(fleet.runs(), [2; 5]);
    let said = fleet.advance();
    assert!(
        said.contains("tool: h5 reads the manifest now, so its fence ends"),
        "{said}"
    );
    assert_eq!(fleet.row_of("tool")["direct"]["fenced"], Value::Null);
}

/// Copies the made bucket and what the publisher keeps beside its key from FROM to TO.
pub fn keep(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap().flatten() {
        let name = entry.file_name().into_string().unwrap();
        if name != "s3" && !name.starts_with("key") {
            continue;
        }
        let target = to.join(&name);
        for words in [
            &["rm", "-rf"][..],
            &["cp", "-a", entry.path().to_str().unwrap()],
        ] {
            let done = Command::new(words[0])
                .args(&words[1..])
                .arg(&target)
                .status();
            assert!(done.unwrap().success());
        }
    }
}

/// Kills the publisher at each write to the bucket, ahead of it and behind it, in each act of the class. Rejects a head that names a release in
/// part, a release that comes into force by a later call of another act, and a same call with the same results that does not finish it. A `stop`
/// that was cut off can go on by any later call.
#[test]
fn a_publisher_that_is_killed_at_any_write_leaves_each_act_done_or_not_begun() {
    let (fleet, root) = limits::bucket(1000);
    let dir = fleet.host.dir.clone();
    // A kill at a read leaves what one behind the write ahead of it leaves.
    let killer = "case \"$*\" in *put-object*|*delete-object*) ;; *) exec \"${0%/*}/real\" \"$@\" ;; esac\n\
         n=$(($(cat \"$COUNT\" 2>/dev/null || echo 0) + 1)); [ -z \"$COUNT\" ] || echo $n > \"$COUNT\"\n\
         [ $n = \"$KILL\" ] && [ $SIDE = ahead ] && { kill -9 $PPID; exit 1; }\n\"${0%/*}/real\" \"$@\"; end=$?\n\
         [ $n = \"$KILL\" ] && [ $SIDE = behind ] && kill -9 $PPID\nexit $end";
    fs::rename(dir.join("bin/aws"), dir.join("bin/real")).unwrap();
    script(&dir.join("bin/aws"), killer);
    let ok = |words: &[&str]| {
        let out = fleet.author(words);
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    let own = dir.join("work-1/tool");
    script(&own, "echo own");
    let join = json!({"campaign": "c1", "kit": "tool", "contract": "v1", "checks": {"says": "says"}, "programs": {own.to_str().unwrap(): "bin/tool"}});
    fs::write(dir.join("c1.json"), join.to_string()).unwrap();
    let [channel, key, store, join] =
        ["channel.json", "key", "store-1", "c1.json"].map(|name| fleet.host.path(name));
    let on =
        |words: &[&str]| ok(&[&["--no-units", "--top", &store, "--host", "h1"], words].concat());
    ok(&[
        "ship",
        &channel,
        &key,
        "tool",
        "v1",
        &fleet.draft_of("1"),
        "says",
    ]);
    ok(&["sign", &channel, &key, "tool"]);
    on(&["setup", &channel, &join]);
    let mut said = direct::said(2);
    said["targets"]["hosts"] = json!({"h1": ["c1"]});
    let ship = fleet.component("tool", "2", &said);
    let activate = fleet.activation("tool", "2");
    let stop = ["stop", &channel, &key, "tool", "2", "it loses rows"];
    let now = || {
        let mut row = body(&root.join("made/channel/head.json"))["kits"]["tool"].take();
        let n = |release: &Value| release["generation"].as_u64();
        assert!(row["staged"].is_null(), "{row}");
        let direct = row["direct"].take();
        [
            n(&row["stands"]),
            n(&direct["installs"]["release"]),
            n(&direct["active"]["release"]),
        ]
    };
    let (start, waits, active) = (
        [Some(1), None, None],
        [Some(1), Some(2), None],
        [Some(2), None, Some(2)],
    );
    let kept = dir.join("kept");
    directory(&kept).unwrap();
    let mut kills = Vec::new();
    for (words, before, behind) in [
        (ship.words(), start, waits),
        (refs(&activate), waits, active),
        (stop.to_vec(), active, start),
    ] {
        assert_eq!(now(), before);
        let passed = match words[0] {
            "stop" => Vec::new(),
            _ => {
                let out = fleet.author(&words);
                lacks(&out, "This call takes the check by two roles");
                fleet.pass_of(&text(&out.stdout)).to_vec()
            }
        };
        keep(&dir, &kept);
        let mut own = 0;
        'calls: for n in 1.. {
            for side in ["ahead", "behind"] {
                let what = format!("{} {side} of write {n}", words[0]);
                keep(&kept, &dir);
                let _ = fs::remove_file(dir.join("count"));
                let all = [
                    &words[..],
                    &passed.iter().map(String::as_str).collect::<Vec<_>>(),
                ]
                .concat();
                let mut call = fleet.as_session("the author", &all);
                let out = call
                    .env("COUNT", dir.join("count"))
                    .env("KILL", n.to_string())
                    .env("SIDE", side)
                    .output()
                    .unwrap();
                if out.status.success() {
                    break 'calls;
                }
                assert_eq!(
                    std::os::unix::process::ExitStatusExt::signal(&out.status),
                    Some(9),
                    "{what}: {out:?}"
                );
                own += 1;
                let left = now();
                assert!([before, behind].contains(&left), "{what}: {left:?}");
                ok(&["freeze", &channel, &key, "a bad week", "tool"]);
                ok(&["lift", &channel, &key]);
                ok(&["advance", &channel, &key]);
                assert!(
                    now() == left || words[0] == "stop" && now() == behind,
                    "{what}: another act went on with it"
                );
                let out = fleet.again(&words, &passed);
                assert_eq!(now(), behind, "{what}: {out:?}");
            }
        }
        assert_eq!(now(), behind);
        kills.push(own);
        on(&["pass"]);
        // The report of a host is ten minutes old at most, and the next act asks for it.
        change(&dir.join("store-1/state.json"), |state| {
            state["reported"] = Value::Null
        });
        on(&["pass"]);
    }
    assert!(kills.iter().all(|own| *own >= 6), "{kills:?}");
}

/// A campaign that begins behind the activation, and one behind the `stop` of it. Rejects a first pass that brings the release ahead of the active
/// one, a host that does not know the build of what it runs, and one that gets a stopped release.
#[test]
fn a_host_that_joins_later_gets_the_release_that_is_active_then() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    fleet.activate("2");
    let joins = |n: u32, release: u64| {
        fleet.add(n, "channel.json");
        fleet.pass(n);
        assert_eq!(fleet.work(n, 1), format!("release {release} x"));
        let out = fleet.on(n, &["effective", &format!("c{n}"), "tool", "--json"]);
        let said: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.code(), Some(0), "{said}");
        said["published"]["active"].clone()
    };
    let active = joins(6, 2);
    assert_eq!(
        (&active["build"], &active["speaks"]),
        (&json!("build 2"), &json!(2))
    );
    fleet.round();
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    let active = joins(7, 1);
    assert_ne!(active["release"], 2);
}

/// The direct release is the cure of a harm, from which nothing led back. Rejects an `activate` that does not tell both roles that no `stop` leads
/// back to the harm, and a `stop` that leads there.
#[test]
fn a_stop_of_an_active_cure_leads_to_no_harm() {
    let fleet = Fleet::new();
    let out = fleet.call("stop", &["tool", "1", "it loses rows"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    fleet.publish("lift", &["tool"]);
    fleet.installs_all(2);
    let out = fleet.author(&refs(&fleet.activation("tool", "2")));
    let harm = "release 1 does harm, so no `stop` of this one leads there for all that: it freezes the kit until a further cure";
    assert!(text(&out.stdout).contains(harm), "{out:?}");
    fleet.activate("2");
    fleet.round();
    let out = fleet.call("stop", &["tool", "2", "it prints a line twice"]);
    lacks(&out, "Release 1 is passed over. Release 1 was stopped at ");
    let kits = body(&fleet.host.dir.join("channel/head.json"))["frozen"]["kits"].take();
    assert_eq!(kits, json!(["tool", "tool 2"]));
    fleet.round();
    (1..=5).for_each(|n| assert_eq!(fleet.work(n, 1), "release 2 x"));
}
