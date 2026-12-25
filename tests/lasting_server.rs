//! `stack/keep.sh`: a Temporal server on a database of its own that holds its state behind a kill.
//! One ignored case takes PostgreSQL's programs from the PATH, as `./check.sh` does; the other
//! cases run a copy of the script on stand-ins for those programs and for curl.

mod common;

use common::TempDir;
use std::fs;
use std::io::Write;
use std::net::TcpListener;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const KEEP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/stack/keep.sh");
/// `init` lays this many listeners behind its base.
const PORTS: u16 = 10;
const BOUND: Duration = Duration::from_secs(90);

/// The first base from 20000 on whose ports are all free.
fn free_base() -> u16 {
    (20_000..32_000)
        .step_by(usize::from(PORTS))
        .find(|base| {
            (*base..base + PORTS).all(|port| TcpListener::bind(("127.0.0.1", port)).is_ok())
        })
        .expect("ten free ports in a row")
}

fn keep(command: &str, dir: &Path, more: &[&str]) -> Output {
    Command::new(KEEP)
        .arg(command)
        .arg(dir)
        .args(more)
        .output()
        .expect("keep.sh runs")
}

/// The status that a command ended at and what it said on its standard error.
fn ended(out: &Output) -> (Option<i32>, String) {
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    (out.status.code(), said)
}

