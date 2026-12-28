//! A final release of one communication component. It stands at once at every host that can read it, and no trial, no first host and no
//! count of uses comes ahead of that.

use super::*;

/// Ships release N of the one component by WAY.
fn ship(fleet: &Fleet, n: u32, way: &str) {
    match way {
        "ordinary" => fleet.ship(n, "h1 / *"),
        _ => fleet.ship(n, "*"),
    };
}

/// Each word of a trial of RELEASE, in the signed head and in the report of each host.
fn trials(fleet: &Fleet, release: u64) -> Vec<String> {
    let head = body(&fleet.host.dir.join("channel/head.json"));
    let row = &head["kits"]["tool"];
    let mut said = Vec::new();
    if !row["staged"].is_null() {
        said.push(format!(
            "the head has it on trial at {}",
            row["staged"]["hosts"]
        ));
    }
    if row["stands"]["generation"] != release {
        let stands = &row["stands"]["generation"];
        said.push(format!("release {stands} stands in its place"));
    }
    for n in 1..=5 {
        let report = json_at(&fleet.host.dir.join(format!("channel/hosts/h{n}.json")));
        let trials = report["trials"].as_array().unwrap().iter();
        let own = trials.filter(|trial| trial["kit"] == "tool" && trial["release"] == release);
        said.extend(own.map(|trial| format!("h{n} has it on trial: {}", trial["why"])));
    }
    said
}

/// Rejects a publisher that asks one host first, one that lets a release stand behind a count of uses alone, and a host that keeps the
/// record of a trial for a final release.
#[test]
fn a_final_release_of_one_component_reaches_every_host_and_enters_no_trial() {
    let mut said = Vec::new();
    for way in ["ordinary", "urgent"] {
        let fleet = Fleet::new();
        ship(&fleet, 2, way);
        fleet.round();
        let runs = fleet.runs();
        if runs != [2; 5] {
            said.push(format!(
                "{way}: the hosts run {runs:?} behind one pass of each"
            ));
        }
        said.extend(trials(&fleet, 2).iter().map(|why| format!("{way}: {why}")));
    }
    assert!(said.is_empty(), "{}", said.join("\n"));
}

/// The control of the case above. The head names release 2 as the one that stands, with no trial, as the publisher signs it only behind
/// a last stage today. The present host takes it as final, so the trial is the work of `ship` alone.
#[test]
fn a_host_enters_no_trial_where_the_head_says_that_a_release_stands() {
    let fleet = Fleet::new();
    ship(&fleet, 2, "urgent");
    let mut head = body(&fleet.host.dir.join("channel/head.json"));
    let row = &mut head["kits"]["tool"];
    row["stands"] = row["staged"]["release"].take();
    row.as_object_mut().unwrap().remove("staged");
    head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
    sign_head(&fleet.host, &head);
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    assert_eq!(trials(&fleet, 2), Vec::<String>::new());
}

