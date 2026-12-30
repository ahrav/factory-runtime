//! What a pass costs in starts of `aws`, and that the list of read releases beside the key saves starts and changes no answer.

use super::gate::{ended, outcome};
use super::looked::lacks;
use super::*;
use std::time::Instant;

/// A made bucket with RELEASES releases of `tool` in each of CHANNELS channels. The last one stands at the host of its channel. The second
/// value names the files of the channels.
pub fn grown(releases: u64, channels: usize) -> (Fleet, String) {
    let (fleet, root) = limits::bucket(1000);
    let given = json_at(&fleet.host.dir.join("channel.json"));
    let (key, tree) = (fleet.host.path("key"), fleet.tool("one"));
    let ok = |words: &[&str]| {
        let out = fleet.cloud(words);
        assert!(out.status.success(), "{words:?}: {out:?}");
    };
    let mut files = Vec::new();
    for (host, name) in [("h1", "channel"), ("h2", "other")]
        .into_iter()
        .take(channels)
    {
        let (file, live) = (
            fleet.host.path(&format!("{name}.json")),
            root.join("made").join(name),
        );
        let mut own = given.clone();
        own["source"] = format!("s3://made/{name}").into();
        fs::write(&file, own.to_string()).unwrap();
        fs::create_dir_all(live.join("hosts")).unwrap();
        let join = |name| json!({"subscription": {"campaign": name, "kit": "tool"}});
        let joins = ["one", "two", "three"].map(join);
        let report = json!({"host": host, "at": ago(1), "lines": [], "key": "none", "frozen": null,
            "campaigns": joins});
        fs::write(live.join(format!("hosts/{host}.json")), report.to_string()).unwrap();
        ok(&["ship", &file, &key, "tool", "v1", &tree, "says"]);
        ok(&["sign", &file, &key, "tool"]);
        let mut last = body(&live.join("tool/releases/1.json"));
        for n in 2..=releases {
            last["release"]["generation"] = n.into();
            last["release"]["digest"] = format!("{n:064x}").into();
            last["archive"] = format!("{n:064x}").into();
            lay(&fleet, name, &format!("tool/releases/{n}"), &last);
        }
        lay(&fleet, name, "tool/latest", &last);
        let mut head = body(&live.join("head.json"));
        head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
        head["kits"]["tool"]["stands"] =
            json!({"generation": releases, "digest": last["release"]["digest"]});
        lay(&fleet, name, "head", &head);
        files.push(file);
    }
    let bin = fleet.host.dir.join("bin");
    fs::rename(bin.join("aws"), bin.join("real")).unwrap();
    hook(&fleet, "");
    (fleet, files.join(","))
}

/// Signs BODY as the object NAME of CHANNEL in the made bucket.
fn lay(fleet: &Fleet, channel: &str, name: &str, body: &Value) {
    let place = format!("s3/made/{channel}/{name}.json");
    sign_at(&fleet.host, &place, body);
}

/// Counts each start of `aws` from here on, and runs ACT ahead of it. A limit on the files of its caller ends here.
pub fn hook(fleet: &Fleet, act: &str) {
    let count = "ulimit -S -f unlimited; echo \"$*\" >> \"$MADE_S3/calls\"";
    let run = "exec \"${0%/*}/real\" \"$@\"";
    script(
        &fleet.host.dir.join("bin/aws"),
        &format!("{count}\n{act}\n{run}"),
    );
}

/// The answer of the call WORDS and its starts of `aws`.
fn counted(fleet: &Fleet, words: &[&str]) -> (Output, usize) {
    let calls = fleet.host.dir.join("s3/calls");
    fs::write(&calls, "").unwrap();
    let out = fleet.cloud(words);
    (out, fs::read_to_string(calls).unwrap().lines().count())
}

fn gate(fleet: &Fleet, files: &str, more: &[&str]) -> (Output, usize) {
    let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
    counted(fleet, &[&["gate", &inbox, files, &key], more].concat())
}

fn hand(fleet: &Fleet, name: &str) -> PathBuf {
    fleet.hand_in("tool", &fleet.tool(name), "says", &["--stages", "h1 / *"])
}

