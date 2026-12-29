//! The final release of one communication component: `ship --direct`, and what ends it. No trial, no first host and no count of uses comes
//! ahead of it.

use super::looked::{lacks, passes};
use super::*;

fn sum(text: &[u8]) -> String {
    use aws_lc_rs::digest::{digest, SHA256};
    let sum = digest(&SHA256, text);
    sum.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// What the author of a component says. Release N speaks version N, and it and the one ahead of it understand each other.
pub fn said(n: u64) -> Value {
    let hosts = (1..=5).map(|n| (format!("h{n}"), json!([format!("c{n}")])));
    let hosts: serde_json::Map<_, _> = hosts.collect();
    json!({"speaks": n, "hears": [1, n], "state": {"reads": [1, n], "writes": n},
        "recovery": {"speaks": 1, "hears": [1, n], "reads": [1, n]},
        "targets": {"inventory": sum(b"the made hosts"), "hosts": hosts},
        "build": format!("build {n}"), "author": "order G"})
}

/// A call of `ship --direct`.
pub struct Made(Vec<String>);

impl Made {
    pub fn words(&self) -> Vec<&str> {
        self.0.iter().map(String::as_str).collect()
    }

    pub fn with(&self, more: &[&str]) -> Made {
        let more = more.iter().map(|word| (*word).to_owned());
        Made(self.0.iter().cloned().chain(more).collect())
    }
}

impl Fleet {
    /// The call for the tree NAME of KIT with what its author SAID.
    pub fn component(&self, kit: &str, name: &str, said: &Value) -> Made {
        let at = NEXT.fetch_add(1, Ordering::Relaxed);
        let tree = self.host.dir.join(format!("direct-{at}"));
        script(
            &tree.join("bin/tool"),
            &format!("echo release {name} \"$@\""),
        );
        self.host.mark(&tree);
        open_all(&tree);
        let draft = self.host.path(&format!("said-{at}"));
        fs::write(&draft, said.to_string()).unwrap();
        let [channel, key] = ["channel.json", "key"].map(|name| self.host.path(name));
        let tree = tree.to_str().unwrap();
        let words = [
            "ship", &channel, &key, kit, "v1", tree, "says", "a cure", "--direct", &draft,
        ];
        Made(words.map(str::to_owned).to_vec())
    }

    pub fn row_of(&self, kit: &str) -> Value {
        body(&self.host.dir.join("channel/head.json"))["kits"][kit].take()
    }

    /// Takes the word of a build that reads a manifest out of the reports of HOSTS.
    pub fn no_reader(&self, hosts: &[u32]) {
        for n in hosts {
            let report = self.host.dir.join(format!("channel/hosts/h{n}.json"));
            change(&report, |report| {
                report.as_object_mut().unwrap().remove("communication");
            });
        }
    }

    /// What host N says of the direct release of its campaign.
    fn installed(&self, n: u32) -> Value {
        let report = json_at(&self.host.dir.join(format!("channel/hosts/h{n}.json")));
        assert_eq!(report["communication"], 1);
        report["installed"][0].clone()
    }

    fn installs(&self) -> Value {
        self.row_of("tool")["direct"]["installs"]["release"]["generation"].take()
    }

    /// Release 2 of the component, which both roles passed.
    fn direct(&self) -> Made {
        let made = self.component("tool", "2", &said(2));
        self.checked("channel", &made.words());
        made
    }

    /// Signs the head with the change CHANGE of the row of KIT.
    pub fn head_with(&self, kit: &str, change: impl Fn(&mut Value)) {
        let mut head = body(&self.host.dir.join("channel/head.json"));
        change(&mut head["kits"][kit]);
        head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
        sign_head(&self.host, &head);
    }
}

/// Lets the release that is on trial by ROW stand.
fn stands(row: &mut Value) {
    row["stands"] = row["staged"]["release"].take();
    row.as_object_mut().unwrap().remove("staged");
}

/// The control of this class. The head names release 2 as the one that stands, as the publisher signs it only behind a last stage today. A
/// host takes it as final, so the trial is the work of `ship` alone.
#[test]
fn a_host_enters_no_trial_where_the_head_says_that_a_release_stands() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.head_with("tool", stands);
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    for n in 1..=5 {
        let report = json_at(&fleet.host.dir.join(format!("channel/hosts/h{n}.json")));
        assert_eq!(report["trials"], json!([]), "h{n}");
    }
}

