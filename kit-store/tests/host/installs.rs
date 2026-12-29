//! An install of a direct release at a host: what ends it early, what counts as installed, and what damages it.

use super::edge::{said, BOTH, FIRST};
use super::*;

/// A kill ends the pass in the middle of the checks. Rejects a next pass that runs them again at once, and a report that says nothing of the attempt.
#[test]
fn an_install_that_ends_its_pass_counts_as_a_try() {
    let fleet = Fleet::new();
    fleet.checked(
        "channel",
        &fleet.component("tool", "2", &said(BOTH, FIRST)).words(),
    );
    let ran = fleet.host.dir.join("tries");
    let own = fleet.host.dir.join("store-3/checks/c3/tool/own/says");
    script(
        &own,
        &format!("echo again >>{}; exec sleep 60", ran.display()),
    );
    let store = fleet.host.path("store-3");
    let mut pass = fleet.host.command();
    pass.args(["--no-units", "--top", &store, "--host", "h3", "pass"]);
    let mut pass = pass.spawn().unwrap();
    let state = fleet.host.dir.join("store-3/state.json");
    let tries = || json_at(&state)["installed"]["c3/tool"]["tries"].as_u64();
    for _ in 0..1500 {
        if ran.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    pass.kill().unwrap();
    pass.wait().unwrap();
    assert_eq!(tries(), Some(1));
    fleet.reports(3);
    assert_eq!(fs::read_to_string(&ran).unwrap(), "again\n");
    let said = fleet.says();
    assert!(
        said.contains(
            "tool release 2 is not installed at h3: c3: its install has begun and has not ended"
        ),
        "{said}"
    );
}

/// Two campaigns of host 1 have the kit, and the release is installed for one of them. Rejects a count that takes the host for one that has it.
#[test]
fn a_host_has_a_direct_release_once_each_campaign_there_has_it() {
    let fleet = Fleet::new();
    fleet.checked(
        "channel",
        &fleet.component("tool", "2", &said(BOTH, FIRST)).words(),
    );
    fleet.round();
    (1..=5).for_each(|n| fleet.reports(n));
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    change(&report, |report| {
        let mut more = report["campaigns"][0].clone();
        more["subscription"]["campaign"] = "c9".into();
        report["campaigns"].as_array_mut().unwrap().push(more);
    });
    let said = fleet.says();
    assert!(
        said.contains("tool release 2 is installed at h2, h3, h4, h5 and not active")
            && said.contains(
                "tool release 2 is not installed at h1: c9: its report says nothing of it"
            ),
        "{said}"
    );
}

/// A file of an installed tree is writable. Rejects a host that calls this tree ready, and a retry that refuses the same tree each time.
#[test]
fn an_installed_tree_that_lost_its_modes_comes_again() {
    let fleet = Fleet::new();
    fleet.checked(
        "channel",
        &fleet.component("tool", "2", &said(BOTH, FIRST)).words(),
    );
    fleet.round();
    let digest = fleet.row_of("tool")["direct"]["installs"]["release"]["digest"].clone();
    let tree = fleet.host.dir.join("store-1/store/c1.tool/registry/tool");
    let file = tree.join(digest.as_str().unwrap()).join("bin/tool");
    let mode = || file.metadata().unwrap().permissions().mode() & 0o777;
    let sealed = mode();
    let state = fleet.host.dir.join("store-1/state.json");
    let own = || json_at(&state)["installed"]["c1/tool"].clone();
    for ready in [true, false] {
        fs::set_permissions(&file, Permissions::from_mode(0o755)).unwrap();
        change(&state, |state| {
            state["read_at"] = ago(60).into();
            let own = &mut state["installed"]["c1/tool"];
            (own["ready"], own["at"]) = (ready.into(), ago(600).into());
        });
        fleet.pass(1);
        assert_eq!(
            (mode(), &own()["ready"]),
            (sealed, &json!(true)),
            "{}",
            own()
        );
    }
}
