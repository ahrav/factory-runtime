//! The child in which a case of this crate that sets a umask runs its body, so that no case sets
//! one in the process the other cases share.

use std::ffi::OsString;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Names the case's directory to the child that [`run`] starts.
const ROOT: &str = "FACTORY_RUNTIME_CHILD";

/// In a child of [`run`], the directory that it was handed; `None` in any other process, also one
/// whose caller set the variable.
pub(crate) fn root() -> Option<PathBuf> {
    handed(std::env::var_os(ROOT), std::os::unix::process::parent_id())
}

/// The directory `named`, where its name holds the process id `parent` between dashes, as each
/// case names the directory it makes.
fn handed(named: Option<OsString>, parent: u32) -> Option<PathBuf> {
    let (dir, parent) = (PathBuf::from(named?), parent.to_string());
    let name = dir.file_name()?.to_str()?;
    name.split('-').any(|part| part == parent).then_some(dir)
}

/// The output of this test binary run again for the case `name` of `module` alone, in a child at
/// `umask` with the standard input `stdin`, whose [`root`] is `dir`. A `dir` that the child would
/// not take for its own is refused.
fn started(module: &str, name: &str, umask: &str, dir: &Path, stdin: Stdio) -> Output {
    let own = handed(Some(dir.into()), std::process::id());
    assert!(own.is_some(), "{}: no process id", dir.display());
    let module = module.split_once("::").expect("a module of the crate").1;
    Command::new("sh")
        .args(["-c", &format!(r#"umask {umask} && exec "$@""#), "sh"])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", &format!("{module}::{name}")])
        .env(ROOT, dir)
        .stdin(stdin)
        .output()
        .unwrap()
}

/// The child of the case `name` of `module` at `umask`, with `dir` as its [`root`] and no
/// standard input.
pub(crate) fn run(module: &str, name: &str, umask: &str, dir: &Path) -> Output {
    started(module, name, umask, dir, Stdio::null())
}

/// Whether `child`, a run of [`run`], passed and ran one case: a name that matches no case runs
/// none and passes.
pub(crate) fn ran_once(child: &Output) -> bool {
    let report = String::from_utf8_lossy(&child.stdout);
    child.status.success() && report.contains("test result: ok. 1 passed")
}

/// Runs the whole body of the case `name` of `module` in a child at umask 022: in that child, a
/// new directory of its own, whose empty file `stdin` is its standard input; elsewhere `None`,
/// behind a child that passed.
pub(crate) fn body(module: &str, name: &str) -> Option<PathBuf> {
    if let Some(dir) = root() {
        return Some(dir);
    }
    let base = std::path::absolute(std::env::temp_dir()).unwrap();
    let dir = base.join(format!("factory-runtime-{name}-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let stdin = File::create_new(dir.join("stdin")).unwrap();
    let child = started(module, name, "022", &dir, stdin.into());
    fs::remove_dir_all(&dir).unwrap();
    assert!(ran_once(&child), "{child:?}");
    None
}

/// A variable that the caller of the tests set names no directory of a case: a value with another
/// process's id gives none, and one with the parent's gives that directory. Rejects a case that
/// takes its child's half wherever the variable stands, which passes with nothing compared (pull
/// request 134, later round C9).
#[test]
fn a_root_that_the_parent_did_not_make_is_none() {
    let named = |name: &str| handed(Some(name.into()), 42);
    let own = "/tmp/factory-runtime-owner-bits-42-0200";
    assert_eq!(named(own), Some(PathBuf::from(own)));
    assert_eq!(named("/tmp/factory-runtime-owner-bits-420-0200"), None);
    assert_eq!(named("/42/elsewhere"), None);
    assert_eq!(handed(None, 42), None);
}

/// A child whose name matches no case runs none, and its run ends at status 0: [`ran_once`] does
/// not take it for a case that passed, and takes the child of a case that ran. Rejects a parent's
/// half that asks the child's status alone, under which a case whose child names no case passes
/// with nothing compared.
#[test]
fn a_child_that_ran_no_case_is_not_taken_for_one_that_passed() {
    let base = std::path::absolute(std::env::temp_dir()).unwrap();
    let dir = base.join(format!("factory-runtime-no-case-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let ran = "a_root_that_the_parent_did_not_make_is_none";
    let [none, one] = ["no_such_case", ran].map(|name| run(module_path!(), name, "022", &dir));
    fs::remove_dir_all(&dir).unwrap();
    assert!(none.status.success() && !ran_once(&none), "{none:?}");
    assert!(ran_once(&one), "{one:?}");
}