fn sum(text: &[u8]) -> String {
    use aws_lc_rs::digest::{digest, SHA256};
    let sum = digest(&SHA256, text);
    sum.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// A release of one component with the text that both roles looked at.
struct Made {
    kit: String,
    tree: String,
    text: String,
    looked: [String; 2],
}

/// What the author of release N of a component says. Its messages have the version N, and it reads each form of the state up to its own.
fn said(n: u64, back: u64) -> Value {
    let hosts: Vec<_> = (1..=5)
        .map(|n| (format!("h{n}"), json!([format!("c{n}")])))
        .collect();
    let hosts: serde_json::Map<_, _> = hosts.into_iter().collect();
    json!({"speaks": n, "hears": [1, n], "state": {"reads": [1, n], "writes": n},
        "recovery": {"release": back, "speaks": back, "reads": [1, back]},
        "targets": {"inventory": sum(b"the made hosts"), "hosts": hosts},
        "build": format!("build {n}"), "author": "the author"})
}

impl Host {
    fn file(&self, name: &str, text: &str) -> String {
        fs::write(self.dir.join(name), text).unwrap();
        self.path(name)
    }
}

fn no_way_back() -> Value {
    json!({"none": "it is the first release of this component"})
}

impl Fleet {
    /// Release N of KIT with what its author SAID, looked at by both roles.
    fn component(&self, kit: &str, n: u64, said: &Value) -> Made {
        let host = &self.host;
        let at = NEXT.fetch_add(1, Ordering::Relaxed);
        let tree = host.dir.join(format!("direct-{at}"));
        script(&tree.join("bin/tool"), &format!("echo release {n} \"$@\""));
        host.mark(&tree);
        open_all(&tree);
        self.looked_at(kit, tree.to_str().unwrap(), said)
    }

    fn looked_at(&self, kit: &str, tree: &str, said: &Value) -> Made {
        let host = &self.host;
        let at = NEXT.fetch_add(1, Ordering::Relaxed);
        let text = host.file(&format!("said-{at}"), &said.to_string());
        let out = self.text_of(kit, tree, &text);
        assert!(out.status.success(), "{out:?}");
        let text = host.path(&format!("manifest-{at}"));
        fs::write(&text, &out.stdout).unwrap();
        let looked = ["proof", "break"].map(|role| {
            let result = result(role, &out.stdout);
            host.file(&format!("{role}-{at}"), &result.to_string())
        });
        Made {
            kit: kit.into(),
            tree: tree.into(),
            text,
            looked,
        }
    }

    fn text_of(&self, kit: &str, tree: &str, said: &str) -> Output {
        let channel = self.host.path("channel.json");
        let words = ["manifest", &channel, kit, "v1", tree, "says", said];
        self.host.command().args(words).output().unwrap()
    }

    fn direct(&self, made: &Made, more: &[&str]) -> Output {
        let [proof, other] = &made.looked;
        let words = [&*made.kit, "v1", &made.tree, "says", "--direct", &made.text];
        let looked = ["--looked", proof, "--looked", other];
        self.call("ship", &[&words[..], &looked, more].concat())
    }

    fn row(&self, kit: &str) -> Value {
        body(&self.host.dir.join("channel/head.json"))["kits"][kit].take()
    }

    /// Gives the report of each host the word of a build that reads a manifest.
    fn all_read(&self) {
        for n in 1..=5 {
            let report = self.host.dir.join(format!("channel/hosts/h{n}.json"));
            change(&report, |report| report["communication"] = 1.into());
        }
    }
}

fn result(role: &str, text: &[u8]) -> Value {
    json!({"role": role, "by": format!("the one of {role}"), "of": sum(text), "passed": true,
        "ran": ["the made cases"], "output": sum(b"passed"), "at": ago(1)})
}

fn refused(out: &Output, why: &str) {
    let said = text(&out.stderr);
    assert!(!out.status.success() && said.contains(why), "{why}: {said}");
}

/// Rejects a publisher that puts a direct release where an earlier build finds one to take, and one that ships it past a host whose store
/// does not read it.
#[test]
fn a_direct_release_is_final_beside_what_stands_and_each_host_without_the_reader_is_named() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", 2, &said(2, 1));
    // A report without the word is one of an earlier build.
    for n in 1..=5 {
        let report = fleet.host.dir.join(format!("channel/hosts/h{n}.json"));
        change(&report, |report| {
            report.as_object_mut().unwrap().remove("communication");
        });
    }
    let out = fleet.direct(&made, &["--fence", "h1 it has no reader yet"]);
    refused(&out, "h2: its store is the build");
    assert!(!text(&out.stderr).contains("h1:"), "{out:?}");
    refused(&fleet.direct(&made, &["--fence", "h9 gone"]), "--fence h9");
    assert!(fleet.row("tool")["direct"].is_null());
    let fences = [1, 2, 3, 4, 5].map(|n| format!("h{n} it has no reader yet"));
    let fences: Vec<_> = fences.iter().flat_map(|why| ["--fence", why]).collect();
    let out = fleet.direct(&made, &fences);
    assert!(out.status.success(), "{out:?}");
    let row = fleet.row("tool");
    assert_eq!(row["stands"]["generation"], 1);
    assert!(row["staged"].is_null(), "{row}");
    assert_eq!(row["direct"]["installs"]["release"]["generation"], 2);
    assert_eq!(row["direct"]["fenced"]["h3"], "it has no reader yet");
    assert_eq!(fleet.latest(), 1);
    let signed = fleet.host.dir.join("channel/communication/tool/2.json");
    let signed: Value = serde_json::from_slice(&fs::read(signed).unwrap()).unwrap();
    let body = signed["body"].as_str().unwrap();
    assert_eq!(row["direct"]["installs"]["manifest"], sum(body.as_bytes()));
    let manifest: Value = serde_json::from_str(body).unwrap();
    assert_eq!(manifest["files"], json!(["bin/tool", "mark"]));
    assert_eq!(manifest["looked"].as_array().unwrap().len(), 2);
    assert!(fleet.says().contains("tool release 2 is final"));
    assert_eq!(trials(&fleet, 1), Vec::<String>::new());
}

