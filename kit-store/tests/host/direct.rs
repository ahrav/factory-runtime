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