/// The calls of `aws` and the seconds of each kind of publishing call, with RELEASES releases in each of CHANNELS channels.
fn costs(releases: u64, channels: usize) -> Vec<(&'static str, usize, f64)> {
    let (fleet, files) = grown(releases, channels);
    let costs = std::cell::RefCell::new(Vec::new());
    let timed = |what: &'static str, act: &dyn Fn() -> (Output, usize)| {
        let begun = Instant::now();
        let (out, calls) = act();
        assert!(out.status.success(), "{what}: {out:?}");
        costs
            .borrow_mut()
            .push((what, calls, begun.elapsed().as_secs_f64()));
    };
    timed(IDLE, &|| gate(&fleet, &files, &[]));
    for what in [FIRST, "a pass that ships"] {
        let place = hand(&fleet, &what.replace(' ', "-"));
        timed(what, &|| gate(&fleet, &files, &[]));
        ended(&place, "shipped", "");
    }
    let (key, tree) = (fleet.host.path("key"), fleet.tool("hand"));
    let words = ["ship", &files, &key, "tool", "v1", &tree, "says"];
    let words = [&words[..], &["says so", "--stages", "h1 / *"]].concat();
    timed("`ship` by hand", &|| counted(&fleet, &words));
    let place = hand(&fleet, "refused");
    let check = refuses_behind_the_upload(&fleet);
    timed("a candidate that is refused behind its upload", &|| {
        gate(&fleet, &files, &["--check", &check])
    });
    ended(&place, "refused", "may-ship refuses it");
    // An approval counts from a time behind the last release.
    std::thread::sleep(Duration::from_secs(1));
    let tree = fleet.tool("approved");
    fleet.expect(&[["h1", "one", SINCE, "tool", &tree, &ago(0)]]);
    let words = ["--expected", &fleet.host.path("expected")];
    let each = |words: &[&str]| {
        for file in files.split(',') {
            ok(&fleet, &[&[words[0], file, &key], &words[1..]].concat());
        }
    };
    each(&["freeze", "a bad week"]);
    gate(&fleet, &files, &words);
    timed("an approved tree waits", &|| gate(&fleet, &files, &words));
    each(&["lift"]);
    timed("an approved tree ships", &|| gate(&fleet, &files, &words));
    let head = body(&fleet.host.dir.join("s3/made/channel/head.json"));
    let last = &head["kits"]["tool"]["staged"]["release"]["generation"];
    assert!(last.as_u64() >= Some(releases + 4), "{head}");
    costs.into_inner()
}

const IDLE: &str = "a pass without a candidate";
const FIRST: &str = "the first pass that ships";
const SINCE: &str = "2026-12-25T00:00Z";

/// A check that lets a candidate go up and refuses it then.
fn refuses_behind_the_upload(fleet: &Fleet) -> String {
    let [check, asked] = ["may-ship", "asked"].map(|name| fleet.host.path(name));
    let _ = fs::remove_dir(&asked);
    script(
        Path::new(&check),
        &format!("mkdir {asked} || {{ echo no; exit 1; }}"),
    );
    check
}

#[track_caller]
fn ok(fleet: &Fleet, words: &[&str]) {
    let out = fleet.cloud(words);
    assert!(out.status.success(), "{words:?}: {out:?}");
}

/// Prints the table of docs/decisions/475-the-cost-of-a-pass.md:
/// `cargo test -p kit-store --test host cost::table -- --ignored --nocapture`.
#[test]
#[ignore = "it measures and rejects nothing"]
fn table() {
    for (channels, releases) in [1, 2]
        .into_iter()
        .flat_map(|c| [1, 50, 200, 1000].map(|n| (c, n)))
    {
        for (what, calls, seconds) in costs(releases, channels) {
            println!("{channels} | {releases} | {what} | {calls} | {seconds:.1} s");
        }
    }
}

/// Rejects a publisher that reads each release again. That took three calls for each release and channel, and more for an approved tree.
#[test]
fn the_calls_of_a_pass_stay_level_as_releases_add_up() {
    for channels in [1, 2] {
        let [few, many] = [20, 200].map(|releases| costs(releases, channels));
        for ((what, few, _), (_, many, _)) in few.into_iter().zip(many) {
            let most = match what {
                IDLE => 3 * channels,
                // This one reads each release once.
                FIRST => few + 180 * channels,
                _ => few,
            };
            assert!(
                many <= most,
                "{channels} channels, {what}: {few} and {many}"
            );
        }
    }
}

/// Ships one more release by a pass, which then knows the tree of each release up to it.
fn learn(fleet: &Fleet, files: &str) -> usize {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    let place = hand(fleet, &format!("next-{next}"));
    let (out, calls) = gate(fleet, files, &[]);
    assert!(out.status.success(), "{out:?}");
    ended(&place, "shipped", "");
    calls
}

/// The files with the trees of the read releases.
fn lists(fleet: &Fleet) -> Vec<PathBuf> {
    let files = fs::read_dir(&fleet.host.dir).unwrap().flatten();
    let files = files.map(|file| file.path());
    let mut own: Vec<_> = files
        .filter(|file| file.to_str().unwrap().contains("/key.trees."))
        .collect();
    own.sort();
    own
}

/// Lays release N of CHANNEL with TREE, withdrawn at AT.
fn withdrawn(fleet: &Fleet, channel: &str, n: u64, tree: &str, at: &str) {
    let digest = fleet.host.ok(&["digest", tree]);
    let place = format!("s3/made/{channel}/tool/releases/{n}.json");
    let mut own = body(&fleet.host.dir.join(place));
    own["release"]["digest"] = digest.trim().into();
    own["withdrawn"] = json!({"at": at, "why": "a secret"});
    lay(fleet, channel, &format!("tool/releases/{n}"), &own);
}

/// The answer of the gate on TREE, which release 5 has and which was withdrawn.
#[track_caller]
fn finds_release_5(fleet: &Fleet, files: &str, tree: &str) {
    let place = fleet.hand_in("tool", tree, "says", &["--stages", "h1 / *"]);
    let (out, _) = gate(fleet, files, &[]);
    assert!(out.status.success(), "{out:?}");
    ended(
        &place,
        "refused",
        "release 5 has this tree and was withdrawn",
    );
}