/// Lays under `$0` a copy of the script from `$1` in a tree whose `check.sh` pins a small archive,
/// and stand-ins for a PATH: a curl that copies that archive and counts its calls, or with
/// `$REFUSED` ends as a refused connection ends; the programs of PostgreSQL that `init` runs; and a
/// `pg_dumpall` that says `$SAID` and ends at status 1, or with none writes what it reads.
const LAY: &str = r#"set -e
root=$0
mkdir -p "$root/tree/stack" "$root/bin" "$root/pack"
cp "$1/keep.sh" "$1/temporal.yaml" "$1/dynamic.yaml" "$root/tree/stack"
lay() { printf '#!/bin/sh\n%s\n' "$2" >"$root/$1" && chmod +x "$root/$1"; }
for nothing in pack/temporal-server pack/temporal-sql-tool bin/pg_ctl; do lay "$nothing" :; done
lay bin/postgres 'echo "postgres (PostgreSQL) 19.0"'
lay bin/initdb 'mkdir -p "$2"'
lay bin/pg_dumpall '[ -n "$SAID" ] || exec cat; echo "$SAID" >&2; exit 1'
lay bin/curl "[ -z \"\$REFUSED\" ] || exit 7; echo >>'$root/fetches'
until [ \"\$1\" = --output ]; do shift || exit 2; done; cp '$root/archive' \"\$2\""
tar -czf "$root/archive" -C "$root/pack" temporal-server temporal-sql-tool
sum=$(sha256sum <"$root/archive") && sum=${sum%% *}
printf '%s\n' TEMPORAL_VERSION=0.0.1 "TEMPORAL_SHA256_LINUX_ARM64=$sum" \
    "TEMPORAL_SHA256_LINUX_AMD64=$sum" POSTGRES_MAJOR=19 >"$root/tree/check.sh"
"#;

/// The tree and the stand-ins of `LAY`. A process of its own lays them, so that no case that starts
/// a process meanwhile holds a program open for a write when the script runs it.
fn made(temp: &TempDir) -> PathBuf {
    let root = temp.programs("made");
    let stack = Path::new(KEEP).parent().expect("the script's directory");
    let mut lay = Command::new("sh");
    lay.args(["-c", LAY]).arg(&root).arg(stack);
    assert!(lay.status().expect("sh runs").success());
    root
}

/// Runs the copy of the script under `root` with the stand-ins first on the PATH, a cache under
/// `root` and then `set` in its environment.
fn copy(root: &Path, command: &str, dir: &Path, more: &[&str], set: &[(&str, &str)]) -> Output {
    let path = std::env::var("PATH").expect("a PATH of text");
    Command::new(root.join("tree/stack/keep.sh"))
        .arg(command)
        .arg(dir)
        .args(more)
        .env("PATH", format!("{}:{path}", root.join("bin").display()))
        .env("FACTORY_RUNTIME_CACHE", root.join("cache"))
        .envs(set.iter().copied())
        .output()
        .expect("keep.sh runs")
}

/// A foreground command in a process group of its own, which the drop kills whole.
struct Part(Child);

impl Part {
    fn start(command: &str, dir: &Path) -> Self {
        let child = Command::new(KEEP)
            .arg(command)
            .arg(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .expect("keep.sh starts");
        Self(child)
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", self.0.id())])
            .status();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "needs PostgreSQL's programs and the pinned server; ./check.sh runs it"]
fn a_kept_server_holds_its_namespace_behind_a_kill_of_the_server_and_of_the_database() {
    let temp = TempDir::new();
    let dir = temp.path().join("server");
    let base = free_base().to_string();
    let made = keep("init", &dir, &[&base]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let again = keep("init", &dir, &[&base]);
    assert_eq!(
        again.status.code(),
        Some(1),
        "a directory that stands is refused"
    );

    // The server starts ahead of the database and waits for it, and `namespace`, started in the
    // same second, waits for the server: a script that does not wait ends at a refused connection.
    let server = Part::start("server", &dir);
    let database = Part::start("postgres", &dir);
    let first = keep("namespace", &dir, &["decisions"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    drop(server);
    drop(database);

    // A namespace that stands is no failure and stays as it is: its 30 days are 2592000 seconds,
    // and 7 days are 604800. Another refusal keeps status 1 with the server's words, so a script
    // that takes each refusal for a namespace that stands fails here.
    let _database = Part::start("postgres", &dir);
    let _server = Part::start("server", &dir);
    let stands = "keep.sh: the namespace decisions stands already";
    let second = keep("namespace", &dir, &["decisions"]);
    assert_eq!(ended(&second), (Some(0), format!("{stands}\n")));
    let week = keep("namespace", &dir, &["decisions", "7"]);
    let kept = format!("{stands}, with the retention 2592000s; DAYS 7 (604800s) is not applied\n");
    assert_eq!(ended(&week), (Some(0), kept));
    let refused = "{\"code\":3,\"message\":\"A valid retention period is not set on request.\"}\n\
                   keep.sh: the namespace none was not registered: the server answered 400\n";
    let none = keep("namespace", &dir, &["none", "0"]);
    assert_eq!(ended(&none), (Some(1), refused.to_owned()));

    let dump = temp.path().join("dump.gz");
    let dumped = keep("dump", &dir, &[dump.to_str().unwrap()]);
    assert!(
        dumped.status.success(),
        "{}",
        String::from_utf8_lossy(&dumped.stderr)
    );
    let text = Command::new("gzip")
        .arg("-dc")
        .arg(&dump)
        .output()
        .unwrap()
        .stdout;
    let text = String::from_utf8_lossy(&text);
    assert!(text.contains("\\connect temporal_visibility") && text.contains("decisions"));

    // The dump goes into a new directory ahead of its server's first start, and into no other.
    let file = dump.to_str().unwrap();
    let used = keep("load", &dir, &[file]);
    let said = String::from_utf8_lossy(&used.stderr).into_owned();
    assert_eq!(used.status.code(), Some(1), "{said}");
    assert!(said.contains("a server has started"), "{said}");
    let further = temp.path().join("further");
    let made = keep("init", &further, &[&free_base().to_string()]);
    assert!(made.status.success());
    let _further_database = Part::start("postgres", &further);
    let loaded = keep("load", &further, &[file]);
    let said = String::from_utf8_lossy(&loaded.stderr).into_owned();
    assert!(loaded.status.success(), "{said}");
    let _further_server = Part::start("server", &further);
    // The namespace came with the dump.
    let stood = keep("namespace", &further, &["decisions"]);
    assert_eq!(ended(&stood), (Some(0), format!("{stands}\n")));

    let env = keep("env", &dir, &["decisions"]);
    let port = base.parse::<u16>().unwrap() + 1;
    assert!(String::from_utf8_lossy(&env.stdout).starts_with(&format!(
        "TEMPORAL_ADDRESS=127.0.0.1:{port}\nTEMPORAL_NAMESPACE=decisions\n"
    )));
}

/// Rejects a script that lays no archive, as the base's, whose second `init` fetches anew; one that
/// leaves a file beside the archive; one that fails where the cache takes no file; and one that
/// lays an archive ahead of the check of its sum.
#[test]
fn init_lays_a_fetched_archive_in_the_cache_and_the_next_init_fetches_none() {
    let temp = TempDir::new();
    let root = made(&temp);
    let fetches = || fs::read_to_string(root.join("fetches")).map_or(0, |all| all.lines().count());
    let init = |name: &str, cache: &Path| {
        let cache = [("FACTORY_RUNTIME_CACHE", cache.to_str().unwrap())];
        copy(&root, "init", &root.join(name), &[], &cache)
    };
    let cache = root.join("cache/of/the/case");
    let first = init("first", &cache);
    assert!(first.status.success(), "{}", ended(&first).1);
    let arch = ["amd64", "arm64"][usize::from(cfg!(target_arch = "aarch64"))];
    let name = format!("temporal_0.0.1_linux_{arch}.tar.gz");
    let held = fs::read_dir(&cache).expect("the cache stands");
    let held: Vec<_> = held.map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(held, [name.as_str()]);
    let archive = fs::read(root.join("archive")).unwrap();
    assert_eq!(fs::read(cache.join(&name)).unwrap(), archive);
    assert!(init("second", &cache).status.success());
    assert_eq!(fetches(), 1, "the second init reads the cache");

    // A cache below a regular file takes no directory, and the server's directory is made.
    let closed = root.join("archive/cache");
    let third = init("third", &closed);
    let closed = closed.display();
    let line = format!(
        "keep.sh: the cache {closed} took no copy of {name}, so the next init fetches it anew\n"
    );
    assert_eq!((ended(&third), fetches()), ((Some(0), line), 2));
    assert!(root.join("third/settings").is_file());

    // An entry of the cache that misses the pin is named, since each later `init` reads it.
    fs::write(cache.join(&name), "").unwrap();
    let entry = cache.join(&name);
    let line = format!(
        "keep.sh: {name} is not at its pinned sha256: it is the copy of the cache's entry {}, \
         which init leaves; remove that entry\n",
        entry.display()
    );
    let (status, said) = ended(&init("fifth", &cache));
    assert!(status == Some(1) && said.ends_with(&line), "{said}");

    fs::write(root.join("archive"), "another archive").unwrap();
    assert_eq!(init("fourth", &root.join("other")).status.code(), Some(1));
    assert!(
        !root.join("other").exists(),
        "an archive off its pin is laid"
    );
}

/// The line of the script's head and of the README's item 9 by which a shell takes `env`, and a
/// command that such a shell starts.
const SHELL_LINE: &str =
    r#"lines=$(stack/keep.sh env DIR NAME) && { set -a; eval "$lines"; set +a; } || false"#;
const CHILD: &str = r#"sh -c 'echo "$TEMPORAL_ADDRESS $TEMPORAL_NAMESPACE"'"#;

/// Rejects a head or a README that gives a shell the plain `eval`, whose commands see neither
/// variable, as the base's head gives no line; and a script whose `env` prints another form than
/// the three lines that a service's environment file takes. Rejects a line that ends at status 0
/// where `env` fails, as `set -a; eval "$(stack/keep.sh env DIR NAME)"; set +a`, and one that fails
/// ahead of an `&&` alone: behind either a shell goes on with the values of an earlier line.
#[test]
fn the_shell_s_line_gives_both_variables_to_a_command_and_a_plain_eval_gives_neither() {
    let temp = TempDir::new();
    let root = made(&temp);
    // The line runs as it is written: in the tree, on a directory `DIR` and the namespace `NAME`.
    let tree = root.join("tree");
    let init = copy(&root, "init", &tree.join("DIR"), &["7230"], &[]);
    assert!(init.status.success(), "{}", ended(&init).1);
    let env = copy(&root, "env", &tree.join("DIR"), &["NAME"], &[]);
    assert_eq!(
        String::from_utf8_lossy(&env.stdout),
        "TEMPORAL_ADDRESS=127.0.0.1:7231\nTEMPORAL_NAMESPACE=NAME\n\
         SERVER_HTTP=http://127.0.0.1:7233/api/v1/namespaces/NAME\n"
    );
    let head = fs::read_to_string(tree.join("stack/keep.sh")).unwrap();
    let readme = fs::read_to_string(common::tree().join("README.md")).unwrap();
    let written = SHELL_LINE.replace("DIR NAME", "\"$HOME/runtime-server\" decisions");
    assert!(
        head.contains(SHELL_LINE),
        "the script's head holds the line"
    );
    assert!(readme.contains(&written), "the README holds: {written}");
    let child_sees = |line: &str| {
        let all = format!("unset TEMPORAL_ADDRESS TEMPORAL_NAMESPACE; {line}; {CHILD}");
        let mut shell = Command::new("bash");
        shell.args(["-c", &all]).current_dir(&tree);
        String::from_utf8_lossy(&shell.output().expect("bash runs").stdout).into_owned()
    };
    assert_eq!(child_sees(SHELL_LINE), "127.0.0.1:7231 NAME\n");
    assert_eq!(child_sees(r#"eval "$(stack/keep.sh env DIR NAME)""#), " \n");
    // Over a directory that holds no settings `env` ends at status 1 with its line and prints
    // nothing: a command behind `&&` does not start, and a shell under `set -e` ends at the line.
    fs::remove_file(tree.join("DIR/settings")).unwrap();
    let said = "keep.sh: DIR is no directory that init made\n";
    for (flags, join) in [("-c", " && "), ("-ec", "; ")] {
        let earlier = "export TEMPORAL_ADDRESS=earlier TEMPORAL_NAMESPACE=line";
        let all = format!("{earlier}; {SHELL_LINE}{join}{CHILD}");
        let mut shell = Command::new("bash");
        shell.args([flags, &all]).current_dir(&tree);
        let out = shell.output().expect("bash runs");
        assert_eq!(ended(&out), (Some(1), said.to_owned()), "{flags}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "", "{flags}");
    }
}

/// Rejects a script that ends with `pg_dumpall`'s words alone, as the base's; one that names the
/// server's directory at every failed dump; and one that leaves a part of a dump or no last dump.
#[test]
fn a_dump_that_fails_with_the_words_of_a_full_disk_names_the_server_s_directory() {
    let temp = TempDir::new();
    let root = made(&temp);
    let dir = root.join("server");
    let init = copy(&root, "init", &dir, &[], &[]);
    assert!(init.status.success(), "{}", ended(&init).1);
    fs::create_dir(root.join("dumps")).unwrap();
    let file = root.join("dumps/dump.gz");
    fs::write(&file, "the last dump").unwrap();
    // The words of PostgreSQL 19's programs on a full disk, twice, and behind the database's end.
    let full = "pg_dump: detail: Error message from server: ERROR:  could not extend file \
                \"base/16384/16573_vm\": No space left on device\nHINT:  Check free disk space.\n\
                pg_dumpall: error: pg_dump failed on database \"temporal\", exiting";
    let closed = "pg_dumpall: error: connection to server at \"127.0.0.1\", port 7230 failed: \
                  FATAL:  could not write init file: No space left on device";
    let away = "pg_dumpall: error: connection to server at \"127.0.0.1\", port 7230 failed: \
                Connection refused\n\tIs the server running on that host and accepting TCP/IP \
                connections?";
    let at = fs::canonicalize(&dir).unwrap().display().to_string();
    let names =
        format!("keep.sh: the server's own directory {at} may be full: free space on its disk\n");
    for (words, last) in [(full, names.as_str()), (closed, names.as_str()), (away, "")] {
        let dump = copy(
            &root,
            "dump",
            &dir,
            &[file.to_str().unwrap()],
            &[("SAID", words)],
        );
        assert_eq!(ended(&dump), (Some(1), format!("{words}\n{last}")));
        let left = fs::read_dir(root.join("dumps")).unwrap().count();
        assert_eq!(left, 1, "no part of a dump stays");
        assert_eq!(fs::read_to_string(&file).unwrap(), "the last dump");
    }
}

/// Rejects a script that stages a dump at a name that can be told ahead, as the base's one line
/// `staged=$1.staged.$$`: its redirect writes through a link that another party laid at that name,
/// or its own file stands there, and its rename takes the entry away.
#[test]
fn a_dump_leaves_a_link_at_a_name_that_can_be_told_ahead_and_its_target_as_they_were_laid() {
    let temp = TempDir::new();
    let root = made(&temp);
    let dir = root.join("server");
    let init = copy(&root, "init", &dir, &[], &[]);
    assert!(init.status.success(), "{}", ended(&init).1);
    fs::create_dir(root.join("dumps")).unwrap();
    let (file, target) = (root.join("dumps/dump.gz"), root.join("another"));
    fs::write(&target, "another party's file").unwrap();
    // The stand-in for `pg_dumpall` waits for its rows on the script's standard input, so the
    // script's shell lives while the case reads its process id and lays the link.
    let path = std::env::var("PATH").expect("a PATH of text");
    let mut dump = Command::new(root.join("tree/stack/keep.sh"));
    dump.arg("dump").arg(&dir).arg(&file);
    dump.env("PATH", format!("{}:{path}", root.join("bin").display()));
    dump.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut dump = dump.stderr(Stdio::piped()).spawn().expect("keep.sh starts");
    let told = PathBuf::from(format!("{}.staged.{}", file.display(), dump.id()));
    let laid = std::os::unix::fs::symlink(&target, &told).is_ok();
    let rows = b"the rows of both databases\n";
    dump.stdin.take().unwrap().write_all(rows).unwrap();
    let out = dump.wait_with_output().expect("keep.sh ends");
    assert_eq!(ended(&out), (Some(0), String::new()));
    let held = String::from_utf8_lossy(&fs::read(&target).unwrap()).into_owned();
    let stays = (laid, fs::read_link(&told).ok(), held.as_str());
    let as_laid = (true, Some(target), "another party's file");
    assert_eq!(stays, as_laid, "the link at {told:?} and its target");
    let whole = Command::new("gzip").arg("-dc").arg(&file).output().unwrap();
    assert_eq!(whole.stdout, rows, "the dump is whole at its name");
    let left = fs::read_dir(root.join("dumps")).unwrap().count();
    assert_eq!(left, 2, "the dump and the link, and no part of a dump");
}

/// Rejects a script that reads a count with a leading zero as octal, as the base's, which takes
/// 010 days for 8 and the base 07230 for 3736, and one that lets a count pass its arithmetic.
#[test]
fn a_count_with_a_leading_zero_is_refused_ahead_of_its_arithmetic() {
    let temp = TempDir::new();
    let root = made(&temp);
    let dir = root.join("server");
    let padded = copy(&root, "init", &dir, &["07230"], &[]);
    let line = "keep.sh: PORT_BASE has no leading zero: 07230\n";
    assert_eq!(ended(&padded), (Some(1), line.to_owned()));
    assert!(copy(&root, "init", &dir, &[], &[]).status.success());
    for days in ["010", "08", "100000"] {
        let refused = [("REFUSED", "7")];
        let out = copy(&root, "namespace", &dir, &["decisions", days], &refused);
        let line = format!("keep.sh: DAYS has no leading zero and at most 5 digits: {days}\n");
        assert_eq!(ended(&out), (Some(1), line));
    }
}

/// Rejects a script that ends at the first refused connection, as the base's, and one that names
/// the port with no wait. The wait is the script's own 60 seconds, which no caller sets. The
/// stand-in for curl ends as a refused connection ends, so the case reaches no port of the host;
/// the port of the line is the default base 7230 and the HTTP port's place 3.
#[test]
#[ignore = "waits the script's 60 seconds; ./check.sh runs it"]
fn a_namespace_with_no_server_at_its_port_waits_and_then_names_the_port() {
    let temp = TempDir::new();
    let root = made(&temp);
    let dir = root.join("server");
    let init = copy(&root, "init", &dir, &[], &[]);
    assert!(init.status.success(), "{}", ended(&init).1);
    let start = Instant::now();
    let out = copy(
        &root,
        "namespace",
        &dir,
        &["decisions"],
        &[("REFUSED", "7")],
    );
    let waited = start.elapsed();
    let line = "keep.sh: the server did not answer on the port 7233 in 60s\n";
    assert_eq!(ended(&out), (Some(1), line.to_owned()));
    assert!(
        (Duration::from_secs(58)..BOUND).contains(&waited),
        "{waited:?}"
    );
}
