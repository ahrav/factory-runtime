## 2026-12-22: A duty is resumed from its checkpoint by one workflow that raises the version once, installs it and reads the target first

**Decision:** `factory-runtime resume --from <dir>` starts a checkpoint's duty
on an installation that knows no update of its id (M3's D7 to D9). The
workflow's input is one of two JSON objects and nothing else, the request's
file or `{"record": <the read-out>}`, read from the payload's own bytes by a
reader that refuses a sequence, a field of another name and a repeated field.

The record keeps every entry of the checkpoint and gains three things, which
the read-in takes in and nothing more: an application of `unknown` end at the
workflow's start, for what the installation that was left may have run; a
version that keeps its holder; and the cause `resume`. No field and no state
enters it. The version is raised once, by the first task's time: the close's
behind the request's deadline, the handoff's behind the duty's deadline that
no task had read, else the resume's own. The raise is owed while the added
entry stands last, so the first of a task's messages meets it, and no second
flag holds it.

Until a read behind that entry states the change, no instruction is laid and
no answer counts. A read that finds the change completes the update only where
the record read in holds a counted answer, in that answer's name; else the
holder's answer opens an application that finds the change standing.

A refused install ends a resumed duty with no reply until one install behind its
resume has returned. The rule holds for each cause a resume raises its version
by, the resume's own, the handoff's and the close's, and for a further version
that a transfer or a deadline takes before that return. The end is one: a closed
record, no result, no reply and no further version. Until one install has
returned, nothing shows that the target admitted this duty since the resume, so a
refusal says that the target holds a version the checkpoint did not know and
that the duty lives elsewhere. The ordinary close behind a refused handoff would
install the next version, which the target can admit as equal, and a second
writer would fix a result. The record tells this end by its entries: behind the
resume's own entry of unknown end an install ended `refused`, and none
`completed`. A target that already holds a version equal to the raised one
admits the install, and the duty goes on to its read. So does one that stores
exactly the further version that a transfer or a deadline takes while the
resume's first install is open: an equal version cannot be told from the
target's side, and that duty can end with a result.

`resume` refuses by the caller's files ahead of any connection. Its status 0
is an observation of the record and no barrier. Working values: its call
timeout, 15 seconds, and 100 milliseconds between two queries.

The stack case runs two installations of its own, one behind the other, on
databases of the command's cluster: `./check.sh` takes nine more ports for
them and hands the tests the server's programs, those ports and the cluster's
port, user and password, and `stack/temporal.yaml` reads its two database
names from the environment.

**Reason:** the target refuses a lower version and admits an equal one, so a
raise ahead of anything else fences the installation that was left while it
stays at the checkpoint's version, and the read finds what it changed since.
Deadlines from the first acceptance keep the request's promise across the
move. A result that named the holder of the added entry would state an answer
that nobody gave.

**What would change it:** an export that ends the duty where it leaves, which
would close the two unfenced ways that `docs/MIGRATION.md` states; a resume
that takes its place from the duty's own trees; or a target that refuses an
equal version.
