# A live planned job

One real request carried by live agents, with the runtime holding the driver's duty. The programs
here lay such a job, start its agents, read its bill, ask the runtime for the duty on a clock, return a
landed ticket to the plan, and check the job's records behind it. The runtime knows none of them.

The job is a plan of the plugin `incremental-planning`, with campaigns of the plugin `campaign`
inside it. The agents run in the client `pi`.

| File | Job |
|---|---|
| `settings.example` | Each setting of a job, with what it is for |
| `lay.sh SETTINGS JOB` | Lays the job's directory: `driver`, `state`, the request, `authority.json`, a clone of the repository at its commit. It starts nothing |
| `agent.sh JOB ROLE` | Starts one agent: a step, a seat of the panel, a campaign's worker or a ticket. It boxes it and keeps its record |
| `spent.sh JOB` | The meter: what every session cost so far, with a reserve on top |
| `keep.sh JOB` | The clock: asks the runtime for the duty at each interval until the plan has ended |
| `ticket.sh JOB` | Has a released ticket built, and returns its result once it has landed |
| `kill.sh JOB ACTION ROLE` | Kills the driver while an agent is at work, and records what stood |
| `proof.rs` | `planned-job-proof JOB`: seven points, `yes` or `no`, each with its evidence |

## Run one

The host needs what `./check.sh stack` needs, and `bwrap`, `jq`, the client, the two plugins with
the `campaign` program built, and a program that says how a session ended.

1. Fill a copy of `settings.example`, write the request in the requester's own words, and run
   `sh lay.sh SETTINGS JOB`. A job has one request and one authority for its life.
2. Start the stack and a worker with `--apply "sh ../apply.sh"` and `--verify "sh ../verify.sh"`, by
   full paths. Then run `keep.sh JOB`. The first ask starts the driver. Each of the three
   outlives a login in a unit of its own; the worker's takes `KillMode=mixed`.
3. Run `kill.sh JOB campaign worker`. It waits for a worker of the campaign to be at its task and
   kills the driver. The next ask starts another one.
4. When `tickets/<n>-<revision>/ready` stands, push that branch from `JOB/published.git` to the code host
   and land it by the repository's own rules, with its head kept as it is: more commits may stand on it. The
   next ask reads the landing and returns it. `land-by` beside `ready` holds the time until which the
   landing counts. Behind it the piece is a stop of the plan, and the rest goes on.
5. When `keep.sh` ends, run `cargo run --example planned-job-proof -- JOB`.

## What holds it

- **The bill.** The driver reads the meter ahead of each session and every five minutes during one,
  and ends at the limit. `agent.sh` reads it ahead of each agent, also of a seat and a worker. `state` then
  reads `stopped`, so the runtime starts no driver. An amount is the client's price for a reply, which
  can differ from the provider's bill. A ticket's session has no driver over it, so `ticket.sh` reads
  the meter for it, as often, and ends it at the limit or at `STEP_SECONDS`.
- **A stop of a provider.** The plugin's `hold.sh` stands in front of every agent. The work of a
  session that its provider ended is held for every later session, seat and model. Only an end that
  the settings' `ENDED` calls `transient` goes on, in the same session.
- **An outage of the credentials.** A session that the host gives no credentials for the model waits and
  tries again, up to `OUTAGE_SECONDS`, and `outages.log` holds when that began and ended. Nobody is asked.
  Behind that time the session ends at status 69. The driver tries the step in one more session and then
  records a stop of its piece alone, and a ticket's piece becomes a stop at once. Such a stop goes back by a
  `refined` event that sets the piece's state again, with the outage in its `note`.
- **The box.** An agent sees an empty home and no credential of the code host. It can write the
  job's directory but for the settings, the authority, the request, the meter and the runtime's
  records. It reaches the network, since its model is there. `HIDE` empties further directories.
- **Drivers that add nothing.** Behind three starts with no new event `state` reads `stopped`.

## What the check cannot show

`planned-job-proof` believes no summary: it adds up the replies, computes each digest again, and asks
git for each commit. It reads files that the job's own user wrote, so it cannot tell a record that
somebody made up from the client's own. The provider's count of calls for the hours of the job can. Point 7
looks for a question to a person in the plan's log and for a list of commands that write to one, and
a way outside that list goes unseen.
