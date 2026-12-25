# The workshop adapter

This document states the adapter for a factory that uses it: what it is, what it holds, what a
factory writes and what a holder does. It grants no use of the runtime: a factory's own check
decides each use, on the evidence that [docs/ADOPTION.md](../docs/ADOPTION.md) names.

## 1. What it is

`adapter/workshop.sh` is one program of POSIX `sh`. It connects a factory that keeps its duties and
their holders as plain files to the commands of one pinned release of the runtime, and does three
things:

- `start` writes one request from one line of the factory's table and starts the update;
- `deliver` carries the instruction that the runtime lays for the request's owner or its successor
  to that holder's directory, once for each authority version;
- `bring` brings the holder's own answer file to the runtime.

The adapter answers for nobody, and a delivered instruction completes nothing. Each command acts
once and ends. The adapter holds no wait, loop, retry or store of its own: the durable wait is the
runtime's, the repetition is the factory's schedule, and the files it keeps beside a request only
stop a second act.

It is pinned to the release `v0.2.1`, whose contract has the version 0, and its own version is
`0.2.1`. The three stand at the script's head, and `sh adapter/workshop.sh version` prints them.
"The contract" below is `docs/contract/v0.md` at the tag `v0.2.1`.

## 2. The pin and its check

A factory builds the binary from the release's tag and writes the release's name into its profile as
`runtime.release`, and the binary's sum, the 64 hex digits alone, as `runtime.sha256`. The
build has a worktree and a target directory of its own, and `FACTORY_RUNTIME_COMMIT` gives it the
tag's commit, which `--version` then names:

    git worktree add --detach ../runtime-v0.2.1 v0.2.1 && cd ../runtime-v0.2.1 &&
        FACTORY_RUNTIME_COMMIT="$(git rev-parse --verify HEAD)" cargo build --locked --target-dir target &&
        sha256sum target/debug/factory-runtime

Ahead of every file it makes, each command but `version` refuses at status 3:

- a profile whose `release` is not the adapter's pin; the line names both releases;
- a binary whose sum is not the profile's; the line names both sums and the release;
- a binary whose own word is not the pin's: the first line of `<binary> --version` is
  `factory-runtime 0.2.1`, or that with a `+` and the build's commit behind it. The line names what it
  found and what it wants. A binary that ends above status 0 there has no word.

So the check finds a profile written for another release, a binary changed since the factory
recorded it and a binary of another number. It proves no origin: a plain build of `main` between this
release and the next reads the same number, and passes with its own sum. It
reads the binary of the adapter's own two calls, `request` and `answer`, and no worker. The factory
starts its worker from the same binary, since two parties that exchange the contract's files run
one release.

**A move to another release.** While the profile's `release` differs from the pin, every command but
`version` ends at status 3: `deliver` and `bring` stop, and no update's deadline does. A factory
therefore moves its adapter, its profile's `release` and `sha256`, its binary and its worker
together, by the rule of a move in [docs/UPGRADING.md](../docs/UPGRADING.md): with no update open,
but between two releases of which a section there says that an open update crosses in both
directions.

## 3. The profile, the table and the holders' file

The profile is one JSON object, as [adapter/example/profile.json](example/profile.json) shows it.
Every field below stands in it but `deadlines`, which can be left out, and an unknown field is
refused by its name. A text is not empty and holds no control character. A path is a text, and a
relative one is read against the profile's directory.

| Field | Kind | What a factory puts there |
|---|---|---|
| `profile` | number | 0, the version of this form |
| `runtime.binary` | path | the runtime's binary, the file whose sum was taken |
| `runtime.release` | text | the release it was built from, the adapter's pin |
| `runtime.sha256` | text | the binary's sum, the 64 hex digits that `sha256sum` prints ahead of the file's name, in lower case as it prints them; the script refuses them in upper case |
| `table.file` | path | the table of duties |
| `table.responsibility` | text | the column of what is owed, a column of names (below) |
| `table.role`, `table.successor` | text | the columns of the holder's role and of the successor's role |
| `table.change` | text | the column of the outcome, which becomes the request's `change`: the line the applier makes and the verifier looks for |
| `holders.file` | path | the holders' file |
| `holders.role`, `holders.holder` | text | its columns of the role and of the name that holds it |
| `scope` | text | the scope of each request's address, a name as below, of the factory's own choice; it resolves nothing here, since each request names its owner and successor |
| `target` | path | what the worker's two commands receive as the target; for the reference client's two scripts, a directory in which the factory has made `dashboard.md` (part 9) |
| `duty_deadline_seconds`, `deadline_seconds` | number | the two deadlines of every duty (below) |
| `deadlines` | object | for a responsibility, by its name, a pair of its own: `{"build-report": {"duty_deadline_seconds": 60, "deadline_seconds": 120}}` |
| `places` | path | the directory that holds each holder's place |
| `work` | path | the adapter's and the runtime's working files |

