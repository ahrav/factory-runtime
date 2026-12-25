# What the runtime trusts on its host

This is a stated limit of the first increment. A review reads a change against it, and a later
change that moves it says so here.

The worker, the commands and the example's scripts run as one user on one host. They act in
directories that a request, a caller or a command names: the request's directory with its target
and its result, the runtime's three trees beside the result (`assignments`, `runs` and `holds`),
a checkpoint directory that `next
--from` or `resume --from` names, the checkpoint directory that `export --to` names with its
parent, where the
export stages the set and renames it into place, the scratch and cache directories of
`./check.sh`, a test's temporary directory, and the worker's temporary directory, in which the
example's verifier keeps its copy of the dashboard while it runs.

Those directories, and every directory through which their paths resolve, are trusted. They are
writable by that user and by parties it trusts with its own rights, and by nobody else. The caller
sees to that, as it sees to it that no untrusted local user reaches the local stack's server,
which authenticates no client.

A new file or directory that the runtime creates for a request takes the request file's access
bits only while that file holds the accepted request's bytes, a file its read and write bits with
owner read and no execute bit, a directory with owner `rwx` and with search where read stands,
narrowed by the creating thread's umask, or by 077 where the thread reports none; where the file at
the request's path cannot be read or holds other bytes, the entry is its owner's alone. An
instruction laid in the place of a lower version's, and a notice laid in the place of a former
holder's instruction, each take only the bits that both the mode it would take as a new file, for
a notice the request's bits as they read at the notice's making, and the instruction that stood
there hold, and the group that the file system gives it at its creation, a set-group-id parent's
included, and not a copy of the standing one's group. A mode short of owner `rwx` for a directory the worker creates
in, or of owner read for a file it reads back, is refused ahead of that entry. A parent's default
ACL, under which the kernel applies no umask, can narrow an entry further. Equal bits do not copy
the request file's group, its access lists or the rights to traverse its path, and a shared `runs`
or `assignments` directory that was created narrower can still restrict a later request.
A request file that carries an access list, or whose list cannot be asked for, lends its owner's
bits alone, so a reader whom the owner named by a list on the request file does not read what the
runtime creates, and on a host where the list cannot be asked for every entry of a request is its
owner's alone; an instruction or a notice laid in the place of an instruction whose list stands or
cannot be asked for
takes only the bits that its mode as a new file and that one's owner bits both hold. Where the
directory in which the entry is made, or the deepest above it that stands, holds a default list, the
file's mode is lent as it reads, and that list names who else reads the entry: so a request file
whose own list denies its group, inside a directory whose default list admits that group, lends its
mask; and a `runs`, `assignments` or `holds` that stood ahead of the result directory's default list
did not take it; where such a directory holds no default list of its own, a request file that carries
a list, or whose list cannot be asked for, lends its owner's bits alone there. Where the directory
that is asked cannot be looked at, the owner's bits alone are lent. To share the
entries, the owner gives the request file the mode bits to lend, with no list on it or with a
default list on the directory in which they are made, or sets the entries' modes afterwards.
The lists meant are the POSIX access lists that the file system shows as the attributes
`system.posix_acl_access` and `system.posix_acl_default`. A list of another kind, as a server of
another protocol keeps it, is not seen, and the README's part "The record" says what an operator does.

A command that the worker starts, an applier or a verifier, runs as the worker's user with the
worker's environment but for the two connection settings, `TEMPORAL_ADDRESS` and
`TEMPORAL_NAMESPACE`. Neither stage inherits them, and this is not client authentication or
isolation from other processes of the same user. An operator who wants a command to hold less
starts the worker with its required connection settings plus only the variables its commands
need. What a command prints stays in the attempt's directory.

The clock of the host that serves the engine is slewed and never stepped while an update is open.
A request's and a duty's deadlines count by the engine's time, read at a workflow task, so a step
of that clock moves them, and it moves the heartbeat's timeout of an install, an application or a
read: a forward step of a few seconds can end an attempt whose command heartbeats each second. A
step of it moves neither an attempt's latest start, which the worker counts on its monotonic
clock from the time the engine allowed the attempt, its deadline less its start as the engine
stamped both, nor the worker's stop of a command at its 60 seconds, a timer of the worker that
started the command. The operator sees to that clock as the caller sees to the directories.