/// Rejects a publisher that signs a direct release without two passes by others on this very text.
#[test]
fn a_direct_release_needs_both_results_on_its_very_text() {
    let fleet = Fleet::new();
    fleet.all_read();
    let made = fleet.component("tool", 2, &said(2, 1));
    let good = fs::read(&made.text).unwrap();
    let again = |change: &dyn Fn(&mut Value), why: &str| {
        let mut result = result("break", &good);
        change(&mut result);
        fs::write(&made.looked[1], result.to_string()).unwrap();
        refused(&fleet.direct(&made, &[]), why);
    };
    again(
        &|one| one["role"] = "proof".into(),
        "one result of `proof` and one of `break`",
    );
    again(
        &|one| one["passed"] = false.into(),
        "says that the check failed",
    );
    again(&|one| one["by"] = "the author".into(), "is by the author");
    again(
        &|one| one["by"] = "the one of proof".into(),
        "both results are by",
    );
    again(
        &|one| one["of"] = sum(b"another text").into(),
        "is for the text",
    );
    again(&|one| one["ran"] = json!([]), "names no command that ran");
    again(
        &|one| one["at"] = ago(-60).into(),
        "which is none that has passed",
    );
    let result = result("break", &good);
    fs::write(&made.looked[1], result.to_string()).unwrap();
    // The same results with another tree.
    let tool = Path::new(&made.tree).join("bin/tool");
    let was = fs::read(&tool).unwrap();
    script(&tool, "echo release 9");
    refused(&fleet.direct(&made, &[]), "are others than in the manifest");
    write_program(&tool, ">", &was);
    let out = fleet.direct(&made, &[]);
    assert!(out.status.success(), "{out:?}");
    // The same call again finds its work done.
    let serial = || body(&fleet.host.dir.join("channel/head.json"))["serial"].clone();
    let was = serial();
    let out = fleet.direct(&made, &[]);
    assert!(out.status.success() && serial() == was, "{out:?}");
    again(
        &|one| one["ran"] = json!(["another case"]),
        "the next one is release 3",
    );
}

/// Rejects a component that shares a file, one without its way back, the store's own program as a component, and a road past the freeze.
#[test]
fn a_direct_release_owns_its_files_alone_and_keeps_its_way_back() {
    let fleet = Fleet::new();
    fleet.all_read();
    let drafted = |kit: &str, said: &Value, why: &str| {
        let made = fleet.host.dir.join("other");
        script(&made.join("bin/tool"), "echo release 1");
        fleet.host.mark(&made);
        let text = fleet.host.file("said", &said.to_string());
        refused(&fleet.text_of(kit, made.to_str().unwrap(), &text), why);
    };
    let mut own = said(2, 1);
    own["place"] = "client".into();
    own["launchers"] = json!(["bin/start"]);
    let made = fleet.component("tool", 2, &own);
    fleet.publish("freeze", &["a bad week", "tool"]);
    refused(&fleet.direct(&made, &[]), "frozen since");
    fleet.publish("lift", &[]);
    let out = fleet.direct(&made, &[]);
    assert!(out.status.success(), "{out:?}");

    let mut other = said(1, 0);
    other["recovery"] = no_way_back();
    other["place"] = "client/".into();
    drafted(
        "other",
        &other,
        "client/bin/tool belongs to release 2 of tool",
    );
    other["place"] = "elsewhere".into();
    other["launchers"] = json!(["bin/start"]);
    drafted("other", &other, "bin/start belongs to release 2 of tool");
    drafted("kit-store", &other, "goes through its stages");
    let mut without = said(3, 1);
    without["recovery"] = no_way_back();
    drafted("tool", &without, "an earlier release stands");
    without["recovery"] = json!({"release": 7, "speaks": 1, "reads": [1, 1]});
    drafted("tool", &without, "its recovery is no earlier release");
    without["later"] = 1.into();
    drafted("tool", &without, "later");
}

