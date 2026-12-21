//! The readings of `/proc` for the three groups of a run: the worker, the server and the
//! database's postmaster, each with its descendants. CPU time is the group's user and system
//! time, that of its ended children included; memory is its summed proportional set size.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::record::Fault;
use crate::rules::GROUPS;

/// Linux reports a process's times in clock ticks of 1/100 second to every user program.
const TICK_MS: f64 = 10.0;

/// How often the sampling thread looks for the window's end.
const LOOK: Duration = Duration::from_millis(10);

/// The server's process id and the database's postmaster, as `./check.sh` hands them to its
/// command in `FACTORY_RUNTIME_SERVER_PID` and `FACTORY_RUNTIME_CLUSTER`, whose `postmaster.pid`
/// names the postmaster first.
pub struct Stack {
    server: u32,
    postmaster: u32,
}

impl Stack {
    pub fn from_env() -> Result<Stack, Fault> {
        let var = |name: &str| {
            std::env::var(name).map_err(|_| Fault(format!("{name} is unset: run under ./bench.sh")))
        };
        let pid = |text: &str, what: &str| {
            let pid = text.trim().parse();
            pid.map_err(|_| Fault(format!("{what} names no process id")))
        };
        let server = var("FACTORY_RUNTIME_SERVER_PID")?;
        let server = pid(&server, "FACTORY_RUNTIME_SERVER_PID")?;
        let cluster = PathBuf::from(var("FACTORY_RUNTIME_CLUSTER")?);
        let text = fs::read_to_string(cluster.join("postmaster.pid"))
            .map_err(|e| Fault(format!("the cluster's postmaster.pid does not read: {e}")))?;
        let postmaster = pid(text.lines().next().unwrap_or(""), "postmaster.pid")?;
        Ok(Stack { server, postmaster })
    }

    /// The roots of the three groups, the worker `worker` first, in the order of [`GROUPS`].
    pub fn roots(&self, worker: u32) -> [u32; 3] {
        [worker, self.server, self.postmaster]
    }
}

/// A process's record as its `stat` file in `/proc` states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stat {
    /// The parent's process id.
    pub parent: u32,
    /// The process's own user and system time, in ticks.
    pub ticks: u64,
    /// The user and system time of its ended children that it reaped, in ticks.
    pub children_ticks: u64,
    /// The start time, in ticks behind the host's boot.
    pub started: u64,
}

/// Reads a `stat` record. The command's name, the second field, stands in parentheses and holds
/// any bytes the process set, a closing parenthesis and bytes that are no UTF-8 among them (the
/// kernel cuts a name at 15 bytes, inside a character as well), so the fields are read behind
/// its last closing parenthesis; none where a field is missing or no number.
pub fn parse_stat(record: &[u8]) -> Option<Stat> {
    let close = record.iter().rposition(|byte| *byte == b')')?;
    let rest = std::str::from_utf8(&record[close + 1..]).ok()?;
    // The fields from the state on: the parent's id is the second, utime, stime, cutime and
    // cstime the twelfth to the fifteenth, the start time the twentieth.
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let number = |at: usize| fields.get(at)?.parse::<u64>().ok();
    Some(Stat {
        parent: fields.get(1)?.parse().ok()?,
        ticks: number(11)? + number(12)?,
        children_ticks: number(13)? + number(14)?,
        started: number(19)?,
    })
}

/// Whether a read of a process's record failed because the process is gone.
fn gone(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
        || error.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error())
}

/// Each process of the host, by its id, from the process directory `root`, as `/proc` is. A
/// process that ends while it is read is left out; a record that does not read for another
/// cause, or does not parse, is a fault, since the process it leaves out can be one of the run.
pub fn processes_at(root: &Path) -> Result<HashMap<u32, Stat>, Fault> {
    let unlisted = |e: io::Error| Fault(format!("{} does not list: {e}", root.display()));
    let mut table = HashMap::new();
    for entry in fs::read_dir(root).map_err(unlisted)? {
        let entry = entry.map_err(unlisted)?;
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        match fs::read(entry.path().join("stat")) {
            Ok(record) => {
                let stat = parse_stat(&record);
                let malformed = || Fault(format!("the record of process {pid} does not parse"));
                table.insert(pid, stat.ok_or_else(malformed)?);
            }
            Err(e) if gone(&e) => {}
            Err(e) => {
                return Err(Fault(format!(
                    "the record of process {pid} does not read: {e}"
                )))
            }
        }
    }
    Ok(table)
}

fn processes() -> Result<HashMap<u32, Stat>, Fault> {
    processes_at(Path::new("/proc"))
}

