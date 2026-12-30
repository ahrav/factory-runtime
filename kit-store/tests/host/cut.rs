//! The tests interrupt `setup` and `remove`, then check recovery with either command.

use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{symlink, MetadataExt};
use std::sync::Mutex;

const UNFINISHED: &str = ".config.json";
const FEW_OPEN: &str = "ulimit -n 64";
const SMALL_FILES: &str = "ulimit -f 64; ulimit -c 0";
const ENDED_PROCESS: u32 = u32::MAX;
const SUBSCRIPTION: &str = "store/made.tool/subscriptions/made/tool";

fn call(host: &Host, words: &[&str]) -> Command {
    let mut call = host.command();
    call.args(["--no-units", "--top", &host.path("store")])
        .args(["--host", "made-host"])
        .args(words);
    call
}

fn under(ahead: &[&str], call: &Command) -> Output {
    let mut all = Command::new(ahead[0]);
    let given = call.get_envs();
    all.args(&ahead[1..])
        .arg(call.get_program())
        .args(call.get_args())
        .envs(given.filter_map(|(name, value)| Some((name, value?))))
        .stdin(Stdio::null());
    all.output().unwrap()
}

fn limited(limits: &str, call: &Command) -> Output {
    // Children inherit an ignored SIGXFSZ disposition, so `limited` restores the default action.
    let ahead = ["env", "--default-signal=XFSZ", "sh", "-c"];
    let run = format!("{limits}; exec \"$@\"");
    under(&[&ahead[..], &[&run, "sh"]].concat(), call)
}

const FAULTS: &str = r##"
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_long, c_uint, c_void, CStr, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::{env, fs};
extern "C" {
    fn dlsym(from: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dirfd(dir: *mut c_void) -> c_int;
    fn telldir(dir: *mut c_void) -> c_long;
    fn __errno_location() -> *mut c_int;
}
thread_local!(static SAYS: Cell<bool> = const { Cell::new(false) });
fn error(selects: &[(&str, PathBuf)]) -> c_int {
    static SEEN: AtomicUsize = AtomicUsize::new(0);
    let named = |(by, at): &(&str, PathBuf)| env::var_os(by).is_some_and(|name| name == at.as_os_str());
    if SAYS.get() || !selects.iter().any(named) {
        return 0;
    }
    let seen = SEEN.fetch_add(1, Relaxed);
    let error: c_int = env::var("ERRORS").map_or(5, |all| {
        all.split(',').nth(seen).map_or(0, |error| error.parse().unwrap())
    });
    if error != 0 && env::var_os("QUIET").is_none() {
        SAYS.set(true);
        eprintln!("a made fault");
        SAYS.set(false);
    }
    if error < 0 {
        let at = |name| env::var_os(name).unwrap();
        fs::rename(at("FROM"), at("TO")).unwrap();
        return 0;
    }
    error
}
#[no_mangle]
pub unsafe extern "C" fn readdir64(dir: *mut c_void) -> *mut c_void {
    let before = *__errno_location();
    let at = fs::read_link(format!("/proc/self/fd/{}", dirfd(dir))).unwrap_or_default();
    let mut selects = Vec::new();
    if telldir(dir) == 0 {
        selects.push(("LISTING", at.clone()));
    }
    let next = dlsym(-1isize as *mut c_void, c"readdir64".as_ptr());
    *__errno_location() = before;
    let entry = std::mem::transmute::<_, extern "C" fn(*mut c_void) -> *mut c_void>(next)(dir);
    let own = *__errno_location();
    if !entry.is_null() {
        let name = CStr::from_ptr((entry as *const c_char).add(19));
        selects.push(("ENTRY", at.join(OsStr::from_bytes(name.to_bytes()))));
    }
    let made = error(&selects);
    *__errno_location() = if made != 0 { made } else { own };
    if made != 0 { std::ptr::null_mut() } else { entry }
}
#[no_mangle]
pub unsafe extern "C" fn opendir(path: *const c_char) -> *mut c_void {
    let at = OsStr::from_bytes(CStr::from_ptr(path).to_bytes()).into();
    let made = error(&[("OPEN", at)]);
    if made != 0 {
        *__errno_location() = made;
        return std::ptr::null_mut();
    }
    let next = dlsym(-1isize as *mut c_void, c"opendir".as_ptr());
    std::mem::transmute::<_, extern "C" fn(*const c_char) -> *mut c_void>(next)(path)
}
type Look = extern "C" fn(c_int, *const c_char, c_int, c_uint, *mut c_void) -> c_int;
#[no_mangle]
pub unsafe extern "C" fn statx(
    dir: c_int, path: *const c_char, flags: c_int, mask: c_uint, to: *mut c_void,
) -> c_int {
    if !path.is_null() {
        let at = OsStr::from_bytes(CStr::from_ptr(path).to_bytes()).into();
        let made = error(&[("LOOK", at)]);
        if made != 0 {
            *__errno_location() = made;
            return -1;
        }
    }
    let next = dlsym(-1isize as *mut c_void, c"statx".as_ptr());
    std::mem::transmute::<_, Look>(next)(dir, path, flags, mask, to)
}
#[no_mangle]
pub unsafe extern "C" fn readlink(path: *const c_char, to: *mut c_char, room: usize) -> isize {
    let at = OsStr::from_bytes(CStr::from_ptr(path).to_bytes()).into();
    let made = error(&[("LINK", at)]);
    if made != 0 {
        *__errno_location() = made;
        return -1;
    }
    let next = dlsym(-1isize as *mut c_void, c"readlink".as_ptr());
    std::mem::transmute::<_, extern "C" fn(*const c_char, *mut c_char, usize) -> isize>(next)(path, to, room)
}
unsafe fn makes(path: *const c_char) -> bool {
    let at = PathBuf::from(OsStr::from_bytes(CStr::from_ptr(path).to_bytes()));
    let made = error(&[("MAKE", at.parent().unwrap_or(&at).to_owned())]);
    if made != 0 {
        *__errno_location() = made;
    }
    made != 0
}
#[no_mangle]
pub unsafe extern "C" fn mkdir(path: *const c_char, mode: c_uint) -> c_int {
    if makes(path) {
        return -1;
    }
    let next = dlsym(-1isize as *mut c_void, c"mkdir".as_ptr());
    std::mem::transmute::<_, extern "C" fn(*const c_char, c_uint) -> c_int>(next)(path, mode)
}
#[no_mangle]
pub unsafe extern "C" fn open64(path: *const c_char, flags: c_int, mode: c_uint) -> c_int {
    if flags & 0o100 != 0 && makes(path) {
        return -1;
    }
    let next = dlsym(-1isize as *mut c_void, c"open64".as_ptr());
    std::mem::transmute::<_, extern "C" fn(*const c_char, c_int, c_uint) -> c_int>(next)(path, flags, mode)
}
fn has_large(dir: &Path) -> bool {
    let mut entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries.any(|entry| match entry.file_type() {
        Ok(kind) if kind.is_dir() => has_large(&entry.path()),
        _ => entry.metadata().is_ok_and(|seen| seen.len() > 500_000),
    })
}
#[no_mangle]
pub unsafe extern "C" fn write(fd: c_int, from: *const c_void, size: usize) -> isize {
    let at = fs::read_link(format!("/proc/self/fd/{fd}")).unwrap_or_default();
    let crowded = env::var_os("CROWDED").map(PathBuf::from);
    if crowded.is_some_and(|dir| at.starts_with(dir.parent().unwrap()) && has_large(&dir)) {
        *__errno_location() = 28;
        return -1;
    }
    let below = env::var_os("BELOW").map(PathBuf::from).filter(|dir| at.starts_with(dir));
    let made = error(&[("WRITE", at), ("BELOW", below.unwrap_or_default())]);
    if made != 0 {
        *__errno_location() = made;
        return -1;
    }
    let next = dlsym(-1isize as *mut c_void, c"write".as_ptr());
    std::mem::transmute::<_, extern "C" fn(c_int, *const c_void, usize) -> isize>(next)(fd, from, size)
}
"##;

/// `LISTING=DIR` in `faults` selects `readdir64` calls whose directory descriptor resolves to `DIR` and whose starting `telldir` is zero. `ENTRY=PATH`
/// selects the full entry path built from that directory and the returned name. `OPEN=PATH`, `LOOK=PATH` and `LINK=PATH` match the pathname argument
/// to `opendir`, `statx` and `readlink` byte for byte. Each loaded instance of the library counts selected calls. With `ERRORS` unset, each fails with
/// `EIO`; otherwise the N-th selected call uses the N-th number. The call proceeds normally when that number is zero or the list is exhausted. At a
/// number below zero the library moves the file `FROM` to `TO` ahead of the call, which then proceeds. `MAKE=DIR` selects `mkdir` and `O_CREAT` calls
/// whose target has parent `DIR`. `WRITE=PATH` selects writes to `PATH`. `BELOW=DIR` selects writes to the files below `DIR`. When `QUIET` is unset,
/// each selected call with a nonzero value prints `a made fault` to stderr.
pub fn faulty(faults: &[String], host: &Host, words: &[&str]) -> Output {
    behind(faults, host, &call(host, words))
}

pub fn behind(faults: &[String], host: &Host, call: &Command) -> Output {
    let [source, library] = ["faults.rs", "faults.so"].map(|name| host.path(name));
    fs::write(&source, FAULTS).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut rustc = Command::new(rustc);
    rustc.args(["--edition", "2021", "--crate-type", "cdylib", "-o"]);
    let made = rustc.args([&library, &source]).output().unwrap();
    assert!(made.status.success(), "{made:?}");
    let library = format!("LD_PRELOAD={library}");
    let faults = faults.iter().map(String::as_str);
    let ahead: Vec<_> = ["env", &library].into_iter().chain(faults).collect();
    under(&ahead, call)
}

/// `nth(error, turn)` selects `error` at the one-based `turn` in each loaded instance of the fault library.
pub fn nth(error: i32, turn: usize) -> String {
    format!("ERRORS={}{error}", "0,".repeat(turn - 1))
}

pub fn met(out: &Output) -> bool {
    text(&out.stderr).contains("a made fault")
}

fn unlisted(dir: &Path, host: &Host, words: &[&str]) -> Output {
    faulty(&[format!("LISTING={}", dir.display())], host, words)
}

fn listing(dir: &Path) -> BTreeSet<String> {
    let mut find = Command::new("find");
    let out = find
        .arg(dir)
        .args(["-mindepth", "1", "-printf", "%P %y %s\n"]);
    let all = text(&out.output().unwrap().stdout);
    all.lines().map(str::to_owned).collect()
}

fn told(host: &Host) -> Value {
    json_at(&host.dir.join("channel/hosts/made-host.json"))
}

fn bare() -> Host {
    let host = Host::bare();
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    symlink("mine", host.dir.join("work/kit")).unwrap();
    host.ship("echo release one \"$@\"");
    host
}

fn empty() -> Host {
    let host = bare();
    host.top(&["setup", &host.path("channel.json")], 0);
    host
}

fn without_own_join() -> Host {
    let host = empty();
    let store = host.dir.join("store");
    fs::remove_file(store.join("joins/this-host.kit-store.json")).unwrap();
    fs::remove_dir_all(store.join("store/this-host.kit-store")).unwrap();
    host
}

/// `Job` attempts to kill and reap the child even when an assertion unwinds the stack.
struct Job(Child);

impl Drop for Job {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `at_work` returns the host, the running job, and the path to the release program the job keeps.
fn at_work() -> (Host, Job, PathBuf) {
    let host = empty();
    change(&host.dir.join("made.json"), |join| {
        join["links"] = json!([])
    });
    host.ship("[ \"$1\" != wait ] || exec sleep 600\necho release one \"$@\"");
    host.top(&["join", &host.path("made.json")], 0);
    let mut job = Command::new(host.dir.join("work/tool"));
    let job = Job(job.arg("wait").spawn().unwrap());
    let begun = std::time::Instant::now();
    while host.uses().is_empty() && begun.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(5));
    }
    let digest = host.uses()[0]["digest"].as_str().unwrap().to_owned();
    let releases = host.dir.join("store/store/made.tool/releases");
    let program = releases.join(digest).join("bin/tool");
    (host, job, program)
}

