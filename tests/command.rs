//! These tests exercise the commands with no server: their validation before the connection,
//! their statuses, the lines they print, and a transfer, a read of the record, an allocation's
//! change and its read-out that make no connection. Every expected word is written here by hand.

mod common;

use common::{example, TempDir};
use factory_runtime::update::Request;
use rustix::fs::{ioctl_getflags, ioctl_setflags, IFlags};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn command<S: AsRef<OsStr>>(args: &[S]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_factory-runtime"));
    command
        .args(args)
        .env_remove("TEMPORAL_ADDRESS")
        .env_remove("TEMPORAL_NAMESPACE");
    command
}

fn run<S: AsRef<OsStr>>(args: &[S]) -> Output {
    command(args).output().expect("run the binary")
}

/// The line of a command that connects where `TEMPORAL_ADDRESS` is unset, written here by hand.
const UNSET_ADDRESS: &str =
    "factory-runtime: TEMPORAL_ADDRESS is unset, empty or not Unicode; set \
                             it to the address of the Temporal server, as host:port\n";

/// The usage as a call for help prints it, each line written here by hand.
const USAGE: &str = "usage:
  factory-runtime worker --apply <command> --verify <command> [--holders <file>]
  factory-runtime request <file>
  factory-runtime answer --request <id> --as <name> [--authority <n>]
  factory-runtime transfer --request <id> --to <name> --expect <n>
  factory-runtime record --request <id> --out <file>
  factory-runtime export --request <id> --to <dir>
  factory-runtime next --from <dir> [--at <time>] [--trees]
  factory-runtime resume --from <dir>
  factory-runtime allocate --file <f> --expect <n>
  factory-runtime allocation --out <file>
  factory-runtime updates [--prefix <text>]
  factory-runtime kit --help
  factory-runtime --help
  factory-runtime --version
The server is the one TEMPORAL_ADDRESS names, in the namespace TEMPORAL_NAMESPACE names; the
server holds the namespace already, since no command creates one. The two options of worker,
of answer and of record go in either order, as --request and --to of transfer do, ahead of
the optional one and of --expect.
worker: each command is split into words at blank space and started with no shell, so no word
of it holds a blank: name a script by a path free of blanks. The update counts up to 3 runs of
the applier and up to 3 of the verifier under an authority version, each run one attempt with a
heartbeat each second, the first one interval behind the hand-over of the attempt's work, or at
once where more has passed, and a heartbeat timeout, counted from the last
heartbeat that the engine recorded or, with none recorded, from the attempt's start,
of 30 seconds for an application and of 3 for an install or a read,
each run for up to 60 seconds; the
worker sends SIGKILL to the process group of a run that reaches its 60 seconds, less what earlier
makings of its attempt and an application's take of its hold took, and of a run whose command ends,
and waits with no deadline for its own process alone, SIGCHLD ignored or not. Behind a run that failed, the next of its kind starts 1 second
later, and 2 seconds behind the second such failure; a read that states no finding counts as failed,
so an update over a target that shows a change up to about 3 seconds late completes on a later read
where the request's deadline leaves time for it.
Behind an application that failed or whose end the update did
not see, the verifier reads the target once any install that is due has run and ahead of any further
application, which runs only behind a read that found the change absent, and not at all behind an
application of unknown end that no install fenced. Inside a run's attempt, a making of its files that
the file system refuses for a while, or a start refused for want of a resource, is made again 1
second later while the attempt's allowance stands. A laying of an instruction, a resolution of an
address or a reply that fails for a while, as where the file system refuses its write, is tried again
until the deadline that bounds it, the reply's with no bound. SIGTERM, SIGINT and SIGHUP each keep an
inherited disposition until their own handler stands, behind the connection; then each drains the
worker: it polls for no new task, though a standing poll can hand it one, waits for the commands it
runs, however long that wait stays open, and ends at status 0 where the drain completes. The worker
reads the holders file once, at its start, and resolves from it the address of a request that names
no owner and successor. A mode handed to a create call short of an owner bit the worker needs, by the
umask its thread reports, fails the operation ahead of the entry.
request: waits for the update's end up to the request's deadline and 12 seconds more and prints
its outcome with the result's path: it ends at 0 where the result reads completed, at 1 where it
reads failed, and at 3, no outcome of this run, where it started nothing, its start got no
answer, its end was not seen inside its wait or the server gave no word of it to the wait, save
beside its own result once the engine holds its reply as completed, or the update ended with no
result of its own or with no reply; the update goes on behind it. A later request of the
same file starts nothing and says how the update stands. A request on a result's path that
another update holds, or under a hold that an ended update left, starts nothing and names the
holder or the hold's file to remove, and one whose id's instruction stands beside the result
starts nothing. Beside the result, the files of a failed application or verification stand
under runs/<id>/, and any instruction that a failed assignment laid under assignments/. Beside a
completed result whose answered_by is another name than the request's owner, request says on
standard error that the duty moved on, and names record, which shows each version's cause.
answer: ends by what the update's record made of the answer: at 0 where it counted; at 1 where the
record refused it, or where nothing was taken, as with no connection or no open update of the id;
and at 3 where no verdict was read. A line at 1 that opens with one of six words gives the reason
and the next step. Once the server took the answer, the command waits up to 15 seconds for a
worker's task to judge it and then up to 15 for the record. Behind status 3 its line says why, and
what factory-runtime record --request <id> --out - can show; the same command again sends a second
answer.
transfer: ends at 0 where the record took the next version and its holder, at 1 where the
update or the server refused it or no open update of the id stands, and at 3 where no outcome
came in 15 seconds, which the same command again returns.
record: writes the update's record as a worker returns it, to standard output where --out is -,
and waits up to 15 seconds for one and then up to 15 for the engine's word of the update; it
ends at 1 where the engine ended the update with no reply, and at 3 where no connection, no
answer for the namespace, no record or no such word came.
export: writes the checkpoint directory --to names, which must not stand, at a safe pause of
the update, and refuses outside one, as while the update waits for its next run behind one that
failed.
next: reads the checkpoint directory --from names with no server and prints the next safe
action at --at, a time of the form YYYY-MM-DDTHH:MM:SS.mmmZ, the present moment by default. It
speaks of the set alone; with --trees it adds one line for each instruction under assignments/
and runs/<id>/ beside the result that states an authority version above the set's, and for
each attempt's there that is not whole or is gone from its directory.
resume: starts the duty of the checkpoint directory --from names on a server that knows no
update of its id, under the next authority version and the original deadlines, and restores no
file. It ends at 0 once the install of that version returned, also behind the request's
deadline, or with nothing started where the update is closed; at 1 where it refuses, in this
order: a set that is not whole, a record outside a safe pause or at the verification, a path of
the request that its laying would refuse here, a result that stands and that the set lacks, an
instruction beside the result that states a version above the set's or is an attempt's and not
whole or gone from its directory, one line for each, the holder's instruction or the hold of the
result's path where the worker would refuse it behind the start, a clock behind the record's last
moment, an update of the id on the server, a start the update refused, an install the target
refused, or a record it saw closed with no result; and at 3 with no outcome in 15 seconds behind
the connection, which record settles.
allocate: sends the limits' file <f> as a change of the namespace's allocation where it stands at
version <n>, and ends at 0 where the allocation stands at n+1 with the file's limits, at 3
where it still stands at n, no connection came or no value came in 15 seconds, and at 1 where
it stands at another version, at n+1 with other limits, or has ended, and where the server holds
no such namespace or the engine takes no further signal of the allocation.
allocation: writes the allocation's read-out, and waits up to 15 seconds for one.
updates: prints one JSON line for each open update of the namespace, or for each whose id begins
with <text>, and then a last line with their count, without which the lines are a part of them. It
asks the engine alone, so it needs no worker. It ends at 3 where a call got no answer in 15 seconds
or was refused for its rate.
";

fn request(from: &str, to: &str) -> (TempDir, String) {
    let dir = TempDir::new();
    let text = fs::read_to_string(example("request.json")).expect("read the shipped request");
    assert!(text.contains(from), "{from} stands in the shipped request");
    let file = dir.write("request.json", &text.replacen(from, to, 1));
    (dir, file.to_str().expect("a UTF-8 path").to_owned())
}

