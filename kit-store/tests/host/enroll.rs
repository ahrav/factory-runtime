//! `enroll` gives a store that stands one more join, and takes no release that waits there.

use super::*;

impl Fleet {
    /// The file of a join of the kit desk for the campaign on host N, with MORE.
    fn desk(&self, n: u32, more: Value) -> String {
        let own = format!("work-{n}/desk");
        if !self.host.dir.join(&own).exists() {
            script(&self.host.dir.join(&own), "echo own desk");
        }
        let mut join = json!({"campaign": format!("c{n}"), "kit": "desk", "contract": "v1", "checks": {"says": "says"},
            "programs": {self.host.path(&own): "bin/tool"}});
        join.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let file = self.host.dir.join(format!("desk-{n}.json"));
        fs::write(&file, join.to_string()).unwrap();
        file.to_str().unwrap().to_owned()
    }

    /// What the campaign on host N starts as its desk.
    fn sits(&self, n: u32) -> String {
        let out = Command::new(self.host.dir.join(format!("work-{n}/desk")))
            .output()
            .unwrap();
        text(&out.stdout)
    }
}

/// No head reads as a campaign begins with a component. Rejects an `enroll` that ends at 0 there, since the campaign's own program then starts
/// beside the active release, and one that leaves something behind.
#[test]
fn enroll_waits_for_a_head_and_changes_nothing_without_one() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let file = fleet.desk(1, json!({}));
    let tool = fleet.host.dir.join("work-1/desk");
    let before = fs::read(&tool).unwrap();
    fs::rename(&head, fleet.host.dir.join("aside")).unwrap();
    let out = fleet.on(1, &["enroll", &file]);
    looked::lacks(
        &out,
        "So nothing says whether desk is an active component, and nothing of this campaign changed",
    );
    assert_eq!(fs::read(&tool).unwrap(), before);
    assert!(!fleet.host.dir.join("store-1/joins/c1.desk.json").exists());
    fs::rename(fleet.host.dir.join("aside"), &head).unwrap();
    looked::passes(&fleet.on(1, &["enroll", &file]));
}

/// The directory of a store is lost, with its record of what it laid. Its launcher still lies in the place of the campaign's program, which
/// lies beside it. Rejects an `enroll` that takes that launcher for a program of the campaign, one that lays it for a program that is gone, and
/// one that takes over the launcher of a store at another place, one of another
/// campaign, or a program of the campaign that calls the store by itself.
#[test]
fn enroll_takes_over_the_launcher_of_a_store_that_is_lost() {
    let fleet = Fleet::new();
    let channel = fleet.host.path("channel.json");
    let lose = |n: u32| {
        let store = fleet.host.path(&format!("store-{n}"));
        for words in [["chmod", "-R", "u+w"], ["rm", "-r", "-f"]] {
            let done = Command::new(words[0])
                .args(&words[1..])
                .arg(&store)
                .status();
            assert!(done.unwrap().success());
        }
        looked::passes(&fleet.on(n, &["setup", &channel]));
    };
    let join = |n: u32| fleet.on(n, &["enroll", &fleet.host.path(&format!("c{n}.json"))]);
    let tool = |n: u32| fleet.host.dir.join(format!("work-{n}/tool"));
    lose(3);
    looked::passes(&join(3));
    fleet.pass(3);
    assert_eq!(fleet.work(3, 1), "release 1 x");
    looked::passes(&fleet.on(3, &["leave", "c3", "tool"]));
    assert_eq!(fleet.work(3, 1), "own x");
    lose(4);
    fs::rename(
        fleet.host.dir.join("work-4/tool.own"),
        fleet.host.dir.join("aside"),
    )
    .unwrap();
    looked::lacks(
        &join(4),
        "it is a launcher of an earlier store here, and the campaign's own program is not beside it",
    );
    fs::rename(
        fleet.host.dir.join("aside"),
        fleet.host.dir.join("work-4/tool.own"),
    )
    .unwrap();
    looked::passes(&join(4));
    lose(5);
    let text = fs::read_to_string(tool(5)).unwrap();
    for (own, other) in [
        ("store-5", "store-6"),
        (" c5 tool ", " c6 tool "),
        (
            "# Laid by the kit store",
            "# By a hand, as the kit store does it",
        ),
    ] {
        assert!(text.contains(own), "{text}");
        write_program(&tool(5), ">", text.replace(own, other).as_bytes());
        assert!(!join(5).status.success(), "{other}");
    }
    // Its first line names another store, and the call in it is as one of this store.
    write_program(
        &tool(5),
        ">",
        text.replacen("store-5", "store-6", 1).as_bytes(),
    );
    assert!(!join(5).status.success());
    write_program(&tool(5), ">", text.as_bytes());
    looked::passes(&join(5));
}