fn whole() -> Host {
    let host = empty();
    host.top(&["join", &host.path("made.json")], 0);
    directory(host.dir.join("said/made")).unwrap();
    symlink(host.path("said"), host.dir.join("store/words")).unwrap();
    let written = format!("store/.state.json.new-{ENDED_PROCESS}");
    fs::write(host.dir.join(written), "{").unwrap();
    host
}

fn cut_setup() -> Host {
    let host = bare();
    let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
    let out = limited(SMALL_FILES, &call(&host, &["setup", &channel, &made]));
    assert!(!out.status.success(), "{out:?}");
    host
}

fn cut_removal(place: &str) -> Host {
    let host = whole();
    let store = host.dir.join("store");
    fs::write(store.join("notes"), "mine").unwrap();
    directory(store.join(place).join("d/".repeat(80))).unwrap();
    let out = limited(FEW_OPEN, &call(&host, &["remove"]));
    assert_eq!(out.status.code(), Some(1), "{place}: {out:?}");
    let said = text(&out.stderr);
    assert!(said.contains("Too many open files"), "{place}: {said}");
    host
}

#[test]
fn a_setup_that_was_cut_off_on_a_new_host_is_finished_by_setup_and_ended_by_remove() {
    let rows = [("ulimit -f 0; ulimit -c 0", false), (SMALL_FILES, true)];
    for (limits, marked) in rows {
        for next in ["setup", "remove"] {
            let host = bare();
            let store = host.dir.join("store");
            directory(&store).unwrap();
            fs::set_permissions(&store, Permissions::from_mode(0o777)).unwrap();
            let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
            let setup = ["setup", &channel, &made];
            let out = limited(limits, &call(&host, &setup));
            assert!(!out.status.success(), "{limits}: {out:?}");
            assert_eq!(store.join(UNFINISHED).exists(), marked, "{limits}");
            let mode = store.metadata().unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
            let said = host.top(&["pass"], 1);
            assert!(said.contains("config.json: No such file"), "{said}");
            if marked {
                host.top(&["join", &made], 1);
            }
            assert_eq!(host.start(), "own x");
            if next == "remove" {
                host.top(&["remove"], i32::from(!marked));
                assert_eq!(store.exists(), !marked, "{limits}");
                assert_eq!(host.start(), "own x");
            }
            host.top(&setup, 0);
            assert!(!store.join(UNFINISHED).exists());
            assert_eq!(host.start(), "release one x");
        }
    }
}

#[test]
fn a_removal_that_was_cut_off_is_finished_by_remove_and_by_setup() {
    for place in ["store", "joins", "lays", "tmp", "checks", "bin"] {
        for next in ["remove", "setup"] {
            let host = cut_removal(place);
            let store = host.dir.join("store");
            assert_eq!(host.start(), "own x");
            let setup = ["setup", &host.path("channel.json"), &host.path("made.json")];
            let link = || fs::read_link(host.dir.join("work/kit")).unwrap();
            match next {
                "setup" => {
                    host.top(&setup, 0);
                    assert_eq!(host.start(), "release one x", "{place}");
                    assert_ne!(link(), Path::new("mine"));
                    assert!(!store.join(UNFINISHED).exists());
                }
                _ => {
                    host.top(&["remove"], 0);
                    assert_eq!(host.start(), "own x", "{place}");
                    assert_eq!(link(), Path::new("mine"));
                    assert_eq!(listing(&store), ["notes f 4".to_owned()].into());
                }
            }
            assert_eq!(fs::read_to_string(store.join("notes")).unwrap(), "mine");
        }
    }
}

#[test]
fn a_directory_of_another_hand_is_neither_taken_nor_emptied() {
    let made = whole();
    let read = |name: &str| fs::read_to_string(made.dir.join("store").join(name)).unwrap();
    let mark = format!("{UNFINISHED}={}", read("config.json"));
    let join = format!("joins/made.tool.json={}", read("joins/made.tool.json"));
    let part = |writer: &str| format!(".{UNFINISHED}.new-{writer}");
    let [ended, draft, signed, zero] = ["4294967295", "draft", "+1", "0"].map(part);
    let (to_lock, holds) = (format!("{ended}@pass.lock"), format!("{ended}/one=1"));
    let (other, pipe) = (format!("{UNFINISHED}=mine"), format!("{UNFINISHED}|"));
    let (link, to) = (
        format!("{UNFINISHED}@notes"),
        format!("notes={}", read("config.json")),
    );
    let (yes, no) = (Some(true), Some(false));
    let rows: [(&[&str], Option<bool>, Option<bool>); 23] = [
        (&[], yes, no),
        (&["pass.lock"], yes, no),
        (&["pass.lock=mine"], yes, no),
        (&["pass.lock", &ended], yes, no),
        (&["pass.lock", &mark, "bin/one=1", "notes=mine"], yes, yes),
        (&["pass.lock", &link, "bin/one=1", &to], yes, yes),
        (&["pass.lock", &mark, &join], no, no),
        (&["pass.lock", &mark, "joins/made.tool.json=mine"], no, no),
        (&["pass.lock", &mark, "joins=mine"], no, no),
        (&["pass.lock", &other, "bin/one=1"], no, no),
        (&["pass.lock", &pipe], no, no),
        (&[&mark, "bin/one=1"], no, no),
        (&[&ended], no, no),
        (&["pass.lock", &draft], no, no),
        (&["pass.lock", &signed], no, no),
        (&["pass.lock", &zero], no, no),
        (&["pass.lock", &to_lock], no, no),
        (&["pass.lock", &holds], no, no),
        (&["pass.lock", "store/one=1"], no, no),
        (&["pass.lock", "words=mine"], no, no),
        (&["pass.lock", "notes=mine"], no, no),
        (&["notes=mine"], no, no),
        (&["pass.lock|"], None, no),
    ];
    for (entries, setup, remove) in rows {
        for (word, taken) in [("setup", setup), ("remove", remove)] {
            let Some(taken) = taken else { continue };
            let host = Host::bare();
            let store = host.dir.join("store");
            directory(&store).unwrap();
            for entry in entries {
                let (name, bytes) = entry.split_once('=').unwrap_or((entry, ""));
                directory(store.join(name).parent().unwrap()).unwrap();
                match (name.strip_suffix('|'), name.split_once('@')) {
                    (Some(name), _) => {
                        let made = Command::new("mkfifo").arg(store.join(name)).status();
                        assert!(made.unwrap().success());
                    }
                    (_, Some((name, to))) => symlink(to, store.join(name)).unwrap(),
                    _ => fs::write(store.join(name), bytes).unwrap(),
                }
            }
            let before = listing(&store);
            let channel = host.path("channel.json");
            let words = if word == "setup" {
                &["setup", &channel][..]
            } else {
                &["remove"]
            };
            let out = under(&["timeout", "60"], &call(&host, words));
            let row = format!("{word} {entries:?}: {out:?}");
            assert_eq!(out.status.code(), Some(i32::from(!taken)), "{row}");
            let notes = |all: BTreeSet<String>| all.into_iter().filter(|e| e.starts_with("notes"));
            match (word, taken) {
                (_, false) => assert_eq!(listing(&store), before, "{row}"),
                ("remove", _) => assert!(listing(&store).into_iter().eq(notes(before)), "{row}"),
                _ => {
                    assert!(store.join("config.json").exists(), "{row}");
                    assert!(notes(listing(&store)).eq(notes(before)), "{row}");
                    assert!(!store.join("bin/one").exists(), "{row}");
                }
            }
        }
    }
}

#[test]
fn an_unfinished_file_with_the_process_number_of_the_call_keeps_no_directory() {
    let host = without_own_join();
    let store = host.dir.join("store");
    fs::rename(store.join("config.json"), store.join(UNFINISHED)).unwrap();
    let file = format!("{}/.program.new-", store.display());
    let files = format!(": > '{file}'$$; : > '{file}+'$$");
    let out = limited(&files, &call(&host, &["remove"]));
    assert!(out.status.success(), "{out:?}");
    let left = listing(&store).into_iter().collect::<Vec<_>>();
    assert!(
        left.len() == 1 && left[0].starts_with(".program.new-+"),
        "{left:?}"
    );
}

