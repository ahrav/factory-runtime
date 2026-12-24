//! The readings of `/proc` for the three groups of a run: the worker, the server and the
//! database's postmaster, each with its descendants. CPU time is the group's user and system
//! time, that of its ended children included; memory is its summed proportional set size.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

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
    /// The kernel's flags word of the process.
    pub flags: u64,
    /// Whether the process has ended: it stands until its parent reaps it.
    pub ended: bool,
}

/// Reads a `stat` record. The command's name, the second field, stands in parentheses and holds
/// any bytes the process set, a closing parenthesis and bytes that are no UTF-8 among them (the
/// kernel cuts a name at 15 bytes, inside a character as well), so the fields are read behind
/// its last closing parenthesis; none where a field is missing or no number.
pub fn parse_stat(record: &[u8]) -> Option<Stat> {
    let close = record.iter().rposition(|byte| *byte == b')')?;
    let rest = std::str::from_utf8(&record[close + 1..]).ok()?;
    // The fields from the state on: the parent's id is the second, the flags word the seventh,
    // utime, stime, cutime and cstime the twelfth to the fifteenth, the start time the
    // twentieth.
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let number = |at: usize| fields.get(at)?.parse::<u64>().ok();
    Some(Stat {
        parent: fields.get(1)?.parse().ok()?,
        ticks: number(11)? + number(12)?,
        children_ticks: number(13)? + number(14)?,
        started: number(19)?,
        flags: number(6)?,
        ended: matches!(fields[0], "Z" | "X"),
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

/// How many censuses of `/proc` a reading of the groups' CPU time takes at most, to find two
/// one behind the other that agree.
const CENSUSES: usize = 100;

/// Whether the census `first` held still up to the census `second` behind it, for the groups of
/// `roots`: each group has the same members in both, each under the same parent, of the same start
/// and with the same time of its reaped children. A process reaped while a census reads `/proc`
/// moves its time into its parent's; the census loses it where it reads the parent first and the
/// process gone, and counts it twice where it reads the process first and the parent behind the
/// reap. Either way the census behind it finds the parent's time of its reaped children changed, or
/// the process gone, and the pair does not agree; nor does one in which a member came, or went to
/// another parent, between the two.
pub fn held_still(
    first: &HashMap<u32, Stat>,
    second: &HashMap<u32, Stat>,
    roots: [u32; 3],
) -> bool {
    let group = |table: &HashMap<u32, Stat>, root| -> HashSet<_> {
        let of = |pid| {
            let stat = table[&pid];
            (pid, stat.parent, stat.started, stat.children_ticks)
        };
        members(table, root).into_iter().map(of).collect()
    };
    let mut roots = roots.into_iter();
    roots.all(|root| group(first, root) == group(second, root))
}

/// Each group's CPU time in ticks from the census `table`; a fault where a group's root is gone or
/// has ended, reaped or not.
pub fn group_ticks(table: &HashMap<u32, Stat>, roots: [u32; 3]) -> Result<[u64; 3], Fault> {
    let mut ticks = [0; 3];
    for (at, root) in roots.into_iter().enumerate() {
        let group = members(table, root);
        if group.is_empty() || table[&root].ended {
            return Err(Fault(format!("the {} process is gone", GROUPS[at])));
        }
        let of = |pid: &u32| table[pid].ticks + table[pid].children_ticks;
        ticks[at] = group.iter().map(of).sum();
    }
    Ok(ticks)
}

/// The CPU time of the groups in milliseconds, at a census or over a window: each group's, in the
/// order of [`GROUPS`], and of the worker's group the worker process's own user and system time,
/// which holds nothing of its children. What is left of the worker's group is its commands' time:
/// that of the children it reaped and of every descendant that still runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cpu {
    pub groups: [f64; 3],
    pub worker_own: f64,
}

/// The CPU time of the groups, by [`held_cpu_ms`] over the host's processes.
fn cpu_ms(roots: [u32; 3]) -> Result<Cpu, Fault> {
    held_cpu_ms(processes, roots)
}

/// The CPU time of the groups from the first of the censuses that `census` takes that held still
/// up to the one behind it; a fault where none did within [`CENSUSES`], or a group's root is gone.
pub fn held_cpu_ms(
    mut census: impl FnMut() -> Result<HashMap<u32, Stat>, Fault>,
    roots: [u32; 3],
) -> Result<Cpu, Fault> {
    let mut first = census()?;
    for _ in 1..CENSUSES {
        let second = census()?;
        if held_still(&first, &second, roots) {
            let ms = |ticks: u64| ticks as f64 * TICK_MS;
            return Ok(Cpu {
                groups: group_ticks(&first, roots)?.map(ms),
                worker_own: ms(first[&roots[0]].ticks),
            });
        }
        first = second;
    }
    Err(Fault(format!(
        "the groups' CPU time did not read whole: no census of {CENSUSES} held still"
    )))
}

/// The proportional set size of the process `pid` in KiB, from its record `smaps_rollup` under
/// the process directory `root`: 0 for a process that has ended, whose memory is gone with it, by
/// the kernel's word that there is no such process, as one not reaped reads, or by its directory
/// gone; a fault for a process whose directory stands without the record, and for a record that
/// does not read for another cause or states no size.
pub fn pss_of(root: &Path, pid: u32) -> Result<u64, Fault> {
    let process = root.join(pid.to_string());
    let ended = |e: &io::Error| {
        e.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error())
            || matches!(process.try_exists(), Ok(false))
    };
    let text = match fs::read(process.join("smaps_rollup")) {
        Ok(bytes) => bytes,
        Err(e) if ended(&e) => return Ok(0),
        Err(e) => {
            return Err(Fault(format!(
                "the memory of process {pid} does not read: {e}"
            )))
        }
    };
    let text = String::from_utf8_lossy(&text);
    let line = text.lines().find(|line| line.starts_with("Pss:"));
    let kib = line.and_then(|line| line.split_whitespace().nth(1)?.parse().ok());
    kib.ok_or_else(|| Fault(format!("the memory of process {pid} states no size")))
}

/// The kernel's mark in a process's flags word of a process created that has not executed a
/// program, `PF_FORKNOEXEC`.
const FORK_NO_EXEC: u64 = 0x40;

/// The summed proportional set size of each group in KiB, from the process directory `root`,
/// every member read; a fault where a member's does not read. In the worker's group, the first,
/// a member other than its root that bears [`FORK_NO_EXEC`] is left out: the worker starts each
/// command by `posix_spawn`, whose child shares the worker's address space until its exec and
/// states the worker's memory a second time. The database's server processes are forked, never
/// execute and each has an address space of its own, so the other groups keep every member.
pub fn pss_kib(root: &Path, roots: [u32; 3]) -> Result<[u64; 3], Fault> {
    let table = processes_at(root)?;
    let mut kib = [0; 3];
    for (at, group) in roots.into_iter().enumerate() {
        for pid in members(&table, group) {
            let unexecuted = table[&pid].flags & FORK_NO_EXEC != 0;
            if at == 0 && pid != group && unexecuted {
                continue;
            }
            kib[at] += pss_of(root, pid)?;
        }
    }
    Ok(kib)
}

/// The end of a meter's window, at which its thread reads the groups' CPU time and stops its
/// samples of their memory: the moment it sees every file of a list, or a moment of the wall
/// clock.
#[derive(Clone, Debug)]
pub enum End {
    Files(Vec<PathBuf>),
    At(SystemTime),
}

impl End {
    /// The end's moment, where it has come: the sight of the last file, or the moment itself.
    fn come(&self) -> Option<SystemTime> {
        match self {
            End::Files(files) => {
                let all = files.iter().all(|file| file.exists());
                all.then(SystemTime::now)
            }
            End::At(at) => (SystemTime::now() >= *at).then_some(*at),
        }
    }
}

/// A window's last readings: the groups' CPU time at its end, and the peak of each group's memory
/// over it in KiB.
type Last = Result<(Cpu, [u64; 3]), Fault>;

/// The readings of a window, from the meter's start to its [`End`]: each group's CPU time, and
/// the peak of its memory, sampled each second. A thread of its own looks for the end each
/// [`LOOK`] and takes the window's last readings there, whenever the meter is finished. A
/// sample that does not read whole leaves the window with no figure, and so does a window whose
/// end had not come at the finish, or whose first reading of the CPU time took longer than the
/// meter's bound, or whose last returned further behind its end than that.
pub struct Meter {
    before: Cpu,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Last>>,
}

impl Meter {
    pub fn start(roots: [u32; 3], end: End, bound: Duration) -> Result<Meter, Fault> {
        let past = move |what: &str, by: Duration| {
            Fault(format!(
                "the {what} {by:?}, past the bound of {bound:?}; the run is invalid"
            ))
        };
        let from = Instant::now();
        let before = cpu_ms(roots)?;
        let took = from.elapsed();
        if took > bound {
            return Err(past("window's first reading of the CPU time took", took));
        }
        let stop: Arc<AtomicBool> = Arc::default();
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            let (mut peak, mut sample) = ([0; 3], Instant::now());
            loop {
                // The stop is read ahead of the look for the end, so a finish behind the end reads
                // it: a stop read behind the look can be one set behind an end that came since.
                let stopping = stopped.load(Ordering::SeqCst);
                if let Some(ended) = end.come() {
                    let after = cpu_ms(roots)?;
                    let behind = SystemTime::now().duration_since(ended).unwrap_or_default();
                    if behind > bound {
                        let what = "window's last reading of the CPU time stands behind its end by";
                        return Err(past(what, behind));
                    }
                    return Ok((after, peak));
                }
                if stopping {
                    return Err(Fault(
                        "the meter's window had not ended at its finish".into(),
                    ));
                }
                if Instant::now() >= sample {
                    for (peak, now) in peak.iter_mut().zip(pss_kib(Path::new("/proc"), roots)?) {
                        *peak = (*peak).max(now);
                    }
                    sample += Duration::from_secs(1);
                }
                std::thread::sleep(LOOK);
            }
        });
        Ok(Meter {
            before,
            stop,
            thread: Some(thread),
        })
    }

    /// Whether the sampling thread has returned its last reading or a fault.
    #[cfg(test)]
    pub fn reader_finished(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(std::thread::JoinHandle::is_finished)
    }

    /// The groups' CPU time over the window, and each group's peak memory in MiB.
    pub fn finish(mut self) -> Result<(Cpu, [f64; 3]), Fault> {
        self.stop.store(true, Ordering::SeqCst);
        let thread = self.thread.take().map(std::thread::JoinHandle::join);
        let ended = || Fault("the meter's readings ended".into());
        let (after, peak) = thread.ok_or_else(ended)?.map_err(|_| ended())??;
        let mib = peak.map(|kib| kib as f64 / 1024.0);
        let before = self.before;
        let cpu = Cpu {
            groups: std::array::from_fn(|at| after.groups[at] - before.groups[at]),
            worker_own: after.worker_own - before.worker_own,
        };
        Ok((cpu, mib))
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
