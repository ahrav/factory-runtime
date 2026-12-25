# A planned job

One duty of a factory, held by the runtime: the driver of a plan runs until the plan has ended.
A plan of the plugin `incremental-planning` takes hours or days and starts campaigns of the plugin
`campaign` inside it. An application of the runtime has 60 seconds, so the runtime does not carry
the plan's work. It carries the duty to keep that work going, with an owner, a successor, a
deadline and a check that reads the plan itself.

| File | Job |
|---|---|
| `request.json` | A request of the duty: the target `job`, the owner `ada`, the successor `lin` |
| `apply.sh` | The applier. It starts the plan's driver where none runs and the plan has work left, and starts nothing under an older authority version |
| `verify.sh` | The verifier. It reads whether a driver runs and what the plan says of itself, and takes nothing from the applier |

## The job's directory

The factory lays the directory `job` with two programs of its own:

- `driver` runs the plan to its end. For `incremental-planning` it changes into the target
  repository and replaces itself, by `exec`, with the plugin's `drive.py` on the directory
  `planning`, with the words `--agent`, `--as` and `--worker` that name the factory's agents. The
  driver holds the file descriptor 9 open until it ends and hands it to no process of its own;
  `drive.py` keeps that rule. A program that hands it on can read as running behind its end.
- `state` prints the plan's next step as one JSON object on one line, with `action` as its first field. For `incremental-planning` it runs
  `plan.py next planning` there.

The first start of a plan needs its request and its `authority.json`, by which a panel of agents
decides what a requester would. Put `--request` and `--authority` into `driver` as well: `drive.py`
reads them at each start and refuses an authority file that differs from the plan's.

The driver runs on the worker's host, in a session of its own, with the worker's user and its
environment. It outlives the applier and the worker. A supervisor that ends the worker's whole
control group, as systemd does behind `KillMode=mixed`, ends the driver as well, and the next update
starts it again.

## Ask, answer, read

Each request has an id and a result of its own and asks once. A factory asks again on its own clock,
such as every 15 minutes, for as long as the plan has work left. The holder of the duty answers its
instruction. Behind a silent owner the duty's deadline hands the duty to the successor, whose answer
starts the driver.

A factory that keeps its duties in a table asks through [the workshop adapter](../../adapter/README.md):
one line of the table names the duty, its role and its successor, and the factory's schedule calls
`start` with a new id at each interval.

The verifier's evidence says what to do next:

| `- driver:` | `- plan:` | Do |
|---|---|---|
| `running` | any word | Ask again at the next interval |
| `none` | `done` | The plan is closed on its evidence. Stop asking, and take its result |
| `none` | `stopped`, `stuck` or `wait` | No work is left that an agent can do. Read the plan's stops, remove a cause within your authority, and ask again |

A result `failed` at `application` or `verification` with `effect` `absent` says that no driver
runs and work is left: `job/driver.log` holds what the last one printed. Ask again under a new id once
its cause is gone.

A lost host needs no act of its own. The kernel frees the driver's lock with the driver, the plan's
records hold all of its state, and the next driver goes on from the last recorded event.

The directory [live](live/README.md) runs one real request with live agents this way, and checks its
records.

`tests/planned_job.rs` runs both scripts, and `tests/stack/planned_job.rs` runs three updates of one
duty on the local stack: a silent owner, a worker that ends, and a plan that closes.