#[test]
fn a_file_of_another_hand_in_a_directory_that_cannot_be_listed_stays() {
    for mode in [0o300, 0o700] {
        let host = Host::bare();
        let store = host.dir.join("store");
        directory(&store).unwrap();
        fs::write(store.join("store"), "mine").unwrap();
        fs::set_permissions(&store, Permissions::from_mode(mode)).unwrap();
        let out = unlisted(&store, &host, &["setup", &host.path("channel.json")]);
        assert_eq!(out.status.code(), Some(1), "{mode:o}: {out:?}");
        let said = text(&out.stderr);
        assert!(said.contains("File exists"), "{mode:o}: {said}");
        assert!(!store.join(UNFINISHED).exists(), "{mode:o}");
        host.top(&["remove"], 1);
        assert_eq!(fs::read_to_string(store.join("store")).unwrap(), "mine");
    }
}

#[test]
fn a_removal_that_cannot_list_a_directory_of_the_store_keeps_the_store() {
    for place in ["joins", "store"] {
        let host = whole();
        let store = host.dir.join("store");
        let out = unlisted(&store.join(place), &host, &["remove"]);
        assert_eq!(out.status.code(), Some(1), "{place}: {out:?}");
        let said = text(&out.stderr);
        assert!(said.contains("Input/output error"), "{place}: {said}");
        assert!(store.join("config.json").exists(), "{place}: {said}");
        assert_eq!(host.start(), "release one x", "{place}");
        host.top(&["remove"], 0);
        assert!(!store.exists());
        assert_eq!(host.start(), "own x");
    }
    let host = cut_removal("store");
    let out = unlisted(&host.dir.join("store/joins"), &host, &["remove"]);
    let said = text(&out.stderr);
    assert!(said.contains("Input/output error"), "{said}");
    host.top(&["remove"], 0);
}

#[test]
fn a_pass_that_cannot_list_the_stores_of_the_campaigns_brings_them_the_next_release() {
    let host = whole();
    host.ship("echo release two \"$@\"");
    let store = host.dir.join("store/store");
    fs::set_permissions(&store, Permissions::from_mode(0o300)).unwrap();
    host.pass();
    assert_eq!(host.start(), "release two x");
    let faults = told(&host)["faults"].clone();
    let fault = faults["cleanup"][1].to_string();
    assert!(fault.contains("Permission denied"), "{faults}");
    assert!(faults["joins"].is_null(), "{faults}");
}

#[test]
fn a_go_that_was_used_leaves_its_name_to_the_next_one_in_a_store_that_lost_a_record() {
    for lists in [true, false] {
        let whole = Whole::new();
        let host = &whole.host;
        let ship = |a: &str| {
            let lead = ("LEAD.md", "read this\n");
            whole.ship(&[lead, ("ops/tick", TICK), ("a", a)]);
            host.pass();
        };
        ship("1");
        let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
        let store = host.dir.join("store");
        fs::remove_file(store.join("joins/this-host.kit-store.json")).unwrap();
        if !lists {
            fs::set_permissions(store.join("store"), Permissions::from_mode(0o300)).unwrap();
        }
        for a in ["2", "3"] {
            ship(a);
            assert!(!go.exists(), "{lists}, {a}");
            says(&go, format!("release {a}\n")).unwrap();
            let said = host.pass();
            assert_eq!(whole.read("a"), a, "{said}");
            let faults = told(host)["faults"].clone();
            let parts: Vec<_> = faults.as_object().unwrap().keys().collect();
            assert_eq!(parts, ["cleanup"], "{faults}");
        }
    }
}

#[test]
fn a_file_in_the_place_of_a_link_stays_where_the_look_at_it_fails() {
    let host = whole();
    let link = host.dir.join("work/kit");
    fs::remove_file(&link).unwrap();
    fs::write(&link, "mine").unwrap();
    let look = format!("LOOK={}", link.display());
    // Without a number each look fails.
    for (one, named) in [
        (Some(nth(5, 1)), "expected a link"),
        (Some(nth(2, 1)), "expected a link"),
        (None, "Input/output error"),
    ] {
        let faults: Vec<_> = [look.clone()].into_iter().chain(one).collect();
        let out = faulty(&faults, &host, &["pass"]);
        assert!(met(&out), "{faults:?}: {out:?}");
        let now = fs::read_to_string(&link).unwrap();
        assert_eq!(now, "mine", "{faults:?}: {out:?}");
        let said = host.top(&["status"], 1);
        let why = format!("work/kit: {named}");
        assert!(said.contains(&why), "{faults:?}: {said}");
    }
}

/// Rejects a pass that leaves a link at the release of before where one look at it fails, since the launcher starts the new one by then.
#[test]
fn a_link_moves_with_its_launcher_where_one_look_at_it_fails() {
    for error in [5, 2] {
        let host = whole();
        let link = host.dir.join("work/kit");
        host.ship("echo release two \"$@\"");
        let made = host.path("made.json");
        for words in [&["pass"][..], &["join", &made]] {
            let look = format!("LOOK={}", link.display());
            let out = faulty(&[look, nth(error, 1)], &host, words);
            assert!(met(&out), "{error}, {words:?}: {out:?}");
            assert!(out.status.success(), "{error}, {words:?}: {out:?}");
            host.top(&["status"], 0);
            assert_eq!(host.start(), "release two x", "{error}, {words:?}");
            let by_link = Command::new(link.join("bin/tool")).arg("x").output();
            let by_link = text(&by_link.unwrap().stdout);
            assert_eq!(by_link, "release two x", "{error}, {words:?}");
        }
    }
}

#[test]
fn a_pass_goes_on_where_one_look_at_its_working_directory_fails() {
    for turn in [1, 2] {
        let host = whole();
        host.ship("echo release two \"$@\"");
        let look = format!("LOOK={}", host.path("store/tmp"));
        let out = faulty(&[look, nth(5, turn)], &host, &["pass"]);
        assert!(met(&out) && out.status.success(), "{turn}: {out:?}");
        assert_eq!(host.start(), "release two x", "{turn}");
        assert_eq!(told(&host)["campaigns"][0]["release"], 2, "{turn}");
    }
}

#[test]
fn a_leave_and_a_removal_with_one_disk_error_leave_a_job_its_release() {
    let own = ["leave", "made", "tool"];
    let store = "store/made.tool";
    let publication = "store/made.tool/publication-tool.json";
    let releases = "store/made.tool/releases";
    let trash = "store/made.tool/trash";
    for (left, words, call_of, place, error) in [
        (false, &own[..], "LISTING", store, 5),
        (false, &own, "ENTRY", publication, 5),
        (false, &own, "OPEN", store, 2),
        (false, &own, "LOOK", SUBSCRIPTION, 2),
        (false, &own, "LOOK", publication, 2),
        (false, &own, "OPEN", releases, 2),
        (false, &own, "OPEN", trash, 2),
        (false, &["remove"], "OPEN", store, 2),
        (false, &["remove"], "LOOK", SUBSCRIPTION, 2),
        (false, &["remove"], "LOOK", publication, 2),
        (false, &["remove"], "OPEN", releases, 2),
        (false, &["remove"], "OPEN", trash, 2),
        (true, &["remove"], "OPEN", store, 2),
        (true, &["remove"], "OPEN", releases, 2),
        (true, &["remove"], "LISTING", store, 5),
        (true, &["remove"], "LOOK", store, 5),
        (true, &["remove"], "LOOK", "joins/made.tool.json", 5),
        (true, &["pass"], "OPEN", releases, 2),
    ] {
        for turn in 1.. {
            let (host, job, mut program) = at_work();
            if place == trash {
                let runs = || fs::read_to_string(format!("/proc/{}/comm", job.0.id())).unwrap();
                let begun = std::time::Instant::now();
                while runs() != "sleep\n" && begun.elapsed() < Duration::from_secs(60) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                let tree = program.ancestors().nth(2).unwrap();
                let digest = tree.file_name().unwrap().to_str().unwrap();
                let aside = host.dir.join("store").join(trash);
                directory(&aside).unwrap();
                let aside = aside.join(format!("releases.{digest}.1"));
                fs::set_permissions(tree, Permissions::from_mode(0o700)).unwrap();
                fs::rename(tree, &aside).unwrap();
                program = aside.join("bin/tool");
            }
            if left {
                host.top(&own, 0);
                symlink("nowhere", host.dir.join("store/store/aaa.tool")).unwrap();
            }
            let at = format!("{call_of}={}", host.dir.join("store").join(place).display());
            let out = faulty(&[at.clone(), nth(error, turn)], &host, words);
            assert!(program.exists(), "{words:?} {at} {turn}: {out:?}");
            let named = text(&out.stderr).contains("Input/output error");
            let ends = match words {
                ["remove"] => out.status.code() == Some(1),
                _ => out.status.success() || named,
            };
            assert!(ends, "{words:?} {at} {turn}: {out:?}");
            drop(job);
            host.top(&["remove"], 0);
            assert!(!host.dir.join("store").exists());
            if !met(&out) {
                assert!(turn > 1, "{words:?} {at}");
                break;
            }
        }
    }
}

#[test]
fn the_archive_of_a_leave_has_its_records_and_a_removal_names_each_place_with_a_program() {
    let host = three_ways_in();
    let records = host.dir.join("state/store");
    let archived = |name: &str| {
        let mut all = proof::below(&records);
        all.retain(|path| path.ends_with(name));
        all
    };
    script(&host.dir.join("work/also"), "echo edited \"$@\"");
    let look = format!("LOOK={}", host.path("work/tool.own"));
    let out = faulty(&[look, "ERRORS=0,5,5".into()], &host, &LEAVE);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let copies = archived("/work/also");
    assert_eq!(copies.len(), 1);
    let said = host.top(&["remove"], 0);
    let place = copies[0].split_once("/programs/").unwrap().0;
    assert!(said.contains(&format!("{place}/programs")), "{said}");

    for turn in 1.. {
        let host = whole();
        let records = host.dir.join("state/store");
        let store = host.dir.join("store").join(SUBSCRIPTION);
        let look = format!("LOOK={}", store.join("selection.json").display());
        let out = faulty(&[look, nth(5, turn)], &host, &LEAVE);
        if !out.status.success() {
            let why = "selection.json: Input/output error";
            assert!(text(&out.stderr).contains(why), "{turn}: {out:?}");
            host.top(&LEAVE, 0);
        }
        let mut all = proof::below(&records).into_iter();
        let kept = all.any(|path| path.ends_with("/selection.json"));
        assert!(kept, "{turn}: {out:?}");
        if !met(&out) {
            assert!(turn > 1);
            break;
        }
    }
}