/// Rejects a publisher that puts a direct release where an earlier build finds one to take, and one that ships it past a host whose store does
/// not read it and names nobody.
#[test]
fn a_direct_release_is_final_beside_what_stands_and_names_each_host_that_goes_without() {
    let fleet = Fleet::new();
    fleet.no_reader(&[1, 2, 3, 4, 5]);
    let made = fleet.component("tool", "2", &said(2));
    // A store up to release 18 refuses the whole head for one field that it does not know, so no fence is enough there.
    let report = fleet.host.dir.join("channel/hosts/h4.json");
    let form = json_at(&report)["form"].take();
    change(&report, |report| {
        drop(report.as_object_mut().unwrap().remove("form"))
    });
    lacks(
        &fleet.author(&made.with(&["--fence", "h4 it is old"]).words()),
        "the store of h4 would refuse the whole head",
    );
    change(&report, |report| report["form"] = form.clone());
    let out = fleet.author(&made.with(&["--fence", "h1 it has no reader yet"]).words());
    lacks(&out, "h2: its store is the build");
    assert!(!text(&out.stderr).contains("h1:"), "{out:?}");
    lacks(
        &fleet.author(&made.with(&["--fence", "h9 gone"]).words()),
        "--fence h9",
    );
    let fences = [1, 2, 3, 4, 5].map(|n| format!("h{n} it has no reader yet"));
    let fences: Vec<_> = fences.iter().flat_map(|why| ["--fence", why]).collect();
    let made = made.with(&fences);
    let act = fleet.asks("channel", &made.words());
    assert!(
        act.contains("ship --direct tool release 2: ")
            && act.contains("it goes without h3: it has no reader yet"),
        "{act}"
    );
    fleet.checked("channel", &made.words());
    let row = fleet.row_of("tool");
    assert_eq!(row["stands"]["generation"], 1);
    assert!(row["staged"].is_null(), "{row}");
    assert_eq!(row["direct"]["installs"]["release"]["generation"], 2);
    assert_eq!(row["direct"]["fenced"]["h3"], "it has no reader yet");
    assert_eq!(fleet.latest(), 1);
    let signed = json_at(&fleet.host.dir.join("channel/communication/tool/2.json"));
    let manifest = signed["body"].as_str().unwrap();
    assert_eq!(
        row["direct"]["installs"]["manifest"],
        sum(manifest.as_bytes())
    );
    let manifest: Value = serde_json::from_str(manifest).unwrap();
    assert_eq!(manifest["files"], json!(["bin/tool", "mark"]));
    assert_eq!(manifest["recovery"]["release"], 1);
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    // The report of h3 shows a reader, and the fence of h3 ends with that.
    fleet.no_reader(&[1, 2, 4, 5]);
    fleet.advance();
    let fenced = fleet.row_of("tool")["direct"]["fenced"].take();
    assert_eq!(
        fenced.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["h1", "h2", "h4", "h5"]
    );
}

/// Rejects a direct release on one session's word, on results for another tree, and an old call that brings a stopped tree back.
#[test]
fn a_direct_release_takes_the_check_by_two_roles_on_what_it_ships() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(2));
    let words = made.words();
    let passed = fleet.pass_of(&fleet.asks("channel", &words));
    let tool = Path::new(words[5]).join("bin/tool");
    let was = fs::read(&tool).unwrap();
    script(&tool, "echo release 9");
    lacks(
        &fleet.again(&words, &passed),
        "the two results are on another act",
    );
    write_program(&tool, ">", &was);
    passes(&fleet.again(&words, &passed));
    assert_eq!(fleet.installs(), 2);
    // The same call again finds its work done.
    let serial = || body(&fleet.host.dir.join("channel/head.json"))["serial"].clone();
    let was = serial();
    passes(&fleet.again(&words, &passed));
    assert_eq!(serial(), was);
    let said = fleet.publish("stop", &["tool", "2", "it loses rows"]);
    assert!(
        said.contains("tool release 2 is stopped ahead of its `activate`"),
        "{said}"
    );
    assert!(fleet.installs().is_null());
    lacks(
        &fleet.again(&words, &passed),
        "the two results are on another act",
    );
    let act = fleet.asks("channel", &words);
    assert!(
        act.contains("release 1 stands, no release is on trial, release 2 is stopped"),
        "{act}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
}

