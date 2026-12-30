## 2026-12-30: A killed pass takes the process group of its checks along

**Decision:** a pass holds a lock on the request of its checks while it waits for them, and names that request to the verifier in
`KIT_STORE_REQUEST_HELD`. The verifier waits for the lock in a thread. The kernel frees it when the pass is gone, and the verifier then kills its own
process group.

**Reason:** a pass that a person started was killed during a check of 6 seconds. The check went on, the next pass began the same check a second
later, and both ran for 5 seconds. The limit of a check is a thread of its pass, so a check that hangs has no end once that pass is killed. In the
run of issue #365 with the store's timer, the check was gone a second behind the kill.

- **The process group is the reach at each end of a check.** The pass kills that group at the limit, at too much output and behind the last check. A
  program in a group of its own goes on, such as one below `timeout` or `setsid`. `timeout --foreground` leaves its program in the group.
- **In doubt the checks go on.** That holds for a pass or a verifier of an earlier build, for a verifier that a person starts, and where the lock or the
  thread fails.
- **The next pass waits for nothing and reports nothing on this.** Issue #365 asked for that where a child of the check still runs, and this gives it up.

**What it costs:** a program in a group of its own can still run beside the next try. A check that handles SIGTERM can get a SIGKILL first when
systemd stops the unit of the pass.

**Not taken:**

- A kill of each process below the verifier. The verifier has to adopt orphans for that, and then no init process reaps them: a check that waits for the end
  of its helpers failed on a sound release. A named check that passed also lost the service that it had started. And `/proc` can count processes in another
  way than the verifier.
- A lock on the output of the checks, which a later pass looks for and which holds its own checks back. A check can lock its output itself.
- A look at the parent's number ten times a second. It uses processor time in the group, and the limit of a check that stands still goes by that time. A
  pass that ends ahead of the first look is missed.
- A signal of the kernel at the parent's end (`PR_SET_PDEATHSIG`). It comes at the end of the thread that started the child, and it reaches the
  verifier alone.

**What would change it:** tests of campaigns that mostly run below plain `timeout` or `setsid`, or a test that fails since an earlier one went on in
another group. A file system where a lock can be lost while its holder lives.