/// The group of `root`: the process and its descendants, none where `root` is gone.
fn members(table: &HashMap<u32, Stat>, root: u32) -> Vec<u32> {
    if !table.contains_key(&root) {
        return Vec::new();
    }
    let mut group = vec![root];
    let mut at = 0;
    while at < group.len() {
        let parent = group[at];
        let children = table.iter().filter(|(_, stat)| stat.parent == parent);
        group.extend(children.map(|(pid, _)| *pid));
        at += 1;
    }
    group
}

/// The descendants of `root`, the process itself left out.
pub fn descendants(root: u32) -> Result<Vec<u32>, Fault> {
    let mut group = members(&processes()?, root);
    group.retain(|pid| *pid != root);
    Ok(group)
}

/// The children of `parent` with their start times.
pub fn children(parent: u32) -> Result<Vec<(u32, u64)>, Fault> {
    let table = processes()?;
    let of = table.into_iter().filter(|(_, stat)| stat.parent == parent);
    Ok(of.map(|(pid, stat)| (pid, stat.started)).collect())
}

/// The record of the process `pid`; none where it is gone, and a fault where it does not read
/// for another cause or does not parse.
pub fn stat(pid: u32) -> Result<Option<Stat>, Fault> {
    match fs::read(format!("/proc/{pid}/stat")) {
        Ok(record) => parse_stat(&record)
            .map(Some)
            .ok_or_else(|| Fault(format!("the record of process {pid} does not parse"))),
        Err(e) if gone(&e) => Ok(None),
        Err(e) => Err(Fault(format!(
            "the record of process {pid} does not read: {e}"
        ))),
    }
}

/// The CPU time of each group, in milliseconds; a fault where a group's root is gone.
fn cpu_ms(roots: [u32; 3]) -> Result<[f64; 3], Fault> {
    let table = processes()?;
    let mut cpu = [0.0; 3];
    for (at, root) in roots.into_iter().enumerate() {
        let group = members(&table, root);
        if group.is_empty() {
            return Err(Fault(format!("the {} process is gone", GROUPS[at])));
        }
        let ticks: u64 = (group.iter())
            .map(|pid| table[pid].ticks + table[pid].children_ticks)
            .sum();
        cpu[at] = ticks as f64 * TICK_MS;
    }
    Ok(cpu)
}

/// The summed proportional set size of each group in KiB, none where no member's reads.
fn pss_kib(roots: [u32; 3]) -> [Option<u64>; 3] {
    let table = processes().unwrap_or_default();
    roots.map(|root| {
        let read: Vec<u64> = members(&table, root)
            .iter()
            .filter_map(|pid| fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok())
            .filter_map(|text| {
                let line = text.lines().find(|line| line.starts_with("Pss:"))?;
                line.split_whitespace().nth(1)?.parse::<u64>().ok()
            })
            .collect();
        (!read.is_empty()).then(|| read.iter().sum())
    })
}

/// The readings of a window: each group's CPU time from its start, and the peak of its memory,
/// sampled each second on a thread of its own, which ends with the meter.
pub struct Meter {
    roots: [u32; 3],
    before: [f64; 3],
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<[Option<u64>; 3]>>,
}

impl Meter {
    pub fn start(roots: [u32; 3]) -> Result<Meter, Fault> {
        let before = cpu_ms(roots)?;
        let stop: Arc<AtomicBool> = Arc::default();
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut peak = [None; 3];
            loop {
                for (peak, now) in peak.iter_mut().zip(pss_kib(roots)) {
                    *peak = (*peak).max(now);
                }
                let next = Instant::now() + Duration::from_secs(1);
                while Instant::now() < next {
                    if stopped.load(Ordering::SeqCst) {
                        return peak;
                    }
                    std::thread::sleep(LOOK);
                }
            }
        });
        Ok(Meter {
            roots,
            before,
            stop,
            thread: Some(thread),
        })
    }

    /// Each group's CPU time over the window in milliseconds, and its peak memory in MiB.
    pub fn finish(mut self) -> Result<([f64; 3], [f64; 3]), Fault> {
        let after = cpu_ms(self.roots);
        self.stop.store(true, Ordering::SeqCst);
        let thread = self.thread.take().map(std::thread::JoinHandle::join);
        let peak = thread.and_then(Result::ok).unwrap_or([None; 3]);
        let after = after?;
        let mut mib = [0.0; 3];
        for (at, peak) in peak.into_iter().enumerate() {
            let group = GROUPS[at];
            let unread = || Fault(format!("the memory of the {group} group did not read"));
            mib[at] = peak.ok_or_else(unread)? as f64 / 1024.0;
        }
        let cpu = std::array::from_fn(|at| after[at] - self.before[at]);
        Ok((cpu, mib))
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