/// The file approves the tree of an earlier release, or of the last one, which was stopped. Each pass looks for it from the last release
/// back. Rejects a listing that costs more calls than it saves.
#[test]
fn a_look_for_an_approved_tree_makes_no_more_calls_than_one_that_knows_no_release() {
    let (fleet, files) = grown(8, 1);
    learn(&fleet, &files);
    let key = fleet.host.path("key");
    ok(&fleet, &["stop", &files, &key, "tool", "9", "a doubt"]);
    let list = lists(&fleet).remove(0);
    let kept = fs::read(&list).unwrap();
    let words = ["--expected", &fleet.host.path("expected")];
    let reads = |rows: &[[&str; 6]]| {
        fleet.expect(rows);
        let (out, knows) = gate(&fleet, &files, &words);
        fs::remove_file(&list).unwrap();
        let (bare, knows_none) = gate(&fleet, &files, &words);
        fs::write(&list, &kept).unwrap();
        assert_eq!((out.status, out.stderr), (bare.status, bare.stderr));
        assert!(knows <= knows_none, "{rows:?}: {knows} and {knows_none}");
        knows_none
    };
    let row = |campaign, tree| ["h1", campaign, SINCE, "tool", tree, SINCE];
    let trees = &json_at(&list)["kits"]["tool"];
    let tree = |n: usize| trees[n.to_string()][1].as_str().unwrap();
    for n in [2, 3, 4, 5, 6, 7, 9] {
        assert_eq!(reads(&[row("one", tree(n))]), 6 + 10 - n);
    }
    // The first two rows have read the releases 9 and 8, so a listing saves the third one nothing.
    let rows = [row("one", tree(9)), row("two", "-"), row("three", tree(7))];
    assert_eq!(reads(&rows), 6 + 3);
}

/// Release 21 alone has the tree and the archive of the candidate, and three later ones follow it. Rejects a look that passes over it: the
/// refusal would take the archive of release 21 out of the channel.
#[test]
fn a_refused_candidate_costs_an_old_release_of_its_tree_no_archive() {
    let (fleet, files) = grown(20, 1);
    let place = hand(&fleet, "twin");
    gate(&fleet, &files, &[]);
    ended(&place, "shipped", "");
    for _ in 0..3 {
        learn(&fleet, &files);
    }
    let live = fleet.host.dir.join("s3/made/channel/tool");
    let place = hand(&fleet, "twin");
    let check = refuses_behind_the_upload(&fleet);
    gate(&fleet, &files, &["--check", &check]);
    ended(&place, "refused", "may-ship refuses it");
    let sum = body(&live.join("releases/21.json"))["archive"].clone();
    let archive = format!("archives/{}.tar.zst", sum.as_str().unwrap());
    assert!(live.join(archive).exists());
    assert_eq!(fs::read_dir(live.join("archives")).unwrap().count(), 5);
}

/// Release 5 has the tree and is withdrawn while the archive goes up, so behind the last listing. Rejects a gate that signs the tree.
#[test]
fn a_withdrawal_between_the_listing_and_the_signature_counts() {
    let (fleet, files) = grown(20, 1);
    let tree = fleet.tool("twin");
    let digest = fleet.host.ok(&["digest", &tree]);
    let place = "tool/releases/5";
    let mut own = body(&fleet.host.dir.join(format!("s3/made/channel/{place}.json")));
    own["release"]["digest"] = digest.trim().into();
    lay(&fleet, "channel", place, &own);
    learn(&fleet, &files);
    let key = fleet.host.path("key");
    let roles = concat!(env!("CARGO_MANIFEST_DIR"), "/two-roles.sh");
    let act = format!(
        "case \"$*\" in *\"s3 cp\"*archives*) {roles} {PROGRAM} withdraw {files} {key} tool 5 'a secret' >&2 || exit 1\n\
         echo went >> \"$MADE_S3/went\" ;; esac"
    );
    hook(&fleet, &act);
    let place = hand(&fleet, "twin");
    gate(&fleet, &files, &[]);
    ended(
        &place,
        "refused",
        "release 5 has this tree and was withdrawn",
    );
    assert!(fleet.host.dir.join("s3/went").exists());
}

/// Rejects a look that goes by the number of a release alone, and one that takes a record in the place of another for a known one.
#[test]
fn another_record_under_an_old_number_is_read() {
    let (fleet, files) = grown(20, 1);
    learn(&fleet, &files);
    let tree = fleet.tool("twin");
    withdrawn(&fleet, "channel", 5, &tree, &ago(-60));
    finds_release_5(&fleet, &files, &tree);
    // `owed` ends at a number that holds another release, since that place can have had the approved tree.
    let live = fleet.host.dir.join("s3/made/channel/tool/releases");
    let own = fs::read(live.join("7.json")).unwrap();
    fs::copy(live.join("9.json"), live.join("7.json")).unwrap();
    learn(&fleet, &files);
    std::thread::sleep(Duration::from_secs(1));
    let tree = fleet.tool("approved");
    fleet.expect(&[["h1", "one", SINCE, "tool", &tree, &ago(0)]]);
    let words = ["--expected", &fleet.host.path("expected")];
    let (out, _) = gate(&fleet, &files, &words);
    let said = text(&[out.stdout, out.stderr].concat());
    assert!(
        said.contains("releases/7 holds release 9") && !said.contains("shipped"),
        "{said}"
    );
    fs::write(live.join("7.json"), own).unwrap();
    let (out, _) = gate(&fleet, &files, &words);
    let said = text(&out.stdout);
    assert!(said.contains(": shipped as release 23"), "{out:?}");
}