**One target.** A profile has one target, and `start` starts any line of its table on it. A factory
with two targets keeps a profile for each, with a table that holds that target's lines alone.

**The table and the holders' file.** Each is lines that end in a line feed, tabs between the cells
and no quoting, under a first line of column names. A carriage return in the cell under `change`
passes the adapter, and the runtime's reader refuses it, so `start` ends at status 1. The made-up
factory's stand as [duties.tsv](example/duties.tsv) and [holders.tsv](example/holders.tsv). A column that the
profile names stands there once, and other columns are not read. A cell is compared as text, whole:
a cell that lists two roles is one role, which finds a holder only where the holders' file gives
that whole text on one line. Neither file
holds a NUL byte. The adapter does not check that, and a shell can drop the byte, so a holder's cell
with one can reach the request as another name.

**Names.** An `<id>` and a holder's name are 1 to 200 ASCII letters, digits, `-` and `_`, since each
names a directory. Together they are short enough that the answer line of part 6, with an authority
of 18 digits, takes at most 256 bytes. A responsibility and the `scope` are names of the same
letters; the runtime's reader refuses another form of these two, and `start` ends at status 1. A
table that states
what is owed in words therefore gives the profile a column of names beside it, and the words reach
no request and no instruction. A holders' file that states its holders in words does the same: the
name in that column, and not the words, stands in the request, the place, the answer line and the
result.

**One id, one request.** An `<id>` names one request for every profile that shares `places`, and is
not used again while a place holds a file of it, since a place's files are named by id and version
alone. A second request under it meets the first one's files: an equal instruction counts as
delivered and its standing answer is brought, and other bytes are passed over at status 3.

**The two roles.** Every duty has a role and a successor's role, and two holders for them: `start`
refuses an empty cell under either column, and a role that the holders' file lacks or gives on two
lines, at status 3. The adapter chooses between no two holders, so a factory whose role has two
gives its holders' file a column in which each role stands on one line, and names that column as
`holders.role`. Where both roles have one holder, the runtime's reader refuses the request and
`start` ends at status 1, since a request names an owner and a successor of two different names, and `request.json`
stays (part 4).

**The deadlines.** No deadline is read from the table. The factory states two whole numbers of
seconds, which count from the moment the server accepts the request, with
`0 <= duty_deadline_seconds < deadline_seconds <= 3153600000`. At the first a duty with no answer
that counted goes to the successor. The second ends the update
at the stage then open, the application and the verification among them. An entry of `deadlines`
gives both numbers. An entry whose name no line of the table holds is held to this form and used for
no duty, with no line, so behind a misspelled name the profile's own pair stays in force.
The adapter refuses any pair of another shape or kind at status 3; the runtime refuses the one pair
that `start` sends outside the range, or with a fraction; `start` then ends at status 1, and
`request.json` stays.

**What stands ahead of a command.** The profile and the binary stand ahead of every command but
`version`, and the table and the holders' file ahead of `start`, which alone reads them; `deliver`
and `bring` read the request and the receipts, and the files that stand laid under
`<work>/<id>/run/assignments/`. The target stands too, though no command of the
adapter asks whether it does: an update over a missing one is started, delivered and answered ahead
of its failure (part 9).
`start` makes `work` and what lies under it. The factory makes `places` and in it each holder's
place, a directory of the holder's name and no link, ahead of the first `deliver`; the adapter never
makes one. A run enters the places of the owner and the successor that `start` wrote into the
request and no other. `deliver` enters one only where an instruction is due for its holder, the owner's
at first and the successor's behind the handoff; `bring` enters one while the receipt of its delivery
stands and none of an answer brought. So each holder that a duty of the table can name needs a
place, and another
line of the holders' file needs none. A factory whose holders keep their files elsewhere carries
them on from the place by a step of its own.

**What a place needs.** The adapter's user can search it and make, link and remove a name there. The
holder can write and rename there. The place and the work directory each take hard links. An answer
file is readable by the adapter's user: one that its holder's closed umask keeps from that user is
passed over at status 4 at each `bring`, and at its deadline the duty goes on.

**Places and work lie apart.** A profile whose `places` and `work` lie inside one another, or that
reaches one of its own files through the places, is refused at status 3. Part 7 has the whole rule.

