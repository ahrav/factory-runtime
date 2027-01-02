//! The processes of this host, by the number that each one has here and the moment of its start.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A process that lives, by the number that this host has for it.
pub struct Live {
    pub ticks: u64,
    pub began: SystemTime,
}

/// The state and the start of the process WHO, by its `stat`.
fn stat(who: &str) -> Option<(char, u64)> {
    let text = fs::read_to_string(format!("/proc/{who}/stat")).ok()?;
    let (_, rest) = text.rsplit_once(") ")?;
    let ticks = rest.split(' ').nth(19)?.parse().ok()?;
    Some((rest.chars().next()?, ticks))
}

/// The begin of this boot by the clock of now.
pub fn began() -> Option<SystemTime> {
    let all = fs::read_to_string("/proc/stat").ok()?;
    let boot = all.lines().find_map(|line| line.strip_prefix("btime "))?;
    Some(UNIX_EPOCH + Duration::from_secs(boot.trim().parse().ok()?))
}

pub fn live(pid: u32) -> Option<Live> {
    let (state, ticks) = stat(&pid.to_string())?;
    let second = rustix::param::clock_ticks_per_second().max(1);
    let since = Duration::from_millis(ticks.saturating_mul(1000) / second);
    let began = began()? + since;
    // One that has ended and waits for its parent runs nothing.
    (!matches!(state, 'Z' | 'X')).then_some(Live { ticks, began })
}

/// The start of this process and the boot that it counts from. A program that takes its place by `exec` keeps both.
pub fn own() -> Option<(u64, String)> {
    Some((stat("self")?.1, boot()?))
}

/// The path that the program file of PID had, where the file has lost its name since the start.
pub fn nameless_program(pid: u32) -> Option<PathBuf> {
    let program = format!("/proc/{pid}/exe");
    let file = fs::read_link(&program).ok()?;
    let name = file.to_str()?.strip_suffix(" (deleted)")?;
    // A file can have these words as the end of its own name, and then it stands at the whole of it.
    let place = |meta: fs::Metadata| (meta.dev(), meta.ino());
    let here = fs::symlink_metadata(&file).ok().map(place);
    (here.is_none() || here != fs::metadata(&program).ok().map(place)).then(|| name.into())
}

/// Each process of this login with such a program file, and that path. A lay puts each file in place by a rename, so a process
/// from ahead of it is among these.
pub fn nameless() -> Vec<(u32, PathBuf)> {
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|entry| {
        let pid = entry.file_name().to_str()?.parse().ok()?;
        Some((pid, nameless_program(pid)?))
    })
    .collect()
}

/// The id of the boot of this host, which no clock changes.
pub fn boot() -> Option<String> {
    let text = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(text.trim().to_owned())
}

/// The number that a process has in the innermost of its namespaces, by the TEXT of its status. None: it has one number alone.
fn inner(text: &str) -> Option<u32> {
    let line = text.lines().find_map(|line| line.strip_prefix("NSpid:"))?;
    let mut all = line.split_whitespace();
    all.next()?;
    all.next_back()?.parse().ok()
}

/// The processes of this host that a record can name by the number of a box of its own. One look at many records reads the table of those and the boot
/// once, and only where it is asked for.
#[derive(Default)]
pub struct Table {
    inside: Option<BTreeMap<(u32, u64), u32>>,
    boot: Option<Option<String>>,
}

impl Table {
    /// Whether AT is the boot of now. Where this host does not say which one that is, the start in ticks alone counts.
    pub fn is_boot(&mut self, at: &str) -> bool {
        let boot = self.boot.get_or_insert_with(boot);
        boot.as_ref().is_none_or(|now| now == at)
    }

    /// The number here of the process that has PID here or in its box, and that started at TICKS.
    pub fn find(&mut self, pid: u32, ticks: u64) -> Option<u32> {
        let here = live(pid).filter(|live| live.ticks == ticks).map(|_| pid);
        here.or_else(|| {
            let inside = self.inside.get_or_insert_with(boxed);
            inside.get(&(pid, ticks)).copied()
        })
    }
}

/// The numbers at this host of the processes in a box of their own, by the number that each has there and its start.
fn boxed() -> BTreeMap<(u32, u64), u32> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|name| name.parse().ok()) else {
            continue;
        };
        let status = fs::read_to_string(entry.path().join("status"));
        let own = status.ok().and_then(|text| inner(&text));
        if let Some((own, live)) = own.and_then(|own| Some((own, live(pid)?))) {
            found.insert((own, live.ticks), pid);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rejects the number that a session has in its box as one of this host, and a process of no box that counts as one in a box.
    #[test]
    fn a_process_in_a_box_has_its_last_number_there() {
        assert_eq!(
            inner("Name:\tpi\nNSpid:\t4711\t31\t7\nThreads:\t1\n"),
            Some(7)
        );
        assert_eq!(inner("Name:\tpi\nNSpid:\t4711\nThreads:\t1\n"), None);
        assert_eq!(inner("Name:\tpi\n"), None);
    }

    /// Rejects a start that this process would not find itself by.
    #[test]
    fn this_process_is_the_one_that_its_start_names() {
        let (ticks, at) = own().unwrap();
        let me = std::process::id();
        assert_eq!(Table::default().find(me, ticks), Some(me));
        assert_eq!(boot(), Some(at));
    }
}