#[test]
fn a_leave_lists_a_store_anew_behind_one_error_and_names_the_second() {
    for (call_of, errors, second) in [
        ("ENTRY", "5", None),
        ("ENTRY", "5,13", Some("Permission denied")),
        ("OPEN", "2", None),
        ("OPEN", "2,2", Some("made.tool: No such file or directory")),
    ] {
        let (host, job, program) = at_work();
        let store = host.dir.join("store/store/made.tool");
        let all = || {
            fs::read_dir(&store)
                .unwrap()
                .map(|entry| entry.unwrap().path())
        };
        let publications = || -> BTreeSet<_> {
            let own = |path: &PathBuf| path.to_str().unwrap().contains("/publication-");
            all().filter(own).collect()
        };
        let before = publications();
        let at = match call_of {
            "ENTRY" => all().last().unwrap(),
            _ => store.clone(),
        };
        let faults = [
            format!("{call_of}={}", at.display()),
            format!("ERRORS={errors}"),
        ];
        let out = faulty(&faults, &host, &["leave", "made", "tool"]);
        assert!(met(&out) && program.exists(), "{faults:?}: {out:?}");
        if let Some(second) = second {
            assert_eq!(out.status.code(), Some(1), "{faults:?}: {out:?}");
            assert!(text(&out.stderr).contains(second), "{faults:?}: {out:?}");
            assert_eq!(publications(), before);
        } else {
            assert!(out.status.success(), "{faults:?}: {out:?}");
        }
        drop(job);
    }
}

#[test]
fn a_campaigns_revision_stays_where_one_listing_in_a_pass_fails() {
    for (call_of, error) in [("LISTING", 5), ("OPEN", 5), ("OPEN", 2)] {
        for turn in 1.. {
            let host = whole();
            let own = host.made("own", "echo release one repaired \"$@\"");
            host.top(&["revise", "made", "tool", &own], 0);
            host.ship("echo release two \"$@\"");
            let at = host.path("store/store/made.tool/subscriptions/made");
            let fault = [format!("{call_of}={at}"), nth(error, turn)];
            let out = faulty(&fault, &host, &["pass"]);
            assert!(out.status.success(), "{fault:?}: {out:?}");
            assert_eq!(host.start(), "release one repaired x", "{fault:?}");
            // The pass must record either a hold for release 2 or the I/O error at subscriptions/made.
            let state = json_at(&host.dir.join("store/state.json"));
            let decided = state["held"]["made/tool"]
                .to_string()
                .contains("Release 2 waits: ");
            let faults = state["faults"].to_string();
            let named = faults.contains("subscriptions/made: Input/output error");
            assert!(decided || named, "{fault:?}: {state}");
            let said = host.pass();
            assert!(said.contains("Release 2 waits: "), "{fault:?}: {said}");
            assert_eq!(host.start(), "release one repaired x", "{fault:?}");
            if !met(&out) {
                assert!(turn > 1);
                break;
            }
        }
    }
}

#[test]
fn an_answer_names_the_listing_that_failed_and_keeps_the_release_that_it_knows() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    fleet.activate("2");
    fleet.round();
    let (host, store) = (&fleet.host, fleet.host.path("store-1"));
    let at = format!("LISTING={store}/store/c1.tool/subscriptions/c1");
    let words = [
        "--top",
        &store,
        "--host",
        "h1",
        "effective",
        "c1",
        "tool",
        "--json",
    ];
    let answer = |turn| {
        let out = faulty(&[at.clone(), nth(5, turn)], host, &words);
        let said: Value = serde_json::from_slice(&out.stdout).unwrap();
        (met(&out), out.status.code(), said)
    };
    let (hit, status, whole) = answer(9);
    let own = &whole["selected"];
    assert_eq!((hit, status, &own["release"]), (false, Some(0), &json!(2)));
    // The effective command uses the first listing of subscriptions/c1 to identify the selected release.
    let (hit, status, said) = answer(1);
    assert_eq!(
        (hit, status, &said["selected"]),
        (true, Some(2), &json!("unknown")),
        "{said}"
    );
    let why = said["why"].to_string();
    assert!(
        why.contains("subscriptions/c1: Input/output error"),
        "{said}"
    );
    // The effective command uses the second listing of subscriptions/c1 to populate selected.at.
    let (hit, status, said) = answer(2);
    let known = json!({"release": 2, "digest": own["digest"], "at": null});
    assert_eq!(
        (hit, status, &said["selected"]),
        (true, Some(0), &known),
        "{said}"
    );
}

const LEAVE: [&str; 3] = ["leave", "made", "tool"];

/// After `made` joins, `work/also` and `work/tool` run release one's `bin/tool`, and `aside/kit` points to release one. Before the join, `aside/kit`
/// points to `mine`.
fn three_ways_in() -> Host {
    let host = empty();
    let [also, link] = ["work/also", "aside/kit"].map(|name| host.path(name));
    script(Path::new(&also), "echo own \"$@\"");
    directory(host.dir.join("aside")).unwrap();
    symlink("mine", &link).unwrap();
    change(&host.dir.join("made.json"), |join| {
        join["programs"][&also] = "bin/tool".into();
        join["links"] = json!([link])
    });
    host.top(&["join", &host.path("made.json")], 0);
    host
}

fn starts(program: &Path) -> String {
    let out = Command::new(program).arg("x").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    text(&out.stdout)
}

#[derive(Debug, PartialEq)]
enum Stage {
    Joined,
    ProgramsBack,
    AllBack,
}

fn stage(host: &Host) -> Stage {
    let places = ["work/also", "work/tool", "aside/kit"];
    let [also, tool, link] = places.map(|name| host.dir.join(name));
    let back = fs::read_link(&link).unwrap() == Path::new("mine");
    assert_eq!(link.join("bin/tool").exists(), !back);
    let own = ["work/also.own", "work/tool.own"].map(|name| host.dir.join(name).exists());
    match ([&*starts(&also), &*starts(&tool)], back) {
        (["release one x", "release one x"], false) => {
            assert_eq!(own, [true; 2]);
            Stage::Joined
        }
        (["own x", "own x"], false) => Stage::ProgramsBack,
        (["own x", "own x"], true) => {
            assert_eq!(own, [false; 2]);
            Stage::AllBack
        }
        mix => panic!("{mix:?}"),
    }
}

#[test]
fn a_leave_and_a_removal_change_nothing_where_a_launcher_or_a_link_does_not_read() {
    for words in [&LEAVE[..], &["remove"]] {
        for (closed, path) in [("work/tool", "work/tool"), ("aside", "aside/kit")] {
            let host = three_ways_in();
            let place = host.dir.join(closed);
            let mode = place.metadata().unwrap().permissions();
            fs::set_permissions(&place, Permissions::from_mode(0o0)).unwrap();
            let said = host.top(words, 1);
            let why = format!("{}: Permission denied", host.path(path));
            assert!(said.contains(&why), "{words:?}: {said}");
            fs::set_permissions(&place, mode).unwrap();
            assert_eq!(stage(&host), Stage::Joined, "{words:?} {closed}");
            host.top(words, 0);
            assert_eq!(stage(&host), Stage::AllBack, "{words:?} {closed}");
        }
    }
}

#[test]
fn a_leave_with_one_read_error_ends_well_or_is_ended_by_the_next_one() {
    for (call_of, path) in [
        ("LOOK", "work/also"),
        ("LOOK", "work/tool"),
        ("LOOK", "work/tool.own"),
        ("LINK", "aside/kit"),
    ] {
        for turn in 1.. {
            let host = three_ways_in();
            let fault = [format!("{call_of}={}", host.path(path)), nth(5, turn)];
            let out = faulty(&fault, &host, &LEAVE);
            let done = out.status.success();
            let record = host.dir.join("store/joins/made.tool.json");
            assert_eq!(record.exists(), !done, "{fault:?}: {out:?}");
            assert_eq!(stage(&host) == Stage::AllBack, done, "{fault:?}: {out:?}");
            if !done {
                assert!(text(&out.stderr).contains("Input/output error"), "{out:?}");
                host.top(&LEAVE, 0);
                assert_eq!(stage(&host), Stage::AllBack, "{fault:?}");
            }
            if !met(&out) {
                assert!(turn > 1, "{fault:?}");
                break;
            }
        }
    }
}

/// A place fails at two looks in a row. Rejects a `leave` that ends well then, one that takes such a launcher for a changed one and moves its program
/// away, and one that forgets the join.
#[test]
fn a_leave_that_cannot_read_a_place_loses_nothing_and_the_next_one_ends_it() {
    for (call_of, path) in [
        ("LOOK", "work/also"),
        ("LOOK", "work/tool"),
        ("LINK", "aside/kit"),
    ] {
        for turn in 1.. {
            let host = three_ways_in();
            let at = host.path(path);
            let fault = [format!("{call_of}={at}"), format!("{},5", nth(5, turn))];
            let out = faulty(&fault, &host, &LEAVE);
            if !met(&out) {
                // One look comes ahead of the first change, and one ahead of the change of this place.
                assert!(turn > 2, "{fault:?}");
                break;
            }
            assert_eq!(out.status.code(), Some(1), "{fault:?}: {out:?}");
            let why = format!("{at}: Input/output error");
            assert!(text(&out.stderr).contains(&why), "{fault:?}: {out:?}");
            for name in ["work/also", "work/tool"] {
                let own = host.dir.join(format!("{name}.own")).exists();
                match &*starts(&host.dir.join(name)) {
                    "own x" => {}
                    "release one x" => assert!(own, "{fault:?}: {name}"),
                    said => panic!("{fault:?}: {said}"),
                }
            }
            assert!(host.dir.join("store/joins/made.tool.json").exists());
            host.top(&LEAVE, 0);
            assert_eq!(stage(&host), Stage::AllBack, "{fault:?}");
        }
    }
}