/// Hosts take a release at different moments, and a `stop` brings the earlier one back. Rejects a release that does not understand the one
/// ahead of it, one that the earlier one does not understand, and one without a way back.
#[test]
fn a_direct_release_and_the_one_ahead_of_it_understand_each_other() {
    let fleet = Fleet::new();
    let drafted = |kit: &str, change: &dyn Fn(&mut Value), why: &str| {
        let mut said = said(2);
        change(&mut said);
        let made = fleet.component(kit, "2", &said);
        lacks(&fleet.author(&made.words()), why);
    };
    drafted(
        "tool",
        &|said| said["hears"] = json!([2, 2]),
        "it hears 2 to 2, and release 1, which stands, speaks version 1",
    );
    drafted(
        "tool",
        &|said| said["recovery"]["hears"] = json!([1, 1]),
        "it speaks version 2, and its way back, release 1, hears 1 to 1",
    );
    drafted(
        "tool",
        &|said| said["recovery"]["reads"] = json!([1, 1]),
        "writes the state in form 2, and its way back, release 1, reads 1 to 1",
    );
    drafted(
        "tool",
        &|said| said["state"]["reads"] = json!([1, 1]),
        "writes the state in form 2 and does not read that",
    );
    drafted(
        "tool",
        &|said| said["recovery"]["release"] = 7.into(),
        "its recovery is release 7, and release 1 stands",
    );
    drafted(
        "tool",
        &|said| said["with"] = json!(["another"]),
        "names another in `with`",
    );
    drafted("tool", &|said| said["later"] = 1.into(), "later");
    drafted("other", &|_| {}, "no release of it stands");
    drafted("kit-store", &|_| {}, "goes through its stages");
    fleet.ship(2, "h1 / *");
    drafted("tool", &|_| {}, "release 2 is on trial");
}

/// Rejects a second component with a file of the first one, and a road past the freeze.
#[test]
fn a_file_has_one_component_and_a_freeze_holds_a_direct_release() {
    let fleet = Fleet::new();
    let tree = fleet.draft_of("other");
    fleet.host.ok(&[
        "ship",
        &fleet.host.path("channel.json"),
        &fleet.host.path("key"),
        "other",
        "v1",
        &tree,
        "says",
    ]);
    fleet.head_with("other", stands);
    let mut own = said(2);
    (own["place"], own["launchers"]) = ("client".into(), json!(["bin/start"]));
    let made = fleet.component("tool", "2", &own);
    fleet.publish("freeze", &["a bad week", "tool"]);
    lacks(&fleet.author(&made.words()), "frozen since");
    fleet.publish("lift", &[]);
    fleet.checked("channel", &made.words());
    for (place, launchers, why) in [
        (
            "client/",
            json!([]),
            "client/bin/tool belongs to release 2 of tool",
        ),
        (
            "elsewhere",
            json!(["bin/start"]),
            "bin/start belongs to release 2 of tool",
        ),
    ] {
        (own["place"], own["launchers"]) = (place.into(), launchers);
        let other = fleet.component("other", "2", &own);
        lacks(&fleet.author(&other.words()), why);
    }
}

/// Rejects a second road to a component, by which one host would take a release ahead of the others.
#[test]
fn a_component_takes_no_release_by_stages_by_the_urgent_road_or_by_the_gate() {
    let fleet = Fleet::new();
    let made = fleet.direct();
    let words = made.words();
    for way in [["--stages", "h1 / *"], ["--urgent", "a made reason"]] {
        lacks(
            &fleet.author(&[&words[..7], &way].concat()),
            "goes by `ship --direct`",
        );
    }
    let inbox = fleet.host.path("inbox");
    let hand_in = [
        "hand-in", &inbox, "tool", "v1", words[5], "says", "--stages", "h1 / *",
    ];
    fleet.host.ok(&hand_in);
    let gate = fleet.author(&["gate", &inbox, words[1], words[2]]);
    let said = text(&[gate.stdout, gate.stderr].concat());
    assert!(said.contains("goes by `ship --direct`"), "{said}");
    let withdraw = ["withdraw", words[1], words[2], "tool", "2", "a secret"];
    lacks(&fleet.author(&withdraw), "`stop` it first");
    assert!(fleet.row_of("tool")["staged"].is_null());
}