#[test]
fn request_refuses_an_owner_that_leaves_its_directory_by_the_field_name() {
    let (_dir, file) = request(r#""ada""#, r#""../ada""#);
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `owner`"), "{stderr}");
}

/// A result named as the runtime's directory `runs` reads, and `check_paths` refuses it behind
/// the reader. Rejects a command that leaves `check_paths` out.
#[test]
fn request_refuses_a_result_named_as_a_directory_of_the_runtime() {
    let (_dir, file) = request(r#""result.json""#, r#""runs""#);
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `result`"), "{stderr}");
}

/// The shipped request with the result `out/result.json` and `target`, laid in `dir`.
fn lay_with_target(dir: &TempDir, target: &str) -> std::path::PathBuf {
    let text = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let text = text.replacen(r#""result.json""#, r#""out/result.json""#, 1);
    let text = text.replacen(r#""dashboard""#, &format!("\"{target}\""), 1);
    dir.write("request.json", &text)
}

/// The request with the result `out/result.json` and `target`, in `dir`: it is refused by
/// `check_paths`, and `request` ends at status 3 with the one line that names the tree as the
/// result's directory spells it, with no server named to start an update at.
fn assert_refused_in_a_tree(dir: &TempDir, target: &str, tree: &str) {
    let file = lay_with_target(dir, target);
    let refused = Request::read(&file).expect("it reads").check_paths();
    let refused = refused.expect_err(target);
    assert_eq!(refused.field(), Some("target"), "{target}: {refused}");
    let output = run(&["request", file.to_str().expect("a UTF-8 path")]);
    let beside = dir.path().canonicalize().expect("resolve the directory");
    let line = format!(
        "factory-runtime: {}: field `target`: expected a path outside {} in any letter case\n",
        file.display(),
        beside.join("out").join(tree).display()
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), line, "{target}");
    assert_eq!(output.status.code(), Some(3), "{target}");
}

/// A `target` in one of the runtime's three directories beside the result is refused at the door
/// by its own field and line. Rejects a command that holds the `result` alone to those
/// directories (issue #271).
#[test]
fn request_refuses_a_target_in_a_directory_of_the_runtime() {
    for (target, tree) in [
        ("out/assignments/mira", "assignments"),
        ("out/runs/x", "runs"),
        ("out/holds/board", "holds"),
    ] {
        assert_refused_in_a_tree(&TempDir::new(), target, tree);
    }
}

/// With the result `out/result.json`, the request in `dir` with `target`, by the command: its
/// status and what it printed, with the directory's own path as `<dir>`. No server is named, so a
/// request whose paths pass ends at status 3 as well, with the line on `TEMPORAL_ADDRESS`.
fn asked(dir: &TempDir, target: &str) -> (Option<i32>, String) {
    let file = lay_with_target(dir, target);
    let output = run(&["request", file.to_str().expect("a UTF-8 path")]);
    let said = String::from_utf8_lossy(&output.stderr);
    let beside = dir.path().canonicalize().expect("resolve the directory");
    let beside = beside.to_str().expect("a UTF-8 path");
    let line = said.lines().next().unwrap_or_default();
    let line = line.replace(beside, "<dir>");
    let line = line.replace(dir.path().to_str().expect("a UTF-8 path"), "<dir>");
    (output.status.code(), line)
}

/// A `target` that leads into one of the three directories once the runtime, or a command's own
/// write, makes what does not stand on it is refused at the door, with nothing started, by the
/// field and its line, each written by hand (issue #286). Each row lays one link ahead of the
/// request and names the wrong check it rejects:
///
/// - `link/x`, `link` leading to `out/runs`: the longest part that stands, with the rest as text;
/// - `link/../runs/x`: the same, which drops `link/..` with no look at the link;
/// - `gone/../link/x`: a walk that looks at no name behind one that does not stand;
/// - `end`, itself a link to `out/runs/x`, and `log`, one to an attempt's `output.log`: a link's own
///   name kept where nothing stands at its end;
/// - `in/other/x`, `other` leading to another request's runs by a text of its own directory: that,
///   and a link's text read against the request's directory;
/// - `out/runs/old/entry`, a link that stands there to a file outside: the place alone at which the
///   path ends, where a command that renames a file over its target replaces the entry in `runs`;
/// - `gone/./../link/x`: a walk that counts the `.` as a second name that does not stand, so that
///   the `..` leaves `gone` missing and `link` is not looked at;
/// - `stands/./../link/x`, with `stands` a directory that stands: a walk that takes a path's names
///   from its text split at the separator, which keeps the `.` and steps up from it alone, to
///   `stands/link/x`;
/// - `dot/x`, `dot` a link whose text is `./out/runs`: a comparison of the places as text;
/// - `link/./x`: a `.` behind a link that leads to nothing yet, which changes no place.
#[test]
fn request_refuses_a_target_that_leads_into_a_tree_once_its_directories_are_made() {
    let log = "out/runs/dashboard-update-1/apply/attempt-1/output.log";
    let rows = [
        ("link", "out/runs", "link/x"),
        ("link", "out/runs", "link/../runs/x"),
        ("link", "out/runs", "gone/../link/x"),
        ("end", "out/runs/x", "end"),
        ("log", log, "log"),
        ("in/other", "../out/runs/another/apply", "in/other/x"),
        ("out/runs/old/entry", "../../../kept", "out/runs/old/entry"),
        ("link", "out/runs", "gone/./../link/x"),
        ("link", "out/runs", "stands/./../link/x"),
        ("link", "out/runs", "link/./x"),
        ("dot", "./out/runs", "dot/x"),
    ];
    let told = rows.map(|(link, to, target)| {
        let dir = TempDir::new();
        dir.write("kept", "kept\n");
        let link = dir.path().join(link);
        fs::create_dir_all(link.parent().expect("a directory")).expect("lay its directory");
        std::os::unix::fs::symlink(to, link).expect("lay the link");
        if target.starts_with("stands/") {
            fs::create_dir(dir.path().join("stands")).expect("lay stands");
        }
        let (status, line) = asked(&dir, target);
        (target, status, line)
    });
    let line = "factory-runtime: <dir>/request.json: field `target`: expected a path outside \
                <dir>/out/runs in any letter case";
    let refused = rows.map(|(_, _, target)| (target, Some(3), line.to_owned()));
    assert_eq!(told, refused);
}

/// A `target` outside the three directories is taken as before, whatever on it does not stand:
/// through names that do not stand, through a link to a directory that stands or to one that does
/// not, and behind a `..` through a name that does not stand, with a `.` on the path or without.
/// Rejects a check that refuses each link whose end does not stand, each `..` behind a name that
/// does not, or each `.` (issue #286).
#[test]
fn a_target_outside_the_directories_of_the_runtime_is_taken_whatever_does_not_stand() {
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("elsewhere")).expect("lay a directory");
    for (link, to) in [("stands", "elsewhere"), ("ahead", "out/notes")] {
        std::os::unix::fs::symlink(to, dir.path().join(link)).expect("lay the link");
    }
    for target in [
        "deep/down/board",
        "stands/board",
        "ahead/board",
        "ahead",
        "gone/../stands/board",
        "gone/../board",
        "gone/./../board",
        "stands/./board",
    ] {
        let request = Request::read(&lay_with_target(&dir, target)).expect("it reads");
        let taken = request.check_paths();
        assert!(taken.is_ok(), "{target}: {taken:?}");
    }
}

/// Links that do not end are refused by the field, a `target`'s and a `result`'s directory's alike:
/// two links that name each other, for a `result` also where its last `..` lies behind them, and a
/// chain of 41 to a directory that does not stand, where one of 40 is taken, the kernel's own bound.
/// Rejects a walk with no bound, which does not return, one whose bound is another, and a look at a
/// `result`'s last `..` that gives the system's error for such links (issue #286).
#[test]
fn request_refuses_a_path_whose_links_do_not_end_by_its_field() {
    let dir = TempDir::new();
    let link = |to: &str, at: &str| {
        std::os::unix::fs::symlink(to, dir.path().join(at)).expect("lay the link");
    };
    link("two", "one");
    link("one", "two");
    link("far", "link-1");
    for n in 2..=41 {
        link(&format!("link-{}", n - 1), &format!("link-{n}"));
    }
    let line = |field: &str| {
        let line = format!("field `{field}`: expected a path whose links end");
        (
            Some(3),
            format!("factory-runtime: <dir>/request.json: {line}"),
        )
    };
    let of_result = |target: &str, result: &str| {
        let text = fs::read_to_string(lay_with_target(&dir, target)).expect("read the request");
        let text = text.replacen("out/result.json", result, 1);
        Request::read(&dir.write("request.json", &text)).expect("it reads")
    };
    let told = ["one/x", "one", "link-41/x"].map(|target| asked(&dir, target));
    let ends = of_result("link-40/x", "out/result.json").check_paths();
    let results = ["one/result.json", "one/../result.json"]
        .map(|result| of_result("board", result).check_paths());
    assert_eq!(told, [(); 3].map(|()| line("target")));
    assert!(ends.is_ok(), "40 links: {ends:?}");
    let refused = "field `result`: expected a path whose links end";
    let said = results.map(|told| told.map_err(|e| e.to_string()));
    assert_eq!(said, [(); 2].map(|()| Err(refused.to_owned())));
}

/// In a directory that folds case, with `out` standing, `OUT` is the same directory: a `target` in
/// one of the three by that spelling is refused as one spelled as the result's directory is, and
/// `OUT/board`, outside them, is taken. Rejects a comparison of the two spellings, which takes
/// each (the review of pull request 207, C2). Passed over where the temporary directory's file
/// system takes no case-folding attribute.
#[test]
fn request_refuses_a_target_in_a_folded_spelling_of_the_results_directory() {
    let dir = TempDir::new();
    let open = fs::File::open(dir.path()).expect("open the directory");
    // `FS_CASEFOLD_FL`, which `chattr +F` sets on an empty directory.
    let folds = IFlags::from_bits_retain(0x4000_0000);
    if let Err(e) = ioctl_getflags(&open).and_then(|at| ioctl_setflags(&open, at | folds)) {
        return eprintln!("no directory here takes the case-folding attribute, passed over: {e}");
    }
    fs::create_dir(dir.path().join("out")).expect("lay out");
    for (target, tree) in [
        ("OUT/runs/x", "runs"),
        ("OUT/assignments/mira", "assignments"),
        ("OUT/holds/board", "holds"),
    ] {
        assert_refused_in_a_tree(&dir, target, tree);
    }
    let text = fs::read_to_string(dir.path().join("request.json")).expect("read the request");
    let file = dir.write(
        "request.json",
        &text.replacen("OUT/holds/board", "OUT/board", 1),
    );
    let taken = Request::read(&file).expect("it reads").check_paths();
    assert!(taken.is_ok(), "OUT/board: {taken:?}");
}

/// While the result's directory `out` does not stand, a `target` in a tree under `OUT` is held by
/// the rule of the directory above, the host's own, as this case reads it here. Where that
/// directory does not tell its rule, or folds case, `OUT` is not told apart from `out`: the request
/// is refused at `check_paths` and at `request`, and an output there lies in the tree. Where it
/// tells that it does not fold, by the attribute read clear on ext4, F2FS, tmpfs or Btrfs, `OUT` is
/// another directory, and the request is taken and the output is in no tree. Rejects a check that
/// reads no rule of the host: one that never folds, where the rule is not told, and one that always
/// folds, where it is told (issue #271).
#[test]
fn request_holds_a_spelling_of_a_results_directory_that_does_not_stand_by_the_hosts_rule() {
    let dir = TempDir::new();
    let open = fs::File::open(dir.path()).expect("open the directory");
    let held_by = rustix::fs::fstatfs(&open).expect("read the file system's type");
    // The type numbers of the four in `linux/magic.h`, and `FS_CASEFOLD_FL`.
    let four = [0xef53, 0xf2f5_2010, 0x0102_1994, 0x9123_683e].contains(&held_by.f_type);
    let clear = ioctl_getflags(&open).is_ok_and(|at| at.bits() & 0x4000_0000 == 0);
    let out = dir.path().join("OUT/runs/record.json");
    if four && clear {
        let taken = Request::read(&lay_with_target(&dir, "OUT/runs/x")).expect("it reads");
        assert!(taken.check_paths().is_ok(), "OUT is another than out here");
        let inside = taken.in_trees(&out);
        return assert!(!matches!(inside, Ok(true)), "an output: {inside:?}");
    }
    assert_refused_in_a_tree(&dir, "OUT/runs/x", "runs");
    let refused = Request::read(&dir.path().join("request.json")).expect("it reads");
    assert!(refused.in_trees(&out).expect("told"), "an output");
}

/// A `result` that names no file is refused by the writer's staging prefix in its text, and by
/// what a path that ends with `/` names. Rejects a refusal that names the staging names alone,
/// which leaves the caller to guess the prefix.
#[test]
fn request_refuses_a_result_that_names_no_file_by_the_staging_prefix() {
    for result in ["out/", "out/.", ".result-staging-1"] {
        let (_dir, file) = request(r#""result.json""#, &format!("\"{result}\""));
        let output = run(&["request", &file]);
        assert_eq!(output.status.code(), Some(3), "{result}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("field `result`"), "{result}: {stderr}");
        assert!(
            stderr.contains("does not begin with `.result-staging-`"),
            "{stderr}"
        );
        assert!(
            stderr.contains("a path that ends with `/` or `/.` names a directory"),
            "{stderr}"
        );
    }
}

/// An entry at the result's path that is no result of this id stays, and the refusal names
/// the next step with the request file to take it in.
#[test]
fn request_refuses_a_file_that_stands_at_the_result_path() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let standing = dir.write("result.json", "an earlier result\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let told = format!(
        "factory-runtime: {}: a file stands at the result's path, and the runtime replaces no \
         result: move it away, or name another `result` in {file}\n",
        standing.display()
    );
    assert_eq!(stderr, told);
    assert_eq!(
        fs::read_to_string(&standing).expect("read the standing file"),
        "an earlier result\n"
    );
}

/// The refusal reports the update's outcome when the result matches the request's id, and reads
/// a file of exactly 64 KiB. Behind a failed result it names the effect that the result states;
/// behind `absent` and behind a failed assignment also what a further update of the change takes, a
/// new `id` among it, and behind `applied` and `unread` that the target is read ahead of any
/// further request, with no new `id` as a step. A different id, a symlink to the matching result, or a file one
/// byte over 64 KiB yields the plain refusal. The runs of the id stand beside each entry, as
/// behind an update that ran from this directory: the entry at the result's path is looked at
/// first. Rejects a bound that leaves a file of exactly 64 KiB unread, a look at the runs
/// ahead of the result, which tells the caller of a completed update that it may be open, a
/// refusal behind a failed update that names no next step, and one that names a further update of
/// a new `id` over a change that the target holds or that nobody read, which a reader followed to
/// a target changed twice (issue #195).
#[test]
fn request_tells_how_the_update_of_its_id_ended_where_its_result_stands() {
    let completed = r#"{"version": 0, "id": "dashboard-update-1", "outcome": "completed",
        "answered_by": "ada", "evidence": "/runs/evidence.md", "live_adoption": "pending"}"#;
    let failed = r#"{"version": 0, "id": "dashboard-update-1", "outcome": "failed",
        "failed_stage": "application", "answered_by": "ada", "effect": "absent",
        "evidence": "/runs/evidence.md", "live_adoption": "pending"}"#;
    let applied = failed.replace("absent", "applied");
    let unread = r#"{"version": 0, "id": "dashboard-update-1", "outcome": "failed",
        "failed_stage": "application", "answered_by": "ada", "effect": "unread",
        "live_adoption": "pending"}"#;
    let unanswered = r#"{"version": 0, "id": "dashboard-update-1", "outcome": "failed",
        "failed_stage": "assignment", "live_adoption": "pending"}"#;
    let other = completed.replace("dashboard-update-1", "another-update");
    // Trailing spaces keep the JSON valid and bring the result to 64 KiB and to one byte more.
    let bound = format!("{completed}{}", " ".repeat(64 * 1024 - completed.len()));
    let past = format!("{bound} ");
    assert_eq!((bound.len(), past.len()), (65536, 65537));
    // What stands behind the result's id, and whether the line says what a further update takes.
    let absent = "failed at application, effect absent";
    let unknown = "failed at application, effect unread: the target can hold the change, whole or \
                   in part, and can still change while an applier of that update runs; the result \
                   says nothing more of the target than its effect states, and the application's \
                   entry in `record` names its outcome and any evidence: read the target, once no \
                   applier of that update can write, ahead of any further request, which under a \
                   new `id` applies the change again where it stands";
    let held = "failed at application, effect applied: the target holds the change; the result \
                says nothing more of the target than its effect states, and the application's \
                entry in `record` names its outcome and any evidence: read the target, once no \
                applier of that update can write, ahead of any further request, which under a new \
                `id` applies the change again where it stands";
    let cases = [
        (completed, false, Some(("completed", false))),
        (failed, false, Some((absent, true))),
        (applied.as_str(), false, Some((held, false))),
        (unread, false, Some((unknown, false))),
        (unanswered, false, Some(("failed at assignment", true))),
        (other.as_str(), false, None),
        (completed, true, None),
        (bound.as_str(), false, Some(("completed", false))),
        (past.as_str(), false, None),
    ];
    for (standing, linked, ended) in cases {
        let (dir, file) = request(r#""ada""#, r#""ada""#);
        fs::create_dir_all(dir.path().join("runs/dashboard-update-1")).expect("lay earlier runs");
        let result = dir.path().join("result.json");
        if linked {
            let kept = dir.write("kept.json", standing);
            std::os::unix::fs::symlink(kept, &result).expect("lay a link");
        } else {
            dir.write("result.json", standing);
        }
        let output = run(&["request", &file]);
        assert_eq!(output.status.code(), Some(3), "{standing}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let further = format!(
            "; an id serves one update and the runtime replaces no result: once the update of \
             this id has ended, a further update of the change takes a new `id` in {file}, and \
             another `result` there or this one moved away"
        );
        let told = match ended {
            Some((ended, next)) => format!(
                "factory-runtime: {}: a file stands at the result's path: the result of \
                 request dashboard-update-1, which {ended}{}\n",
                result.display(),
                if next { &further } else { "" }
            ),
            None => format!(
                "factory-runtime: {}: a file stands at the result's path, and the runtime \
                 replaces no result: move it away, or name another `result` in {file}\n",
                result.display()
            ),
        };
        assert_eq!(stderr, told, "linked: {linked}, {} bytes", standing.len());
    }
}