## 4. The commands

    sh adapter/workshop.sh start <profile> <responsibility> <id>
    sh adapter/workshop.sh deliver <profile> <id>
    sh adapter/workshop.sh bring <profile> <id>
    sh adapter/workshop.sh version

`start` finds the duty's one line, writes `<work>/<id>/request.json` and runs the runtime's
`request` on it, which waits for the update's end. A caller that goes on meanwhile starts it in the
background. `deliver` and `bring` act once and end, and a factory calls them as often as it wants.
An entry at `<work>/<id>/run/result.json` stops both at every call: they print that the update has
ended and do nothing, so a round can leave that id out. They take any entry there, also a link,
and read nothing of it: it proves no end of the update, and the factory lays nothing at that name.

| Status | Of | When |
|---|---|---|
| 0 | `version` | it printed its line |
| 0 | `start` | the update completed |
| 0 | `deliver` | each instruction that was due was delivered, or none was due, or an entry stands at the result's name |
| 0 | `bring` | the server took each answer that was found, or none was found, or an entry stands at the result's name |
| 1 | `start` | the runtime's `request` ended above 0: it refused the request or did not start it; the update failed or ended with no result; or the word of the start or of the end was lost while the update runs on |
| 1 | `bring` | the runtime's `answer` ended above 0, or the bound ended it, TERM at 30 seconds and KILL 5 seconds behind it (`ANSWER_SECONDS` and `KILL_SECONDS` at the script's head) |
| 2 | all | the words are not those of a command above |
| 3 | all but `version` | the adapter refused: the `PATH` (part 5), the profile, the binary (part 2), the paths (part 7), an `<id>` that is no name, or a file of its own that it could not write |
| 3 | `start` | no line or two lines of the table for the responsibility; an empty cell under either role, under `change` or under the holder; a role that the holders' file lacks or gives on two lines; a named column that is missing or doubled; a holder's name of another form or an answer line above 256 bytes (part 3); a `change` that is no UTF-8 text or is too long; a `request.json` of another text under this `<id>` |
| 3 | `deliver`, `bring` | no request of `<id>` stands; or a holder's place, where the run has a delivery or an answer to look for there, is a link or no directory that opens, and the other holder is still served |
| 3 | `deliver` | the request of `<id>` cannot be read, or is no one JSON object whose owner and successor are holders' names (part 3), and nothing is delivered; or an instruction laid for `<id>` states no one authority, and nothing is delivered; or `run/assignments/` stands and cannot be listed or searched, `run/` or a holder's directory in `run/assignments/` cannot be searched, or an entry at `run/assignments/<holder>/<id>.md`, for any holder, is a link or no regular file, and nothing is delivered; or in a place the staging name stands or cannot be made, or the copy's name holds another entry or cannot be written, and the other holder is still served |
| 4 | `bring` | it passed over an entry of a holder's place (part 6), also where it brought another answer or passed over a place, and nothing ended the run at 1 or 3 |

`version` reads no profile and refuses nothing. Each other command refuses in this order: the
`PATH`, a profile that does not stand or is no JSON, its release, the rest of its `runtime`, the
binary's sum, its other fields, the paths, the binary's own word, the `<id>`, and then what the
command itself reads.

A call of `answer` that fails ends the run of `bring` at 1 at once, and a receipt that cannot be
written ends it at 3; its other answers wait for the next run. Its line for a
call that the bound ended reads `the runtime's answer did not end inside its bound, TERM at 30
seconds and KILL 5 seconds behind it`.

A file at a former holder's name under `run/assignments/` can be the notice that the runtime leaves
there behind a move of the duty. `deliver` carries it to no place
and counts the version that it names, so a copy of that holder's earlier instruction is not carried.
With a notice that names no one version `deliver` refuses the `<id>` at status 3. `bring` counts a
notice the same way for its line of an answer (below). A laid file that states no one authority
stops no answer and counts for nothing: the line of an answer is held to the highest version that
the other laid files state.
`bring` also sends its answers where an entry or a directory there cannot be read as laid, its line
held to the versions it could read: the runtime judges each answer by the version that it laid.
`deliver` also carries nothing and ends at status 0 with no line in two courses. One is a highest
version laid for a third holder (part 6): each later run ends so too while that version is the
highest. The other is a file of a higher version laid behind the run's copies of the instructions
and ahead of its listing of them: the next `deliver` carries it only where it is the owner's or the
successor's instruction.