/// Rejects a call that ends ahead of the head and leaves its number, its archive or its manifest in the way of the next one, and one that failed
/// and comes into force by a later call of another act.
#[test]
fn a_call_that_failed_brings_nothing_later_and_goes_through_by_the_same_words() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(2));
    let passed = fleet.pass_of(&fleet.asks("channel", &made.words()));
    let channel = fleet.host.dir.join("channel");
    directory(channel.join("communication/tool")).unwrap();
    directory(channel.join("checks")).unwrap();
    let mode = |mode| fs::set_permissions(&channel, Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let out = fleet.again(&made.words(), &passed);
    mode(0o755);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(channel.join("tool/releases/2.json").exists());
    fleet.publish("freeze", &["a bad week", "tool"]);
    fleet.advance();
    assert!(fleet.row_of("tool")["direct"].is_null());
    fleet.publish("lift", &[]);
    passes(&fleet.again(&made.words(), &passed));
    assert_eq!(fleet.installs(), 2);
}

/// Rejects a direct release that waits for its author for ever, and one that is taken for a stopped one behind its end.
#[test]
fn a_direct_release_that_nobody_activates_ends_by_itself() {
    let fleet = Fleet::new();
    let made = fleet.direct();
    let until = fleet.row_of("tool")["direct"]["until"].take();
    let until = until.as_str().unwrap();
    assert!(
        *ago(-23 * 60) < *until && *until < *ago(-25 * 60),
        "{until}"
    );
    let said = fleet.advance();
    assert!(
        said.contains(
            "tool release 2 is installed at no host yet and not active. Its author calls `activate` or `stop`"
        ) && said.contains("tool release 2: no report since its `ship` from h1, h2, h3, h4, h5"),
        "{said}"
    );
    fleet.round();
    assert!(fleet
        .says()
        .contains("tool release 2 is installed at h1, h2, h3, h4, h5 and not active"));
    // The kit is frozen meanwhile, and that holds up no end.
    fleet.publish("freeze", &["a bad week", "tool"]);
    fleet.head_with("tool", |row| row["direct"]["until"] = ago(1).into());
    let said = fleet.advance();
    assert!(
        said.contains("tool release 2 has ended, since nobody activated it by"),
        "{said}"
    );
    let row = fleet.row_of("tool");
    assert_eq!(
        (&row["direct"], &row["stands"]["generation"]),
        (&json!({}), &json!(1))
    );
    fleet.publish("lift", &[]);
    fleet.checked("channel", &made.words());
    assert_eq!(fleet.installs(), 2);
}

/// Rejects a change of the key that leaves the manifest under the old one, which no host would read.
#[test]
fn a_change_of_the_key_signs_the_manifest_again_with_the_same_text() {
    let fleet = Fleet::new();
    fleet.direct();
    let at = fleet.host.dir.join("channel/communication/tool/2.json");
    let was = json_at(&at);
    fleet.round();
    let public = fleet.rotate("key", "key-2", &[]);
    let now = json_at(&at);
    assert_eq!((&now["body"], &now["key"]), (&was["body"], &json!(public)));
    assert_ne!(now["signature"], was["signature"]);
}

/// Rejects a host that runs a release ahead of its activation, one that says nothing of it, and one that needs the channel again for a tree
/// that it has.
#[test]
fn each_host_installs_a_direct_release_and_goes_on_with_what_it_runs() {
    let fleet = Fleet::new();
    fleet.direct();
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    let row = fleet.row_of("tool");
    let sealed = &row["direct"]["installs"];
    let digest = sealed["release"]["digest"].as_str().unwrap();
    for n in 1..=5 {
        let own = fleet.installed(n);
        assert_eq!(own["campaign"], format!("c{n}"));
        assert_eq!(
            (&own["release"], &own["ready"]),
            (&json!(2), &json!(true)),
            "{own}"
        );
        assert_eq!(
            (&own["digest"], &own["manifest"]),
            (&json!(digest), &sealed["manifest"])
        );
        assert_eq!(own["why"], Value::Null);
        assert_eq!(fleet.work(n, 1), "release 1 x");
        let report = json_at(&fleet.host.dir.join(format!("channel/hosts/h{n}.json")));
        assert_eq!(
            (&report["trials"], &report["faults"]),
            (&json!([]), &json!({}))
        );
        assert_eq!(report["campaigns"][0]["release"], 1);
    }
    let said = text(&fleet.on(1, &["status"]).stdout);
    assert!(
        said.contains("c1 tool: release 2 is installed and not active"),
        "{said}"
    );
    let said = fleet.says();
    assert!(
        said.contains("tool release 2 is installed at h1, h2, h3, h4, h5 and not active"),
        "{said}"
    );
    // It stands now, as an activation will say it, and the channel has lost the archive.
    fs::remove_dir_all(fleet.host.dir.join("channel/tool/archives")).unwrap();
    fleet.head_with("tool", |row| {
        row["stands"] = row["direct"]["installs"]["release"].take();
        row["direct"] = json!({});
    });
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    for n in 1..=5 {
        let report = json_at(&fleet.host.dir.join(format!("channel/hosts/h{n}.json")));
        assert_eq!(
            (&report["trials"], &report["installed"]),
            (&json!([]), &json!([])),
            "h{n}"
        );
        assert_eq!(report["faults"], json!({}), "h{n}");
    }
}