#[test]
fn a_leave_whose_record_does_not_read_keeps_the_lay_and_the_next_one_ends_it() {
    let whole = Whole::new();
    let ship = |lead| whole.ship(&[("LEAD.md", lead), ("ops/tick", TICK)]);
    for lead in ["read this\n", "read that\n"] {
        ship(lead);
        whole.host.pass();
    }
    // The campaign's own text is that of the earlier release.
    fs::write(whole.at("LEAD.md"), "read this\n").unwrap();
    let store = whole.host.dir.join("store");
    let record = store.join("store/whole.camp/subscriptions/whole/camp/selection.json");
    let look = format!("LOOK={}", record.display());
    let leave = ["leave", "whole", "camp"];
    let out = faulty(&[look, "ERRORS=5,5".into()], &whole.host, &leave);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let why = "selection.json: Input/output error";
    assert!(text(&out.stderr).contains(why), "{out:?}");
    for name in ["joins/whole.camp.json", "lays/whole.camp.json"] {
        assert!(store.join(name).exists(), "{name}");
    }
    whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    whole.host.top(&leave, 0);
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    let mut all = proof::below(&whole.host.dir.join("state/store")).into_iter();
    assert!(all.any(|path| path.ends_with("/selection.json")));
}

#[test]
fn a_leave_without_a_release_ends_where_a_look_behind_its_cleanup_fails() {
    for (dir, errors, stays) in [
        ("releases", "0,5", false),
        ("trash", "0,5", false),
        ("releases", "0,5,5", true),
        ("trash", "0,5,5", true),
    ] {
        let host = Host::bare();
        host.own("own");
        host.join_file("made", "v1", &json!({"says": "says"}));
        change(&host.dir.join("made.json"), |join| {
            join["links"] = json!([])
        });
        host.top(&["setup", &host.path("channel.json")], 0);
        host.top(&["join", &host.path("made.json")], 0);
        let place = host.dir.join("store/store/made.tool").join(dir);
        let open = format!("OPEN={}", place.display());
        let out = faulty(&[open, format!("ERRORS={errors}")], &host, &LEAVE);
        assert!(met(&out) && out.status.success(), "{dir}: {out:?}");
        let store = host.dir.join("store/store/made.tool");
        assert_eq!(store.exists(), stays, "{dir} {errors}");
        host.pass();
        assert!(!store.exists(), "{dir} {errors}");
        assert_eq!(starts(&host.dir.join("work/tool")), "own x");
    }
}

/// Somebody changed the launcher, so its program goes into the archive. Rejects a `leave` that ends well and neither moves that program nor names it.
#[test]
fn a_leave_names_the_program_of_a_changed_launcher_where_one_look_at_it_fails() {
    for turn in 1.. {
        let host = three_ways_in();
        let [tool, own] = ["work/tool", "work/tool.own"].map(|name| host.dir.join(name));
        script(&tool, "echo edited");
        let before = fs::read(&own).unwrap();
        let fault = [format!("LOOK={}", own.display()), nth(5, turn)];
        let out = faulty(&fault, &host, &LEAVE);
        let said = text(&out.stdout);
        let mut lines = said.lines();
        let place =
            lines.find_map(|line| line.strip_prefix("the program it had ahead of the store is "));
        let named = place.is_some_and(|place| fs::read(place).is_ok_and(|now| now == before));
        let done = named && !own.exists();
        assert_eq!(out.status.success(), done, "{turn}: {out:?}");
        assert_eq!(starts(&tool), "edited");
        if !met(&out) {
            assert!(turn > 1);
            break;
        }
    }
}

/// The campaign puts its own file in a place between the first look and the change. Rejects a `leave` that goes by the first look, also where the new
/// program is closed to the store.
#[test]
fn a_leave_keeps_what_the_campaign_puts_in_a_place_during_the_call() {
    // The leave looks at `tool.own` once ahead of its first change and once ahead of the change of `tool`.
    for (name, mode, turn) in [
        ("work/tool", 0o755, 1),
        ("work/tool", 0o755, 2),
        ("work/tool", 0o111, 1),
        ("aside/kit", 0, 1),
    ] {
        let host = three_ways_in();
        let (place, new) = (host.dir.join(name), host.dir.join("new"));
        match mode {
            0 => symlink("other", &new).unwrap(),
            mode => {
                script(&new, "echo new");
                fs::set_permissions(&new, Permissions::from_mode(mode)).unwrap();
            }
        }
        let own = new.symlink_metadata().unwrap().ino();
        let faults = [
            format!("LOOK={}", host.path("work/tool.own")),
            nth(-1, turn),
            format!("FROM={}", new.display()),
            format!("TO={}", place.display()),
        ];
        let out = faulty(&faults, &host, &LEAVE);
        let row = format!("{name} {mode:o} {turn}: {out:?}");
        assert!(met(&out) && out.status.success(), "{row}");
        let stands = place.symlink_metadata().unwrap().ino();
        assert_eq!(stands, own, "{row}");
        let said = format!("{} was changed by hand and stays", place.display());
        assert!(text(&out.stdout).contains(&said), "{row}");
        assert_eq!(starts(&host.dir.join("work/also")), "own x");
    }
}

#[test]
fn a_leave_keeps_what_the_campaign_put_in_the_place_of_a_launcher_and_a_link() {
    let long = "a".repeat(300);
    for odd in [
        "nothing",
        "a directory",
        "a closed program",
        "a program of the same length",
        "a socket",
        "tool",
        &long,
    ] {
        let host = empty();
        host.top(&["join", &host.path("made.json")], 0);
        let [tool, link] = ["work/tool", "work/kit"].map(|name| host.dir.join(name));
        let mut launcher = fs::read(&tool).unwrap();
        *launcher.last_mut().unwrap() = b'#';
        fs::remove_file(&tool).unwrap();
        match odd {
            "nothing" => {}
            "a program of the same length" => fs::write(&tool, &launcher).unwrap(),
            "a directory" => fs::create_dir(&tool).unwrap(),
            "a closed program" => {
                script(&tool, "echo mine");
                fs::set_permissions(&tool, Permissions::from_mode(0o111)).unwrap();
            }
            "a socket" => {
                // `sun_path` holds at most 108 bytes.
                let dir = fs::File::open(host.dir.join("work")).unwrap();
                let short = format!("/proc/self/fd/{}/tool", dir.as_raw_fd());
                drop(std::os::unix::net::UnixListener::bind(short).unwrap());
            }
            to => symlink(to, &tool).unwrap(),
        }
        let stands = || {
            let seen = tool.symlink_metadata().ok()?;
            Some((seen.ino(), fs::read_link(&tool).ok()))
        };
        let before = stands();
        fs::remove_file(&link).unwrap();
        fs::write(&link, "mine").unwrap();
        let said = host.top(&LEAVE, 0);
        assert_eq!(stands(), before, "{odd}");
        let why = "the program it had ahead of the store is ";
        assert!(said.contains(why), "{odd}: {said}");
        assert_eq!(fs::read(&link).unwrap(), b"mine", "{odd}");
        assert!(!host.dir.join("store/joins/made.tool.json").exists());
    }
}

#[test]
fn a_program_whose_place_lies_below_a_link_starts_behind_a_leave() {
    for (body, moved) in [
        ("echo release one \"$@\"", false),
        ("echo own \"$@\"", false),
        ("echo own \"$@\"", true),
    ] {
        let host = empty();
        let (file, link) = (host.path("made.json"), host.dir.join("work/kit"));
        let own = host.dir.join("work/mine/bin/tool");
        script(&own, body);
        let before = fs::read(&own).unwrap();
        change(Path::new(&file), |join| {
            join["programs"] = json!({host.path("work/kit/bin/tool"): "bin/tool"})
        });
        host.top(&["join", &file], 0);
        assert!(fs::read_link(&link).unwrap().starts_with(&host.dir));
        if moved {
            fs::remove_file(&own).unwrap();
            symlink("tool.own", &own).unwrap();
        }
        let said = host.top(&LEAVE, 0);
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("mine"));
        let kept = own.with_file_name("tool.own");
        assert_eq!(fs::read(kept).unwrap(), before, "{said}");
        let word = if body.contains("one") {
            "release one x"
        } else {
            "own x"
        };
        assert_eq!(starts(&link.join("bin/tool")), word, "{said}");
    }
}

#[test]
fn a_join_that_fails_takes_its_launcher_back_where_its_link_does_not_read() {
    for renewed in [false, true] {
        for turn in 1.. {
            let host = empty();
            let file = host.path("made.json");
            if renewed {
                host.top(&["join", &file], 0);
            }
            let names = ["side/tool", "side/kit", "side/notes"];
            let [new, link, note] = names.map(|name| host.path(name));
            script(Path::new(&new), "echo own \"$@\"");
            symlink("mine", &link).unwrap();
            fs::write(&note, "mine").unwrap();
            change(Path::new(&file), |join| {
                join["programs"][&new] = "bin/tool".into();
                let links = join["links"].as_array_mut().unwrap();
                links.extend([json!(link), json!(note)]);
            });
            let fault = [format!("LINK={link}"), nth(5, turn)];
            let out = faulty(&fault, &host, &["join", &file]);
            assert_eq!(out.status.code(), Some(1), "{out:?}");
            assert_eq!(starts(Path::new(&new)), "own x", "{turn}: {out:?}");
            assert!(!Path::new(&format!("{new}.own")).exists());
            assert_eq!(fs::read_link(&link).unwrap(), Path::new("mine"));
            if !met(&out) {
                assert!(turn > 1);
                break;
            }
        }
    }
}

