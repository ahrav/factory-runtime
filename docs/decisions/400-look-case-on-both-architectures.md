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
line is not shown. No worker was run over a mount that does not answer, and this case cannot show
it: `strace` keeps the held thread, and with it the process, until it lets the call go. What
`297-worker-lines.md` and part 6 of the contract say of the look, that it holds nothing back, is
shown for the worker's lines, its polls and its stop, and is not shown for the end of its process.
Part 9 now names that end among what has no test.

This stands on `main` behind the tag v0.2.1 and in no release.

**Reason:** on x86_64 the case delayed no call, so it passed there whether the look had a bound or
not. The last line had 20 seconds from the worker's start, where a poll that the server does not end
at a stop stands for up to a minute, and the case failed so on a loaded host. A longer bound alone
would let a line pass that the worker wrote behind the call's end, so the call is held past the
bound, by one second, since each second of the hold is one of the case.

**What would change it:** a run of a worker over a mount that does not answer, stopped while the
look stands: where the process is held, the look's call leaves the worker's threads, and where it
ends, the contract says for which mounts that was shown; a look that asks by another call; or a
server that ends every poll of a stopped worker, under which a shorter bound and hold would do.
