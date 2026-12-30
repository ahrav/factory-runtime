//! What a publisher hears of a tree ahead of a ship is what the host says of it behind the ship.

use super::*;

const OPS: (&str, &str) = ("ops/tick", TICK);
const LEAD: (&str, &str) = ("LEAD.md", "read this\n");

impl Whole {
    /// What the publisher hears of a tree of FILES that holds the revisions HOLDS, and the status.
    fn both(&self, files: &[(&str, &str)], holds: &[&str]) -> (i32, String) {
        let (channel, tree) = (self.host.path("channel.json"), self.made(files));
        let mut words = vec!["both", &channel, "camp", tree.to_str().unwrap()];
        words.extend(holds);
        let out = self.host.command().args(&words).output().unwrap();
        (out.status.code().unwrap(), text(&out.stdout))
    }

    fn change(&self, changes: &[(&str, Option<&str>)]) {
        for (path, body) in changes {
            let at = self.at(path);
            match body {
                None if at.is_dir() => fs::remove_dir_all(at).unwrap(),
                None => fs::remove_file(at).unwrap(),
                Some(body) => {
                    directory(at.parent().unwrap()).unwrap();
                    fs::write(at, body).unwrap();
                }
            }
        }
    }
}

/// Each row: what the campaign did, the files of the next release, and the files that both changed.
#[test]
fn a_publisher_hears_ahead_of_a_ship_what_the_host_says_behind_it() {
    type Row<'a> = (
        &'a [(&'a str, Option<&'a str>)],
        &'a [(&'a str, &'a str)],
        &'a [&'a str],
    );
    let rows: &[Row] = &[
        (&[("a", Some("mine"))], &[("a", "1"), ("d/b", "2")], &[]),
        (&[("a", Some("mine"))], &[("a", "2"), ("d/b", "1")], &["a"]),
        (&[("a", Some("mine"))], &[("a", "mine"), ("d/b", "2")], &[]),
        (&[("a", Some("mine"))], &[("d/b", "2")], &["a"]),
        (&[("a", None)], &[("a", "2"), ("d/b", "1")], &["a"]),
        (&[("a", None)], &[("d/b", "2")], &[]),
        (
            &[("d/b", Some("mine"))],
            &[("a", "1"), ("d", "a file")],
            &["d/b"],
        ),
        (&[("d", None)], &[("a", "1"), ("d", "a file")], &[]),
    ];
    for (n, (changes, files, met)) in rows.iter().enumerate() {
        let whole = Whole::new();
        whole.ship(&[LEAD, OPS, ("a", "1"), ("d/b", "1")]);
        whole.host.pass();
        whole.change(changes);
        let own = whole.revise();
        // The first pass checks the revision, and the next one lays it for the publisher and reports.
        for _ in 0..2 {
            whole.host.pass();
        }
        let files = [&[LEAD, OPS][..], files].concat();
        let (status, said) = whole.both(&files, &[]);
        assert_eq!(status, 0, "row {n}: {said}");
        let wanted = match met {
            [] => String::new(),
            met => format!(
                "whole on made-host: it changed {} in its revision {}, and",
                met.join(", "),
                &own[..12]
            ),
        };
        assert!(
            said.starts_with(&wanted) && said.is_empty() == met.is_empty(),
            "row {n}: {said}"
        );
        whole.ship(&files);
        let said = whole.host.pass();
        let words = format!("both changed {}\n", met.join(", "));
        assert_eq!(said.contains(&words), !met.is_empty(), "row {n}: {said}");
        assert_eq!(
            said.contains("holds release 2"),
            met.is_empty(),
            "row {n}: {said}"
        );
    }
}

