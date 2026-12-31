## 2026-12-31: A merge is built and tried by a program of its own

**Decision:** `kit-release` is a second program of this workspace. A timer at the publisher calls it. It takes the newest green commit of `main` where that
changes the program, has it built twice for each processor, compares the bytes and runs the trials.

- **The program decides, and commands of the publisher's file do the work.** The names of machines and their paths stay out of this repository.
- **One commit is at hand until its end.** Merges that come meanwhile go as one, by the newest green commit.
- **A step that fails runs once more.** A test host under load has failed sound builds. The second failure counts. Two builds with different bytes are
  not tried again, since a third one would settle nothing.
- **A commit that fails rests until its issue is closed or a later one is green.** A later commit is tried also where it leaves the program as it is, since
  the cure can lie in a rehearsal.
- **The issue has fixed sentences, the names of the steps and those of the failed tests.** It is public, and what a step prints can name a host.
- **`off` is a file.** It holds behind a restart of the machine, and a pass at work reads it each 200 milliseconds.

**Reason:** by the owner's word of 31 December 2026 no step between a merge and the hosts is made by hand.

**Not taken:** a workflow of the code host. Its runners cannot reach the made hosts of the rehearsals, and a runner of our own would run the code of
strangers ([the trust boundary](../TRUST.md)).

**What it costs:** two builds for each processor and about an hour of test hosts for each commit.

**What would change it:** a second program that ships from this repository.