/// Rejects a host that calls a release ready which its own checks or its contract refuse, one that says no reason, and one that runs a failing
/// check at each pass.
#[test]
fn a_host_that_cannot_use_a_direct_release_says_why_and_keeps_what_it_has() {
    let fleet = Fleet::new();
    fleet.direct();
    let ran = fleet.host.dir.join("tries");
    let own = fleet.host.dir.join("store-3/checks/c3/tool/own/says");
    let was = fs::read(&own).unwrap();
    script(
        &own,
        &format!(
            "echo again >>{}; echo 'no such table' >&2; exit 3",
            ran.display()
        ),
    );
    let policy = "store-4/store/c4.tool/subscriptions/c4/tool/policy.json";
    let policy = fleet.host.dir.join(policy);
    change(&policy, |policy| policy["contract"] = "v2".into());
    fleet.round();
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    let three = fleet.installed(3);
    let why = three["why"].as_str().unwrap();
    assert!(
        three["ready"] == false && why.contains("no such table"),
        "{three}"
    );
    assert_eq!(fs::read_to_string(&ran).unwrap(), "again\n");
    let four = fleet.installed(4);
    let why = four["why"].as_str().unwrap();
    assert!(
        four["ready"] == false
            && why.contains("it is made for contract v1, and the campaign has v2"),
        "{four}"
    );
    let said = fleet.says();
    assert!(
        said.contains("tool release 2 is installed at h1, h2, h5 and not active")
            && said.contains("tool release 2 is not installed at h3: c3: "),
        "{said}"
    );
    // The check is right again, and its next try comes.
    write_program(&own, ">", &was);
    let state = fleet.host.dir.join("store-3/state.json");
    change(&state, |state| {
        state["installed"]["c3/tool"]["at"] = ago(2).into()
    });
    fleet.round();
    assert_eq!(fleet.installed(3)["ready"], true);
}