/// Each list here says that release 5 has another tree. Rejects a gate that believes the list of another channel or of another key, and
/// one that ends at a list which is broken or closed.
#[test]
fn a_list_that_is_broken_closed_or_of_another_channel_or_key_changes_no_answer() {
    let (fleet, files) = grown(20, 1);
    let tree = fleet.tool("twin");
    withdrawn(&fleet, "channel", 5, &tree, &ago(-60));
    learn(&fleet, &files);
    let list = lists(&fleet).remove(0);
    let good = json_at(&list);
    let whole = |list: &Path| {
        let mode = list.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let now = json_at(list);
        assert_eq!(
            (&now["source"], &now["key"]),
            (&good["source"], &good["key"])
        );
        assert_eq!(now["kits"]["tool"]["5"], good["kits"]["tool"]["5"]);
    };
    whole(&list);
    let other = "0".repeat(64);
    for how in ["broken", "closed", "source", "key"] {
        let mut lies = good.clone();
        lies["kits"]["tool"]["5"][1] = other.as_str().into();
        if good[how].is_string() {
            lies[how] = other.as_str().into();
        }
        let text = lies.to_string();
        let end = if how == "broken" {
            text.len() / 2
        } else {
            text.len()
        };
        fs::write(&list, &text[..end]).unwrap();
        if how == "closed" {
            fs::set_permissions(&list, Permissions::from_mode(0o000)).unwrap();
        }
        finds_release_5(&fleet, &files, &tree);
        whole(&list);
    }
    // A list that is gone is made again.
    fs::remove_file(&list).unwrap();
    finds_release_5(&fleet, &files, &tree);
    whole(&list);
}

/// Rejects a look that takes the first page for the whole listing, one that ends at 2,000 releases, and a gate that ends at a listing which
/// breaks off.
#[test]
fn a_listing_in_pages_is_read_whole_and_one_that_breaks_off_costs_reads_alone() {
    let (fleet, files) = grown(20, 1);
    let tree = fleet.tool("twin");
    withdrawn(&fleet, "channel", 5, &tree, &ago(-60));
    learn(&fleet, &files);
    let level = learn(&fleet, &files);
    fs::write(fleet.host.dir.join("s3/page"), "7").unwrap();
    // Three looks, each with four pages for one.
    assert_eq!(learn(&fleet, &files), level + 9);
    finds_release_5(&fleet, &files, &tree);
    hook(
        &fleet,
        "case \"$*\" in *list-objects-v2*tool/releases/*) echo '{\"IsTruncated\": true}'; exit ;; esac",
    );
    finds_release_5(&fleet, &files, &tree);
    assert!(learn(&fleet, &files) > level + 60);
    let (fleet, files) = grown(2100, 1);
    learn(&fleet, &files);
    assert_eq!(learn(&fleet, &files), level + 6);
}

/// A limit on the length of a file kills the gate in the middle of the write of its list, with none there and with one. Rejects a write in
/// the place of the last list, a second shipment, and an unfinished copy that stays.
#[test]
fn a_gate_that_is_killed_in_the_write_of_its_list_ships_once_and_leaves_no_copy() {
    let (fleet, files) = grown(200, 1);
    let bin = fleet.host.path("bin");
    let path = format!("{bin}:{}", std::env::var("PATH").unwrap());
    let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
    for (at, name) in ["none", "one"].into_iter().enumerate() {
        let before: Vec<_> = lists(&fleet).iter().map(|f| fs::read(f).unwrap()).collect();
        assert_eq!(before.len(), at);
        let place = hand(&fleet, name);
        let limit = "ulimit -S -f 8; ulimit -S -c 0; exec \"$@\"";
        let mut command = Command::new("sh");
        command
            .args(["-c", limit, "sh", PROGRAM, "gate", &inbox, &files, &key])
            .env("PATH", &path)
            .env("MADE_S3", fleet.host.dir.join("s3"))
            .env("MADE_HOLD", "none")
            .env("MADE_RACE", "none");
        let out = command.output().unwrap();
        // SIGXFSZ
        assert_eq!(out.status.signal(), Some(25), "{out:?}");
        let copies = || {
            let files = fs::read_dir(&fleet.host.dir).unwrap().flatten();
            let names = files.map(|file| file.file_name().into_string().unwrap());
            names.filter(|name| name.starts_with(".key.trees.")).count()
        };
        assert_eq!(copies(), 1);
        let now: Vec<_> = lists(&fleet).iter().map(|f| fs::read(f).unwrap()).collect();
        assert!(now == before);
        let (out, _) = gate(&fleet, &files, &[]);
        assert!(out.status.success(), "{out:?}");
        ended(&place, "shipped", "");
        assert_eq!(outcome(&place)["releases"]["s3://made/channel"], 201 + at);
        assert_eq!((copies(), lists(&fleet).len()), (0, 1));
        json_at(&lists(&fleet)[0]);
    }
}

