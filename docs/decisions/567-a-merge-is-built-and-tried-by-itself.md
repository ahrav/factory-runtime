## 2026-12-31: A merge is built and tried by a program of its own

**Decision:** `kit-release` is a second program of this workspace. A timer at the publisher calls it. It takes the newest green commit of `main` where that
changes the program, has it built twice for each processor, compares the sums and runs the trials.

- **The program decides, and commands of the publisher's file do the work.** The names of machines and their paths stay out of this repository.
- **One commit is at hand until its end.** Merges that come meanwhile go as one, by the newest green commit.
- **The last run of a job counts.** A job that failed for a reason of its runner can be run again, and the commit is green then. `merge.sh` is stricter: it
  judges the head of somebody else ahead of a merge, where a new commit costs little.
- **A step that fails runs once more.** A test host under load has failed sound builds. The second failure counts. Two builds with two sums are not
  tried again, since a third one would settle nothing.
- **What was built is known by its sum.** It is taken as each build ends. The programs are held against it behind the trials, and again behind a
  pass that was cut off.
- **The commands of the publisher are trusted as this program is.** They run under its login and could change its record too. The sums find a kit that a
  trial or a disk spoiled. They do not hold against a trial that means harm.
- **A pass that is killed in the moment between the end of a step and its record tries that step again.** A commit passes only by a whole run of each
  trial in any case.
- **The answers of `git` and `gh` are taken as they are where these end well.** What is checked is what the code host can say: a cut list, another commit, a run
  at work.
- **A commit that fails rests.** It is tried once more behind six hours, since no hand should have to do that for a machine that was full. A later
  commit is tried at once, also where it leaves the program as it is: the cure can lie in a rehearsal.
- **The issue has fixed sentences, the names of the steps, and those of failed tests that the commit has.** It is public, and what a step prints can name
  a host.
- **`off` is a file with an hour in it.** It holds behind a restart of the machine and ends by itself, so nobody has to remember it.

**Reason:** by the owner's word of 31 December 2026 no step between a merge and the hosts is made by hand.

**Not taken:** a workflow of the code host. Its runners cannot reach the made hosts of the rehearsals, and a runner of our own would run the code of
strangers ([the trust boundary](../TRUST.md)).

**What it costs:** two builds for each processor and about an hour of test hosts for each commit.

**What would change it:** a second program that ships from this repository.