#[test]
fn a_host_whose_join_has_not_ended_names_that_in_the_place_of_an_installed_release() {
    let fleet = Fleet::new();
    fleet.direct();
    let record = fleet.host.dir.join("store-1/joins/c1.tool.json");
    for _ in ["ahead of the install", "behind it"] {
        change(&record, |laid| laid["joining"] = true.into());
        fleet.pass(1);
        let one = fleet.installed(1);
        let why = one["why"].as_str().unwrap_or_default();
        let open = "a `join` of this campaign has not ended";
        assert!(one["ready"] == false && why == open, "{one}");
        let (_, said) = fleet.effective(1, &[]);
        let open = "it has not ended, so the campaign takes no new release. Run it again";
        assert!(said["holds"].to_string().contains(open), "{said}");
        let out = fleet.on(1, &["join", &fleet.host.path("c1.json")]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(fleet.installed(1)["ready"], true);
    }
}

/// Rejects a host that runs checks while its campaign holds, or takes in anything new under a freeze.
#[test]
fn a_hold_and_a_freeze_wait_ahead_of_the_install_too() {
    let fleet = Fleet::new();
    fleet.direct();
    fleet.publish("freeze", &["a bad week", "tool"]);
    let words = fleet.host.dir.join("said/c2");
    directory(&words).unwrap();
    open_all(&fleet.host.dir.join("said"));
    let hold = words.join("KIT-STORE-HOLD");
    fs::write(&hold, "a long run\n").unwrap();
    fs::set_permissions(&hold, Permissions::from_mode(0o644)).unwrap();
    std::os::unix::fs::symlink(
        fleet.host.dir.join("said"),
        fleet.host.dir.join("store-2/words"),
    )
    .unwrap();
    fleet.round();
    let one = fleet.installed(1);
    assert!(
        one["ready"] == false && one["why"].as_str().unwrap().contains("frozen since"),
        "{one}"
    );
    fleet.publish("lift", &[]);
    fleet.round();
    assert_eq!(fleet.installed(1)["ready"], true);
    let two = fleet.installed(2);
    assert!(
        two["ready"] == false && two["why"].as_str().unwrap().contains("KIT-STORE-HOLD"),
        "{two}"
    );
    fs::remove_file(hold).unwrap();
    fleet.round();
    assert_eq!(fleet.installed(2)["ready"], true);
}

/// Rejects a host that installs by a manifest which the head does not name, or by one of a later build.
#[test]
fn a_host_installs_by_the_manifest_that_the_head_names_and_reads_no_later_form() {
    let fleet = Fleet::new();
    fleet.direct();
    let at = fleet.host.dir.join("channel/communication/tool/2.json");
    let mut manifest: Value = serde_json::from_str(json_at(&at)["body"].as_str().unwrap()).unwrap();
    let lay = |manifest: &Value| {
        let text = manifest.to_string();
        let signed = lost::signed_as(&fleet, &text, "key", Value::Null);
        fs::write(&at, signed).unwrap();
        sum(text.as_bytes())
    };
    manifest["speaks"] = 1.into();
    lay(&manifest);
    fleet.round();
    let one = fleet.installed(1);
    assert!(
        one["why"]
            .as_str()
            .unwrap()
            .contains("is another one than the head names"),
        "{one}"
    );
    manifest["form"] = 2.into();
    let sum = lay(&manifest);
    fleet.head_with("tool", |row| {
        row["direct"]["installs"]["manifest"] = sum.clone().into()
    });
    fleet.round();
    let one = fleet.installed(1);
    assert!(
        one["why"]
            .as_str()
            .unwrap()
            .contains("has the form 2, and this build reads 1"),
        "{one}"
    );
    assert_eq!(fleet.runs(), [1; 5]);
}

/// Rejects a host that keeps a stopped release as one that waits for its activation.
#[test]
fn a_host_lets_a_direct_release_go_once_the_head_names_it_no_more() {
    let fleet = Fleet::new();
    fleet.direct();
    fleet.round();
    assert_eq!(fleet.installed(5)["ready"], true);
    // Its tree stays in the store meanwhile, and `status` says why. No later pass gets it once more.
    fleet.round();
    fleet.round();
    let five = fleet.installed(5);
    assert!(five["ready"] == true && five["tries"] == 1, "{five}");
    let trees = text(&fleet.on(5, &["status", "--json"]).stdout);
    assert!(
        trees.contains("it is installed and waits for its activation"),
        "{trees}"
    );
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    for n in 1..=5 {
        assert_eq!(fleet.installed(n), Value::Null);
        let said = text(&fleet.on(n, &["status"]).stdout);
        assert!(!said.contains("release 2 is installed"), "{said}");
    }
}

impl Fleet {
    /// Another session makes CALLS while the next call of the publisher packs its tree, ahead of the turn of the key.
    fn in_between(&self, calls: &[Vec<String>]) -> PathBuf {
        let quoted = |word: &String| format!("'{}'", word.replace('\'', "'\\''"));
        let line = |call: &Vec<String>| {
            let words: Vec<_> = call.iter().map(quoted).collect();
            format!("PI_SESSION_ID=another {PROGRAM} {}", words.join(" "))
        };
        let lines: Vec<_> = calls.iter().map(line).collect();
        let [tar, said] = ["bin/tar", "between"].map(|name| self.host.dir.join(name));
        directory(tar.parent().unwrap()).unwrap();
        let text = format!(
            "PATH=${{PATH#*:}}; rm \"$0\"; {{ {}; }} >'{}' 2>&1; exec tar \"$@\"",
            lines.join(" && "),
            said.display()
        );
        script(&tar, &text);
        said
    }
}

/// Both roles passed release 2. While the call packs its tree, another session ships the same tree to one host and stops it for its harm. Rejects a
/// call that compares the channel ahead of that alone, and one that packs a tree ahead of any result.
#[test]
fn a_stop_in_the_middle_of_a_direct_release_voids_its_results() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(2));
    let words = made.words();
    let own = |words: &[&str]| {
        words
            .iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>()
    };
    let staged = own(&[&words[..8], &["--stages", "h1 / *"]].concat());
    let stop = own(&["stop", words[1], words[2], "tool", "2", "it loses rows"]);
    let between = fleet.in_between(&[staged, stop]);
    let passed = fleet.pass_of(&fleet.asks("channel", &words));
    assert!(!between.exists());
    let out = fleet.again(&words, &passed);
    let said = fs::read_to_string(&between).unwrap();
    assert!(said.contains("tool release 2 is stopped"), "{said}");
    lacks(
        &out,
        "the two results are on an earlier state of the channel",
    );
    let row = fleet.row_of("tool");
    assert!(
        row["direct"].is_null() && row["stands"]["generation"] == 1,
        "{row}"
    );
    assert!(!fleet.host.dir.join("channel/communication").exists());
}

