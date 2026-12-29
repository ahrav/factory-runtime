use super::*;

const SUMS: &str =
    "find . -type f ! -name SUMS ! -path './.kit/*' | LC_ALL=C sort | xargs cksum > SUMS";

fn ship(whole: &Whole, n: u64) {
    let (b, list) = (n.to_string(), format!("of release {n}\n"));
    let tree = whole.made(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "1"),
        ("b", &b),
        ("SUMS", &list),
    ]);
    whole.ship_tree(&tree, &[]);
}

/// Edits to `files` select the conflicts with release 2; `a` carries a campaign-only change.
fn changed(files: &[&str]) -> Whole {
    let whole = Whole::new();
    script(&whole.host.dir.join("renew.sh"), SUMS);
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew.sh".into())]);
    ship(&whole, 1);
    whole.publish(&["sign", "camp"]);
    whole.host.pass();
    for name in files.iter().chain(&["a"]) {
        fs::write(whole.at(name), "mine\n").unwrap();
    }
    ship(&whole, 2);
    whole
}

const CALL: &str = "`kit-store revise whole camp` ends this wait, by the campaign and once its files are at rest: this release then comes with the campaign's own ";

/// `status` recommends `kit-store revise whole camp` for the `SUMS` conflict. The command lets release 2 proceed with the campaign's `a` and `SUMS`.
#[test]
fn a_wait_for_a_file_that_follows_from_the_others_names_the_call_that_ends_it() {
    let whole = changed(&["SUMS"]);
    let said = whole.host.pass();
    assert!(
        said.contains("both changed SUMS, which is written from the other files")
            && said.contains(CALL),
        "{said}"
    );
    whole.host.top(&["revise", "whole", "camp"], 0);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(!said.contains("were not laid"), "{said}");
    let read = ["a", "b", "SUMS"].map(|name| whole.read(name));
    assert_eq!(read, ["mine\n", "2", "mine\n"]);
}

/// `status` lists both `SUMS` and `b` and reserves the `revise` recommendation for conflicts confined to `renewed` files.
#[test]
fn a_wait_for_a_file_of_the_campaigns_hand_names_no_such_call() {
    let whole = changed(&["SUMS", "b"]);
    let said = whole.host.pass();
    assert!(
        said.contains("both changed SUMS, b") && !said.contains(CALL),
        "{said}"
    );
}