/// A later `request` that finds its own completed result standing, with another name than the
/// owner as its `answered_by`, says ahead of its refusal that the duty moved on, in the line of the
/// wait's end, written here by hand, and ends at status 3 as it did: for the successor, for a
/// name that a transfer gave the duty, and for a name with a line feed, which it prints escaped on
/// its one line. Beside a completed result in the owner's name and a failed one in the
/// successor's it writes the refusal alone. The words that the README counts the line by stand in
/// the line and not in the usage. Rejects a later request that leaves the line to the wait's end,
/// a line for each result that names the successor, one that names the successor whoever
/// answered, and a name printed as the file holds it.
#[test]
fn a_later_request_says_that_the_duty_of_its_completed_result_moved_on() {
    let completed = r#""completed", "evidence": "/runs/evidence.md""#;
    let failed = r#""failed", "failed_stage": "application", "effect": "unread""#;
    let counted = "so the duty moved on; ";
    assert!(
        !USAGE.contains(counted),
        "the usage holds the counted words"
    );
    let cases = [
        (completed, "lin", true),
        (completed, "kai", true),
        (completed, r"li\nn", true),
        (completed, "ada", false),
        (failed, "lin", false),
    ];
    for (outcome, by, says) in cases {
        // The name with a line feed is written as JSON escapes it, which is how the line prints it.
        let moved = format!(
            "factory-runtime: request dashboard-update-1: {by}'s answer counted, and the \
             request's owner is ada, {counted}`factory-runtime record --request \
             dashboard-update-1 --out -` shows each version with its cause"
        );
        let says = says.then_some(moved.as_str());
        let (dir, file) = request(r#""ada""#, r#""ada""#);
        let result = format!(
            r#"{{"version": 0, "id": "dashboard-update-1", "outcome": {outcome},
            "answered_by": "{by}", "live_adoption": "pending"}}"#
        );
        dir.write("result.json", &result);
        let output = run(&["request", &file]);
        assert_eq!(output.status.code(), Some(3), "{result}");
        assert!(output.stdout.is_empty(), "{result}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let mut lines = stderr.lines().rev();
        let refusal = lines.next().expect("the refusal");
        let stands = "a file stands at the result's path: the result of request dashboard-update-1";
        assert!(refusal.contains(stands), "{stderr}");
        assert_eq!(lines.collect::<Vec<_>>(), Vec::from_iter(says), "{result}");
    }
}

/// The runs of the id beside the result, with no result, read as an update that ran or runs
/// from this directory: the refusal names where an open update's result will stand, as the path
/// its own request named and this file's only where the file started it and has not changed,
/// and tells the caller to take no new `id`, since that update may be open.
#[test]
fn request_refuses_an_id_whose_runs_stand_beside_the_result() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let runs = dir.path().join("runs/dashboard-update-1");
    fs::create_dir_all(&runs).expect("lay earlier runs");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let told = format!(
        "factory-runtime: {}: the runs of this id stand beside the result: an update of this id \
         ran or runs from this directory, open or ended, and an id serves one update; where it \
         is open, its result will stand at the result's path that its own request named, which \
         is {} where that update was started from this file and the file has not changed \
         since\n",
        runs.display(),
        dir.path().join("result.json").display()
    );
    assert_eq!(stderr, told);
}

/// A lookup of `runs/<id>` can return `PermissionDenied` when `runs` lacks search permission.
/// `request` then reports `runs/<id>: Permission denied` on stderr and exits with status 3, ahead
/// of any connection: a server's address that a listener holds takes none. Rejects a refusal that
/// connects to add how the update stands (the check of round 1's repairs).
#[test]
fn request_refuses_an_id_whose_runs_cannot_be_looked_up() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let runs = dir.path().join("runs");
    let id = runs.join("dashboard-update-1");
    fs::create_dir_all(&id).expect("lay earlier runs");
    fs::set_permissions(&runs, fs::Permissions::from_mode(0o600)).expect("close runs");
    let denied = id
        .symlink_metadata()
        .is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    server
        .set_nonblocking(true)
        .expect("a listener that does not wait");
    let address = server.local_addr().expect("its address").to_string();
    let outputs = denied.then(|| {
        let unseen = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
            .args(["request", &file])
            .env("TEMPORAL_ADDRESS", &address)
            .env("TEMPORAL_NAMESPACE", "default")
            .output()
            .expect("run the binary");
        dir.write("result.json", "an earlier result\n");
        (unseen, run(&["request", &file]))
    });
    fs::set_permissions(&runs, fs::Permissions::from_mode(0o700)).expect("open runs");
    let Some((unseen, standing)) = outputs else {
        eprintln!("runs takes a search under mode 600 here: case passed over");
        return;
    };
    assert!(server.accept().is_err(), "request connected to the server");
    assert_eq!(unseen.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&unseen.stderr);
    let named = format!("{}: Permission denied", id.display());
    assert!(stderr.contains(&named), "{stderr}");
    assert_eq!(standing.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&standing.stderr);
    assert!(
        stderr.contains("a file stands at the result's path"),
        "{stderr}"
    );
}