/// Release 5 of the second channel alone has the tree. Rejects one list for two channels, and a list for a channel that starts no `aws`.
#[test]
fn each_channel_has_a_list_of_its_own() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    assert!(lists(&fleet).is_empty());
    let (fleet, files) = grown(20, 2);
    let tree = fleet.tool("twin");
    withdrawn(&fleet, "other", 5, &tree, &ago(-60));
    learn(&fleet, &files);
    let own = lists(&fleet);
    let mut sources: Vec<_> = own.iter().map(|f| json_at(f)["source"].clone()).collect();
    sources.sort_by_key(Value::to_string);
    assert_eq!(sources, ["s3://made/channel", "s3://made/other"]);
    finds_release_5(&fleet, &files, &tree);
    // Each lies in the place of the other.
    let aside = fleet.host.dir.join("aside");
    fs::rename(&own[0], &aside).unwrap();
    fs::rename(&own[1], &own[0]).unwrap();
    fs::rename(&aside, &own[1]).unwrap();
    finds_release_5(&fleet, &files, &tree);
}

/// A recovery on another machine signs the releases anew while a pass of this one clears up its upload, and the head is still by the old
/// key. Rejects a pass that takes a release for its own by the number, and one that notes a release of another publisher as read.
#[test]
fn a_release_that_another_publisher_signed_anew_is_seen_at_each_pass() {
    let (fleet, files) = grown(20, 1);
    learn(&fleet, &files);
    let root = fleet.host.dir.join("s3");
    let live = root.join("made/channel/tool/releases");
    let copy = |from: &Path, to: &Path| {
        let done = Command::new("cp").arg("-a").arg(from).arg(to).status();
        assert!(done.unwrap().success());
    };
    let (kept, named) = (root.join("kept"), root.join("named"));
    copy(&root.join("made/channel"), &kept);
    copy(Path::new(&files), &named);
    let next = fleet.host.path("next");
    ok(&fleet, &["key", &next]);
    ok(&fleet, &["rotate", &files, &next, "--lost"]);
    fs::rename(&live, root.join("next")).unwrap();
    fs::remove_dir_all(root.join("made/channel")).unwrap();
    copy(&kept, &root.join("made/channel"));
    copy(&named, Path::new(&files));
    let swap = "case \"$*\" in *\"s3 cp\"*archives*) cp \"$MADE_S3\"/next/* \"$MADE_S3/made/channel/tool/releases/\" ;; esac";
    hook(&fleet, swap);
    let place = hand(&fleet, "refused");
    let check = refuses_behind_the_upload(&fleet);
    for _ in 0..2 {
        gate(&fleet, &files, &["--check", &check]);
        ended(
            &place,
            "waits",
            "of tool, so another publisher works in this channel",
        );
    }
}

/// The new key gets the name of the old one, and its list stands there still. Rejects a publisher that goes on by it.
#[test]
fn a_change_of_the_key_costs_one_more_read_of_each_release() {
    let (fleet, files) = grown(20, 1);
    let tree = fleet.tool("twin");
    withdrawn(&fleet, "channel", 5, &tree, &ago(-60));
    learn(&fleet, &files);
    let level = learn(&fleet, &files);
    let next = fleet.host.path("next");
    ok(&fleet, &["key", &next]);
    ok(
        &fleet,
        &[
            "rotate",
            &files,
            &fleet.host.path("key"),
            &next,
            "--gone",
            "h1",
            "--why",
            "it is away",
        ],
    );
    let own = fs::read_dir(&fleet.host.dir).unwrap().flatten();
    for file in own.map(|file| file.path()) {
        let name = file.file_name().unwrap().to_str().unwrap();
        if let Some(rest) = name.strip_prefix("next") {
            fs::rename(&file, file.with_file_name(format!("key{rest}"))).unwrap();
        }
    }
    let first = learn(&fleet, &files);
    assert!(first > level + 20, "{first} and {level}");
    assert_eq!(learn(&fleet, &files), level);
    finds_release_5(&fleet, &files, &tree);
}

/// Release 9 does not answer the first look. Rejects a look that then forgets each release that it read.
#[test]
fn a_look_that_breaks_off_keeps_what_it_read() {
    let (fleet, files) = grown(20, 1);
    let away = fleet.host.dir.join("s3/away");
    fs::write(&away, "releases/9.json").unwrap();
    let place = hand(&fleet, "late");
    gate(&fleet, &files, &[]);
    ended(&place, "waits", "Timeout");
    fs::remove_file(away).unwrap();
    let (_, calls) = gate(&fleet, &files, &[]);
    ended(&place, "shipped", "");
    assert_eq!(calls, learn(&fleet, &files) + 1);
}

/// A channel in a made bucket with release 1 of `tool`, which stands at h1. `calls` has each start of `aws`.
pub struct Bucket {
    pub fleet: Fleet,
    pub root: PathBuf,
}

impl Bucket {
    pub fn new() -> Bucket {
        let (fleet, root) = limits::bucket(1000);
        fs::remove_dir_all(fleet.host.dir.join("channel")).unwrap();
        std::os::unix::fs::symlink(root.join("made/channel"), fleet.host.dir.join("channel"))
            .unwrap();
        let bin = fleet.host.dir.join("bin");
        fs::rename(bin.join("aws"), bin.join("real")).unwrap();
        hook(&fleet, "");
        let [channel, key, join] =
            ["channel.json", "key", "c1.json"].map(|name| fleet.host.path(name));
        let own = fleet.host.dir.join("work-1/tool");
        script(&own, "echo own \"$@\"");
        let body = json!({"campaign": "c1", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
            "programs": {own.to_str().unwrap(): "bin/tool"}});
        fs::write(&join, body.to_string()).unwrap();
        let tree = fleet.tool("one");
        let bucket = Bucket { fleet, root };
        bucket.ok(&["ship", &channel, &key, "tool", "v1", &tree, "says"]);
        bucket.ok(&["sign", &channel, &key, "tool"]);
        bucket.on(&["setup", &channel, &join]);
        bucket
    }