/// Rejects a release by stages that goes on trial although the kit became a component while its tree was packed.
#[test]
fn a_kit_that_becomes_a_component_in_the_middle_of_a_ship_takes_no_trial() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(2));
    let words = made.words();
    let passed = fleet.pass_of(&fleet.asks("channel", &words));
    let direct = words.iter().map(|word| (*word).to_owned()).chain(passed);
    let between = fleet.in_between(&[direct.collect()]);
    let other = fleet.draft_of("3");
    let out = fleet.author(&[
        "ship", words[1], words[2], "tool", "v1", &other, "says", "--stages", "h1 / *",
    ]);
    let said = fs::read_to_string(&between).unwrap();
    assert!(said.contains("tool release 2"), "{said}");
    lacks(&out, "goes by `ship --direct`");
    assert_eq!(fleet.installs(), 2);
    assert!(fleet.row_of("tool")["staged"].is_null());
}

/// The release that stands does harm, nothing leads back from it, and its cure is a direct release. Rejects one that ends by its time or by a
/// `stop` and leaves the harm to each new host, and a `stop` of the harm that does not name the cure which it holds up.
#[test]
fn a_direct_cure_that_ends_leaves_the_harm_frozen() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let kits = || body(&head)["frozen"]["kits"].take();
    let made = fleet.direct();
    let harm = || fleet.call("stop", &["tool", "1", "it loses rows"]);
    lacks(
        &harm(),
        ". The freeze holds up release 2, which waits for its `activate`. Where that is the cure, `lift` with the name tool lets it go on",
    );
    fleet.publish("lift", &["tool"]);
    assert_eq!(kits(), json!(["tool 1"]));
    fleet.head_with("tool", |row| row["direct"]["until"] = ago(1).into());
    let said = fleet.advance();
    assert!(said.contains("tool is frozen since"), "{said}");
    assert_eq!(kits(), json!(["tool", "tool 1"]));
    fleet.publish("lift", &["tool"]);
    fleet.checked("channel", &made.words());
    let n = fleet.installs().to_string();
    fleet.publish("stop", &["tool", &n, "it does not start"]);
    assert_eq!(kits(), json!(["tool", "tool 1"]));
}

/// Rejects a call with an option that this build does not know, and that lets the tree out on trial.
#[test]
fn a_ship_with_an_option_that_it_does_not_know_ships_nothing() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(2));
    let words = made.words();
    let words = words.iter().map(|word| match *word {
        "--direct" => "--drect",
        word => word,
    });
    let out = fleet.author(&words.collect::<Vec<_>>());
    lacks(
        &out,
        "--drect: `ship` has no such option, so nothing is shipped",
    );
    assert!(!fleet.host.dir.join("channel/tool/releases/2.json").exists());
    // The README has the option first, since an earlier build takes it for the file of the channel there and stops.
    let words = made.words();
    let at = words.iter().position(|word| *word == "--direct").unwrap();
    let draft = [&words[at..at + 2], &words[1..at], &words[at + 2..]].concat();
    fleet.checked("channel", &[&["ship"][..], &draft].concat());
    assert_eq!(fleet.installs(), 2);
}
