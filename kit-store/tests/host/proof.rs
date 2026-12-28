//! The faults that a proof on live hosts found: what `remove` leaves, a release that gives no tree, and why a tree stays.

use super::*;

/// Each path below DIR that is no directory, by its name behind the directory of its `leave`.
fn below(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_owned()];
    while let Some(dir) = open.pop() {
        for entry in fs::read_dir(dir).into_iter().flatten() {
            let path = entry.unwrap().path();
            match path.is_dir() {
                true => open.push(path),
                false => found.push(path.to_str().unwrap().to_owned()),
            }
        }
    }
    found
}

/// Rejects a `remove` that leaves its own records, one that deletes the former text of a campaign's file, and one that does not say
/// where that text is.
#[test]
fn a_removal_ends_its_records_and_names_the_former_texts_that_stay() {
    let whole = Whole::new();
    let records = whole.host.dir.join("state/store");
    whole.with(&[("a", "1")]);
    whole.host.pass();
    whole.host.top(&["leave", "whole", "camp"], 0);
    assert!(!below(&records).is_empty());
    let said = whole.host.top(&["remove"], 0);
    assert!(!records.exists() && !said.contains("stay in"), "{said}");
    assert!(!whole.host.dir.join("store").exists());

    let whole = Whole::new();
    let records = whole.host.dir.join("state/store");
    whole.has("kept", "mine");
    whole.with(&[("kept", "mine")]);
    whole.host.pass();
    whole.with(&[("kept", "2")]);
    whole.host.pass();
    let said = whole.host.top(&["remove"], 0);
    let left = below(&records);
    assert!(
        left.len() == 1 && left[0].ends_with("/former/kept"),
        "{left:?}"
    );
    assert_eq!(fs::read_to_string(&left[0]).unwrap(), "mine");
    let place = left[0].strip_suffix("/kept").unwrap();
    assert!(
        said.contains(&format!(
            "from ahead of the kit stay in {place}. The store reads"
        )),
        "{said}"
    );
}

/// Two stores of one login have the same last name and so one directory of records, and an earlier build left a record there too.
/// Rejects a `remove` that takes a record of the other store, and one that is silent on what names no store.
#[test]
fn a_removal_leaves_the_records_of_another_store_of_the_same_name() {
    let host = Host::new();
    let records = host.dir.join("state/store");
    let other = host.dir.join("other/store");
    let there = |words: &[&str]| {
        let mut command = host.command();
        command.args([
            "--no-units",
            "--top",
            other.to_str().unwrap(),
            "--host",
            "b",
        ]);
        let out = command.args(words).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        text(&out.stdout)
    };
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    host.ship("echo release one \"$@\"");
    script(&host.dir.join("work-b/tool"), "echo own");
    let file = host.dir.join("b.json");
    let join = json!({"campaign": "b", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "programs": {host.path("work-b/tool"): "bin/tool"}});
    fs::write(&file, join.to_string()).unwrap();
    there(&["setup", &host.path("channel.json"), file.to_str().unwrap()]);
    host.pass();
    there(&["leave", "b", "tool"]);
    let mine = below(&records);
    assert!(!mine.is_empty());
    let old = records.join("made.tool.2026-12-01T000000.000Z");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("selection.json"), "{}").unwrap();
    let said = host.top(&["remove"], 0);
    assert!(
        said.contains("1 records of a build before 0.3.12 stay in "),
        "{said}"
    );
    let mut left = [mine, below(&old)].concat();
    left.sort();
    let mut now = below(&records);
    now.sort();
    assert_eq!(now, left);
    fs::remove_dir_all(&old).unwrap();
    there(&["remove"]);
    assert!(!records.exists());
}

impl Host {
    /// Gives release N of KIT these bytes as its archive. The signature and the sum are right.
    fn forge(&self, kit: &str, n: u64, bytes: &[u8]) -> PathBuf {
        let place = format!("channel/{kit}/releases/{n}.json");
        let mut said = body(&self.dir.join(&place));
        let new = self.dir.join(format!("channel/{kit}/archives/new"));
        fs::write(&new, bytes).unwrap();
        let out = Command::new("sha256sum").arg(&new).output().unwrap();
        let sum = text(&out.stdout)[..64].to_owned();
        let archive = new.with_file_name(format!("{sum}.tar.zst"));
        fs::rename(new, &archive).unwrap();
        said["archive"] = sum.into();
        said["bytes"] = bytes.len().into();
        sign_at(self, &place, &said);
        archive
    }

    pub fn archive(&self, kit: &str, n: u64) -> PathBuf {
        let said = body(&self.dir.join(format!("channel/{kit}/releases/{n}.json")));
        let sum = said["archive"].as_str().unwrap();
        self.dir
            .join(format!("channel/{kit}/archives/{sum}.tar.zst"))
    }
}