#[test]
fn a_change_behind_the_last_revision_is_told_by_its_name() {
    let whole = Whole::new();
    whole.ship(&[LEAD, OPS, ("a", "1"), ("SUMS", "1")]);
    script(&whole.host.dir.join("renew"), "echo anew >SUMS");
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
    whole.host.pass();
    let next = [LEAD, OPS, ("a", "2"), ("SUMS", "2")];
    let (_, said) = whole.both(&next, &[]);
    assert_eq!(said, "", "a host that has the release as it came");
    whole.change(&[("a", Some("mine")), ("SUMS", Some("by hand"))]);
    look_again(&whole);
    let (status, said) = whole.both(&next, &[]);
    assert_eq!(status, 0);
    assert!(
        said.contains("whole on made-host: it changed a behind what the channel has of it"),
        "{said}"
    );
    assert!(
        said.contains("it changed SUMS by hand, which each lay writes anew")
            && said.contains("`kit-store revise whole camp`"),
        "{said}"
    );
    let (_, said) = whole.both(&[LEAD, OPS, ("a", "1"), ("SUMS", "1"), ("b", "2")], &[]);
    assert_eq!(said, "", "a tree that changes neither");
}

/// A publisher that hears nothing could take it for a tree that fits.
#[test]
fn what_does_not_read_is_told_and_is_no_tree_that_fits() {
    let whole = Whole::new();
    whole.ship(&[LEAD, OPS, ("a", "1")]);
    whole.host.pass();
    whole.change(&[("a", Some("mine"))]);
    let own = whole.revise();
    for _ in 0..2 {
        whole.host.pass();
    }
    let next = [LEAD, OPS, ("a", "2")];
    let channel = whole.host.dir.join("channel");
    let archive = channel.join(format!("revisions/made-host.whole.camp/{own}.tar.zst"));
    let bytes = fs::read(&archive).unwrap();
    fs::remove_file(&archive).unwrap();
    let (status, said) = whole.both(&next, &[]);
    assert_eq!(status, 3, "{said}");
    assert!(
        said.contains("whole on made-host: what it has does not read"),
        "{said}"
    );
    // Another whole tree in its place.
    let other = whole.made(&[LEAD]);
    let tar = Command::new("tar")
        .args(["--zstd", "-cf"])
        .arg(&archive)
        .arg("-C")
        .arg(&other)
        .arg(".")
        .status();
    assert!(tar.unwrap().success());
    let (status, said) = whole.both(&next, &[]);
    assert!(
        status == 3 && said.contains("it holds another tree"),
        "{said}"
    );
    fs::write(&archive, bytes).unwrap();
    assert_eq!(whole.both(&next, &[]).0, 0);
    let report = channel.join("hosts/made-host.json");
    let good = fs::read_to_string(&report).unwrap();
    for body in ["", "{", "null", "[]", "{}", "{\"directories\": 1}"] {
        fs::write(&report, body).unwrap();
        let (status, said) = whole.both(&next, &[]);
        assert!(
            status == 3 && said.contains("made-host: "),
            "{body}: {said}"
        );
    }
    let mut torn: Value = serde_json::from_str(&good).unwrap();
    for (name, value) in [
        ("digest", Value::Null),
        ("release", "1".into()),
        ("changed", Value::Null),
        ("campaign", "../x".into()),
    ] {
        let was = torn["directories"][0][name].take();
        torn["directories"][0][name] = value;
        fs::write(&report, torn.to_string()).unwrap();
        let (status, said) = whole.both(&next, &[]);
        assert_eq!(status, 3, "{name}: {said}");
        torn["directories"][0][name] = was;
    }
    fs::write(&report, good).unwrap();
    assert_eq!(whole.both(&next, &[]).0, 0);
}

/// The home of a publisher can lie behind a link, and no digest is asked by such a path.
#[test]
fn a_scratch_directory_behind_a_link_reads_as_any_other() {
    let whole = Whole::new();
    whole.ship(&[LEAD, OPS, ("a", "1")]);
    whole.host.pass();
    whole.change(&[("a", Some("mine"))]);
    whole.revise();
    for _ in 0..2 {
        whole.host.pass();
    }
    let (real, link) = (whole.host.dir.join("real"), whole.host.dir.join("link"));
    directory(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let tree = whole.made(&[LEAD, OPS, ("a", "2")]);
    let mut command = whole.host.command();
    let command = command.args([
        "both",
        &whole.host.path("channel.json"),
        "camp",
        tree.to_str().unwrap(),
    ]);
    let out = command.env("TMPDIR", &link).output().unwrap();
    let said = text(&out.stdout);
    assert!(out.status.success(), "{said}{}", text(&out.stderr));
    assert!(said.contains("it changed a in its revision"), "{said}");
    assert_eq!(fs::read_dir(&real).unwrap().count(), 0);
}

/// Reads the laid files again now, as a host does every ten minutes.
fn look_again(whole: &Whole) -> String {
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| state["read_at"] = "".into());
    whole.host.pass()
}

