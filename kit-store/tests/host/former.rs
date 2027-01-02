//! A process that still runs a former form of a file of the kit is named with the file, the count and its start.

use super::*;
use std::process::{Child, Stdio};

const SAID: &str = "processes still run a former form";

/// A process of the kit's own program. It waits for its input, so it lives until the test ends it.
struct Runs(Child);

impl Runs {
    fn of(whole: &Whole) -> Runs {
        let mut command = Command::new(whole.at("bin/reader"));
        let child = command.stdin(Stdio::piped()).spawn().unwrap();
        // `spawn` comes back behind the `exec`, so the process has its program by now.
        Runs(child)
    }

    fn lives(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }
}

impl Drop for Runs {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Ships a release whose program has END behind its bytes, which a program of this format does not read.
fn ship(whole: &Whole, note: &str, end: &[u8]) {
    let tree = whole.made(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("note", note),
    ]);
    directory(tree.join("bin")).unwrap();
    let program = [&fs::read("/bin/cat").unwrap(), end].concat();
    fs::write(tree.join("bin/reader"), program).unwrap();
    fs::set_permissions(tree.join("bin/reader"), Permissions::from_mode(0o755)).unwrap();
    whole.ship_tree(&tree, &[]);
    let said = whole.host.pass();
    assert_eq!(whole.read("note"), note, "{said}");
}

fn former(whole: &Whole) -> Value {
    let all: Value = serde_json::from_str(&whole.host.top(&["status", "--json"], 0)).unwrap();
    let rows = all["directories"].as_array().unwrap();
    rows.iter().find(|row| row["kit"] == "camp").unwrap()["former"].clone()
}

/// Rejects a lay after which nothing says that a process runs on with the program from ahead of it. Rejects the line for a process
/// whose file got a new place with the same bytes, for one that started behind the lay, and for one that has ended.
#[test]
fn a_process_from_ahead_of_the_lay_is_named_until_it_ends() {
    let whole = Whole::new();
    ship(&whole, "1", b"a");
    let mut first = Runs::of(&whole);
    assert_eq!(former(&whole), json!([]));

    // The same bytes at a new place.
    fs::copy(whole.at("bin/reader"), whole.at("bin/again")).unwrap();
    fs::rename(whole.at("bin/again"), whole.at("bin/reader")).unwrap();
    ship(&whole, "2", b"a");
    let link = fs::read_link(format!("/proc/{}/exe", first.0.id())).unwrap();
    assert!(link.to_str().unwrap().ends_with(" (deleted)"), "{link:?}");
    assert_eq!(former(&whole), json!([]));
    assert!(!whole.host.top(&["status"], 0).contains(SAID));

    // As many bytes as before, and the last one is another.
    ship(&whole, "3", b"b");
    let mut second = Runs::of(&whole);
    let rows = former(&whole);
    assert_eq!(rows.as_array().unwrap().len(), 1, "{rows}");
    assert_eq!(rows[0]["path"], "bin/reader");
    assert_eq!(rows[0]["processes"], 1);
    let said = whole.host.top(&["status"], 0);
    let line = said.lines().find(|line| line.contains(SAID)).unwrap();
    let since = rows[0]["since"].as_str().unwrap();
    assert!(
        line.starts_with("whole: ") && line.ends_with(&format!("bin/reader in 1 since {since}")),
        "{said}"
    );
    // The look ends and starts nothing, and it is no fault of the release.
    assert!(first.lives() && second.lives());
    assert!(
        !said.contains("FAULT") && !said.contains("fault since"),
        "{said}"
    );

    // Another number of bytes. The first process runs the program of two releases ago.
    ship(&whole, "4", b"more");
    assert_eq!(former(&whole)[0]["processes"], 2);
    drop(second);
    assert_eq!(former(&whole)[0]["processes"], 1);
    drop(first);
    assert_eq!(former(&whole), json!([]));
}

/// Writes BYTES with MODE to PATH by a process of its own. A program that this one has open to write does not start, and a child that
/// another test begins in that moment holds it open for a while.
fn write(path: &Path, bytes: &[u8], mode: u32) {
    let text = path.with_extension("bytes");
    fs::write(&text, bytes).unwrap();
    fs::set_permissions(&text, Permissions::from_mode(mode)).unwrap();
    let copied = Command::new("cp").arg("-p").args([&*text, path]).status();
    assert!(copied.unwrap().success());
    fs::remove_file(&text).unwrap();
}

/// Puts BYTES with MODE at a new place under the name of the program.
fn place(whole: &Whole, bytes: &[u8], mode: u32) {
    let new = whole.at("bin/new");
    write(&new, bytes, mode);
    fs::rename(&new, whole.at("bin/reader")).unwrap();
}

/// Rejects a look into a program that is closed to others, as it runs or as it lies there. The one that lies closed has the bytes of the
/// process once and others once, and the store can tell neither.
#[test]
fn a_program_that_is_closed_to_others_gives_no_line() {
    let whole = Whole::new();
    ship(&whole, "1", b"");
    let same = fs::read(whole.at("bin/reader")).unwrap();
    let other = [&same[..], b"\n"].concat();
    let open = Runs::of(&whole);
    place(&whole, &same, 0o750);
    assert_eq!(former(&whole), json!([]));
    place(&whole, &other, 0o750);
    assert_eq!(former(&whole), json!([]));
    drop(open);

    place(&whole, &same, 0o750);
    let _closed = Runs::of(&whole);
    place(&whole, &other, 0o755);
    assert_eq!(former(&whole), json!([]));
}

/// Rejects a process of a file whose own name ends in the words that the kernel puts behind a file that is gone.
#[test]
fn a_file_that_is_named_like_a_gone_one_is_no_former_form() {
    let whole = Whole::new();
    ship(&whole, "1", b"");
    let odd = whole.at("bin/reader (deleted)");
    write(
        &odd,
        &[&fs::read("/bin/cat").unwrap()[..], b"\n"].concat(),
        0o755,
    );
    let mut command = Command::new(&odd);
    let mut runs = Runs(command.stdin(Stdio::piped()).spawn().unwrap());
    let link = fs::read_link(format!("/proc/{}/exe", runs.0.id())).unwrap();
    assert_eq!(link.file_name(), odd.file_name());
    assert_eq!(former(&whole), json!([]));
    assert!(runs.lives());
}