A `change` is too long where it passes the system's own bound on one argument, on Linux 32 pages of
memory with the byte that ends it, 131,072 bytes where a page is 4,096. The adapter's call of `jq`
then fails, and `start` ends at status 3 with `cannot be carried as UTF-8 text`, behind a line of
the shell's. The request as a whole has the runtime's own bound, 196,608 bytes, and above it the
runtime refuses the request and `start` ends at status 1.

**The streams.** Each line of the adapter's but the usage begins `workshop.sh: `, and this document
quotes them without that head. On the standard output the adapter prints the lines of what was done:
`delivered <path>`, with the copy's absolute path, `brought the answer of <holder> to the request
<id> under authority <n>`, `the update <id> has ended; nothing is left to do`, and the version. The
line of an answer under a lower version than one that stood laid for the request when the run of
`bring` began goes on `; it counts for nothing, since authority <m> is laid for the request`, with
the highest version that a laid file stated then as `<m>`. The adapter's
other lines go to the standard error. The runtime's lines stay on the streams the runtime gave them,
ahead of the adapter's, so a log that keeps one stream loses the other's lines. The line of an
update's end is the runtime's, on the standard output of `start`, with no such head: `request <id>:
completed; result <path>`, `request <id>: ended: failed at assignment; read the result <path>` or, at
the two other stages, `request <id>: ended: failed at <stage>, effect <effect>; read the result
<path>`.

These refusals are all on the standard error. The first three end `start` at status 3, over the
table or over the holders' file, which the script calls the table as well and names by its path, as
in `the table <holders' file> holds 2 lines with <role> under <column>`:

    the table <file> holds <n> lines with <text> under <column>
    the table <file> holds nothing under <column> for <text>
    the table <file> has no one column <column>
    no request of <id> stands at <work>/<id>/request.json
    <work>/<id>/request.json cannot be read, or holds no one JSON object whose owner and successor are names of 1 to 200 ASCII letters, digits, - and _
    the field `<field>`, <path>, lies inside the field `places`, <places>
    the field `places`, <places>, lies inside the field `work`, <work>

**What stands under `<work>/<id>/`.**

- `request.json`, the request, written once.
- `run/`, the runtime's alone: its instructions, its attempts and `result.json`. The result's
  `outcome` reads `completed` or `failed`, a failed one with its stage in `failed_stage`, and
  `live_adoption` reads `pending` in every result, since no result grants a use. The adapter changes
  nothing there.
- `delivered/<holder>.<n>` and `brought/<holder>.<n>`, the receipts: this version's instruction was
  delivered to the holder, and the server took the holder's answer to it.
- `.run.*`, a run's own scratch, which the run removes at its end; one that was killed can leave it.

**A start that started nothing.** Equal bytes of `request.json` count as written, so `start` with
the same words over the same files calls the runtime again, which starts the update where none was
started; where one was, the runtime refuses it at status 3 and `start` ends at 1. A request that the
runtime's reader refused started nothing, but `request.json` stays, so a corrected `start` under
that `<id>` ends at status 3. Where that id's one `start` ended so, with the runtime's line
`factory-runtime: <the request file>: field`, the field and the cause, and the adapter's line
`the runtime's request ended at status 3`, the factory takes another id, or first removes
`<work>/<id>/`. A line that names another path first, as the result's in the line of a second
`start` over a result, is no such proof, also where it names the request file and a field: an
update of that id can have run or still run, and the directory stays. Any other status 1 of
`start` is
no proof that the server took nothing, so the factory keeps that id in its rounds and starts the
duty under no other id until the end of that update is known.

A directory under `<work>` with a request and no result is thus an open update, a start that started
nothing, or an update that ended with no result, as by a termination at the engine. The adapter
takes the last for open, so a `bring` with an answer to send ends at status 1 at each call; the
factory reads such an id at the engine and retires it. So a factory takes the
ids of a round from its own record of each `start`, with its status and its lines.

**The factory's schedule.** An instruction waits for the next `deliver`, and an answer for the next
`bring`. The runtime judges an answer at the time of the worker's task that reads it, so a holder
has at most the duty's deadline less both waits and less what the worker takes to lay the
instruction and to read the answer. A factory sizes its interval against the shortest
deadline of its duties. While a place does not stand, each `deliver` that has an instruction for it
ends at status 3, and the update runs on to its deadlines. The result of a duty that nobody answered
does not say whether an instruction came. No receipt under `delivered/` means that no delivery is on
record; a copy can stand ahead of its receipt (part 11).