#[test]
fn request_refuses_a_runs_directory_that_is_a_link() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir(dir.path().join("elsewhere")).expect("lay another directory");
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), dir.path().join("runs"))
        .expect("lay runs as a link");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let runs = dir.path().join("runs");
    let named = format!("{}: the runs directory is a link", runs.display());
    assert!(stderr.contains(&named), "{stderr}");
}

/// An instruction of the request's id that stands under `assignments/` beside the result, under
/// another name than the request's owner, with no runs, is refused with the file named and
/// nothing started. Rejects a `request` with no look at the instructions, which goes on to its
/// connection, where an earlier update's instruction would have an owner answer for this change.
#[test]
fn request_refuses_an_id_whose_instruction_stands_beside_the_result() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir_all(dir.path().join("assignments/noor")).expect("lay an owner's directory");
    let laid = dir.write("assignments/noor/dashboard-update-1.md", "# Assignment\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!(
        "{}: an instruction of this id stands beside the result, so this request starts nothing",
        laid.display()
    );
    assert!(stderr.contains(&named), "{stderr}");
}

/// Where `request` cannot look for a standing instruction of its id, it ends at 3 ahead of any
/// connection, with the path and the system's error, and starts nothing: at `assignments` where
/// the directory cannot be listed, and at the candidate where an owner's directory in it takes no
/// search. A tree that does not stand and a regular file beside the owners' directories, under
/// which no instruction can stand, pass that look: the command goes on to its connection and
/// names the variable that is not set. Rejects a failed look read as no instruction, behind which
/// `request` starts an update of an id whose earlier instruction would have an owner answer for
/// this change (issue 147, C19), and a look that refuses every tree but a whole one.
#[test]
fn request_refuses_an_id_whose_instructions_cannot_be_looked_up() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let assignments = dir.path().join("assignments");
    let owner = assignments.join("noor");
    let unset = |case: &str| {
        let output = run(&["request", &file]);
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(3), "{case}");
        assert!(stderr.contains("TEMPORAL_ADDRESS"), "{case}: {stderr}");
    };
    unset("no tree");
    fs::create_dir_all(&owner).expect("lay an owner's directory");
    dir.write("assignments/notes", "a file of the operator's\n");
    unset("a file beside the owners'");
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    server
        .set_nonblocking(true)
        .expect("a listener that does not wait");
    let address = server.local_addr().expect("its address").to_string();
    let candidate = owner.join("dashboard-update-1.md");
    for (closed, mode, named) in [
        (&assignments, 0o300, &assignments),
        (&owner, 0o600, &candidate),
    ] {
        fs::set_permissions(closed, fs::Permissions::from_mode(mode)).expect("close it");
        let denied =
            fs::read_dir(named).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
        let output = denied.then(|| run_at(&address, &["request", &file]));
        fs::set_permissions(closed, fs::Permissions::from_mode(0o700)).expect("open it");
        let Some(output) = output else {
            eprintln!("mode {mode:o} binds nothing here: case passed over");
            return;
        };
        assert!(server.accept().is_err(), "request connected to the server");
        assert_eq!(output.status.code(), Some(3));
        let stderr = String::from_utf8_lossy(&output.stderr);
        let line = format!("factory-runtime: {}: Permission denied", named.display());
        assert!(stderr.starts_with(&line), "{stderr}");
    }
}

/// An entry at the hold's path that reads as no hold is named, with what it is not, ahead of any
/// connection: a file of other bytes, and another request's result under `holds/result.json/`,
/// which stays. Rejects advice to remove the entry whatever it is.
#[test]
fn request_names_a_hold_that_reads_as_no_hold() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir(dir.path().join("holds")).expect("lay the holds directory");
    let hold = dir.write("holds/result.json", "no hold");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!(
        "{} stands at the hold's path of {path} and reads as no hold: remove it only where you \
         know it as the hold of an update that ended, once no update writes at {path}",
        hold.display(),
        path = dir.path().join("result.json").display()
    );
    assert!(stderr.contains(&named), "{stderr}");
    fs::remove_file(&hold).expect("remove the file");
    fs::create_dir(&hold).expect("lay another request's result directory");
    let result = dir.write("holds/result.json/deep.json", "another request's result\n");
    let under = run(&["request", &file]);
    assert!(String::from_utf8_lossy(&under.stderr).contains(&named));
    assert!(result.is_file(), "the other request's result went");
    assert!(!dir.path().join("assignments").exists());
}

/// The hold of the request's own id on its result's path refuses it as a later `request` of the
/// file, with the hold named and nothing started. Rejects a `request` that reads its own hold as
/// a free path, which would start an update over a hold it reads.
#[test]
fn request_refuses_a_path_its_own_id_holds() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir(dir.path().join("holds")).expect("lay the holds directory");
    let hold = dir.write("holds/result.json", "dashboard-update-1\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!(
        "{}: the hold of this id stands on the result's path, so this request starts nothing",
        hold.display()
    );
    assert!(stderr.contains(&named), "{stderr}");
}

/// The hold of another request with no word from the server of its update: with no server
/// named, `request` ends at status 3, names the holder, says that the server gave no word, and
/// names no file to remove. With a result standing at the path as well, it names the result,
/// which it looks at ahead of the hold. Rejects a `request` that reads no answer as an update
/// that ended or as an id the server does not know, under which an operator is told to remove
/// the hold of an update that may be open, and one that reads the hold ahead of the result's
/// path.
#[test]
fn request_names_a_holder_of_whose_update_the_server_gave_no_word() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir(dir.path().join("holds")).expect("lay the holds directory");
    dir.write("holds/result.json", "another-update\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!(
        "request dashboard-update-1: request another-update holds the result's path {}, and the \
         server gave no word of its update, so this request starts nothing",
        dir.path().join("result.json").display()
    );
    assert!(stderr.contains(&named), "{stderr}");
    assert!(!stderr.contains("remove"), "{stderr}");

    dir.write("result.json", "an earlier result\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("a file stands at the result's path"),
        "{stderr}"
    );
    assert!(!stderr.contains("another-update"), "{stderr}");
}

/// A `runs` the caller cannot search hides whether the runs of the id stand beside the result, so
/// the command refuses the id with the path and the system's error, ahead of its connection.
/// Rejects a look that reads that failure as absence, which goes on to the unset address.
#[test]
fn request_refuses_an_id_whose_runs_it_cannot_look_up() {
    use std::os::unix::fs::PermissionsExt;
    if rustix::process::geteuid().is_root() {
        eprintln!("skipped: the caller is root, whom no directory's mode keeps from searching it");
        return;
    }
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let tree = dir.path().join("runs");
    fs::create_dir(&tree).expect("lay the runs directory");
    let mode = |bits| fs::set_permissions(&tree, fs::Permissions::from_mode(bits));
    mode(0o600).expect("take the search bits");
    let output = run(&["request", &file]);
    mode(0o755).expect("give the search bits back");
    let told = format!(
        "factory-runtime: {}: Permission denied (os error 13)\n",
        tree.join("dashboard-update-1").display()
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), told);
    assert_eq!(output.status.code(), Some(3));
}