/// Release 2 of tool waits at host 1 for the next pass. Rejects an `enroll` that brings it, as a `join` does, one that the timer does not finish, and
/// one that takes a program from the campaign before a release is there.
#[test]
fn enroll_adds_a_kit_to_a_host_that_stands_and_takes_no_release() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    let first = fleet.draft_of("desk");
    fleet.publish("ship", &["desk", "v1", &first, "says"]);
    let state = fs::read(fleet.host.dir.join("store-1/state.json")).unwrap();
    let out = fleet.on(1, &["enroll", &fleet.desk(1, json!({}))]);
    assert!(out.status.success(), "{out:?}");
    let said = text(&out.stdout);
    assert!(
        said.contains(
            "c1/desk is enrolled. The next pass of this store's timer looks for its release"
        ),
        "{said}"
    );
    assert_eq!((fleet.runs()[0], fleet.sits(1)), (1, "own desk".into()));
    assert_eq!(
        fs::read(fleet.host.dir.join("store-1/state.json")).unwrap(),
        state
    );
    fleet.pass(1);
    assert_eq!((fleet.runs()[0], fleet.sits(1)), (2, "release desk".into()));
    // The control: a `join` brings what waits there for another kit.
    fleet.pass(2);
    fleet.publish("stop", &["tool", "2", "a control"]);
    fleet.pass(2);
    assert_eq!(fleet.runs()[1], 1);
    fleet.ship(4, "*");
    let out = fleet.on(2, &["join", &fleet.desk(2, json!({}))]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fleet.runs()[1], 4);
}

/// The join holds each release until a line of its go file names it. Rejects an `enroll` that cannot renew such a join without that condition, and one
/// that brings the release by itself.
#[test]
fn enroll_renews_a_join_and_leaves_its_release_to_the_next_pass() {
    let fleet = Fleet::new();
    let page = fleet.host.dir.join("page");
    let go = fleet.host.dir.join("intake");
    for place in [&page, &go] {
        directory(place).unwrap();
        fs::set_permissions(place, Permissions::from_mode(0o755)).unwrap();
    }
    let laid = |more: Value| {
        let mut join = json!({"campaign": "c1", "kit": "page", "contract": "v1", "checks": {"says": null}, "tree": page});
        join.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let file = fleet.host.dir.join("page.json");
        fs::write(&file, join.to_string()).unwrap();
        let out = fleet.on(1, &["enroll", file.to_str().unwrap()]);
        assert!(out.status.success(), "{out:?}");
    };
    laid(json!({"go": go.join("GO")}));
    let tree = fleet.host.dir.join("page-1");
    script(&tree.join(".kit/checks/says"), "exit 0");
    fs::write(tree.join("PAGE.md"), "one").unwrap();
    open_all(&tree);
    fleet.publish("ship", &["page", "v1", tree.to_str().unwrap(), "says"]);
    (0..2).for_each(|_| drop(fleet.pass(1)));
    assert!(!page.join("PAGE.md").exists());
    laid(json!({}));
    assert!(!page.join("PAGE.md").exists());
    (0..2).for_each(|_| drop(fleet.pass(1)));
    assert_eq!(fs::read_to_string(page.join("PAGE.md")).unwrap(), "one");
}