**The server.** The runtime reads its two environment variables, `TEMPORAL_ADDRESS` and
`TEMPORAL_NAMESPACE`, from the adapter's caller; the profile names no server. The worker, `start`
and every `bring` of an id run with the same two values, and the adapter records neither: a `bring`
under others can leave a receipt that stops the right one (part 7). `start` reaches the
server, and so does a `bring` that finds an answer, and both need the two set.
`deliver` reaches none, so a schedule with
neither variable set runs clean until the first answer. With no worker in the namespace `start`
prints the runtime's line that the update started, and ends at status 1 about 12 seconds behind
`deadline_seconds`, where the runtime's `request` ends at status 3. The update stays open. `deliver`
and `bring` end at status 0 with no line.

## 5. The tools

The adapter needs `sh`, `jq`, `sha256sum`, `awk`, `sed`, `cmp` and GNU coreutils: `dd` with
`conv=excl`, `oflag=nofollow`, `status=none` and `iflag=fullblock,nofollow,nonblock`; `ln -T`;
`timeout -k`; `readlink -m`; `mktemp -d`; and `cat`, `cp`, `mkdir`, `rm` and `wc`. Each is a
prerequisite of `./check.sh` or a part of the coreutils it asks for.

Every part of the `PATH` is an absolute path. An empty or a relative part is refused at status 3,
since it would find a tool in the working directory, which is a holder's place while the adapter
works there. The adapter checks no more than that, and it runs the first program of a name that the
`PATH` finds, from its own first line on. So each directory of the `PATH`, and each on the way to
one, is the factory's own: none lies in the places, and no holder can write there.

## 6. A holder's part

A factory can hand this part to its holders, with its own words for the one thing that the
instruction leaves out: which duty it is. The text is the runtime's, byte for byte. It gives the
request's id, the target, the cell under `change`, the version, the result's path, the moment by
which the holder answers and the moment the update ends, and names no responsibility.

The text also names the command `factory-runtime record`, which a holder on a host that reaches the
server can run to see who holds the duty. A holder that sees its place alone passes over that
paragraph and answers by the file below.

**The instruction** arrives in the holder's place as `<id>.<n>.md`, readable whatever the factory's
umask. `<n>` is the authority version: 1 for the owner, and the next number for the holder that the
duty went to. `deliver` carries an instruction only while no higher version is laid for the request.
The higher one counts for whichever holder it is laid, but `deliver` serves the owner and the
successor that `start` wrote into the request and no other, so an instruction that a transfer lays
for a third holder is not delivered.
Once a higher number stands, an answer to a lower one for the same id counts no more.

**The time.** An instruction that holds the item `- answer by: ` binds its holder to that moment,
the duty's deadline (part 3); one that holds none, as the successor's behind the handoff, names
the update's end alone. A worker's task reads the answer ahead of the moment that binds or the
answer counts for nothing, so the wait for the next `bring` of the factory's schedule comes off the
holder's time (part 4). A delivered instruction stays in its place as it came, and nothing but a
further instruction comes there, so a place shows the same files for a duty that waits for its
answer, for one that went on and for an update that has ended. No file there says that a moment has
passed: the holder holds the instruction's moments, which the server's clock judges, against its
own clock, and what its clock runs behind the server's comes off its time.

**The answer** is a file `<id>.<n>.answer` beside it. It holds, as text, the instruction's line
under `The answer:`, with no blank ahead of it, one line feed behind it and
nothing else; the instruction shows that line behind four blanks. The holder does not run that line
as a command, since `bring` runs the runtime's `answer` for a file that holds it. The holder writes
the file whole under another name, readable by the adapter's user, and
renames it, since a file read half is passed over. One command takes the line from the delivered
instruction by its words, less the four blanks, so the holder types the names of the files alone.
For the instruction `week-7.1.md`, in the holder's place:

    sed -n 's/^    \(factory-runtime answer .*\)/\1/p' ./week-7.1.md | (IFS= read -r line &&
        ! IFS= read -r more && [ -z "$more" ] && printf '%s\n' "$line" |
        dd of=./week-7.1.tmp conv=excl oflag=nofollow status=none && chmod a+r ./week-7.1.tmp &&
        mv -T ./week-7.1.tmp ./week-7.1.answer) || { echo 'no answer file was written' >&2; false; }

The command writes the answer file only where the instruction gave one such line that ends in a
line feed. Every other output of `sed`, and a scratch name `./week-7.1.tmp` that stands already, a
link among them, end it above status 0 with its line, behind the line of `dd` (part 5) for the
scratch name: nothing is opened through that name, and an answer that stands is left as it is.
It does not tell whether that line is this holder's, which `bring` does. The file is made readable
to every user, as the instruction is. Each name stands behind `./`, since an id can begin with `-`
(part 3), and a program takes a name that begins so for an option.
The command needs GNU `dd`, with `conv=excl`, `oflag=nofollow` and `status=none`, and GNU `mv`,
with `-T`; on a host without them the holder writes the answer file by the rule above in its own
way: the one line, one line feed, a scratch name of its own making, and a rename.

