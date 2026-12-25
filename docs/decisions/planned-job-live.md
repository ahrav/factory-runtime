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
  17 ways and expects the broken point to turn.

**What would change it:** the runtime repeating a duty on an interval of its own, which takes the
place of `keep.sh`; or the tickets kit writing the plan's result events, which takes the place of the
second half of `ticket.sh`.