/// Rejects an `enroll` that asks systemd for something, one that makes a store, and one that leaves half a join behind a refusal.
#[test]
fn enroll_asks_systemd_for_nothing_and_makes_no_store() {
    let login = Login::new();
    let file = login.host.dir.join("unit.json");
    let write = |more: Value| {
        let mut join = json!({"campaign": "reader", "kit": "page", "contract": "v1", "checks": {"says": null}});
        join.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        fs::write(&file, join.to_string()).unwrap();
    };
    let store = login.host.path("store");
    let enroll = || {
        login.call(
            Path::new(PROGRAM),
            &["bin", "tools"],
            &["--top", &store, "enroll", file.to_str().unwrap()],
        )
    };
    write(json!({"tree": login.host.path("page")}));
    let out = enroll();
    assert!(
        !out.status.success() && !login.host.dir.join("store").exists(),
        "{out:?}"
    );
    // A directory of somebody else gets no lock file either.
    let strange = login.host.dir.join("store");
    directory(&strange).unwrap();
    let out = enroll();
    assert!(
        !out.status.success() && fs::read_dir(&strange).unwrap().count() == 0,
        "{out:?}"
    );
    fs::remove_dir(&strange).unwrap();
    login.setup();
    let calls = || fs::read_to_string(login.host.dir.join("calls")).unwrap();
    let before = calls();
    write(json!({"units": {"reader.service": "bin/tool"}}));
    let out = enroll();
    let said = text(&out.stderr);
    assert!(
        out.status.code() == Some(1)
            && said.contains("reader/page has a unit, which needs systemd. `join` enrolls it"),
        "{out:?}"
    );
    assert!(!login.host.dir.join("store/joins/reader.page").exists());
    write(json!({"tree": login.host.path("page")}));
    let out = enroll();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(calls(), before);
}

/// From the publisher's machine. Rejects a call that brings another program or starts a `setup`, and one that leaves its files at the host.
#[test]
fn enroll_goes_to_another_host_with_the_directory_of_the_join() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    let first = fleet.draft_of("desk");
    fleet.publish("ship", &["desk", "v1", &first, "says"]);
    let join = fleet.host.dir.join("a join");
    directory(&join).unwrap();
    let file = fleet.desk(1, json!({"checks": {"says": "own-says"}}));
    fs::rename(file, join.join("join.json")).unwrap();
    fs::copy(fleet.host.dir.join("says"), join.join("own-says")).unwrap();
    let (stub, tmp) = (fleet.host.dir.join("ssh"), fleet.host.dir.join("remote"));
    script(&stub, "shift; exec \"$@\"");
    directory(&tmp).unwrap();
    let call = |words: &[&str]| {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("on-host.sh");
        let mut call = Command::new(script);
        call.args(["there", "enroll"])
            .args(words)
            .env("KIT_STORE_SSH", &stub);
        call.env("HOME", &fleet.host.dir)
            .env("KIT_STORE_TOP", fleet.host.dir.join("store-1"))
            .env("TMPDIR", &tmp);
        call.output().unwrap()
    };
    let program = fs::read_link(fleet.host.dir.join("store-1/program")).unwrap();
    let out = call(&[join.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    assert!(text(&out.stdout).contains("c1/desk is enrolled"), "{out:?}");
    assert_eq!((fleet.runs()[0], fleet.sits(1)), (1, "own desk".into()));
    assert_eq!(
        fs::read_link(fleet.host.dir.join("store-1/program")).unwrap(),
        program
    );
    assert_eq!(fs::read_dir(&tmp).unwrap().count(), 0);
    fleet.pass(1);
    assert_eq!(fleet.sits(1), "release desk");
    let out = call(&[]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}
