## 2026-12-30: A pass runs the first checks of a release at up to four campaigns at once

**Decision:** A pass starts the first checks of a release at up to four campaigns of its host at once, at one kit of each. Meanwhile it goes on with
the lay of each campaign that has no checks due. Checks that fail there run once more by themselves in the same pass, and that run alone counts.

**Reason:** One campaign's checks went behind those of the other. Four campaigns with a check of three seconds each held a pass for 12.5 seconds, and
the checks of one release may take 45 seconds. The way from a publication to the first job that runs it has two minutes at p95 (#254, #365).

- **A failure beside others does not count.** The checks of four campaigns share the processors of the host, and each thing that it has once, such as
  a port. A failure counts toward the end of the release at that campaign, so it comes from a run by itself.
- **Checks that failed or were cut off run by themselves in each later pass.** Checks that end their own pass then cost each other campaign one try.
- **The kits of one campaign never have their checks at once,** since they can lay files in one directory.
- **The thread of the pass starts each verifier and lays each release.** A program that one thread is writing does not start while another thread
  starts a process, and the state of the pass has one writer. A thread for each verifier waits for its end.

**What it costs:**

- Up to four times the memory that the checks of one campaign take.
- The checks of a release that fails run twice in the pass that brings it, where another campaign's are due too.
- A pass that ends within the checks leaves one cut-off try at up to four campaigns, where it was one campaign before.

**Not taken:** the whole step of a campaign in a thread of its own. Each write of a program then needs a lock that each start of a process waits for,
since Linux starts no file that is open for writing.

**What would change it:** a test that passes since another campaign's runs beside it.