/// A `result` spelled `sub/../result.json`, with no directory `sub` beside the request, reads to
/// nothing until a write makes `sub`, and to `result.json` from then: the command refuses it by
/// its field ahead of any connection, where a result stands at `result.json`, and makes no `sub`.
#[test]
fn request_refuses_a_result_through_a_directory_that_does_not_stand_beside_a_result() {
    let (dir, file) = request(r#""result.json""#, r#""sub/../result.json""#);
    let standing = dir.write("result.json", "an earlier result\n");
    let output = run(&["request", &file]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `result`"), "{stderr}");
    assert_eq!(output.status.code(), Some(3));
    assert!(!dir.path().join("sub").exists());
    assert_eq!(
        fs::read_to_string(&standing).expect("read the standing file"),
        "an earlier result\n"
    );
}

/// The same `result`, where `runs` beside the request is a link: the command refuses it by its
/// field ahead of any connection.
#[test]
fn request_refuses_a_result_through_a_directory_that_does_not_stand_beside_a_linked_runs() {
    let (dir, file) = request(r#""result.json""#, r#""sub/../result.json""#);
    fs::create_dir(dir.path().join("elsewhere")).expect("lay another directory");
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), dir.path().join("runs"))
        .expect("lay runs as a link");
    let output = run(&["request", &file]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `result`"), "{stderr}");
    assert_eq!(output.status.code(), Some(3));
    assert!(!dir.path().join("sub").exists());
}

/// A request file that does not stand is named once, at status 3. A file named as the call for
/// help is a file where a path names it (issue #156). Rejects a `request` that takes
/// `<directory>/--help` for the call for help, which ends at status 2 with the usage.
#[test]
fn a_missing_request_file_is_named_once() {
    let dir = TempDir::new();
    for name in ["missing.json", "--help", "-h"] {
        let file = dir.path().join(name);
        let file = file.to_str().expect("a UTF-8 path");
        let output = run(&["request", file]);
        assert_eq!(output.status.code(), Some(3), "{name}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(stderr.matches(file).count(), 1, "{stderr}");
    }
}

/// Each misuse prints the usage on the standard error and then, last, the one line that names
/// what was wrong, at status 2, with nothing on the standard output; the standard error is the
/// usage whole and that line. Rejects a command that prints the usage alone, one that prints
/// the fault ahead of it, one whose usage lost a sentence, and one that prints a word with a
/// line break as it stands, which splits the last line, and a misuse of an optional option told
/// a form that leaves the option out, which its call holds already, and a `request` that reads a
/// call for help as its request file, which ends at status 3 with a file that does not stand.
#[test]
fn a_misuse_is_named_on_the_last_line_behind_the_usage() {
    let not_utf8 = OsStr::from_bytes(b"request\xff");
    let words = |line: &'static str| line.split(' ').map(OsStr::new).collect::<Vec<_>>();
    let worker = "worker takes --apply <command> --verify <command> [--holders <file>], with each \
                  command quoted as one argument";
    let answer = "answer takes --request <id> --as <name> [--authority <n>]";
    let unquoted = [
        "worker",
        "--apply",
        "sh",
        "apply.sh",
        "--verify",
        "sh",
        "verify.sh",
    ];
    let updates = "updates takes [--prefix <text>]";
    let cases: [(Vec<&OsStr>, &str); 26] = [
        (vec![], "no command was given"),
        (
            vec![OsStr::new("deliver")],
            "`deliver` is none of the commands worker, request, answer, transfer, record, export, \
             next, resume, allocate, allocation, updates and kit",
        ),
        (
            vec![OsStr::new("de\nliver")],
            "`de\\nliver` is none of the commands worker, request, answer, transfer, record, \
             export, next, resume, allocate, allocation, updates and kit",
        ),
        (vec![not_utf8], "an argument is not UTF-8 text"),
        (unquoted.map(OsStr::new).to_vec(), worker),
        (words("worker --apply true --verify true --holders"), worker),
        (
            vec![OsStr::new("request")],
            "request takes one argument, the request file",
        ),
        (
            words("request --help"),
            "request takes one argument, the request file",
        ),
        (
            words("request -h"),
            "request takes one argument, the request file",
        ),
        (words("answer --request an-id"), answer),
        (
            words("answer --request an-id --as ada --authority two"),
            answer,
        ),
        (
            [
                "transfer",
                "--request",
                "an-id",
                "--to",
                "kai",
                "--expect",
                "one",
            ]
            .map(OsStr::new)
            .to_vec(),
            "transfer takes --request <id> --to <name> --expect <n>",
        ),
        (
            ["record", "--out", "r.json"].map(OsStr::new).to_vec(),
            "record takes --request <id> --out <file>",
        ),
        // An option given twice, and one left out, in the orders that the commands now take.
        (
            words("record --out r.json --out s.json"),
            "record takes --request <id> --out <file>",
        ),
        (
            words("record --request an-id --request an-id"),
            "record takes --request <id> --out <file>",
        ),
        (
            words("transfer --to kai --to lin --expect 1"),
            "transfer takes --request <id> --to <name> --expect <n>",
        ),
        (
            words("transfer --to kai --request an-id"),
            "transfer takes --request <id> --to <name> --expect <n>",
        ),
        (
            words("transfer --to kai --expect 1 --request an-id"),
            "transfer takes --request <id> --to <name> --expect <n>",
        ),
        (
            ["next", "--at", "2026-01-01T00:00:00.000Z"]
                .map(OsStr::new)
                .to_vec(),
            "next takes --from <dir> [--at <time>] [--trees]",
        ),
        (
            words("resume --from set --at now"),
            "resume takes --from <dir>",
        ),
        (words("updates --prefix"), updates),
        (words("updates north_"), updates),
        // `%` stands for any text in a store's comparison, and no text begins every id.
        (
            words("updates --prefix north%"),
            "--prefix: field `prefix`: expected ASCII letters, digits, - and _ alone, found \
             \"north%\"",
        ),
        (
            ["updates", "--prefix", ""].map(OsStr::new).to_vec(),
            "--prefix: field `prefix`: expected ASCII letters, digits, - and _ alone, found \"\"",
        ),
        (
            ["--help", "extra"].map(OsStr::new).to_vec(),
            "the call for help takes no argument",
        ),
        (
            ["--version", "extra"].map(OsStr::new).to_vec(),
            "the call for the version takes no argument",
        ),
    ];
    for (args, named) in cases {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let told = format!("{USAGE}factory-runtime: {named}\n");
        assert_eq!(stderr, told, "{args:?}");
    }
}

/// Each command that the misuse line lists is one the binary takes: a mistyped call of it is
/// named by its command, never as none of the commands, and the usage holds a line of it.
/// With the case above, which holds the list's text, it rejects a list that names a command
/// the binary does not take, and a command the binary takes whose misuse is told that it is
/// none of the commands.
#[test]
fn each_listed_command_is_one_the_binary_takes() {
    for word in [
        "worker",
        "request",
        "answer",
        "transfer",
        "record",
        "export",
        "next",
        "allocate",
        "allocation",
        "updates",
    ] {
        let output = run(&[word, "--mistyped", "x"]);
        assert_eq!(output.status.code(), Some(2), "{word}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let last = stderr.lines().last().unwrap_or_default();
        assert!(
            last.starts_with(&format!("factory-runtime: {word} takes ")),
            "{last}"
        );
        assert!(
            USAGE.contains(&format!("\n  factory-runtime {word} ")),
            "{word}"
        );
    }
}

/// A call for help is no misuse: the usage goes to the standard output alone, whole, at status
/// 0. Rejects a usage that lost or changed a line of what the commands take, need and print.
#[test]
fn help_prints_the_usage_to_the_standard_output_at_status_0() {
    for word in ["--help", "-h", "help"] {
        let output = run(&[word]);
        assert_eq!(output.status.code(), Some(0), "{word}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), USAGE, "{word}");
        assert!(output.stderr.is_empty(), "{word}");
    }
}

/// `--version` prints one line on the standard output alone, at status 0, with no server named:
/// the package's version, and behind a `+` the commit that this build's environment named in
/// `FACTORY_RUNTIME_COMMIT`, which Cargo gives this test's build and the binary's alike; the
/// version alone where it named none or an empty one. So each run holds one form: a run with the
/// variable unset the version alone, and one with it exported, as the release's line runs
/// `./check.sh`, the commit's; `src/main.rs` holds both forms of the text in every run. Rejects a
/// build that names a commit it was
/// not given, or leaves out the one it was.
#[test]
fn the_version_names_the_commit_that_the_builds_environment_named() {
    let named = match option_env!("FACTORY_RUNTIME_COMMIT") {
        None | Some("") => String::new(),
        Some(commit) => format!("+{commit}"),
    };
    let output = run(&["--version"]);
    assert_eq!(output.status.code(), Some(0));
    let told = format!("factory-runtime {}{named}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8_lossy(&output.stdout), told);
    assert!(output.stderr.is_empty());
}

/// `TOKIO_WORKER_THREADS=0` makes Tokio panic during runtime startup.
#[test]
fn the_version_is_told_ahead_of_the_runtimes_start() {
    let run = |args: &[&str]| {
        let mut command = command(args);
        command.env("TOKIO_WORKER_THREADS", "0");
        command.output().expect("run the binary")
    };
    let told = run(&["--version"]);
    assert_eq!(told.status.code(), Some(0));
    let package = concat!("factory-runtime ", env!("CARGO_PKG_VERSION"));
    assert!(told.stdout.starts_with(package.as_bytes()), "{told:?}");
    let misuse = run(&["--version", "extra"]);
    assert_eq!(misuse.status.code(), Some(2));
    assert!(misuse.stderr.starts_with(b"usage:"), "{misuse:?}");
}

/// The two options of `worker`, of `answer` and of `record` are taken in either order, as
/// `--request` and `--to` of `transfer` are ahead of `--expect`, and `updates` with its
/// option, of every kind of character that an id holds, or without: each command goes on
/// to the connection, which the unset address ends at status 1. Rejects a command that takes
/// the options in the usage's order alone, which ends at status 2, and a prefix's rule narrower
/// than an id's.
#[test]
fn the_options_of_a_command_are_taken_in_either_order() {
    let cases: [&[&str]; 12] = [
        &["updates"],
        &["updates", "--prefix", "_North-1"],
        &["worker", "--apply", "true", "--verify", "true"],
        &["worker", "--verify", "true", "--apply", "true"],
        &["answer", "--request", "an-id", "--as", "ada"],
        &["answer", "--as", "ada", "--request", "an-id"],
        // A file's name with a dot and a holder's with a blank are no ids: an order that hands
        // either to `--request` is refused ahead of the connection.
        &["record", "--request", "an-id", "--out", "r.json"],
        &["record", "--out", "r.json", "--request", "an-id"],
        &[
            "transfer",
            "--request",
            "an-id",
            "--to",
            "kai b",
            "--expect",
            "1",
        ],
        &[
            "transfer",
            "--to",
            "kai b",
            "--request",
            "an-id",
            "--expect",
            "1",
        ],
        &[
            "answer",
            "--request",
            "an-id",
            "--as",
            "ada",
            "--authority",
            "2",
        ],
        &[
            "answer",
            "--as",
            "ada",
            "--request",
            "an-id",
            "--authority",
            "2",
        ],
    ];
    for args in cases {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(stderr, UNSET_ADDRESS, "{args:?}");
    }
    // Each option of `record` and of `transfer` binds its own value in either order: the id that
    // is none is named as `--request`'s. Rejects an order that swaps the two values.
    let cases: [&[&str]; 4] = [
        &["record", "--request", "an id", "--out", "an-id"],
        &["record", "--out", "an-id", "--request", "an id"],
        &[
            "transfer",
            "--request",
            "an id",
            "--to",
            "kai",
            "--expect",
            "1",
        ],
        &[
            "transfer",
            "--to",
            "kai",
            "--request",
            "an id",
            "--expect",
            "1",
        ],
    ];
    for args in cases {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let told =
            "factory-runtime: --request: field `id`: expected ASCII letters, digits, - and _ \
                    alone, found \"an id\"\n";
        assert_eq!(String::from_utf8_lossy(&output.stderr), told, "{args:?}");
    }
    // Each option of `worker` binds its own value in either order, with `--holders` behind them
    // or without: the empty command is named by its option ahead of the connection and the
    // holders file. Rejects an order that swaps the two values, and an order with `--holders`
    // that is not taken.
    let cases: [(&[&str], &str); 4] = [
        (&["worker", "--apply", "", "--verify", "true"], "--apply"),
        (&["worker", "--verify", "true", "--apply", ""], "--apply"),
        (&["worker", "--apply", "true", "--verify", ""], "--verify"),
        (&["worker", "--verify", "", "--apply", "true"], "--verify"),
    ];
    for ((args, flag), holders) in cases
        .into_iter()
        .flat_map(|case| [&[][..], &["--holders", "h.json"]].map(|holders| (case, holders)))
    {
        let args = [args, holders].concat();
        let output = run(&args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let told = format!("factory-runtime: the command of {flag} holds no word\n");
        assert_eq!(String::from_utf8_lossy(&output.stderr), told, "{args:?}");
    }
}

/// With nothing that listens at the address, the refusal names the innermost cause in plain
/// words and what the commands need. Rejects the library's error printed as it stands, one
/// type inside another.
#[test]
fn no_connection_names_its_cause_and_the_server_the_commands_need() {
    let address = nothing_listens().to_string();
    let output = command(&["answer", "--request", "an-id", "--as", "ada"])
        .env("TEMPORAL_ADDRESS", &address)
        .env("TEMPORAL_NAMESPACE", "default")
        .output()
        .expect("run the binary");
    assert_eq!(output.status.code(), Some(1));
    let told = format!(
        "factory-runtime: no connection to the Temporal server at {address}: Connection refused \
         (os error 111); the commands need a server that listens at the address \
         TEMPORAL_ADDRESS names\n"
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), told);
}

/// A request file far above the text's bound, a sparse file of 1 TiB, and a source with no end,
/// `/dev/zero`: the command ends at status 3 with the text's refusal ahead of any connection,
/// which states the file's whole size, and `more` where the source states none. The child runs in
/// 4 GiB of address space and for 60 seconds at most. Rejects a read of the whole file ahead of the
/// bound, which takes the file's size in memory or does not end, inside those limits.
#[test]
fn request_refuses_a_file_far_above_the_texts_bound_with_no_read_of_it_whole() {
    let dir = TempDir::new();
    let sparse = dir.path().join("request.json");
    let laid = fs::File::create(&sparse).and_then(|file| file.set_len(1 << 40));
    laid.expect("lay a sparse file");
    let sparse = sparse.to_str().expect("a UTF-8 path");
    for (file, found) in [(sparse, "1099511627776"), ("/dev/zero", "more")] {
        let output = Command::new("sh")
            .args(["-c", r#"ulimit -v 4194304 && exec timeout 60 "$@""#, "sh"])
            .args([env!("CARGO_BIN_EXE_factory-runtime"), "request", file])
            .env("TOKIO_WORKER_THREADS", "2")
            .env_remove("TEMPORAL_ADDRESS")
            .env_remove("TEMPORAL_NAMESPACE")
            .output()
            .expect("run the binary under its limits");
        assert_eq!(output.status.code(), Some(3), "{file}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let refusal =
            format!("{file}: field `text`: expected at most 196608 bytes, found {found}\n");
        assert_eq!(stderr, format!("factory-runtime: {refusal}"));
    }
}

/// An unknown word prints the usage at status 2, and the usage names every command the binary
/// takes, once each, in this order: the commands of issue 22, the transfer of issue 28, the export
/// of issue 51, the reader of issue 40, the resume of issue 52, the allocation's two commands of
/// issue 102 and the read of the open updates of issue 191, and then the calls for help and for the
/// version. Rejects a usage that leaves out a command a merge brought.
#[test]
fn an_unknown_subcommand_prints_the_usage_and_ends_at_status_2() {
    let output = run(&["deliver"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("usage:"), "{stderr}");
    let commands: Vec<&str> = stderr
        .lines()
        .filter_map(|line| line.strip_prefix("  factory-runtime "))
        .filter_map(|line| line.split(' ').next())
        .collect();
    let all = [
        "worker",
        "request",
        "answer",
        "transfer",
        "record",
        "export",
        "next",
        "resume",
        "allocate",
        "allocation",
        "updates",
        "kit",
        "--help",
        "--version",
    ];
    assert_eq!(commands, all, "{stderr}");
    // An export with no `--to` is no command, and the usage names the export.
    let output = run(&["export", "--request", "dashboard-update-1"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("\n  factory-runtime export --request <id> --to <dir>\n"),
        "{stderr}"
    );
}

/// An `--out` that ends with `/` or `/.` names a directory: `record` ends at status 1 with one
/// line that names it, with no server named, and leaves the directory as it was, also where it
/// stands. An `--out` that ends in `..` gets the same line. Rejects a refusal behind the
/// connection, which names the missing server instead, a
/// path whose end is dropped, which would write the record at the directory's name (issue 65, W5
/// and W6; issue 107, pull request 86's first run C4), and other words for a path that ends in
/// `..`.
#[test]
fn a_record_to_a_path_that_names_a_directory_is_refused_ahead_of_any_connection() {
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("kept")).expect("lay the directory");
    let base = dir.path().to_str().expect("a UTF-8 path");
    for end in [
        "kept/",
        "kept/.",
        "record.json/",
        "record.json/.",
        "kept/..",
    ] {
        let out = format!("{base}/{end}");
        let output = run(&["record", "--request", "dashboard-update-1", "--out", &out]);
        assert_eq!(output.status.code(), Some(1), "{end}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), "", "{end}");
        let line = format!(
            "factory-runtime: {out}: --out names no file, as a path that ends with `/` or `/.` \
             names a directory; no record was written; choose a file's path\n"
        );
        assert_eq!(String::from_utf8_lossy(&output.stderr), line);
    }
    let entries = |dir: &std::path::Path| fs::read_dir(dir).unwrap().count();
    assert_eq!(entries(dir.path()), 1);
    assert_eq!(entries(&dir.path().join("kept")), 0);
}

/// An export to a directory that stands ends at status 1 with one line on the error stream, with
/// no server named, and leaves the directory as it was. Rejects an export that connects ahead of
/// its first step, which names the missing server instead.
#[test]
fn an_export_to_a_directory_that_stands_is_refused_ahead_of_any_connection() {
    let dir = TempDir::new();
    dir.write("kept.md", "An earlier set.\n");
    let to = dir.path().to_str().expect("a UTF-8 path");
    let output = run(&["export", "--request", "dashboard-update-1", "--to", to]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = format!(
        "factory-runtime: {to}: an entry stands there, and the export writes none over it\n"
    );
    assert_eq!(stderr, line);
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["kept.md"]);
}

/// A service at the address that answers in another protocol than the server's gets the same
/// line, with its cause in plain words and no type of the library. The cause's words vary with
/// the moment the service closes the connection, so the case holds the line's two ends, a cause
/// between them, and no word of the library's types. Rejects the library's answer printed in
/// its debug form, which names its types inside braces, and a line with nothing as its cause.
#[test]
fn a_service_of_another_protocol_at_the_address_is_named_in_plain_words() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address").to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\n\r\n");
        }
    });
    let output = command(&["answer", "--request", "an-id", "--as", "ada"])
        .env("TEMPORAL_ADDRESS", &address)
        .env("TEMPORAL_NAMESPACE", "default")
        .output()
        .expect("run the binary");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let start = format!("factory-runtime: no connection to the Temporal server at {address}: ");
    let end = "; the commands need a server that listens at the address TEMPORAL_ADDRESS names\n";
    let cause = stderr
        .strip_prefix(start.as_str())
        .and_then(|rest| rest.strip_suffix(end));
    assert!(cause.is_some_and(|cause| !cause.is_empty()), "{stderr}");
    for word in ["Status", "tonic", "Error", "{", "get_system_info"] {
        assert!(!stderr.contains(word), "{word}: {stderr}");
    }
}

/// A line that cannot be written changes no status: a refusal whose standard error is a full
/// device ends at the refusal's status 3, a misuse whose standard error is one ends at 2, and a
/// call for help whose standard output is one ends at 0. Rejects a command that prints by a
/// macro that panics there, which ends at 101.
#[test]
fn a_line_that_cannot_be_written_leaves_the_status_as_it_is() {
    let full = || {
        fs::File::options()
            .write(true)
            .open("/dev/full")
            .expect("the full device")
    };
    let refused = command(&["request", "/nonexistent/request.json"])
        .stderr(Stdio::from(full()))
        .status()
        .expect("run the binary");
    assert_eq!(refused.code(), Some(3));
    let misused = command(&["deliver"])
        .stderr(Stdio::from(full()))
        .status()
        .expect("run the binary");
    assert_eq!(misused.code(), Some(2));
    let helped = command(&["--help"])
        .stdout(Stdio::from(full()))
        .status()
        .expect("run the binary");
    assert_eq!(helped.code(), Some(0));
}

/// `answer` in a name of 201 bytes ends at status 1 with the bound named, ahead of the missing
/// server variables and so of any connection; one of 200 bytes passes that bound, and in a
/// holder's form it goes on to them. Rejects a name that reaches the update, where the record would
/// refuse it, and a bound counted in characters.
#[test]
fn answer_refuses_a_name_longer_than_a_holders_ahead_of_its_connection() {
    let said = |name: &str| {
        let output = run(&["answer", "--request", "an-id", "--as", name]);
        assert_eq!(output.status.code(), Some(1), "{name}");
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let refused = "factory-runtime: --as: a name of 201 bytes: expected at most 200\n";
    assert_eq!(said(&"k".repeat(201)), refused);
    assert_eq!(said(&format!("{}k", "é".repeat(100))), refused);
    let told = said(&"k".repeat(200));
    assert!(told.contains("TEMPORAL_ADDRESS"), "{told}");
    let told = said(&"é".repeat(100));
    assert!(
        told.starts_with("factory-runtime: --as: field `as`: "),
        "{told}"
    );
}

/// `answer` in the empty name ends at status 1 with the rule of a holder's name, in the form of a
/// malformed `--request`'s refusal, ahead of the missing server variables. Rejects an answer that
/// no holder can have sent and that the record alone would refuse.
#[test]
fn answer_refuses_an_empty_name_ahead_of_its_connection() {
    let output = run(&["answer", "--request", "an-id", "--as", ""]);
    assert_eq!(output.status.code(), Some(1));
    let refused = "factory-runtime: --as: field `as`: expected ASCII letters, digits, - and _ \
                   alone, found \"\"\n";
    assert_eq!(String::from_utf8_lossy(&output.stderr), refused);
}

/// `answer` in a name that holds a blank ends as in the empty one. Rejects a rule that asks for a
/// name alone.
#[test]
fn answer_refuses_a_name_no_holder_can_have_ahead_of_its_connection() {
    let output = run(&["answer", "--request", "an-id", "--as", "ada lin"]);
    assert_eq!(output.status.code(), Some(1));
    let refused = "factory-runtime: --as: field `as`: expected ASCII letters, digits, - and _ \
                   alone, found \"ada lin\"\n";
    assert_eq!(String::from_utf8_lossy(&output.stderr), refused);
}

/// `answer` that names the authority version 0 ends at status 1 ahead of the missing server
/// variables: the first version is 1. Rejects an answer that no duty can count.
#[test]
fn answer_refuses_the_version_0_ahead_of_its_connection() {
    let output = run(&[
        "answer",
        "--request",
        "an-id",
        "--as",
        "ada",
        "--authority",
        "0",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let refused = "factory-runtime: --authority: field `authority`: expected a version of 1 or \
                   above, found 0\n";
    assert_eq!(String::from_utf8_lossy(&output.stderr), refused);
}

/// The worker reads its holders file at its start, ahead of its connection: a file of another
/// version, one of a byte above the bound, one of a tebibyte with no bytes laid, `/dev/zero`, which
/// is no regular file, and a file that is not there, each end it at status 1 with the file and the
/// refusal named, ahead of the missing server variables. Rejects a worker that reads
/// the file at a resolution, or takes no account of it, and a read of the whole file ahead of the
/// bound, which the tebibyte ends.
#[test]
fn worker_refuses_a_holders_file_it_cannot_read_at_its_start() {
    let dir = TempDir::new();
    let later = dir.write("holders.json", r#"{"version": 1, "holders": []}"#);
    let missing = dir.path().join("missing.json");
    let empty = r#"{"version": 0, "holders": []}"#;
    let blank = " ".repeat(1_048_577 - empty.len());
    let long = dir.write("long.json", &format!("{empty}{blank}"));
    let sparse = dir.write("sparse.json", "");
    let file = std::fs::File::options().write(true).open(&sparse);
    let laid = file.and_then(|file| file.set_len(1 << 40));
    laid.expect("a sparse file");
    let endless = std::path::PathBuf::from("/dev/zero");
    for (file, named) in [
        (&later, "field `version`"),
        (&long, "field `text`: expected at most 1048576 bytes"),
        (&sparse, "field `text`: expected at most 1048576 bytes"),
        (&endless, "expected a regular file, or a link to one"),
        (&missing, "missing.json"),
    ] {
        let file = file.to_str().expect("a UTF-8 path");
        let args = [
            "worker",
            "--apply",
            "sh a",
            "--verify",
            "sh v",
            "--holders",
            file,
        ];
        let output = run(&args);
        assert_eq!(output.status.code(), Some(1), "{file}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(named) && stderr.contains(file), "{stderr}");
        assert!(!stderr.contains("TEMPORAL_"), "{stderr}");
    }
}

/// A worker whose umask takes off an owner bit that the runtime needs on its own entries ends at
/// status 1 at its start, with one line that names the umask and the bits, and makes no
/// connection to a server that listens; under 0022 and 0077 it goes on and connects. Each umask
/// is set in a shell that becomes the worker. Rejects a worker that starts under 0200, where a
/// laying and a reply meet a refused mode at every attempt, a reply with no end (issue 107); a
/// check of the owner's write bit alone; and one that refuses a umask of group and other bits.
#[test]
fn a_worker_whose_umask_takes_an_owner_bit_ends_at_its_start_with_no_connection() {
    // Whether a worker under `umask` connected to a server of its own, inside 20 seconds and
    // ahead of its end, and how it ended, by its own end or the case's kill behind that.
    let started = |umask: &str| {
        let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
        let waits = server.set_nonblocking(true);
        waits.expect("a listener that does not wait");
        let mut worker = Command::new("sh")
            .args(["-c", r#"umask "$1" && shift && exec "$@""#, "sh", umask])
            .arg(env!("CARGO_BIN_EXE_factory-runtime"))
            .args(["worker", "--apply", "sh a", "--verify", "sh v"])
            .env("TEMPORAL_ADDRESS", server.local_addr().unwrap().to_string())
            .env("TEMPORAL_NAMESPACE", "default")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start the worker");
        let until = Instant::now() + Duration::from_secs(20);
        let mut ended = false;
        let mut connected = false;
        while !connected && !ended && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
            ended = worker.try_wait().expect("look at the worker").is_some();
            connected = server.accept().is_ok();
        }
        let _ = worker.kill();
        (
            connected,
            worker.wait_with_output().expect("the worker's end"),
        )
    };
    for (umask, bits) in [("0200", "0200"), ("0500", "0500"), ("0777", "0700")] {
        let (connected, output) = started(umask);
        assert!(!connected, "{umask}: the worker connected");
        assert_eq!(output.status.code(), Some(1), "{umask}");
        let line = format!(
            "factory-runtime: the worker's umask {umask} takes the owner's bits {bits} off the \
             files and directories it creates: start it under one that leaves them, as 0022 or \
             0077\n"
        );
        assert_eq!(String::from_utf8_lossy(&output.stderr), line, "{umask}");
    }
    for umask in ["0022", "0077"] {
        let (connected, output) = started(umask);
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(connected, "{umask}: the worker made no connection: {said}");
    }
}

/// Runs the binary with `args` on the server at `address`, in the namespace `default`.
fn run_at(address: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(args)
        .env("TEMPORAL_ADDRESS", address)
        .env("TEMPORAL_NAMESPACE", "default")
        .output()
        .expect("run the binary")
}

/// A local address where nothing listens: port 1, below the range from which the system gives a
/// listener a free port, and where the cases take it that no program of the host listens. A port
/// that a case binds and drops can go to another case's listener.
fn nothing_listens() -> std::net::SocketAddr {
    ([127, 0, 0, 1], 1).into()
}

/// `transfer` at a local port where nothing listens ends at 3 and says that the transfer has no
/// outcome. Rejects a failed connection reported at 1, which reads as the update's refusal (the
/// inline review's second finding). With its standard error on a full device it ends at 3 as
/// well, where a print macro that panics there ends it at 101.
#[test]
fn a_transfer_with_no_connection_ends_at_3_with_no_outcome() {
    let address = nothing_listens();
    let mut transfer = Command::new(env!("CARGO_BIN_EXE_factory-runtime"));
    transfer
        .args(["transfer", "--request", "dashboard-update-1", "--to", "kai"])
        .args(["--expect", "1"])
        .env("TEMPORAL_ADDRESS", address.to_string())
        .env("TEMPORAL_NAMESPACE", "default");
    let output = transfer.output().expect("run the binary");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("the transfer has no outcome"), "{stderr}");
    let full = fs::File::options().write(true).open("/dev/full");
    let unwritten = transfer.stderr(full.expect("the full device")).status();
    assert_eq!(unwritten.expect("run the binary").code(), Some(3));
}

/// `record` at a local port where nothing listens ends at 3 with the connection's line and writes
/// nothing at `--out` or on standard output, and at an address that is no `host:port` it ends at 1
/// with the address's refusal. Rejects a failed connection reported at 1, which a script reads as
/// the engine's end of the update or as no update of the id, and a malformed address read at 3,
/// which the same command again never settles.
#[test]
fn a_record_with_no_connection_ends_at_3_and_writes_nothing() {
    let dir = TempDir::new();
    let out = dir.path().join("record.json");
    let address = nothing_listens().to_string();
    let line = format!(
        "factory-runtime: no connection to the Temporal server at {address}: Connection refused \
         (os error 111); the commands need a server that listens at the address \
         TEMPORAL_ADDRESS names\n"
    );
    let refused = "factory-runtime: TEMPORAL_ADDRESS is not an address of the form host:port\n";
    for to in [out.to_str().expect("a UTF-8 path"), "-"] {
        let args = ["record", "--request", "an-id", "--out", to];
        for (at, status, told) in [(&*address, 3, &*line), ("127.0.0.1", 1, refused)] {
            let output = run_at(at, &args);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!((output.status.code(), &*stderr), (Some(status), told));
            assert!(output.stdout.is_empty());
        }
    }
    let left = fs::read_dir(dir.path()).expect("read the directory");
    assert_eq!(left.count(), 0, "an entry stands beside --out");
}

/// `record` at an `--out` in a directory that does not stand, with no name of the runtime's trees
/// in its path, ends at status 1 ahead of any connection, at an address where nothing listens,
/// with the line that says so and its step, written here by hand, and makes no directory. Under
/// `Runs`, a tree's name in another case, the request's trees decide, so the command goes on to
/// its connection. Rejects a look behind the connection, which ends at status 3 with the server
/// named; a line that sends the caller to another file, which the caller named already; and a
/// look that takes a path under a tree's name, whose line is the tree's.
#[test]
fn a_record_into_a_directory_that_does_not_stand_is_refused_ahead_of_any_connection() {
    let dir = TempDir::new();
    let address = nothing_listens().to_string();
    let read = |out: &str| {
        let output = run_at(&address, &["record", "--request", "an-id", "--out", out]);
        assert!(output.stdout.is_empty(), "{out}");
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), stderr)
    };
    let out = format!("{}/gone/record.json", dir.path().display());
    let line = format!(
        "factory-runtime: request an-id: invalid: {out}: the directory of --out does not stand, \
         and no record was written; make that directory, or name an --out in a directory that \
         stands\n"
    );
    // Under a temporary directory whose own path holds a tree's name, every path is the
    // request's trees' to decide, and the refusal ahead of the connection is passed over.
    let trees = ["assignments", "runs", "holds"];
    let tree = |name: &OsStr| trees.iter().any(|tree| name.eq_ignore_ascii_case(tree));
    let base = dir
        .path()
        .canonicalize()
        .expect("the temporary directory resolves");
    if base.iter().any(tree) {
        eprintln!("{}: under a tree's name: passed over", base.display());
    } else {
        assert_eq!(read(&out), (Some(1), line));
    }
    let connection = format!(
        "factory-runtime: no connection to the Temporal server at {address}: Connection refused \
         (os error 111); the commands need a server that listens at the address \
         TEMPORAL_ADDRESS names\n"
    );
    let tree = format!("{}/Runs/an-id/record.json", dir.path().display());
    assert_eq!(read(&tree), (Some(3), connection));
    let left = fs::read_dir(dir.path()).expect("read the directory");
    assert_eq!(left.count(), 0, "a directory came to stand");
}

/// Eight commands that connect tell an unset `TEMPORAL_ADDRESS`, and then an unset
/// `TEMPORAL_NAMESPACE`, with what the variable holds, in one text written here by hand: at
/// status 1, and `request`, on a copy of the shipped request in a directory of the case's own,
/// at 3. Rejects a line that names the variable alone, the address's words under the
/// namespace's name, and a command of the eight with a text of its own.
#[test]
fn an_unset_address_or_namespace_is_told_with_what_the_variable_holds() {
    let namespace =
        "factory-runtime: TEMPORAL_NAMESPACE is unset, empty or not Unicode; set it to \
                     the name of a namespace that the server holds\n";
    let dir = TempDir::new();
    let request = dir.path().join("request.json");
    fs::copy(example("request.json"), &request).expect("copy the shipped request");
    let request = request.to_str().expect("a UTF-8 path");
    let set = dir.path().join("set");
    let set = set.to_str().expect("a UTF-8 path");
    let cases: [(&[&str], i32); 8] = [
        (&["worker", "--apply", "true", "--verify", "true"], 1),
        (&["request", request], 3),
        (&["answer", "--request", "an-id", "--as", "ada"], 1),
        (
            &[
                "transfer",
                "--request",
                "an-id",
                "--to",
                "kai",
                "--expect",
                "1",
            ],
            1,
        ),
        (&["record", "--request", "an-id", "--out", "-"], 1),
        (&["export", "--request", "an-id", "--to", set], 1),
        (&["allocation", "--out", "-"], 1),
        (&["updates"], 1),
    ];
    for (args, status) in cases {
        let told = |output: Output| {
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            (output.status.code(), stderr)
        };
        let unset = told(run(args));
        assert_eq!(unset, (Some(status), UNSET_ADDRESS.to_owned()), "{args:?}");
        let mut addressed = command(args);
        addressed.env("TEMPORAL_ADDRESS", "127.0.0.1:7233");
        let unset = told(addressed.output().expect("run the binary"));
        assert_eq!(unset, (Some(status), namespace.to_owned()), "{args:?}");
    }
}

/// A request file that misspells `successor` is refused by the missing field's name, the
/// reader's order (part 2 of the contract), and one clause behind it names the field that a
/// request does not have, each line written here by hand: of several such fields the first in the
/// file's order, with the count of the others; and with none, the refusal as it was. Rejects a
/// refusal that names the missing field alone, one that names the unknown field first, and a
/// clause that takes the first such name by the names' order, `alpha` here, for the file's.
#[test]
fn a_missing_field_is_told_with_the_field_that_a_request_does_not_have() {
    let dir = TempDir::new();
    let file = dir.path().join("request.json");
    let path = file.to_str().expect("a UTF-8 path");
    let cases = [
        (
            r#""sucessor": "lin", "#,
            "; the file holds `sucessor`, a field that a request does not have",
        ),
        (
            r#""zeta": 1, "sucessor": "lin", "alpha": null, "#,
            "; the file holds `zeta`, a field that a request does not have, and 2 more such",
        ),
        ("", ""),
    ];
    for (fields, clause) in cases {
        let text = format!(
            r#"{{"version": 0, "id": "an-id", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row", "owner": "ada", {fields}
            "duty_deadline_seconds": 5, "deadline_seconds": 30, "result": "result.json"}}"#
        );
        fs::write(&file, text).expect("lay the request");
        let output = run(&["request", path]);
        let told = format!(
            "factory-runtime: {path}: field `successor`: missing beside the owner{clause}\n"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!((output.status.code(), &*stderr), (Some(3), &*told));
    }
}

/// A limits' file that the reader refuses, for a bound of 0, ends `allocate` at 1 with the file and
/// the field's name, and a text that is no JSON object with the file and no field named, each
/// ahead of any connection: the server's address is a listener of the test's, which no connection
/// reaches. Rejects an `allocate` that sends the change and leaves the refusal to the record,
/// which ends at 3 or 0.
#[test]
fn allocate_refuses_a_limits_file_by_the_field_name_with_no_connection() {
    let dir = TempDir::new();
    let zero = r#"{"version": 0, "instructions": "leads", "limits": [{"scope": "reports",
        "responsibility": "board", "leads_at_most": 2, "held_at_most": 0, "spare_seconds": 60}]}"#;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener
        .set_nonblocking(true)
        .expect("a listener that does not block");
    let address = listener.local_addr().expect("the listener's address");
    let held = Some("field `limits[0].held_at_most`");
    for (text, named) in [(zero, held), ("[1]", None)] {
        let file = dir.write("limits.json", text);
        let args = [
            "allocate",
            "--file",
            file.to_str().expect("a UTF-8 path"),
            "--expect",
            "0",
        ];
        let output = run_at(&address.to_string(), &args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert!(output.stdout.is_empty());
        assert!(
            stderr.contains(&format!("{}: ", file.display())),
            "{stderr}"
        );
        match named {
            Some(named) => assert!(stderr.contains(named), "{stderr}"),
            None => assert!(!stderr.contains("field `"), "{stderr}"),
        }
        assert!(listener.accept().is_err(), "allocate opened a connection");
    }
}

/// `allocate` at a local port where nothing listens ends at 3, for a change that expects version 0
/// and one that expects version 1, with the line that the change has no outcome, the connection's
/// own cause with the address and the server the commands need, and `allocation` there ends at 1
/// with the connection's line and nothing written; at an address that is no `host:port`,
/// `allocate` ends at 1 with the address's refusal. Rejects a failed connection told as 15 seconds
/// that no one spent, which sends the caller to a worker; a failed connection read as the
/// allocation's refusal of a change, at 1, also one read as no allocation, which a change that
/// expects 1 would take for version 0, and a malformed address read as no outcome, which the same
/// command again never settles.
#[test]
fn allocate_with_no_connection_ends_at_3_with_no_outcome() {
    let dir = TempDir::new();
    let file = dir.write(
        "limits.json",
        r#"{"version": 0, "instructions": "leads", "limits": []}"#,
    );
    let (file, out) = (
        file.to_str().expect("a UTF-8 path"),
        dir.path().join("out.json"),
    );
    let address = nothing_listens().to_string();
    let line = format!(
        "factory-runtime: the change has no outcome: no connection to the Temporal server at \
         {address}: Connection refused (os error 111); the commands need a server that listens at \
         the address TEMPORAL_ADDRESS names; the same command again or allocation settles it\n"
    );
    for expect in ["0", "1"] {
        let output = run_at(&address, &["allocate", "--file", file, "--expect", expect]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!((output.status.code(), stderr.as_ref()), (Some(3), &*line));
        assert!(output.stdout.is_empty());
    }
    let output = run_at(
        &address,
        &["allocation", "--out", out.to_str().expect("a UTF-8 path")],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    let named = format!("factory-runtime: no connection to the Temporal server at {address}: ");
    assert!(stderr.starts_with(&named), "{stderr}");
    assert!(output.stdout.is_empty() && !out.exists());
    let output = run_at("127.0.0.1", &["allocate", "--file", file, "--expect", "1"]);
    let refused = "factory-runtime: TEMPORAL_ADDRESS is not an address of the form host:port\n";
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!((output.status.code(), stderr.as_ref()), (Some(1), refused));
    assert!(output.stdout.is_empty());
}

/// The usage names the allocation's two commands in their forms. Rejects a usage that leaves
/// either out.
#[test]
fn the_usage_names_the_allocation_s_two_commands() {
    let output = run(&["allocate"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    for form in [
        "\n  factory-runtime allocate --file <f> --expect <n>\n",
        "\n  factory-runtime allocation --out <file>\n",
    ] {
        assert!(stderr.contains(form), "{stderr}");
    }
}

/// A request whose `id` is the allocation's id in the engine is refused by `id` ahead of any
/// connection, so no update of a request takes that id. Rejects an allocation's id that the rule
/// of an `id` takes.
#[test]
fn a_request_of_the_allocation_s_id_is_refused_by_id() {
    let id = factory_runtime::workflow::ALLOCATION_ID;
    let (_dir, file) = request(r#""dashboard-update-1""#, &format!("{id:?}"));
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `id`"), "{stderr}");
}

/// `--request` with the allocation's id ends `answer`, `transfer` and `record` at 1 each, in the
/// request reader's words on the rule of an `id`, ahead of any connection. Rejects an `answer`
/// that hands the id to the engine, which writes its signal to the allocation's history and has no
/// verdict of it, a `transfer` or a `record` that asks the allocation's run, and one of the three that
/// ends above 0 for want of a server alone.
#[test]
fn an_answer_a_transfer_and_a_record_of_the_allocation_s_id_are_refused_by_id() {
    let id = factory_runtime::workflow::ALLOCATION_ID;
    let words = r#"field `id`: expected ASCII letters, digits, - and _ alone, found "factory-runtime.allocation""#;
    for form in [
        "answer --request <id> --as ada",
        "transfer --request <id> --to kai --expect 1",
        "record --request <id> --out record.json",
    ] {
        let args = form.replace("<id>", id);
        let output = run(&args.split(' ').collect::<Vec<_>>());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{form}: {stderr}");
        assert!(stderr.contains(words), "{form}: {stderr}");
    }
}

/// `record` and `allocation` refuse an `--out` of a staging name's form ahead of any connection,
/// and go on to it with another `.tmp` name; `allocation` refuses there as well a name that begins
/// as the result's staging files do, in any case, which `record` refuses behind its read. Rejects
/// a refusal of every `.tmp` name, and an `allocation` that goes on with the result's prefix.
#[test]
fn an_out_that_spells_a_staging_name_is_refused_ahead_of_any_connection() {
    let (dir, address) = (TempDir::new(), nothing_listens().to_string());
    let reserved = "a name the runtime reserves for its staging files; no record was written; ";
    let none = "no connection";
    for (name, lines, ends) in [
        ("r.71-0.tmp", [reserved; 2], [1, 1]),
        ("r.71.tmp", [none; 2], [3, 1]),
        (".Result-staging-r", [none, reserved], [3, 1]),
    ] {
        let out = dir.path().join(name).display().to_string();
        let forms = ["record --request an-id --out", "allocation --out"];
        for ((form, line), status) in forms.into_iter().zip(lines).zip(ends) {
            let args = form.split(' ').chain([&*out]).collect::<Vec<_>>();
            let output = run_at(&address, &args);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(status), "{form}: {stderr}");
            assert!(stderr.contains(line), "{form}: {stderr}");
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0, "{form}");
        }
    }
}

/// `record` and `allocation` each refuse, ahead of any connection, an `--out` in an export's staging
/// directory, which goes with it where that export fails. Rejects a guard that looks at the last
/// name alone, and one that a single command of the two has.
#[test]
fn an_out_in_a_staging_directory_is_refused_by_either_command() {
    let (dir, address) = (TempDir::new(), nothing_listens().to_string());
    fs::create_dir(dir.path().join(".x.export-1-2-3")).expect("lay a staging directory");
    let out = dir.path().join(".x.export-1-2-3/out.json");
    let line = format!(
        "factory-runtime: {}: it lies in .x.export-1-2-3, an export's staging directory, which \
         that export renames or removes; choose another directory\n",
        out.display()
    );
    let ends = ["record --request an-id --out", "allocation --out"].map(|form| {
        let args = form.split(' ').chain(out.to_str()).collect::<Vec<_>>();
        let output = run_at(&address, &args);
        (
            output.status.code(),
            String::from_utf8(output.stderr).unwrap(),
        )
    });
    assert_eq!(ends, [(Some(1), line.clone()), (Some(1), line)]);
}
