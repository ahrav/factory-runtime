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
        assert_eq!(whole.both(&files, &[&own]), (0, "".into()), "row {n}");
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
    // A host reads the laid files again after some minutes.
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| state["read_at"] = "".into());
    whole.host.pass();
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