The holder makes no change. A brought answer means that the server took it; it takes the duty only
where the runtime counts it while its holder holds the duty, and the worker's applier makes the
change behind an answer that counted.

**What is passed over.** `bring` reads the one name `<id>.<n>.answer`, only for a version whose
receipt of delivery stands and none of an answer brought. A file under another name, as
`week-7.answer`, `week-7.1.md.answer` or `week-7.1.tmp`, and a line written into
the instruction itself are not read and get no line: for `bring` no answer stands then, and a run
with nothing else to do ends at status 0. It passes over an entry at the one name at every
call, at status 4 by the table of part 4, with a line that names the file and the cause:

- `is a link or no regular file`;
- `cannot be read`;
- `holds more than 256 bytes` (`ANSWER_BYTES` at the script's head);
- `does not hold the answer line of the delivered instruction`: another holder's, id's or version's
  line, a part of it, the line with its four blanks or with no line feed, or any other text. The
  line for this cause ends `; it wants <the answer line> and one line feed`, with the answer line
  as the adapter writes it from the request's id, the holder's name and the version, and with no
  byte of the file.

An answer to an instruction that went stale is brought where its instruction was delivered: while
the update is open the server takes it at status 0, and it counts for nothing. The line of `bring`
says so where a higher version stood laid for the request when the run began (part 4). In every
other case the line reads as any other answer's, as where the duty had moved and nothing of the new
version was laid yet. That the server took an answer is no verdict on it: the update's record lists
the answers that counted and the last few that it refused in a holder's name, each with its reason,
less the oldest where a read-out passes its cap (part 11 of the contract; part 7 says which read of
it can show a verdict that no task gave); an answer that it does not list has no verdict by that.
The result of an update that has ended names no answer
that was refused, and names whose answer counted last only where part 3 of the contract has it name
one: a result that failed at `assignment` names none, also where an answer counted.

**What the holder does not learn.** Nothing but instructions comes to a place. That an answer was
passed over, or was taken and counted for nothing, reaches a holder only by a way of the factory's
own. The adapter removes no file of a place but its own staging name, so a place keeps every
update's files until the holder or the factory removes them. Once an entry stands at the result's
name, `deliver` and `bring` do nothing for the id and need none of them.

## 7. What it trusts and what it never does

The profile, the binary, the table, the holders' file and the work directory are the factory's own,
trusted as [docs/TRUST.md](../docs/TRUST.md) states for the directories a request names. A holder's
place is another party's directory, of which the adapter trusts a plain file's bytes alone: it
opens nothing there through a link, for a read or for a write, and replaces nothing that stands. Its
tests of a name's kind and its change into a place look up what a link names before they refuse it,
and such a lookup waits as long as its file system does. The shell cannot read the kind of a file it
has opened, so an entry swapped behind its test is read as bytes, through no link and with no wait.

**The refused paths.** A profile is refused, at status 3 and ahead of every file a command makes, if
its places lie inside the work directory or its work directory inside the places, as the paths
resolve; if the directory that holds the resolved profile file is at or below the places; or if any
of the binary, the table, the holders' file, the work directory, the target and the profile itself
lies inside the places by its resolved path, or has the places among the directories of its path as
given, made absolute, so that a path which passes through the places is refused also where it
resolves outside them. The cost: a factory that reaches one of its own files through a link inside
the places is refused at status 3 for every command of the adapter but `version`, and it writes the
file's real path into its profile instead.

The refusal's line (part 4) names the places first where they are the work directory or lie inside
it. Else it holds the resolved path of a file that lies inside the places. For a
path that only passes through them it holds the last directory of that path that lies in the places,
the places themselves for a link that stands directly in them, and neither the path as given nor the
file's real path.

**The layout that the operator sees to**, since the adapter does not check it: no place lies below
the target, neither the work directory nor the target lies inside the other, and no link of the
factory's own outside the places leads through them, since that is held by where it ends alone.

- One directory of places serves one factory. A place's files are named by id and version alone, so
  of two factories that share it and use one id, one can take the other's equal copy as delivered,
  and one answer file is sent to the updates of both.
- One work directory serves one namespace at one server. The request and its receipts are kept by id
  alone, and the caller's environment names the server and the namespace at each call. A `bring`
  under another namespace can answer an open update of the same id there and record the answer as
  brought, so the right update never gets it.
- An id keeps, for all its rounds, the profile and the server's two variables of its start, but for
  the profile's `runtime` fields, which a move that an open update crosses changes (part 2). `start`
  carries the target as the profile spells it, made absolute, so a later `start` with another
  spelling of the same target is another request and is refused at status 3.
- Each holder writes in its own place alone, and `places` and each directory above it are writable by
  the factory alone. The adapter checks no owner and no mode of them or of an answer file, so whoever
  can write in a place answers as its holder. A delivered copy has the mode 644 whatever the
  factory's umask, so whoever reaches a place reads the instruction.
- Each path is given in one spelling. The refusals compare resolved paths as text, so on a directory
  that folds case a work directory or a target inside the places passes them under another spelling.

**What the adapter never does.** It writes no answer file. It reads no receipt, result or
instruction as an answer. It starts an update from a duty's line alone. It calls neither the
runtime's `transfer` nor its `record`. It changes no file under `run/` and writes nothing in a
target. A brought answer means that the server took it: the result's `answered_by`, where the
result holds one, names whose answer counted last, and an update completes by the verifier's read
of the target alone. A duty whose
instruction nobody answers goes to the successor at its deadline, and the update fails at
`assignment` at the request's.

The two commands that it does not call are commands of the contract (part 6 there).
`transfer` hands a duty to the name that its caller gives, under the next authority version.
`record`, as `factory-runtime record --request <id> --out <file>`, writes an update's record as a
worker of the namespace returns it, with the answers that it keeps (part 6) and whether each
counted. A
read that the server hands to a worker while no task of that update is pending or running is
answered in a pass of its own, at an earlier task's time (part 11 of the contract): it can show an
answer or a deadline's end that reached the update behind its last task as no task judges it, such
as the owner's answer `counted` where the task that reads it refuses it. Such a read settles
nothing and changes nothing of the update, since the release's worker keeps no run between tasks
(`docs/decisions/122-no-kept-run.md`): the update's tasks judge each event at their own times, and
a read behind them states what they left. So a factory takes no verdict from a read that was under
way with no worker. A serving worker narrows the case and does not close it: a read that waits for
the worker while an answer or a deadline's end reaches the update is answered in the same pass.
What stands is what a read behind the task that read the event states, as the record of an update
that has ended does. A
factory that asks only how an update ended needs neither: it reads the result, or the engine where
an update ended with none (part 4).

## 8. The four cells that are not carried

A request of the release has no field for four things that a table of duties can hold:

| The cell | Where its matter lives at this release |
|---|---|
| the deadline in words | the profile's two numbers |
| what happens when the duty is late | the handoff at the duty's deadline, and `failed` at `assignment` at the request's; a factory's own escalation stays the factory's and reads the update's result |
| the recovery | not carried |
| the check | the worker's `--verify` command, one for a namespace, which reads the request's id, target and change from its instruction; the factory turns its table's check into that command |

## 9. The worker

The factory runs the worker; the adapter starts none. The worker reads the server's two variables
(part 4) from its own caller. It starts with both commands, the same two for every worker of a
namespace:

    factory-runtime worker --apply 'sh apply.sh' --verify 'sh verify.sh'

It splits each of the two into words at blank space and starts it with no shell, in the directory in
which the worker itself was started. So these two find their scripts only where the worker was
started in the scripts' own directory. A worker started in another one serves, and each update fails
at `application` once its owner has answered. Where the duty goes to the successor first, the
applier's install fails, no instruction is laid for the successor, and the update fails at
`assignment` at its deadline. The attempt's `output.log` tells the cause, for an application
`<work>/<id>/run/runs/<id>/apply/attempt-1/output.log`.

The worker says on its standard error that it serves, which build it is, why an attempt failed and
that it stops. SIGTERM, SIGINT or SIGHUP ends it at status 0 once the commands it runs have ended.
The server's dynamic configuration holds the key `frontend.enableCancelWorkerPollsOnShutdown`, as
the repository's `stack/dynamic.yaml` has it: the key keeps a task that the server hands out in the
moment of the stop.

A factory writes the two for its own targets, by parts 4 and 5 of the contract, or keeps a target in
the form of the reference client's two scripts, `apply.sh` and `verify.sh` of
`examples/dashboard-update` at the release's tag; the adapter's directory holds neither. That form
is a directory in which the factory has made `dashboard.md`, into which the applier writes the cell
under `change`, as it stands, as the line `- <change> (request <id>)`, and where the verifier reads
it. The file can be empty at first, or hold text with no NUL byte in which no line ends with the
`(request <id>)` of an update still to run.
An update over a target with no `dashboard.md` fails at `application`, or behind a handoff at
`assignment`, as above.

An applier receives the cell under `change` verbatim, one line, and makes that change once. For each
authority version that a handoff takes it also runs as an install. At every application, as at an
install, it stores the version at the target for the request's id, and it refuses a lower one for
that id at status 3 with evidence. The reference client's applier keeps two files for this in the
target beside `dashboard.md`: `<id>.authority`, one for each request's id, and `dashboard.lock`.
Each of the two commands writes its evidence at the path it is given. Parts 4 and 5 of the contract
state the rest.

The worker lays the instructions and writes the result under `<work>/<id>/run/`. So it runs as the
adapter's user, on a host where `<work>` and the target stand at the same paths.

## 10. The made-up factory's run

[adapter/example](example) is a made-up factory: a table of one duty, a holders' file of two
holders, a board and a profile, whose sum of zeros stands for the one a factory records. One command
runs it whole, from the repository's root on the prerequisites of `./check.sh`:

    ./check.sh cargo test --locked --test adapter -- --ignored --exact an_update_runs_from_the_table_to_completed_behind_the_owners_own_answer --show-output

It starts the local stack, copies the example into a directory of its own, writes the sum of the
binary it built into the profile under the pin's name, and starts a worker with the reference
client's scripts. A reader sees `request workshop-1: completed` with the result's path, then each
call of the adapter with its status and its lines: `deliver` and `bring` at each round until the
instruction is delivered to
`ada`, the `bring` that brings her answer, and each command once more behind the end, `start` at
status 1 and the other two at status 0. The case then passes, and `./check.sh` ends at status 0. The
binary is this tree's build and not the release's.

**The same round by hand**, for a factory that holds the adapter's directory and the release's
binary and not this repository. What part 3 names stands, and the server's two variables are set for
the worker, `start` and `bring`. The worker runs (part 9). `start` runs in the background, since it
waits for the update's end. `deliver` is called until it prints `delivered <path>`: status 3 with
`no request of <id> stands` means that `start` has not written the request yet, and status 0 with no
line that none is due, since no instruction is laid yet or an earlier call delivered it. The holder
writes the answer file (part 6). `bring` is called
until it prints `brought the answer`. `start` then prints the runtime's line of the end and ends at
status 0 where the update completed, and `<work>/<id>/run/result.json` holds the outcome.

The made-up factory's profile gives the owner's answer 60 seconds from the moment the server accepts
the request, and the update 120 (`duty_deadline_seconds` and `deadline_seconds`, part 3). `start`
writes the pair into the request once, so a reader at a keyboard writes a larger pair into its copy
of the profile ahead of `start`. With the pair as it stands, a worker's task behind the 60 seconds
hands the duty to `lin`. `bring` still brings an answer of `ada` at status 0, with the line that
says that it counts for nothing once the instruction of `lin` stands laid; the next `deliver`
carries that instruction to the place of `lin`; and with no answer of hers the update fails behind
the 120 seconds, and `start` prints `request <id>: ended: failed at assignment; read the result
<path>` and ends at status 1.

## 11. The limits

- **A second offer of an instruction.** Where a run of `deliver` died between the copy and its
  receipt and the holder has removed the copy, the next run delivers it again.
- **A second answer.** Where the server takes a call of `answer` later than the bound behind the end
  of its process, no receipt stands, and the next `bring` sends the answer again while no entry
  stands at the result's name and the file holds that line. The runtime counts it at most once.
- **No lock.** Two runs of `deliver` at once leave one copy. Two runs of `bring` at once can each
  send the answer, which the runtime counts at most once.
- **The bound of `answer`.** A call that it ends leaves no receipt and ends the run at status 1.
- **The staging names.** `deliver` writes a copy under `.<id>.<n>.md.<pid>.staging` in the place,
  with its own process id, and links it to its name. Names of that form are the adapter's. A run
  removes the one it made and no other, so a run that died leaves its name in the place. The holder
  or the factory removes such a name only when no run is at work. A run that is given the same
  process id finds the name standing and passes the place over at status 3. Where several hosts or
  process-id namespaces share one place, two runs can be given one process id, and the later one's
  place is passed over the same way.
- **A failed lookup.** Where a lookup or a listing under `run/` fails and the tests behind part 4's
  status 3 show no cause, as at a fault of the file system, an instruction can count as not laid:
  `deliver` then ends at status 0 with nothing or a lower version carried, and the line of `bring`
  does not say that an answer counts for nothing.
- **A loss of power.** The adapter syncs nothing, so a loss of power can take a file that it wrote.
