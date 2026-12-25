## 2026-12-24: A plan's work stays outside the runtime, and an update keeps its driver running

**Decision:** a second example, `examples/planned-job`, holds one duty of a factory: the driver of a
plan runs until the plan has ended. Its applier starts the driver in a session of its own where none
runs and work is left. Its verifier reads whether a driver holds its lock and what the plan says of
itself. A factory asks again under a new id on its own clock. No line under `src/` changes, and the
contract names the example's scripts among what stands outside it.

**Reason:** a factory's request becomes a plan of its planning plugin, whose driver starts agents and
campaigns for hours or days with no person to answer. The runtime gives a duty an owner, a successor,
a deadline and an independent check, and such a job had no example of any of them. An application has
60 seconds and three tries, so a step of the plan, which can take hours, does not fit in one. The
plan's own log holds its state and its driver goes on from it after any end, so the runtime needs to
hold the duty to keep it going and nothing of the plan.

Weighed against it:

- One update for each step of the plan, whose holder runs the step ahead of its answer. The duty's
  deadline then has to outlast the longest step, and a dead holder is found that late.
- One update for the whole job, with a deadline of days. A driver that died in its first hour is found at
  the duty's deadline.
- A file with the driver's process id. It stands behind a killed driver, and its number can name
  another process later. The kernel frees a lock with its holder.

**What would change it:** a duty that the runtime itself repeats on an interval, which would take the
place of the factory's clock; or an application that may outlast 60 seconds.