#[test]
fn a_link_that_a_join_could_not_look_at_has_its_earlier_target_behind_the_leave() {
    let host = empty();
    let (file, link) = (host.path("made.json"), host.path("work/kit"));
    let fault = [format!("LOOK={link}"), nth(5, 1)];
    let out = faulty(&fault, &host, &["join", &file]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let why = format!("{link}: Input/output error");
    assert!(text(&out.stderr).contains(&why), "{out:?}");
    host.top(&["join", &file], 0);
    host.top(&LEAVE, 0);
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("mine"));
}

#[test]
fn a_link_that_no_place_can_hold_joins_nothing_and_holds_up_no_leave() {
    for (name, why) in [
        (&*"a".repeat(256), "File name too long"),
        ("plain/kit", "Not a directory"),
        ("a\0b", "unexpected NUL byte"),
    ] {
        let host = empty();
        fs::write(host.dir.join("work/plain"), "mine").unwrap();
        let link = host.path(&format!("work/{name}"));
        let file = host.path("made.json");
        let links = |links: Value| change(Path::new(&file), |join| join["links"] = links.clone());
        links(json!([link]));
        let said = host.top(&["join", &file], 1);
        assert!(said.contains(why), "{said}");
        assert!(said.contains("nothing of this campaign changed"), "{said}");
        assert_eq!(host.start(), "own x");
        links(json!([]));
        host.top(&["join", &file], 0);
        let record = host.dir.join("store/joins/made.tool.json");
        change(&record, |laid| laid["links"][&link] = Value::Null);
        host.top(&LEAVE, 0);
        assert_eq!(host.start(), "own x");
        assert!(!record.exists());
    }
}

#[test]
fn an_unlisted_subscription_has_the_line_that_the_build_in_use_gives_too() {
    let host = whole();
    let at = host.dir.join("store/store/made.tool/subscriptions/made");
    let open = |mode| fs::set_permissions(&at, Permissions::from_mode(mode)).unwrap();
    open(0o300);
    let said = host.ok(&["records", &host.path("store")]);
    open(0o700);
    assert!(said.contains("made tool: no release"), "{said}");
}

#[test]
fn a_removal_that_met_an_error_at_the_list_of_its_stores_does_not_end_well() {
    for turn in 1.. {
        let host = whole();
        let at = format!("LISTING={}", host.path("store/store"));
        let out = faulty(&[at, nth(5, turn)], &host, &["remove"]);
        assert_eq!(out.status.success(), !met(&out), "{turn}: {out:?}");
        if !met(&out) {
            assert!(turn > 1);
            break;
        }
        host.top(&["remove"], 0);
        assert!(!host.dir.join("store").exists());
    }
}

#[test]
fn a_left_store_that_does_not_read_holds_up_no_other() {
    for (mode, named) in [(0o0, "made/tool keeps all: "), (0o300, " in cleanup: ")] {
        let (host, job, _) = at_work();
        change(&host.dir.join("made.json"), |join| {
            join["campaign"] = "next".into();
            join["programs"] = json!({host.path("next"): "bin/tool"});
        });
        script(&host.dir.join("next"), "echo own");
        host.top(&["join", &host.path("made.json")], 0);
        let mut second = Command::new(host.dir.join("next"));
        let second = Job(second.arg("wait").spawn().unwrap());
        let uses = "store/store/next.tool/subscriptions/next/tool/uses.jsonl";
        let begun = std::time::Instant::now();
        while !host.dir.join(uses).exists() && begun.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(5));
        }
        for name in ["made", "next"] {
            host.top(&["leave", name, "tool"], 0);
        }
        drop(job);
        drop(second);
        let stores = host.dir.join("store/store");
        let [first, other] = ["made.tool", "next.tool"].map(|name| stores.join(name));
        assert!(first.exists() && other.exists());
        fs::set_permissions(&first, Permissions::from_mode(mode)).unwrap();
        let said = host.pass();
        fs::set_permissions(&first, Permissions::from_mode(0o700)).unwrap();
        let mut lines = said.lines();
        let line = lines.find(|line| line.contains(named)).expect(&said);
        assert!(line.contains("made.tool") && line.contains("Permission denied"));
        assert!(!other.exists(), "{said}");
        host.pass();
        assert!(!first.exists());
    }
}

#[test]
fn a_join_ends_well_beside_a_left_store_that_does_not_read() {
    for (call_of, place, once) in [
        ("LOOK", SUBSCRIPTION, false),
        ("LOOK", "store/made.tool", false),
        ("LISTING", "store/made.tool", true),
    ] {
        let (host, job, program) = at_work();
        host.top(&["leave", "made", "tool"], 0);
        host.join_file("other", "v1", &json!({"says": "says"}));
        let at = host.dir.join("store").join(place);
        let mut faults = vec![format!("{call_of}={}", at.display())];
        faults.extend(once.then(|| nth(5, 1)));
        let out = faulty(&faults, &host, &["join", &host.path("other.json")]);
        assert!(met(&out) && out.status.success(), "{faults:?}: {out:?}");
        assert!(program.exists(), "{faults:?}: {out:?}");
        drop(job);
        host.top(&["remove"], 0);
        assert!(!host.dir.join("store").exists());
    }
}

#[test]
fn a_removal_keeps_a_store_that_does_not_read_and_names_it() {
    let store = "store/made.tool";
    for (call_of, place, named) in [
        (
            "LOOK",
            "joins/made.tool.json",
            "store/made.tool still stands",
        ),
        ("LOOK", store, "made.tool does not read: Input/output error"),
        ("LISTING", store, "store/made.tool: Input/output error"),
        (
            "LOOK",
            SUBSCRIPTION,
            "made/tool: Input/output error (os error 5). The directory",
        ),
    ] {
        let (host, job, program) = at_work();
        host.top(&["leave", "made", "tool"], 0);
        let at = host.dir.join("store").join(place);
        let at = format!("{call_of}={}", at.display());
        let out = faulty(&[at], &host, &["remove"]);
        assert!(met(&out) && program.exists(), "{place}: {out:?}");
        assert_eq!(out.status.code(), Some(1), "{place}: {out:?}");
        assert!(text(&out.stderr).contains(named), "{place}: {out:?}");
        assert!(
            !text(&out.stderr).contains("those jobs"),
            "{place}: {out:?}"
        );
        assert!(host.dir.join("state/store").exists(), "{place}: {out:?}");
        drop(job);
        host.top(&["remove"], 0);
        assert!(!host.dir.join("store").exists());
        assert!(!host.dir.join("state/store").exists());
    }
}

/// Rejects a removal that names the store which it cannot look at and leaves out the job that keeps another one.
#[test]
fn a_removal_names_a_running_job_beside_a_store_that_does_not_read() {
    let (host, job, program) = at_work();
    change(&host.dir.join("made.json"), |join| {
        join["campaign"] = "next".into();
        join["programs"] = json!({host.path("next"): "bin/tool"});
    });
    script(&host.dir.join("next"), "echo own");
    host.top(&["join", &host.path("made.json")], 0);
    // Both stores have the release that the job runs, so both stay.
    for name in ["made", "next"] {
        host.top(&["leave", name, "tool"], 0);
    }
    let next = host.dir.join("store/store/next.tool");
    let look = format!("LOOK={}", next.join("subscriptions/next/tool").display());
    let out = faulty(&[look], &host, &["remove"]);
    let stand = program.exists() && next.exists();
    drop(job);
    assert!(met(&out) && stand, "{out:?}");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let said = text(&out.stderr);
    for named in [
        "next/tool: Input/output error",
        "made/tool releases/",
        "Run remove again when those jobs have ended",
    ] {
        assert!(said.contains(named), "{named}: {said}");
    }
    host.top(&["remove"], 0);
    assert!(!host.dir.join("store").exists());
}

#[test]
fn a_removal_names_the_leave_that_ends_an_empty_record() {
    let host = whole();
    let store = host.dir.join("store");
    directory(store.join("store/other.tool")).unwrap();
    fs::write(store.join("joins/other.tool.json"), "{}").unwrap();
    let said = host.top(&["remove"], 1);
    assert!(said.contains("behind `leave other tool`"), "{said}");
    host.top(&["leave", "other", "tool"], 0);
    host.top(&["remove"], 0);
    assert!(!store.exists());
}

#[test]
fn a_removal_takes_a_link_that_leads_nowhere_with_the_store() {
    for place in ["nowhere", "made.json/below"] {
        let host = whole();
        let link = host.dir.join("store/store/other.tool");
        symlink(host.dir.join(place), link).unwrap();
        host.top(&["remove"], 0);
        assert!(!host.dir.join("store").exists());
    }
}

#[test]
fn a_removal_keeps_a_store_in_the_layout_of_the_first_build() {
    let host = empty();
    let at = |name: &str| host.dir.join("store/store").join(name);
    fs::write(at("publication-tool.lock"), "").unwrap();
    directory(at("releases")).unwrap();
    let said = host.top(&["remove"], 1);
    assert!(said.contains("publication-tool.lock"), "{said}");
    assert!(at("releases").exists());
}

#[test]
fn a_pipe_in_the_place_of_a_record_holds_up_no_removal() {
    for marked in [false, true] {
        let host = whole();
        let at = |name: &str| host.dir.join("store").join(name);
        let pipe = at("joins/a.b.json");
        assert!(Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap()
            .success());
        if marked {
            fs::rename(at("config.json"), at(UNFINISHED)).unwrap();
        }
        let out = under(&["timeout", "60"], &call(&host, &["remove"]));
        assert_eq!(out.status.code(), Some(1), "{marked}: {out:?}");
        assert!(pipe.exists());
    }
}