/// The archive of release 2 ends in the middle, and that of release 3 holds another tree. Rejects a store that waits for either, one
/// that takes the other tree, and one that asks for the same bytes at each pass.
#[test]
fn a_release_that_gives_no_tree_fails_its_trial_at_the_first_host() {
    let fleet = Fleet::new();
    let one = fs::read(fleet.host.archive("tool", 1)).unwrap();
    for (n, why) in [
        (2, "is broken: its archive does not unpack: tar ended with "),
        (
            3,
            "is broken: its archive holds another tree, with the digest ",
        ),
    ] {
        fleet.ship(n, "h1 / *");
        let all = fs::read_dir(fleet.host.dir.join("channel/tool/releases")).unwrap();
        let all = all.map(|entry| entry.unwrap().path().file_stem().unwrap().to_owned());
        let number: u64 = all
            .map(|n| n.to_str().unwrap().parse().unwrap())
            .max()
            .unwrap();
        let whole = fs::read(fleet.host.archive("tool", number)).unwrap();
        let archive = fleet.host.forge(
            "tool",
            number,
            if n == 2 {
                &whole[..whole.len() / 2]
            } else {
                &one
            },
        );
        let said = fleet.pass(1);
        assert!(said.contains(&format!("Release {number} {why}")), "{said}");
        assert!(
            said.contains(&format!(
                "c1/tool: release {number} failed its trial here: Release {number} is broken"
            )),
            "{said}"
        );
        assert!(!said.contains("fault since"), "{said}");
        // The bytes are asked for once.
        if n == 2 {
            fs::remove_file(&archive).unwrap();
        }
        let said = fleet.pass(1);
        assert!(
            said.contains(&format!("Release {number} {why}")) && !said.contains("fault since"),
            "{said}"
        );
        assert_eq!(fleet.runs(), [1, 1, 1, 1, 1]);
        let said = fleet.advance();
        assert!(
            said.contains(&format!(
                "tool release {number} is stopped: h1: Release {number} is broken"
            )),
            "{said}"
        );
        fleet.round();
        assert_eq!(fleet.work(1, 1), "release 1 x");
    }
    fleet.ship(4, "h1 / *");
    fleet.pass(1);
    assert_eq!(fleet.work(1, 1), "release 4 x");
}

/// The files that the host makes to try its own `tar` stand beside those of the kit. Rejects one that takes the place of the archive.
#[test]
fn a_broken_release_is_known_whatever_the_name_of_its_kit() {
    let host = Host::bare();
    for kit in ["made", "control", "tree", "a"] {
        let store = host.path(&format!("store-{kit}"));
        let words = |words: &[&str]| {
            let mut command = host.command();
            command
                .args(["--no-units", "--top", &store, "--host", "h"])
                .args(words);
            let out = command.output().unwrap();
            text(&[out.stdout, out.stderr].concat())
        };
        script(&host.dir.join(format!("work-{kit}/tool")), "echo own");
        let file = host.dir.join(format!("{kit}.json"));
        let join = json!({"campaign": "c", "kit": kit, "contract": "v1", "checks": {"says": "says"},
            "programs": {host.path(&format!("work-{kit}/tool")): "bin/tool"}});
        fs::write(&file, join.to_string()).unwrap();
        for n in 1..=2 {
            let tree = host.dir.join(format!("tree-{kit}-{n}"));
            script(&tree.join("bin/tool"), &format!("echo release {n}"));
            let (channel, key) = (host.path("channel.json"), host.path("key"));
            host.ok(&[
                "ship",
                &channel,
                &key,
                kit,
                "v1",
                tree.to_str().unwrap(),
                "says",
            ]);
        }
        let bytes = fs::read(host.archive(kit, 2)).unwrap();
        host.forge(kit, 2, &bytes[..bytes.len() / 2]);
        let latest = format!("channel/{kit}/latest.json");
        fs::copy(
            host.dir.join(format!("channel/{kit}/releases/2.json")),
            host.dir.join(latest),
        )
        .unwrap();
        let said = words(&["setup", &host.path("channel.json"), file.to_str().unwrap()]);
        assert!(
            said.contains("Release 2 is broken: its archive does not unpack"),
            "{kit}: {said}"
        );
    }
}

