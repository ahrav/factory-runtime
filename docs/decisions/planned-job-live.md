## 2026-12-25: A live planned job is laid, metered and checked by programs beside the example

**Decision:** `examples/planned-job/live` holds what one real request with live agents needs beside the
runtime: the launcher, the start of each agent, the meter, the clock, the return of a landed ticket, the
kill of the driver, and a program that reads the job's records and answers seven points. No line under
`src/` changes, and the crate gains no dependency. The program is a Cargo example, so a release's binary holds none of it.

**Reason:** the example ran made programs, which cannot show that a duty over language models holds:
those sessions last for hours, cost money, get throttled and get stopped by their provider. Each answer sits outside the
runtime. The job's `state` program says `stopped` where the spend reached its limit, where a provider
ended a session, and where three drivers in a row added nothing, and the runtime then starts no
driver, by the rule that it has already.

Weighed against it:

- The programs in the factory's repository. The check has to stand where the runtime's records are
  read, and an outsider needs one checkout for the whole job. A launcher of the factory that takes the
  limit from its own record of spend can replace `lay.sh`.
- A check by an agent. A program gives each reader the same answer, and its test breaks a made job in
  23 ways and expects the broken point to turn. An auditor read the first live job beside it, and found what the
  program could not: the last paragraph below.

**What would change it:** the runtime repeating a duty on an interval of its own, which takes the
place of `keep.sh`; or the tickets kit writing the plan's result events, which takes the place of the
second half of `ticket.sh`.

**The first live job,** on 25 December 2026, gave one repair with its case and five tests, for 47.79 USD and 7 hours.
An agent that had no part in it read its records. What it found is repaired here, each with a case:

- A plan's checks, the hooks of an agent's clone and the landed tree ran as the login itself. They run in the box now.
- Nine readers that a ticket's agent started by itself cost 3.77 USD that the meter did not see. The meter counts such clients,
  the prompts name a way that has a hold, and a stop in one of them holds the agent's work.
- A landing by a merge commit was checked at the branch's own head.
- A check in words came back as a failed test. It comes back open.
- Four calls without credentials, in five seconds, became two stops and ended the job for two hours. A session that reaches no
  model waits, and does not count as one that changed nothing.
- A review that could not run passed as built. It goes with the branch now.
- An arbiter shared the family of a vote. The launcher asks for a third family or a reason.