#[test]
fn a_store_that_cannot_be_listed_is_renewed_and_removed() {
    let host = whole();
    let store = host.dir.join("store");
    let close = || fs::set_permissions(&store, Permissions::from_mode(0o300)).unwrap();
    close();
    host.top(&["setup", &host.path("channel.json")], 0);
    let mode = store.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    directory(store.join(UNFINISHED).join("one")).unwrap();
    close();
    host.top(&["remove"], 0);
    assert!(!store.exists());
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_removal_keeps_a_directory_of_words_and_tells_the_channel() {
    let host = without_own_join();
    let store = host.dir.join("store");
    let words = store.join("words/made");
    directory(&words).unwrap();
    fs::copy(store.join("config.json"), store.join(UNFINISHED)).unwrap();
    let said = host.top(&["remove"], 0);
    assert!(
        said.contains("holds other files, which stay: words"),
        "{said}"
    );
    assert!(words.exists());
    assert!(told(&host)["removed"].is_string());
}

#[test]
fn a_removal_that_waited_for_a_setup_gives_the_programs_back() {
    let host = whole();
    let at = |name: &str| host.dir.join("store").join(name);
    fs::rename(at("joins"), host.dir.join("joins")).unwrap();
    fs::rename(at("config.json"), at(UNFINISHED)).unwrap();
    let turn = fs::File::open(at("pass.lock")).unwrap();
    turn.lock().unwrap();
    let mut remove = call(&host, &["remove"]);
    let mut remove = remove.stdout(Stdio::null()).spawn().unwrap();
    assert!(opens(&remove, &at("pass.lock")));
    fs::rename(host.dir.join("joins"), at("joins")).unwrap();
    fs::rename(at(UNFINISHED), at("config.json")).unwrap();
    drop(turn);
    assert!(remove.wait().unwrap().success());
    assert!(!host.dir.join("store").exists());
    assert!(!host.dir.join("work/tool.own").exists());
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_store_that_lost_its_records_is_not_removed() {
    for lost in [&["joins"][..], &["joins", "store"]] {
        let host = whole();
        assert_eq!(host.start(), "release one x");
        let (store, aside) = (host.dir.join("store"), host.dir.join("aside"));
        directory(&aside).unwrap();
        for name in lost {
            fs::rename(store.join(name), aside.join(name)).unwrap();
        }
        let said = host.top(&["remove"], 1);
        assert!(said.contains("No such file"), "{said}");
        assert!(host.dir.join("work/tool.own").exists());
        assert!(!told(&host)["removed"].is_string());
        for name in lost {
            fs::rename(aside.join(name), store.join(name)).unwrap();
        }
        host.pass();
        assert_eq!(host.start(), "release one x");
        host.top(&["remove"], 0);
        assert_eq!(host.start(), "own x");
    }
}

#[test]
fn a_join_whose_record_is_gone_keeps_its_releases_until_it_joins_again() {
    for lost in ["joins/made.tool.json", "joins"] {
        let host = whole();
        let away = host.dir.join("away");
        fs::rename(host.dir.join("store").join(lost), away).unwrap();
        fs::write(host.dir.join("store/store/publication-page.json"), "{}").unwrap();
        host.top(&["setup", &host.path("channel.json")], 1);
        let records = host.ok(&["records", &host.path("store")]);
        assert_eq!(records, "this-host kit-store: no release", "{lost}");
        let said = host.pass();
        assert!(said.contains("made.tool.json is gone"), "{lost}: {said}");
        assert!(said.contains("publication-page.json"), "{lost}: {said}");
        assert!(!said.contains("publication-page/json"), "{lost}: {said}");
        fs::remove_file(host.dir.join("store/store/publication-page.json")).unwrap();
        let release = host.dir.join("work/kit").canonicalize().unwrap();
        let look = host.path(&format!("store/{SUBSCRIPTION}"));
        for turn in 1.. {
            let faults = [format!("LOOK={look}"), nth(5, turn)];
            let out = faulty(&faults, &host, &["pass"]);
            assert!(release.join("bin/tool").exists(), "{lost}, {turn}: {out:?}");
            assert_eq!(host.start(), "release one x", "{lost}, {turn}");
            if !met(&out) {
                assert!(turn > 2);
                break;
            }
        }
        host.top(&["remove"], 1);
        assert_eq!(host.start(), "release one x", "{lost}");
        assert!(host.dir.join("work/kit/bin/tool").exists(), "{lost}");
        assert!(!told(&host)["removed"].is_string());
        host.top(&["join", &host.path("made.json")], 0);
        assert!(!host.pass().contains("fault since"), "{lost}");
        host.top(&["remove"], 0);
        assert_eq!(host.start(), "own x", "{lost}");
        assert!(!host.dir.join("store").exists());
    }
}

#[test]
fn a_store_that_lost_the_record_of_its_own_join_asks_for_a_setup() {
    let host = empty();
    fs::remove_file(host.dir.join("store/joins/this-host.kit-store.json")).unwrap();
    let said = host.pass();
    assert!(said.contains("`setup` lays it again"), "{said}");
    host.top(&["setup", &host.path("channel.json")], 0);
    assert!(!host.pass().contains("fault since"));
}

#[test]
fn a_pass_deletes_nothing_behind_a_link_in_the_place_of_its_working_directory() {
    let host = empty();
    let (tmp, aside) = (host.dir.join("store/tmp"), host.dir.join("aside"));
    directory(&aside).unwrap();
    fs::write(aside.join("notes"), "mine").unwrap();
    let setup = ["setup", &host.path("channel.json")];
    for (call, to) in [(&["pass"][..], &aside), (&setup, &aside), (&setup, &tmp)] {
        fs::remove_dir_all(&tmp).unwrap();
        symlink(to, &tmp).unwrap();
        host.top(call, 0);
        assert!(tmp.is_dir() && !tmp.is_symlink(), "{call:?}");
    }
    assert_eq!(fs::read_to_string(aside.join("notes")).unwrap(), "mine");
}

#[test]
fn a_kit_of_the_whole_host_leaves_in_a_removal_that_one_campaign_holds_up() {
    let host = whole();
    script(&host.dir.join("there/tool"), "echo there \"$@\"");
    let file = host.dir.join("there.json");
    let join = json!({"campaign": "this-host", "kit": "tool", "contract": "v1",
        "checks": {"says": "says"}, "programs": {host.path("there/tool"): "bin/tool"}});
    fs::write(&file, join.to_string()).unwrap();
    host.top(&["join", file.to_str().unwrap()], 0);
    let work = host.dir.join("work");
    fs::set_permissions(&work, Permissions::from_mode(0o500)).unwrap();
    host.top(&["remove"], 1);
    fs::set_permissions(&work, Permissions::from_mode(0o700)).unwrap();
    assert!(!host.dir.join("there/tool.own").exists());
    assert!(!host.pass().contains("fault since"));
}

#[test]
fn the_stores_own_program_does_not_leave() {
    let host = empty();
    let said = host.top(&["leave", "this-host", "kit-store"], 1);
    assert!(said.contains("`remove` ends both"), "{said}");
    let record = "store/joins/this-host.kit-store.json";
    assert!(host.dir.join(record).exists());
}

#[test]
fn a_join_that_fails_at_its_second_link_is_undone_and_holds_up_no_removal() {
    let host = empty();
    host.top(&["join", &host.path("made.json")], 0);
    script(&host.dir.join("there/tool"), "echo there \"$@\"");
    fs::write(host.dir.join("there/notes"), "mine").unwrap();
    let file = host.dir.join("there.json");
    let links = ["there/kit", "there/notes"].map(|name| host.path(name));
    let join = json!({"campaign": "there", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "programs": {host.path("there/tool"): "bin/tool"}, "links": links});
    fs::write(&file, join.to_string()).unwrap();
    let words = ["join", file.to_str().unwrap()];
    let said = host.top(&words, 1);
    assert!(said.contains("nothing of this campaign changed"), "{said}");
    assert!(!host.dir.join("there/kit").is_symlink());
    assert!(!host.dir.join("there/tool.own").exists());
    let said = host.top(&["leave", "there", "tool"], 1);
    assert!(said.contains("has no join with"), "{said}");
    let state = host.dir.join("store/state.json");
    change(&state, |state| state["reported"] = Value::Null);
    host.pass();
    assert_eq!(told(&host)["kits"], json!(["kit-store", "tool"]));
    change(&file, |join| join["links"] = json!([links[0]]));
    host.top(&words, 0);
    host.top(&["remove"], 0);
    assert!(!host.dir.join("store").exists());
    assert!(!host.dir.join("there/kit").is_symlink());
    let there = Command::new(host.dir.join("there/tool")).arg("x").output();
    assert_eq!(text(&there.unwrap().stdout), "there x");
}

#[test]
fn a_removal_ends_a_join_that_got_no_store() {
    let host = Host::bare();
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
    host.top(&["setup", &channel, &made], 0);
    let store = host.dir.join("store");
    fs::remove_dir_all(store.join("store/made.tool")).unwrap();
    host.top(&["remove"], 0);
    assert!(!store.exists());
    assert_eq!(host.start(), "own x");
    assert!(!host.dir.join("work/tool.own").exists());
}

#[test]
fn a_leave_and_a_removal_that_could_not_give_a_program_back_can_be_called_again() {
    for words in [&["leave", "made", "tool"][..], &["remove"]] {
        let host = whole();
        let work = host.dir.join("work");
        let mode = |mode| fs::set_permissions(&work, Permissions::from_mode(mode)).unwrap();
        mode(0o500);
        let said = host.top(words, 1);
        mode(0o700);
        assert!(said.contains("Permission denied"), "{said}");
        assert_eq!(host.start(), "release one x");
        let said = host.pass();
        assert!(!said.contains("fault since"), "{words:?}: {said}");
        host.top(words, 0);
        assert_eq!(host.start(), "own x");
        assert!(!work.join("tool.own").exists());
        let link = fs::read_link(work.join("kit")).unwrap();
        assert_eq!(link, Path::new("mine"));
    }
}

#[test]
fn a_removal_takes_the_records_that_a_cut_off_leave_had_begun_to_copy() {
    let host = whole();
    let uses = "store/store/made.tool/subscriptions/made/tool/uses.jsonl";
    fs::write(host.dir.join(uses), "x".repeat(1 << 20)).unwrap();
    let out = limited(SMALL_FILES, &call(&host, &["leave", "made", "tool"]));
    assert!(!out.status.success(), "{out:?}");
    let records = host.dir.join("state/store");
    let kept = fs::read_dir(&records).unwrap().next().unwrap().unwrap();
    assert!(kept.path().join("uses.jsonl").exists());
    fs::rename(kept.path(), records.join("made.tool.earlier")).unwrap();
    let said = host.top(&["remove"], 0);
    assert!(!said.contains("stay in"), "{said}");
    assert!(!records.exists() && !host.dir.join("store").exists());
    assert_eq!(host.start(), "own x");
}

const CHANGES: &str = "/^(openat|rename|link|symlink|unlink|rmdir|mkdir|fsync|fchmod|chmod|utimensat|ftruncate|write|copy_file|sendfile)";

fn run(host: &Host, word: &str, ahead: &[&str]) -> Output {
    let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
    let setup = ["setup", &*channel, &*made];
    let words = if word == "setup" { &setup[..] } else { &[word] };
    under(&[&["env"], ahead].concat(), &call(host, words))
}

fn places(host: &Host, word: &str) -> Vec<(String, u32)> {
    let (log, trace) = (host.path("trace"), format!("trace={CHANGES}"));
    let out = run(host, word, &["strace", "-qq", "-o", &log, "-e", &trace]);
    assert!(out.status.success(), "{word}: {out:?}");
    // `strace` identifies a call by its system call name and its occurrence number within calls of that name.
    let mut seen = BTreeMap::<String, u32>::new();
    let mut places = Vec::new();
    for line in fs::read_to_string(log).unwrap().lines() {
        let Some((name, _)) = line.split_once('(') else {
            continue;
        };
        let n = seen.entry(name.to_owned()).or_default();
        *n += 1;
        if name != "openat" || line.contains("O_CREAT") {
            places.push((name.to_owned(), *n));
        }
    }
    places
}

fn kill(host: &Host, word: &str, (name, n): &(String, u32)) -> bool {
    let trace = format!("trace={CHANGES}");
    let fault = std::env::var("FAULT").unwrap_or("signal=KILL".into());
    let kill = format!("inject={name}:{fault}:when={n}");
    let ahead = ["strace", "-qq", "-o/dev/null", "-e", &trace, "-e", &kill];
    let out = run(host, word, &ahead);
    !out.status.success()
}

fn plain(host: &Host, said: &str) -> String {
    let said = said.replace(&host.path(""), "");
    let dated = |word: &&str| word.starts_with("20") && word.contains('T');
    let hex = |part: &str| part.len() >= 12 && part.chars().all(|c| c.is_ascii_hexdigit());
    let word = |word: &str| {
        let parts = word.trim_end_matches(':').split('/');
        let parts = parts.map(|part| if hex(part) { "TREE" } else { part });
        parts.collect::<Vec<_>>().join("/")
    };
    let words = said.split(' ').filter(|word| !dated(word)).map(word);
    words.collect::<Vec<_>>().join(" ")
}

fn end(host: &Host, then: &str) -> String {
    let mut failed = String::new();
    for word in then.split(' ') {
        let out = run(host, word, &[]);
        let said = text(&out.stderr);
        let gone = word == "remove" && said.contains("config.json: No such file");
        if !out.status.success() && !gone {
            failed += &format!("{word}: {}; ", plain(host, &said));
        }
    }
    let starts = host.start();
    let pass = run(host, "pass", &[]).status.code();
    let status = text(&run(host, "status", &[]).stdout);
    let status: Vec<_> = status
        .lines()
        .skip(1)
        .map(|line| plain(host, line))
        .collect();
    let told = fs::read(host.dir.join("channel/hosts/made-host.json")).unwrap_or_default();
    let told: Value = serde_json::from_slice(&told).unwrap_or_default();
    let lines = told["lines"].as_array().into_iter().flatten();
    let lines: Vec<_> = lines
        .map(|line| plain(host, line.as_str().unwrap()))
        .collect();
    let told = (lines, &told["kits"], told["removed"].is_string());
    let link = fs::read_link(host.dir.join("work/kit")).ok();
    let link = link.map(|link| plain(host, link.to_str().unwrap()));
    let mut names = BTreeSet::new();
    for dir in [
        "store",
        "store/joins",
        "store/store",
        "store/bin",
        "store/checks",
        "store/checks/made",
        "work",
    ] {
        for entry in fs::read_dir(host.dir.join(dir)).into_iter().flatten() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let hidden = dir == "work" && name.starts_with('.');
            let rest = name == "pass.lock" || name.starts_with(&format!(".{UNFINISHED}.new-"));
            names.extend((!hidden && !rest).then(|| format!("{dir}/{name}")));
        }
    }
    let kept = fs::read_dir(host.dir.join("state/store"));
    for dir in kept.into_iter().flatten().flatten() {
        for entry in fs::read_dir(dir.path()).unwrap().flatten() {
            let name = entry.file_name().into_string().unwrap();
            names.extend((!name.starts_with('.')).then(|| format!("state/{name}")));
        }
    }
    format!("{failed} | {starts} | {pass:?} | {status:?} | {told:?} | {link:?} | {names:?}")
}

type Made<'a> = &'a (dyn Fn() -> Host + Sync);

fn row(name: &str, made: Made, first: &str, then: &str) -> Vec<String> {
    let host = made();
    let places = places(&host, first);
    let right = [end(&made(), then), end(&host, then)];
    let [next, kills] = [(); 2].map(|()| AtomicU32::new(0));
    let wrong = Mutex::new(Vec::new());
    let work = || {
        while let Some(place) = places.get(next.fetch_add(1, Ordering::Relaxed) as usize) {
            let host = made();
            kills.fetch_add(u32::from(kill(&host, first, place)), Ordering::Relaxed);
            let between = host.start();
            let end = end(&host, then);
            if !right.contains(&end) || !between.ends_with(" x") {
                let end = format!("{first} | {then} | {place:?} | {between} | {end}");
                wrong.lock().unwrap().push(end);
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            scope.spawn(work);
        }
    });
    let wrong = wrong.into_inner().unwrap();
    let (kills, all, bad) = (kills.into_inner(), places.len(), wrong.len());
    println!("{name} | {first} | {then} | {kills} kills at {all} places | {bad} wrong");
    if let Some(end) = wrong.first() {
        println!("right: {right:#?}\nthe first of the others: {end}");
    }
    wrong
}

#[test]
#[ignore = "it needs strace and takes minutes"]
fn count() {
    let back = || {
        let host = whole();
        host.ship("echo release two \"$@\"");
        host.pass();
        let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
        host.ok(&["sign", &channel, &key, "tool"]);
        host.top(&["go-back", "made", "tool", "1", "two is slow"], 0);
        host.pass();
        host
    };
    let noted = || {
        let host = empty();
        fs::write(host.dir.join("store/notes"), "mine").unwrap();
        host
    };
    let removal = || {
        let host = cut_removal("checks");
        fs::remove_file(host.dir.join("store/words")).unwrap();
        host
    };
    let rows: [(&str, Made, &str, &[&str]); 10] = [
        ("a new host", &bare, "setup", &["setup", "remove"]),
        ("a store", &whole, "setup", &["setup", "remove"]),
        ("no campaign", &empty, "remove", &["remove", "setup"]),
        ("notes", &noted, "remove", &["remove", "setup"]),
        ("a join", &whole, "remove", &["remove", "remove setup"]),
        ("a way back", &back, "remove", &["remove", "remove setup"]),
        ("a cut setup", &cut_setup, "setup", &["setup", "remove"]),
        ("a cut setup", &cut_setup, "remove", &["setup", "remove"]),
        ("a cut removal", &removal, "setup", &["setup", "remove"]),
        ("a cut removal", &removal, "remove", &["setup", "remove"]),
    ];
    let mut wrong = Vec::new();
    for (name, made, first, thens) in rows {
        for then in thens {
            wrong.extend(row(name, made, first, then));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Rejects a `leave` that removes the program to which the campaign's own link leads, in its first call and in the one behind a late error.
#[test]
fn a_leave_keeps_the_program_that_a_link_of_the_campaign_starts() {
    for words in [&LEAVE[..], &["remove"]] {
        let host = three_ways_in();
        let tool = host.dir.join("work/tool");
        fs::remove_file(&tool).unwrap();
        symlink("tool.own", &tool).unwrap();
        let said = host.top(words, 0);
        assert_eq!(starts(&tool), "own x", "{words:?}: {said}");
        let place = format!("ahead of the store is {}", host.path("work/tool.own"));
        assert!(said.contains(&place), "{words:?}: {said}");

        let host = empty();
        let [link, own, closed] =
            ["work/kit", "work/mine/bin/tool", "work/mine/private"].map(|name| host.dir.join(name));
        script(&own, "echo own \"$@\"");
        directory(&closed).unwrap();
        symlink("mine", closed.join("link")).unwrap();
        let file = host.path("made.json");
        change(Path::new(&file), |join| {
            join["programs"] = json!({host.path("work/kit/bin/tool"): "bin/tool"});
            join["links"] = json!([link.join("private/link"), link]);
        });
        host.top(&["join", &file], 0);
        fs::remove_file(&own).unwrap();
        symlink("tool.own", &own).unwrap();
        let mode = |mode| fs::set_permissions(&closed, Permissions::from_mode(mode)).unwrap();
        mode(0o0);
        let said = host.top(words, 1);
        mode(0o755);
        assert!(said.contains("private/link: Permission denied"), "{said}");
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("mine"));
        let said = host.top(words, 0);
        assert_eq!(starts(&own), "own x", "{words:?}: {said}");
    }
}

/// Rejects a cleanup that makes this directory anew, which ends a `leave` with 1 on a full disk once its join is gone.
#[test]
fn a_leave_and_a_pass_keep_the_directory_of_the_subscriptions() {
    let (host, job, program) = at_work();
    let place = host.dir.join("store/store/made.tool/subscriptions");
    // An open directory keeps its number from a new one.
    let held = fs::File::open(&place).unwrap();
    let before = held.metadata().unwrap().ino();
    for words in [&LEAVE[..], &["pass"]] {
        host.top(words, 0);
        assert_eq!(place.metadata().unwrap().ino(), before, "{words:?}");
        assert_eq!(fs::read_dir(&place).unwrap().count(), 0, "{words:?}");
    }
    assert!(program.exists());
    drop(job);
    host.top(&["remove"], 0);
}