/// What keeps the archive of release 2 from the host is in turn the channel, its rights, the disk of the host, and a host without
/// `zstd`. Rejects a store that takes one of these for a fault of the release, and one that does not try again.
#[test]
fn a_fault_of_the_road_or_the_host_stops_no_release() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    let archive = fleet.host.archive("tool", 2);
    let whole = fs::read(&archive).unwrap();
    let bin = fleet.host.dir.join("bin");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let pass = || {
        let store = fleet.host.path("store-1");
        let mut command = fleet.host.command();
        command
            .env("PATH", &path)
            .args(["--no-units", "--top", &store, "--host", "h1", "pass"]);
        command.output().unwrap();
        text(&fleet.on(1, &["status"]).stdout)
    };
    let real = text(
        &Command::new("sh")
            .args(["-c", "command -v tar"])
            .output()
            .unwrap()
            .stdout,
    );
    let full = format!("case \"$*\" in *' -xf '*) echo 'tar: No space left on device' >&2; exit 2 ;; esac; exec {real} \"$@\"");
    let ways: [(&str, &dyn Fn(), &str); 5] = [
        (
            "absent",
            &|| fs::remove_file(&archive).unwrap(),
            "the channel lacks the archive",
        ),
        (
            "other bytes",
            &|| fs::write(&archive, &whole[..9]).unwrap(),
            "the archive differs from the signed release",
        ),
        (
            "no right",
            &|| fs::set_permissions(&archive, Permissions::from_mode(0o000)).unwrap(),
            "ermission denied",
        ),
        (
            "full disk",
            &|| script(&bin.join("tar"), &full),
            "No space left on device",
        ),
        (
            "no zstd",
            &|| script(&bin.join("tar"), "echo 'zstd: Cannot exec' >&2; exit 2"),
            "zstd: Cannot exec",
        ),
    ];
    for (way, spoil, why) in ways {
        spoil();
        let said = pass();
        assert!(
            said.contains("release 2 did not arrive: ") && said.contains(why),
            "{way}: {said}"
        );
        assert!(
            said.contains("fault since") && !said.contains("is broken"),
            "{way}: {said}"
        );
        let said = fleet.advance();
        assert!(
            said.contains("tool release 2 waits at h1") && !said.contains("is stopped"),
            "{way}: {said}"
        );
        let _ = fs::remove_file(&archive);
        fs::write(&archive, &whole).unwrap();
        let _ = fs::remove_file(bin.join("tar"));
    }
    let said = pass();
    assert!(!said.contains("fault since"), "{said}");
    assert_eq!(fleet.work(1, 1), "release 2 x");
}

/// Twelve releases on trial at one host, each used ahead of the next. Rejects a cleanup that takes one to which a stop can lead back,
/// a `status` that is silent on a tree, and a store that holds them all once the last one stands.
#[test]
fn each_tree_that_stays_has_its_reason_and_goes_once_no_stop_leads_back_to_it() {
    let host = Host::new();
    without_links(&host);
    host.most(3);
    host.ship("echo release 1 \"$@\"");
    host.pass();
    let publish = |word: &str, words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[word, &channel, &key], words].concat())
    };
    publish("sign", &["tool"]);
    for n in 2..=12 {
        host.ship(&format!("echo release {n} \"$@\""));
        host.pass();
        assert_eq!(host.start(), format!("release {n} x"));
    }
    assert_eq!(host.releases(), 12);
    let said = host.pass();
    for n in 2..=11 {
        let why =
            format!("release {n} ran here on trial, and a stop of a later one can lead back to it");
        assert!(said.contains(&why), "{said}");
    }
    let trees = |said: &str| -> usize {
        let lines = said
            .lines()
            .filter_map(|line| line.strip_prefix("made/tool keeps "));
        lines
            .map(|line| line.split(':').next().unwrap().split(' ').count())
            .sum()
    };
    assert_eq!(trees(&said), 12, "{said}");
    // The report for the publisher has a limit, and it needs none of this.
    let sent = json_at(&host.dir.join("channel/hosts/made-host.json"));
    assert!(
        sent.get("kept").is_none() && sent["lines"].is_array(),
        "{sent}"
    );
    assert!(said.contains(": it is in use"), "{said}");
    publish("stop", &["tool", "12", "a doubt"]);
    host.pass();
    assert_eq!(host.start(), "release 11 x");
    for _ in 0..6 {
        host.start();
    }
    host.pass();
    assert!(publish("advance", &[]).contains("tool release 11 stands"));
    let said = host.pass();
    // The one in use, the stopped one, what ran ahead of the trials, and three more by the limit.
    assert_eq!((host.releases(), trees(&said)), (6, 6), "{said}");
    assert!(!said.contains("ran here on trial"), "{said}");
    host.ship("echo release 13 \"$@\"");
    host.pass();
    publish("stop", &["tool", "a doubt"]);
    host.pass();
    assert_eq!(host.start(), "release 11 x");
}

/// A file of the campaign differs from release 3, and release 2 gives no tree. Rejects a store that says at each try that it could
/// not read release 2, which no host ever laid.
#[test]
fn a_release_that_gives_no_tree_says_nothing_on_a_file_of_the_campaign() {
    let whole = Whole::new();
    for n in ["1", "2", "3"] {
        whole.with(&[("a", n)]);
    }
    let bytes = fs::read(whole.host.archive("camp", 2)).unwrap();
    whole.host.forge("camp", 2, &bytes[..bytes.len() / 2]);
    whole.has("a", "mine");
    let said = whole.host.pass();
    assert!(said.contains("both changed a"), "{said}");
    assert!(!said.contains("does not read now"), "{said}");
}