Inside that boundary the runtime keeps its own names apart from the caller's, refuses a request
that is spelled wrongly, compares paths as they resolve, and writes each file so that its own
crash, retry, second process or second request leaves no half state and loses no data of the
caller's. A failure of that kind is a defect of the runtime.

The runtime owes no defense against another party that writes, links, mounts or swaps a name in
those directories between two of its steps. So the directories a request names are writable by the
worker's user and by parties it trusts alone, and the one helper through which the runtime syncs
an update's files owes no defense against a party that swaps a name there between its steps
(issue #12). The hold of a result's path is held to the runtime's own second request, and to no
party that swaps a name in `holds` (issue #77).

The first change that lets a request reach a worker from a party other than the worker's user
owns the file operations that hold against such a party: opens relative to a held directory, with
no link followed, for every path that party names.

The workshop adapter, `adapter/workshop.sh`, is that change: a holder's place lies outside the
trusted directories, and there the adapter acts from the place as its working directory, opens
nothing through a link, replaces nothing that stands and takes a plain file's bytes alone, where it
reads the kind by a test of the name ahead of the open, so that an entry swapped behind the test is
read as bytes, through no link, while the runtime's own file operations stay as this file states
them. Its tests of a name's kind and its change into a place look up what a link names and read no
byte through it, so a link to a file system that does not answer holds that run.

Kit adoption (`docs/KIT-ADOPTION.md`) adds one store to that boundary. The store's root, the
verifier, the reader, and the publisher's tree and file during a delivery are the service account's
own. They and every directory through which their paths resolve are writable by that account and by
parties it trusts with its own rights, and by nobody else. The runtime
refuses a root, a subscription's directory, a verifier or a reader of another owner, reached
through a link, or writable by its group or by others. It checks the store's `registry/` and
`releases/` for links alone, and neither their owner nor their mode. A job that pins runs as the
service account, so each campaign's job can read the whole store, the policies and the selections of
other campaigns among it. Its digest covers each entry's name, kind
and bytes, and shows that a tree changed; it says nothing of who built the tree or whether it is
fit to run. A verifier and a reader run as that account and are believed: what they report of the
loaded release is their word. The order of a store's writers rests on file locks, so every process
on one store runs on hosts whose file system honors them, one host in the tree's own cases. A
release's `ready_at` is read against the host's clock once, where its description enters the store,
and one ahead of the clock is refused there; the stored record is held to its form alone, so a clock
set back later stops no job. A verifier or a reader that lies inside the store is refused, since the
store's own trees are what they judge.

## The kit store

The kit store (`kit-store/README.md`) brings each release of a kit to many hosts. In short:

| What can go wrong | What limits it | What stays open |
|---|---|---|
| A bad release passes its checks | It runs at one host first. It goes on to a few, and then to all, behind ordinary jobs that used it without a fault. A fault that the store sees stops it, and the host goes back to the release before it | The jobs of the first host, a fault that the store does not see or that shows only behind the last stage, a kit's first release, which has none before it, and the first release of a kit in a channel without a signed head, which reaches every host at once |
| A writer of the channel changes a release | Each host verifies a signature with the key in its own store | He can hold hosts on the release that they have |
| A writer of the channel shows an old release | The signed head ends 72 hours behind its signing, and no host goes below the greatest serial that it saw | A host that has seen no later head, for those 72 hours |
| The publisher's key is due for a change | The old key and the new one sign the change, and each host then refuses the old one | A host that has not followed yet |
| The publisher's key is stolen, or lost ahead of a change | `setup` brings a new key to each host by another road | A thief runs code at each host until then |
| Releases have to stop now | One command freezes the channel, and one lifts the freeze | A host that a writer of the channel holds on an earlier head |
| A repair cannot wait for the stages | `ship --urgent` reaches every host at once and is logged first | A bad urgent release reaches every host as well |

The rest of this part says each of these in full.

The channel lies outside the host. Each host of a fleet can write to it, so nothing in it is trusted for its
place. A host takes a release only where the description verifies with the key in the store's own
`config.json` and names this channel and this kit, and where the archive has the length and the digest that
the description signs. Under a head the description also has the number and the digest that the head names. A
host changes that key in two ways alone: a second `setup` gives it another, or the channel holds a change that
the present key signed.

- **The holder of the key runs code as the login of each host.** That covers a release's checks and programs
  and the store's own next program. They run with `HOME` and in no sandbox, so they reach what the login
  reaches, the channel's credentials among it. The mark of a first release (`.kit/as-stands`) comes from the
  same hand: at its first lay a host writes nothing and takes the campaign's files as they stand.
- **A writer of the channel** can hold every host on its present release for as long as he removes or damages
  what it reads, and each host then says so. He can put an older signed text in its place. Where the channel
  has a head, that serves him for the 72 hours of that head at most, and only at a host that has seen no later
  one: each host keeps the greatest serial that it has seen. It takes nothing by a head below that, by one
  that has ended, or without one. A new host has seen none, so its `setup` gives it the least serial by a road
  outside the channel. A host whose clock is set back takes an ended head. A channel without a head has no
  such bound: a host refuses only what is older than its own release, and a new host, or a join behind a
  leave, takes any signed description.
- **A planned change of the key goes through the channel.** The old key and the new one sign it together, for
  one channel. A host checks both against the key that it has, saves the new one, and refuses the old one from
  then on. This protects against an old key that is lost later: a copy of it moves no host that has followed.
  - It does not protect a host that has not followed yet. That host still believes the old key. A writer of
    the channel can keep it there by removing the change, and it then takes what the old key signs.
  - The publisher learns from the reports who has followed, and nobody signs those.
- **A planned change is no answer to a stolen key.** The thief can sign a change to a key of his own. So the
  publisher brings the new key to each host by `setup`, over a road that the thief does not have. Until then
  the thief runs code there. From then on no word of the old key moves that host. What he ran before stays: a
  new key cleans no host.
- **The head is signed by the key that signs the releases,** and by it alone the publisher says which host
  takes what. `advance` runs by a timer, so the key lies open to the login that runs it. The publisher signs
  from its own copy of the last head, and never on top of what the channel shows where that is older.
- **A freeze is a part of the signed head.** Each host keeps the last one that it saw on its own disk, with
  the serial of its head, so a writer of the channel lifts none. He can still keep a new freeze from a host by
  holding that host on the head ahead of it, for the 72 hours of that head. A host that runs an earlier build
  which reads no head knows no freeze: it takes what `latest.json` names, and the publisher changes that only
  where no freeze covers the kit.
- **The log of urgent releases is a record for honest people.** `ship --urgent` sends a release to every host
  at once. It first writes who did it, when, what and why: in a file beside the key, and as a signed object in
  the channel. If it cannot write both, no host gets the release. What the log shows and what it does not:
  - It shows each use of this program's urgent road. The name is that of the login that ran it, not of a
    person.
  - An entry can stand without a release, where the call was killed in between.
  - **It is no defense against the holder of the key.** He can sign a release without this program, and then
    there is no entry. He can also change the file and sign a false entry.
  - A writer of the channel can delete an entry there, and `fleet` then does not show it. He can make none and
    change none. The file beside the key still has the line, so compare the two where it matters.
  - A few ways to every host write no entry. The README lists them. The first release of a kit in a channel
    without a head is one of them.
  - The reason is open to every reader of the channel. Write no secret in it.
- **Under a signed head a release reaches one host first.** The publisher names that host and the later stages. The
  release moves on where ordinary jobs at each host of its stage used it without a fault that the store saw, and
  it stops at the first one. The store reads how the job of a unit ended. Where a campaign's own program starts the
  kit, it counts the start alone, and a crash passes for a use. The join's `used` program is what tells it of such
  a fault.
- **It moves on by the hosts' own reports, which nobody signs.** Every host can write the report of each other
  one. So one bad host can vouch for a bad release at every stage, or stop a good one. It can sign none and
  put none in the channel. The publisher reads at most 200 reports of 256 KiB each. More of them hold every
  stage and leave the hourly signing as it is. The program counts the hosts of a kit by these reports as well:
  a host that hides the others' reports can make it look as if one host or none has the kit. The stages bound
  the reach of a mistake. They are no defense against the holder of the key, or against a host that lies.
- **`hosts/` and `revisions/` in the channel are unsigned.** The first is what each host reports, with the
  last words of a failed check. The second is each revision that a campaign made, whole, whether a hand or
  `revise_after_minutes` made it. Every reader of the channel reads both, so a campaign that revises lets its
  kit's files leave the host. A file that the campaign closed to others behind its lay is in neither: the
  store checks the mode of the name and of the opened file ahead of a read. A file that was closed ahead of
  the first lay, and that the kit holds, is read and can be in a revision. A publisher reads a revision as a
  proposal from an unknown hand.
- **A campaign's revision runs on its own host ahead of its use.** Its checks start files that an agent of the
  campaign has changed, as the login and outside that agent's sandbox.
- **The files that a join names** are its caller's: each check of the campaign runs as the login in an empty
  directory, and `ready` and `after` run as the login in the campaign's directory. The store keeps a copy from
  the time of the join.
- **The operator keeps four places writable by the login alone:** the store's directory, the campaign's
  programs that a join names, the directory that `tree` names, and the login's unit files. The store sets the
  mode of its own directory and checks none of the others. `tar`, `zstd` and `aws` run as the login.

## Hosted CI

This repository is public, so anyone can open a pull request, and its code runs in CI ahead of any review. The
code host asks for an approval only ahead of an account's first contribution. `.github/workflows/` rests on
these rules, and `tests/workflows.rs` fails where a workflow breaks one of the first three or the last:

- **Each job runs on a runner of the code host,** a machine made for that job and thrown away behind it. A
  runner of our own would run a stranger's code on a machine that keeps state and reaches other hosts.
- **Each action is held to a commit.** A tag can be moved to other code.
- **The jobs hold no secret, and their token can only read.** The code they run can print everything they
  hold.
- **What a job installs is trusted.** The PostgreSQL packages come from Ubuntu's and PostgreSQL's signed
  archives at their newest build of the pinned major. The Rust toolchain comes from rustup at the pinned
  version. The server's archive is held to its SHA-256, and each crate to its checksum in `Cargo.lock`.
- **Runs of `main` alone save the cache of compiled dependencies.** A pull request's run reads it.
  `Cargo.lock`'s checksums hold the crates that were compiled, and no check holds the compiled files: code
  that `main` ran could change what later runs link. `tests/workflows.rs` fails where a job saves a cache on
  another event.

**A green check says that the head, merged into its base as the base stood when the run began, passed the
checks in that same merge.** Three things follow:

- A pull request that changes `.github/`, `check.sh` or a test also changes what green means. It can even add
  a job that reports under the name `checks`. A reader of such a change reads those files first.
- `main` can move behind the run. Two pull requests that are each green can break `main` together, and the run
  on `main` then shows it.
- A pull request runs on arm64 alone, and only the parts that `.github/reach.sh` says its change can reach. The
  run on `main` behind the merge runs each part on arm64 and amd64, and shows what the other left out.

**Nothing on the code host enforces a green check.** `main` has no branch protection, so any token that can
push a branch can push to `main`, merge a red head, or report a status of its own. `.github/merge.sh` keeps an
honest agent from merging a red, unfinished or moved head. It does not stop a stolen token.

**A crate runs its author's code** in every build here and in every program that a build makes. `Cargo.lock`
pins each crate to a checksum, so a crate changes only by a change of that file. Two checks cover such a
change:

- **A new version waits seven days.** `.github/crate-age.sh` refuses one that crates.io published later than
  that, so a stolen publisher account has time to be found. A version that must come sooner, as one that
  repairs a vulnerability, gets a line with its reason in `.github/young-crates`. crates.io's index gives the
  time and is trusted for it.
- **Known vulnerabilities are looked up twice a day and at each change of `Cargo.lock`.** `.github/advisories.sh`
  asks the RustSec database and fails on a vulnerable, an unsound or a withdrawn version, and on a crate from
  any source other than crates.io. A crate that nobody maintains counts only where this workspace names it
  itself. An advisory that nobody has filed is not seen.
