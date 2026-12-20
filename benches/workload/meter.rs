//! The readings of `/proc` for the three groups of a run: the worker, the server and the
//! database's postmaster, each with its descendants. CPU time is the group's user and system
//! time, that of its ended children included; memory is its summed proportional set size.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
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

/// Each process of the host, by its id: its parent's id and its user and system time, that of
/// its ended children included, in ticks.
fn processes() -> HashMap<u32, (u32, u64)> {
    let mut table = HashMap::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        // The fields behind the command's closing parenthesis, from the state on: the parent's
        // id is the second, utime, stime, cutime and cstime the twelfth to the fifteenth.
        let Some((_, rest)) = stat.rsplit_once(')') else {
            continue;
        };
        let fields: Vec<&str> = rest.split_whitespace().collect();
        let number = |at: usize| fields.get(at).and_then(|f| f.parse::<u64>().ok());
        let ticks = number(11).unwrap_or(0)
            + number(12).unwrap_or(0)
            + number(13).unwrap_or(0)
            + number(14).unwrap_or(0);
        table.insert(pid, (number(1).unwrap_or(0) as u32, ticks));
    }
    table
}

/// The group of `root`: the process and its descendants, none where `root` is gone.
fn members(table: &HashMap<u32, (u32, u64)>, root: u32) -> Vec<u32> {
    if !table.contains_key(&root) {
        return Vec::new();
    }
    let mut group = vec![root];
    let mut at = 0;
    while at < group.len() {
        let parent = group[at];
        let children = table.iter().filter(|(_, (ppid, _))| *ppid == parent);
        group.extend(children.map(|(pid, _)| *pid));
        at += 1;
    }
    group
}

/// The descendants of `root`, the process itself left out.
pub fn descendants(root: u32) -> Vec<u32> {
    let mut group = members(&processes(), root);
    group.retain(|pid| *pid != root);
    group
}

/// The parent's id and the start time, in ticks behind the host's boot, of the process `pid`,
/// as `/proc` states them; none where it is gone.
pub fn stat(pid: u32) -> Option<(u32, u64)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    Some((fields.get(1)?.parse().ok()?, fields.get(19)?.parse().ok()?))
}

/// The CPU time of each group, in milliseconds; a fault where a group's root is gone.
fn cpu_ms(roots: [u32; 3]) -> Result<[f64; 3], Fault> {
    let table = processes();
    let mut cpu = [0.0; 3];
    for (at, root) in roots.into_iter().enumerate() {
        let group = members(&table, root);
        if group.is_empty() {
            return Err(Fault(format!("the {} process is gone", GROUPS[at])));
        }
        let ticks: u64 = group.iter().map(|pid| table[pid].1).sum();
        cpu[at] = ticks as f64 * TICK_MS;
    }
    Ok(cpu)
}

/// The summed proportional set size of each group in KiB, none where no member's reads.
fn pss_kib(roots: [u32; 3]) -> [Option<u64>; 3] {
    let table = processes();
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
