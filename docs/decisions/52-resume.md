## 2026-12-22: A duty is resumed from its checkpoint by one workflow that raises the version once, installs it and reads the target first

**Decision:** `factory-runtime resume --from <dir>` starts a checkpoint's duty
on an installation that knows no update of its id (M3's D7 to D9). The
workflow's input is one of two JSON objects and nothing else, the request's
file or `{"record": <the read-out>}`, read from the payload's own bytes by a
reader that refuses a sequence, a field of another name and a repeated field.

The record keeps every entry of the checkpoint and gains three things, which
the read-in takes in and nothing more: an application of `unknown` end at the
workflow's start, for what the installation that was left may have run; one
version; and the cause `resume`, which alone keeps the holder that stood. No
field and no state enters it. The version is raised once, by the first task's
time: the close's behind the request's deadline, with no holder; the handoff's
behind the duty's deadline that no task had read, where another than the
successor holds the duty, for the successor; else the resume's own, which keeps
the holder. The raise is owed while the added
entry stands last, so the first of a task's messages meets it, and no second
flag holds it.

A duty whose installs are spent and none of whose entries owes anything is resumed as any
other: it keeps open its timers
and nothing else, so it stands at the safe pause that
the specification names, `export` writes its set, and the version that the resume
raises has installs of its own, which the version that stands has no more. An older
application of unknown end that no install fenced still owes, and so does the mark
of a resume whose own installs are spent: such a duty is at no safe pause.

This changes the entry "`next` reads a duty whose installs are spent" (2026-12-22,
issue 165), which stays as written. Spent installs alone are no safe pause: where an
older application of unknown end that no install fenced still owes, or the mark of a
resume whose own installs are spent, `next` and `export` refuse the duty with that
entry named. And what that entry names as what would change it has come: the resume
takes a duty whose installs are spent and none of whose entries owes anything up at
its assignment, under the next authority version. The line that `next` prints for such
a duty still names what moves the duty in its own course, since a resume is a start on
another installation, whose own lines say whether it takes the set.

A resume takes a duty up at its assignment, and refuses one that stands in the
verification. A transfer inside the wait between two reads, whose installs then
fail three times, leaves a duty there at a safe pause; `export` and `next` take that
set. The read-in tells the stage by the latest application, and behind a resume that
is the resume's own, so what such a resumed duty writes would be refused, or read in at
the assignment. The refusal comes ahead of any connection. To resume such a duty is a later
change, which carries the verification across the resume in the read-in's rules.

Until a read behind that entry states the change, no instruction is laid and
no answer counts. A read that finds the change completes the update only where
the record read in holds a counted answer, in that answer's name; else the
holder's answer opens an application that finds the change standing.

A refused install ends a resumed duty with no reply until one install behind its
resume has returned, by each cause a resume raises its version by: the resume's
own, the handoff's and the close's. The end is one: a closed record, no result,
no reply and no further version. Until one install has returned, nothing shows
that the target admitted this duty since the resume, so a refusal says that the
target holds a version the checkpoint did not know and that the duty lives
elsewhere. The ordinary close behind a refused handoff would install the next
version, which the target can admit as equal, and a second writer would fix a
result.

For the same reason the record takes no further version until that return. A
transfer is refused with the install named, the open one or, inside the wait for
a retry and behind spent installs, the one that ended last; the duty's deadline
holds its
handoff, and the request's deadline waits for the open install's end, inside the
install's own bound, and takes the close's version only behind a return. A
further version taken earlier would leave the open install to end `unknown`, its
refusal lost, and a target two versions ahead would admit the further one as
equal. For a caller this means that a transfer of a duty that a resume just took
up is refused, and its handoff held, until the resume's install has returned.
The update's validator makes that refusal, also ahead of the first task's raise,
so no such transfer is accepted: an accepted update keeps its first outcome, and
the same command could never be taken behind the install's return.
Where the installs end with no return and no refusal, as with a target that
cannot be reached, the three attempts of the raised version are all it takes: no
further version is taken, and the duty ends at the request's deadline, or at the
end of the close's one install in a set resumed behind it, with a closed record,
no result and no reply. A result that is wrong for the duty that lives costs more
than a late duty that says nothing.

This change was joined with the wait between two attempts, which landed ahead of it
(the entry "A wait between two attempts is no safe pause", issue 135). So a failed
install of the raised version is tried again no earlier than a second and then two
behind its end, and what the paragraph above holds stands inside that wait too. No
retry of an install that has not returned starts
behind the request's deadline: where that deadline falls inside the wait, no install
is open for it to wait for, and the duty ends there with no result and no reply, with
the attempts that were left not made.

This change was joined as well with the entries that say why a closed duty failed (the
entry "A closed duty's record says why it failed", issue 154), by three rules. A resumed
duty names no laying while the read that settles the resume's entry is owed, so a deadline
that comes over that read lists none: an entry for it would state the end of a laying that
no task named and no worker started. A laying whose tries the engine ended at their bound
keeps its record away from a safe pause: `export`, `next` and `resume` refuse it with that
laying named until the deadline that bounds it has come. A resume from there would leave an
attempt to run on the installation that is left, and the wait is bounded by the request's
own deadlines. And a set of a build whose entries of `instructions` state no `outcome` is
refused by `resume` as by `next`, ahead of any connection, since the read-in takes one form
of an entry; the price is that such a duty, once its installation is lost, is not resumed.
No released build wrote a checkpoint.

This change was joined as well with the count of a duty's moves (the entry "A duty's
moves are counted, so that its update keeps room for its reply", issue 185). `transfer`
is refused at the door by the record first and then by the count, so a transfer that a
resume holds back reads the resume's line, also at the count. The count over a resumed
duty stays the record's whole: each install, application and read that was read in from
the checkpoint and the entry of unknown end that the resume adds, though none of them is
an event of the resumed workflow's own history. That lets no move through whose reply the
history could not hold: the record that the resumed start carries, at most 1,048,576
bytes in a set that `export` wrote, can take from the bytes kept free for answers, and
takes none of the inputs kept for the rest of the update. The price
is that a resume gives no moves back. A duty resumed near its count has few moves or none,
on each later installation too, though its new history has room, and the refusal's line
counts the resume's entry as an application. While the read behind the resume's install is
owed, that line names the holder's answer as what remains; an answer sent then is refused,
and the line stays as it is, since that read ends by itself and the holder's answer is
what remains behind it.

The workflow that a resume starts counts its tells from 1 again where the request holds
`tell` (the entry "A duty tells the allocation where its request says so, and the
allocation's history turns with its record whole", issue 106), since the checkpoint holds no
count of them and the allocation orders a duty's summaries by the authority version first,
which the resume raised.

This change was joined as well with the three entries of issue 182, by four rules. The
first narrows the entry "A duty's deadline is read by one task, and what stays a limit of the
record and its driver": on a duty that a resume took up, that task is the first at or behind
the deadline that finds an install behind the resume returned, and the first task of the
resumed workflow reads a deadline that is due ahead of the raise. An answer in another name
than the holder's is refused by its name on a resumed duty in each state, while the duty moves
and while the read behind the install's return is owed, since neither return lets it count;
the holder's own answer alone is told what it waits for. `resume` refuses at `answers`, by
the one read-in, a set that holds an answer in a name of more than 200 bytes. And a counted
answer that an earlier build took from a payload that repeated a field reads in as counted,
and a resume carries it on: a set keeps the one name it counted under, so the read-in cannot
tell it from an answer that gave each field once.

The record tells the two ends with no reply by its entries: behind the resume's
own entry of unknown end no install reads `completed`, and one reads `refused` or
none does. What stays outside is a target that stores exactly the version that
the resume raised first: it admits that install, an equal version cannot be told
from the target's side, and the duty goes on to its read and can end with a
result.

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
