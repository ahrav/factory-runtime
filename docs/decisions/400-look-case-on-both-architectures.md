## 2026-12-25: The case of a look that does not end delays the look's call on both architectures and waits as long as a stopped worker may take

**Decision:** the stack case
`a_look_at_a_program_that_does_not_end_holds_neither_the_worker_nor_its_stop`
(`tests/stack/signals.rs`) changes in three points, and no line of the worker changes:

- `strace` delays the first call of the look on `sh` whose name begins with `access` or
  `faccessat`. The look asks by `rustix::fs::access`, which the library makes as `faccessat` on
  aarch64 and as `access` on x86_64, as a trace of a worker's start showed on each;
- the worker's last line has 120 seconds from the worker's start, the bound that the file's other
  cases give a stopped worker, and the call is held for 121. The laying keeps its 20 seconds;
- the case fails where `strace` held no call: the worker's status then comes ahead of the hold's
  length.

The case lasts as long as the call is held. With the first two points it passed on both
architectures and failed there at the laying against a build that makes the look on the thread of
its start with no bound; the third point was run on aarch64 alone.

Whether a look whose call no signal ends can keep the worker's process from ending behind its last
line is shown by runs of a worker over a mount that did not answer, stopped by SIGTERM while the
look stood, on Linux 6.12 on aarch64, three runs of each course:

- a file system on a suspended block device: the process was held. Its parent's wait returned when
  the device was resumed;
- FUSE, with a server that had read the look-up and held it: the process was held. The wait returned
  when the server answered;
- FUSE, with a server that read no request behind its first answer: the process was not held. The
  wait returned milliseconds behind the last line.

In each run the worker wrote its last line at once and its status was 0. An NFS mount, another
kernel, another architecture and a host under load are not shown. So of what `297-worker-lines.md`
and part 6 of the contract say of the look, that it holds nothing back, the runs showed this much:
the worker wrote its two lines of the stop within milliseconds of the signal, at status 0, on every
mount; the wait for its process returned with the mount's answer on the suspended block device and
on the FUSE server that held the look-up, and milliseconds behind the last line on the FUSE server
that read no request. They do not show when the worker's polls began or whether it wrote a warning
at its start. The repair follows in a change of its own, which brings part 6 to it. The case cannot
show the end of the process: `strace` keeps the held thread, and with it the process, until it lets
the call go. Part 9 now names it among what has no test.

This stands on `main` behind the tag v0.2.1 and in no release.

**Reason:** on x86_64 the case delayed no call, so it passed there whether the look had a bound or
not. The last line had 20 seconds from the worker's start, where a poll that the server does not end
at a stop stands for up to a minute, and the case failed so on a loaded host. A longer bound alone
would let a line pass that the worker wrote behind the call's end, so the call is held past the
bound, by one second, since each second of the hold is one of the case.

**What would change it:** the repair of the end of the process, behind which a case under `strace`
may show that end; a look that asks by another call; or a server that ends every poll of a stopped
worker, under which a shorter bound and hold would do.