    pub fn ok(&self, words: &[&str]) -> String {
        let out = self.fleet.cloud(words);
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    }

    pub fn on(&self, words: &[&str]) {
        let store = self.fleet.host.path("store-1");
        let top = ["--no-units", "--top", &store, "--host", "h1"];
        self.ok(&[&top[..], words].concat());
    }

    pub fn component(&self, name: &str) -> direct::Made {
        let mut said = direct::said(2);
        said["targets"]["hosts"] = json!({"h1": ["c1"]});
        said["build"] = format!("build of {name}").into();
        self.fleet.component("tool", name, &said)
    }

    /// The next release is shipped and waits. The answer is its number and the calls of that `ship`.
    pub fn ships(&self, name: &str) -> (String, String) {
        self.on(&["pass"]);
        let made = self.component(name);
        let passed = self
            .fleet
            .pass_of(&text(&self.fleet.cloud(&made.words()).stdout));
        let calls = self.fleet.host.dir.join("s3/calls");
        fs::write(&calls, "").unwrap();
        self.ok(&made.with(&passed.each_ref().map(String::as_str)).words());
        let n = &self.fleet.row_of("tool")["direct"]["installs"]["release"]["generation"];
        (n.to_string(), fs::read_to_string(&calls).unwrap())
    }

    pub fn stops(&self, n: &str) {
        let [channel, key] = ["channel.json", "key"].map(|name| self.fleet.host.path(name));
        self.ok(&["stop", &channel, &key, "tool", n, "it loses rows"]);
    }
}

/// As the tree accumulates stopped releases, each `ship --direct` reads each stopped release record at most twice.
#[test]
fn a_direct_release_reads_the_record_of_each_stopped_one_once_for_its_tree() {
    let bucket = Bucket::new();
    let mut stopped = Vec::new();
    for name in ["two", "three", "four", "five"] {
        let (n, all) = bucket.ships(name);
        for n in &stopped {
            let reads = all.matches(&format!("tool/releases/{n}.json")).count();
            assert!(reads <= 2, "release {n} is read {reads} times: {all}");
        }
        let words = all.matches("tool/stood/1.json").count();
        assert!(
            words <= 3,
            "the word on release 1 is read {words} times: {all}"
        );
        bucket.stops(&n);
        stopped.push(n);
    }
}

/// The one `stop` of BUCKET has a time ten minutes ahead of this clock. The head names a release beside it that stood until a `stop`, whose word keeps stops too.
pub fn stopped_ahead(bucket: &Bucket) {
    let fleet = &bucket.fleet;
    let mut head = body(&bucket.root.join("made/channel/head.json"));
    let row = &mut head["kits"]["tool"];
    let mut stops: Vec<_> = row["stops"].take().as_array().cloned().unwrap_or_default();
    stops.extend(Some(row["back"].take()).filter(Value::is_object));
    assert_eq!(stops.len(), 1, "{stops:?}");
    stops[0]["at"] = ago(-10).trim().into();
    let mut stood = stops[0].clone();
    stood["of"] = 9.into();
    stood["at"] = ago(10).trim().into();
    stood["why"] = "after it stood: it loses rows".into();
    stops.push(stood);
    row["stops"] = json!(stops);
    row.as_object_mut().unwrap().remove("back");
    head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
    lay(fleet, "channel", "head", &head);
}

/// The clock of the machine that stopped release 2 is ten minutes ahead, and the bucket gives no answer to one read of what names that stop. Rejects a text for
/// both roles by a list of the stops that lacks this one.
#[test]
fn a_stop_whose_record_the_channel_did_not_give_is_no_missing_stop() {
    let bucket = Bucket::new();
    let fleet = &bucket.fleet;
    let (n, _) = bucket.ships("two");
    bucket.stops(&n);
    stopped_ahead(&bucket);
    let again = bucket.component("two");
    for record in [format!("releases/{n}"), "stood/1".into(), "stood/9".into()] {
        let once = fleet.host.path(&record.replace('/', "-"));
        let read = format!("*{record}.json*) [ -e '{once}' ] || {{ : > '{once}'; echo 'made fault' >&2; exit 1; }}");
        hook(fleet, &format!("case \"$*\" in {read} ;; esac"));
        let out = fleet.cloud(&again.words());
        assert!(Path::new(&once).exists(), "{out:?}");
        lacks(&out, "made fault");
        lacks(&fleet.cloud(&again.words()), "has the time");
    }
}