/// Rejects a second road to a component, by which one host would take a release ahead of the others.
#[test]
fn a_component_takes_no_release_by_stages_by_the_urgent_road_or_by_the_gate() {
    let fleet = Fleet::new();
    fleet.all_read();
    let made = fleet.component("tool", 2, &said(2, 1));
    let out = fleet.direct(&made, &[]);
    assert!(out.status.success(), "{out:?}");
    let words = ["tool", "v1", &made.tree, "says"];
    for way in [["--stages", "h1 / *"], ["--urgent", "a made reason"]] {
        let out = fleet.call("ship", &[&words[..], &way].concat());
        refused(&out, "goes by `ship --direct`");
    }
    let inbox = fleet.host.path("inbox");
    let hand_in = [
        "hand-in", &inbox, "tool", "v1", &made.tree, "says", "--stages", "h1 / *",
    ];
    fleet.host.ok(&hand_in);
    let (channel, key) = (fleet.host.path("channel.json"), fleet.host.path("key"));
    let gate = fleet
        .host
        .command()
        .args(["gate", &inbox, &channel, &key])
        .output()
        .unwrap();
    let said = text(&[gate.stdout, gate.stderr].concat());
    assert!(said.contains("goes by `ship --direct`"), "{said}");
    assert!(fleet.row("tool")["staged"].is_null());
}

/// Rejects a call that ends ahead of the head and leaves a number, an archive or a manifest in the way of the next one.
#[test]
fn a_publisher_that_ends_ahead_of_the_head_ships_the_same_release_by_the_same_call() {
    let fleet = Fleet::new();
    fleet.all_read();
    let made = fleet.component("tool", 2, &said(2, 1));
    let channel = fleet.host.dir.join("channel");
    directory(channel.join("communication/tool")).unwrap();
    let mode = |mode| fs::set_permissions(&channel, Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let out = fleet.direct(&made, &[]);
    mode(0o755);
    assert!(!out.status.success(), "{out:?}");
    assert!(channel.join("tool/releases/2.json").exists());
    assert!(fleet.row("tool")["direct"].is_null());
    let out = fleet.direct(&made, &[]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        fleet.row("tool")["direct"]["installs"]["release"]["generation"],
        2
    );
}

/// Rejects a change of the key that leaves the manifest under the old one, which no host would read.
#[test]
fn a_change_of_the_key_signs_the_manifest_again_with_the_same_text() {
    let fleet = Fleet::new();
    fleet.all_read();
    let made = fleet.component("tool", 2, &said(2, 1));
    let out = fleet.direct(&made, &[]);
    assert!(out.status.success(), "{out:?}");
    let at = fleet.host.dir.join("channel/communication/tool/2.json");
    let was: Value = serde_json::from_slice(&fs::read(&at).unwrap()).unwrap();
    fleet.round();
    let public = fleet.rotate("key", "key-2", &[]);
    let now: Value = serde_json::from_slice(&fs::read(&at).unwrap()).unwrap();
    assert_eq!((&now["body"], &now["key"]), (&was["body"], &json!(public)));
    assert_ne!(now["signature"], was["signature"]);
}