/// The campaign's revision has `a` as `2`, and `b` was changed behind it.
#[test]
fn a_tree_that_names_the_revision_is_asked_for_what_was_changed_behind_it() {
    let whole = Whole::new();
    whole.ship(&[LEAD, OPS, ("a", "1"), ("b", "1"), ("c", "1")]);
    whole.host.pass();
    whole.change(&[("a", Some("2"))]);
    let own = whole.revise();
    whole.host.pass();
    whole.change(&[("b", Some("local"))]);
    look_again(&whole);
    let files = |b| [LEAD, OPS, ("a", "2"), ("b", b), ("c", "2")];
    assert_eq!(whole.both(&files("1"), &[&own]), (0, "".into()));
    let (status, said) = whole.both(&files("its"), &[&own]);
    let words = "whole on made-host: it changed b behind what the channel has of it";
    assert!(status == 0 && said.starts_with(words), "{said}");
    whole.ship_on(&files("its"), &[&own]);
    let said = whole.host.pass();
    assert!(said.contains("both changed b"), "{said}");
}

/// Two revisions of one release: `a` is `2` in the first and `3` in the one that lies.
#[test]
fn a_tree_that_names_an_earlier_revision_is_compared_with_that_one() {
    let whole = Whole::new();
    whole.ship(&[LEAD, OPS, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.change(&[("a", Some("2"))]);
    let first = whole.revise();
    whole.host.pass();
    whole.change(&[("a", Some("3"))]);
    whole.revise();
    for _ in 0..2 {
        whole.host.pass();
    }
    let files = [LEAD, OPS, ("a", "2"), ("b", "2")];
    let (_, said) = whole.both(&files, &[]);
    assert!(said.contains("it changed a in its revision"), "{said}");
    assert_eq!(whole.both(&files, &[&first]), (0, "".into()));
    // A name that is no revision of this campaign helps it nowhere.
    let (_, said) = whole.both(&files, &[&"0".repeat(64)]);
    assert!(said.contains("names revisions of others alone"), "{said}");
    whole.ship_on(&files, &[&"0".repeat(64)]);
    let said = whole.host.pass();
    assert!(said.contains("Release 2 waits: "), "{said}");
    whole.ship_on(&files, &[&first]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 3 in this campaign's"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "3");
}

/// `renew` writes the list from the joined tree, so it can change where neither tree has another form of it.
#[test]
fn a_list_that_was_changed_by_hand_is_told_where_the_lay_writes_it_anew() {
    let whole = Whole::new();
    script(&whole.host.dir.join("renew"), "cat a b >SUMS");
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
    whole.ship(&[LEAD, OPS, ("a", "1"), ("b", "1"), ("SUMS", "11")]);
    whole.host.pass();
    whole.change(&[("a", Some("mine")), ("SUMS", Some("mine1"))]);
    whole.revise();
    whole.host.pass();
    whole.change(&[("SUMS", Some("by hand"))]);
    look_again(&whole);
    let files = [LEAD, OPS, ("a", "1"), ("b", "2"), ("SUMS", "11")];
    let (status, said) = whole.both(&files, &[]);
    let words = "whole on made-host: it changed SUMS by hand, which each lay writes anew";
    assert!(status == 0 && said.starts_with(words), "{said}");
    whole.ship(&files);
    let said = whole.host.pass();
    assert!(said.contains("both changed SUMS"), "{said}");
}

/// Release 2 has passed its checks with the campaign's file in it and waits for the driver.
#[test]
fn a_tree_behind_a_release_that_waits_is_told_that_it_waits_too() {
    let whole = driven();
    whole.publish(&["sign"]);
    let files = |b, c| [LEAD, OPS, ("a", "1"), ("b", b), ("c", c)];
    whole.ship(&files("1", "1"));
    whole.go();
    whole.change(&[("a", Some("mine"))]);
    whole.revise();
    whole.go();
    whole.ship(&files("2", "1"));
    for _ in 0..2 {
        whole.host.pass();
    }
    let next = files("2", "2");
    let (status, said) = whole.both(&next, &[]);
    let words = "whole on made-host: release 2 waits there with its own revision";
    assert!(status == 0 && said.starts_with(words), "{said}");
    whole.ship(&next);
    let said = whole.host.pass();
    assert!(said.contains("which stands in no directory"), "{said}");
    whole.publish(&["stop", "camp", "2", "3 holds all of it"]);
    assert_eq!(whole.both(&next, &[]), (0, "".into()));
    let said = whole.host.pass();
    assert!(said.contains("The files of release 3 in"), "{said}");
}

/// A join can name any number of files that each lay writes anew. Rejects a report that grows past what a publisher reads.
#[test]
fn a_long_list_of_files_that_each_lay_writes_anew_takes_no_report_past_its_bound() {
    let whole = Whole::new();
    script(&whole.host.dir.join("renew"), "echo anew >SUMS");
    let report = whole.host.dir.join("channel/hosts/made-host.json");
    whole.ship(&[LEAD, OPS, ("a", "1"), ("SUMS", "1")]);
    whole.host.pass();
    let state = whole.host.dir.join("store/state.json");
    let renewed = |names: usize| {
        let long = |n| format!("{n:0>100}");
        let names: Vec<_> = (0..names).map(long).chain(["SUMS".into()]).collect();
        whole.renew(&[("renewed", json!(names)), ("renew", "renew".into())]);
        // A host whose lines are the same reports every ten minutes.
        change(&state, |state| state["reported"] = Value::Null);
        whole.host.pass();
        let row = body_of(&report)["directories"][0]["renewed"].take();
        (fs::metadata(&report).unwrap().len(), row)
    };
    let (length, row) = renewed(20);
    assert!(length < 256 * 1024 && row.as_array().unwrap().len() == 21);
    let (length, row) = renewed(3000);
    assert!(length < 256 * 1024 && row.is_null(), "{length}: {row}");
    whole.change(&[("a", Some("mine"))]);
    look_again(&whole);
    let (status, said) = whole.both(&[LEAD, OPS, ("a", "2"), ("SUMS", "1")], &[]);
    assert!(
        status == 0 && said.contains("does not say which files each lay writes anew"),
        "{said}"
    );
}

fn body_of(file: &Path) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

/// A name says that the tree holds the change. The host judges that word by the file.
#[test]
fn a_tree_that_names_the_revision_and_lacks_its_change_is_told_so() {
    let whole = Whole::new();
    whole.ship(&[LEAD, OPS, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.change(&[("a", Some("mine"))]);
    let own = whole.revise();
    for _ in 0..2 {
        whole.host.pass();
    }
    for (body, lost) in [("1", true), ("mine", false), ("a third form", false)] {
        let files = [LEAD, OPS, ("a", body), ("b", "2")];
        let (status, said) = whole.both(&files, &[&own]);
        let words = "whole on made-host: this tree takes away what it changed in a,";
        assert_eq!(said.starts_with(words), lost, "{body}: {said}");
        assert!(status == 0 && said.is_empty() != lost, "{body}: {said}");
    }
    whole.ship_on(&[LEAD, OPS, ("a", "1"), ("b", "2")], &[&own]);
    let said = whole.host.pass();
    assert!(
        said.contains("takes the campaign's change away from a"),
        "{said}"
    );
}

/// The release is at fault here and not the campaign, so each campaign that has the file says it.
#[test]
fn a_tree_that_makes_a_directory_of_a_file_is_told_so_ahead_of_its_ship() {
    let whole = Whole::new();
    whole.ship(&[LEAD, OPS, ("a", "1")]);
    whole.host.pass();
    let files = [LEAD, OPS, ("a/x", "2")];
    let (status, said) = whole.both(&files, &[]);
    let words =
        "whole on made-host: this tree makes a directory of a, which is a file in release 1";
    assert!(status == 0 && said.starts_with(words), "{said}");
    whole.ship(&files);
    let said = whole.host.pass();
    assert!(
        said.contains("needs an earlier release without that file"),
        "{said}"
    );
}