/// The machine that stopped release 2 has a clock ten minutes ahead, and the record of release 2 names no tree any more. The same tree gets no text for the two roles
/// ahead of that time, since that `stop` would end it.
#[test]
fn a_stop_ahead_of_the_clock_whose_tree_nothing_names_holds_the_next_ship() {
    for text in [Some(""), Some("{"), None] {
        let bucket = Bucket::new();
        let (n, _) = bucket.ships("two");
        bucket.stops(&n);
        stopped_ahead(&bucket);
        let record = bucket
            .root
            .join(format!("made/channel/tool/releases/{n}.json"));
        match text {
            Some(text) => fs::write(&record, text).unwrap(),
            None => fs::remove_file(&record).unwrap(),
        }
        let out = bucket.fleet.cloud(&bucket.component("two").words());
        lacks(&out, "whose tree nothing names any more, in ");
        lacks(&out, "has the time");
    }
}

/// The record of release 2 does not read. A call asks for it once, whatever it has to decide by it.
#[test]
fn a_record_that_does_not_read_is_asked_once_by_a_call() {
    let bucket = Bucket::new();
    let (n, _) = bucket.ships("bad");
    bucket.stops(&n);
    let asks = || {
        hook(&bucket.fleet, "");
        fs::write(bucket.root.join("calls"), "").unwrap();
        let cure = bucket.component("cure");
        bucket.fleet.cloud(&cure.words());
        let calls = fs::read_to_string(bucket.root.join("calls")).unwrap();
        calls.matches(&format!("tool/releases/{n}.json")).count()
    };
    let whole = asks();
    let away = bucket.root.join("away");
    fs::write(&away, format!("tool/releases/{n}.json")).unwrap();
    assert_eq!((whole, asks()), (1, 1));
}

/// The word on the release that stands is shut for good. The call that needs it names it, since the keeper of the channel has to open it.
#[test]
fn a_word_that_is_shut_is_named() {
    let bucket = Bucket::new();
    hook(
        &bucket.fleet,
        "case \"$*\" in *tool/stood/1.json*) echo 'AccessDenied: a made one' >&2; exit 254 ;; esac",
    );
    let out = bucket.fleet.cloud(&bucket.component("two").words());
    lacks(&out, "s3://made/channel/tool/stood/1.json: ");
}

/// The record of a release that a `stop` ended is shut for good. Its cure goes out once the word on a later release names the tree of that `stop`. Ahead of that the
/// call names the record and who repairs it.
#[test]
fn an_old_record_that_is_shut_holds_up_no_cure_where_a_word_names_its_tree() {
    let bucket = Bucket::new();
    let [channel, key] = ["channel.json", "key"].map(|name| bucket.fleet.host.path(name));
    let (n, _) = bucket.ships("bad");
    bucket.stops(&n);
    let shut = format!(
        "case \"$*\" in *releases/{n}.json*) echo 'AccessDenied: a made one' >&2; exit 254 ;; esac"
    );
    // The cure goes behind release 1, and then behind `next`.
    let asks = |behind: Option<&str>| {
        let mut said = direct::said(2);
        said["targets"]["hosts"] = json!({"h1": ["c1"]});
        if let Some(name) = behind {
            said["recovery"] = json!({"build": format!("build of {name}"), "speaks": 2, "hears": [1, 2], "reads": [1, 2]});
        }
        let cure = bucket.fleet.component("tool", "cure", &said);
        hook(&bucket.fleet, &shut);
        let out = bucket.fleet.cloud(&cure.words());
        hook(&bucket.fleet, "");
        out
    };
    let out = asks(None);
    lacks(&out, &format!("tool/releases/{n}.json: "));
    lacks(
        &out,
        "until the keeper of the channel has repaired that record",
    );
    let (next, _) = bucket.ships("next");
    for _ in 0..2 {
        change(&bucket.fleet.host.dir.join("store-1/state.json"), |state| {
            state["reported"] = Value::Null
        });
        bucket.on(&["pass"]);
    }
    let words = [
        "activate",
        &channel,
        &key,
        "tool",
        &next,
        "a made reason",
        "--behind",
        "h1 it is off",
    ];
    let asked = bucket.fleet.cloud(&words);
    assert!(!asked.stdout.is_empty(), "{asked:?}");
    let passed = bucket.fleet.pass_of(&text(&asked.stdout));
    let passed: Vec<_> = passed.iter().map(String::as_str).collect();
    bucket.ok(&[&words[..], &passed].concat());
    bucket.on(&["pass"]);
    let out = asks(Some("next"));
    assert!(text(&out.stdout).contains("ship --direct tool"), "{out:?}");
}

/// Campaigns joined through `Camp` share one host and subscribe to the `camp` kit.
struct Camp {
    bucket: Bucket,
}

impl Camp {
    fn new() -> Camp {
        let (fleet, root) = limits::bucket(1000);
        let bin = fleet.host.dir.join("bin");
        fs::rename(bin.join("aws"), bin.join("real")).unwrap();
        hook(&fleet, "");
        let camp = Camp {
            bucket: Bucket { fleet, root },
        };
        camp.bucket.on(&["setup", &camp.path("channel.json")]);
        camp
    }

    fn begins(&self, signed: bool) {
        self.ship("1", &[]);
        if signed {
            self.publish(&["sign", "camp"]);
        }
    }

    fn path(&self, name: &str) -> String {
        self.bucket.fleet.host.path(name)
    }

    fn publish(&self, words: &[&str]) {
        let [channel, key] = ["channel.json", "key"].map(|name| self.path(name));
        self.bucket
            .ok(&[&[words[0], &channel, &key][..], &words[1..]].concat());
    }

    fn ship(&self, page: &str, more: &[&str]) {
        let tree = PathBuf::from(self.path(&format!("release-{page}")));
        script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/page\"");
        fs::write(tree.join("page"), page).unwrap();
        fs::write(tree.join("lead"), "theirs").unwrap();
        open_all(&tree);
        let words = ["ship", "camp", "v1", tree.to_str().unwrap(), "reads"];
        self.publish(&[&words[..], more].concat());
    }

    fn joins(&self, name: &str) {
        directory(self.path(name)).unwrap();
        let join = json!({"campaign": name, "kit": "camp", "contract": "v1", "checks": {"reads": null},
            "tree": self.path(name)});
        let file = self.path(&format!("{name}.json"));
        fs::write(&file, join.to_string()).unwrap();
        self.bucket.on(&["join", &file]);
    }

    fn has(&self, name: &str) -> [String; 2] {
        let dir = PathBuf::from(self.path(name));
        ["page", "lead"].map(|file| fs::read_to_string(dir.join(file)).unwrap_or_default())
    }

    /// Each `camp/archives/` match in the S3 call log during `act` counts as one archive read.
    fn reads(&self, act: impl FnOnce()) -> usize {
        let calls = self.path("s3/calls");
        fs::write(&calls, "").unwrap();
        act();
        let calls = fs::read_to_string(calls).unwrap();
        calls.matches("camp/archives/").count()
    }
}

#[test]
fn campaigns_of_a_kit_take_a_release_from_each_other() {
    for (signed, changed, reads) in [(false, "c", 1), (true, "c", 1), (true, "a", 2)] {
        let camp = Camp::new();
        camp.begins(signed);
        let first = camp.reads(|| ["a", "b", "c"].iter().for_each(|name| camp.joins(name)));
        assert_eq!(first, 1, "{signed}");
        fs::write(camp.path(&format!("{changed}/lead")), "mine").unwrap();
        camp.bucket.on(&["revise", changed, "camp"]);
        camp.ship("2", if signed { &["--stages", "*"] } else { &[] });
        let next = camp.reads(|| camp.bucket.on(&["pass"]));
        assert_eq!(next, reads, "{signed}, {changed}");
        let sent = camp.bucket.root.join("made/channel/camp/releases/2.json");
        let sent = &body(&sent)["release"]["digest"];
        for name in ["a", "b", "c"] {
            let own = name == changed;
            let lead = ["theirs", "mine"][usize::from(own)];
            assert_eq!(camp.has(name), ["2", lead], "{signed}, {changed}: {name}");
            let lay = camp.path(&format!("store-1/lays/{name}.camp.json"));
            let lay = json_at(Path::new(&lay));
            assert_eq!(lay["digest"] == *sent, !own, "{signed}, {changed}: {name}");
        }
    }
}

#[test]
fn a_campaign_takes_no_changed_copy_and_no_withdrawn_release_from_another_one() {
    let camp = Camp::new();
    camp.begins(true);
    camp.joins("a");
    let store = PathBuf::from(camp.path("store-1/store/a.camp"));
    let mut find = Command::new("find");
    let pages = find.arg(&store).args(["-name", "page"]).output().unwrap();
    let pages = text(&pages.stdout);
    assert_eq!(pages.lines().count(), 2, "{pages}");
    for page in pages.lines() {
        fs::set_permissions(page, Permissions::from_mode(0o600)).unwrap();
        fs::write(page, "other").unwrap();
        fs::set_permissions(page, Permissions::from_mode(0o444)).unwrap();
    }
    assert_eq!(camp.reads(|| camp.joins("b")), 1);
    assert_eq!(camp.has("b"), ["1", "theirs"]);
    camp.publish(&["withdraw", "camp", "1", "a closed file"]);
    assert_eq!(camp.reads(|| camp.joins("c")), 0);
    assert_eq!(camp.has("c"), ["", ""]);
}

#[test]
fn a_release_withdrawn_between_two_campaigns_of_a_pass_reaches_the_first_alone() {
    for signed in [false, true] {
        let camp = Camp::new();
        camp.joins("a");
        camp.joins("b");
        camp.begins(signed);
        let [kit, was, next] =
            ["s3/made/channel/camp", "s3/was", "s3/next"].map(|at| camp.path(at));
        let copied = Command::new("cp").args(["-a", &kit, &was]).status();
        assert!(copied.unwrap().success());
        camp.publish(&["withdraw", "camp", "1", "a closed file"]);
        fs::rename(&kit, &next).unwrap();
        fs::rename(&was, &kit).unwrap();
        // On the first `aws` call after an archive read, the hook replaces `kit` with `next` if `next` exists.
        let act = format!(
            "last=$(tail -n 2 \"$MADE_S3/calls\" | head -n 1)\n\
             case $last in *camp/archives/*) [ ! -e {next} ] || {{ rm -r {kit}; mv {next} {kit}; }} ;; esac"
        );
        hook(&camp.bucket.fleet, &act);
        assert!(camp.reads(|| camp.bucket.on(&["pass"])) > 0, "{signed}");
        assert!(!Path::new(&next).exists(), "{signed}");
        assert_eq!(camp.has("a"), ["1", "theirs"], "{signed}");
        assert_eq!(camp.has("b"), ["", ""], "{signed}");
    }
}
