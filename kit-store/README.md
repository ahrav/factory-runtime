# kit-store

`kit-store` brings each new release of a kit into the campaigns of a host. A campaign stays on the
last release that passed its checks, and starts its own copy of a program where the store cannot
give one. No person and no agent takes part in an ordinary update.

One store serves one host. It runs as a timer of the login's service manager and needs no server.
The host needs `aws` for an S3 channel, `tar` and `zstd`, and `diff` where a join names `diff`.

## Set up a host

```sh
kit-store/on-host.sh HOST setup CHANNEL.json JOIN-DIRECTORY ...   # from the publisher's machine
kit-store setup CHANNEL.json JOIN.json ...                        # on the host itself
kit-store/on-host.sh HOST enroll JOIN-DIRECTORY                   # one more kit on a host that stands
kit-store/on-host.sh HOST remove                                  # and the way back
```

Setup lays the store, enrolls the campaigns, takes the newest releases and starts the timer. The
same call again renews what stands. The tests of a renewed join judge each later release. The release in
use stays, and where it lacks a program that the join now names, the campaign's own copy starts. Changing the join
or one of its scripts resets the wait for checks that failed under the old join. Eligible checks can run in the next pass. A trial
failure recorded under the old join does not count against the new one. A release that the old join refused is taken by the next pass once the
new join fits it, where the channel then offers that same release to this host as a later one and no word or revision of the campaign keeps it
out. A way back from a stop, and a release that was joined to the campaign's own changes, stay out until a later release comes. Enrollment errors
trigger an attempt to undo the enrollment. If enrollment succeeds and the following pass reports a fault, the new policy and launchers can remain
installed even though the command exits with an error. Remove gives each campaign its own programs back first and then deletes the store. It names what stays with a
campaign: the files that `tree` laid, with their release, and the go files that were used. The records that each `leave` kept in
`~/.local/state/<name of the store's directory>` go too, those of this store alone. A record of a build before 0.3.12 names no store, so it stays, and
`remove` says how many there are. What a campaign had there ahead of the kit stays: the former text of a
file that a release changed, under `former`, and a program of its own that somebody changed by hand, under `programs`. `remove`
names each such place that has the mark of this store, and nobody reads it from then on. Under an earlier build, a `leave` that was cut off could
leave a copy without that mark, which stays and is not named. **A `leave` or a `remove` that cannot read a place of a campaign ends with 1 and names
it.** It looks at each launcher, link and unit file of that campaign ahead of its first change there, and tries a failed look once more. If one of
these looks fails twice, the campaign stays as it is. If a later one does, the changes so far stay, and so does the join. The same call does the rest
once the place reads. If only the cleanup of its releases fails, the join has ended, and the next pass does the rest. **A job that still runs from a
release keeps the store's directory,** since
it reads its programs from there until it ends, and `remove` ends no job. The first call then gives the campaigns their programs back, stops
the timer and names the release that stays and why. The same call behind that job's end takes the rest. The host's report in
the channel then says that its store was removed, and no stage waits for it. The builds up to release 15 leave the report
as it was, so call `remove` there with a later program.

**A `setup` or a `remove` that was cut off is finished by the same call.** A `setup` on a new host keeps its settings in `.config.json` until
the store's program stands, and `remove` keeps them there while it deletes the store. A pass or a `join` fails in such a directory, since it has no
`config.json`. The next `setup` takes away what the store has there and starts anew, and the next `remove` deletes it. A `setup` that
was cut off ahead of that file, and a `remove` that was cut off behind its deletion, leave at most `pass.lock` and unfinished copies of the
settings. `setup` takes such a directory, and `remove` says that `config.json` is missing.

**`setup` and `join` run a pass,** which takes each release that waits on the host, for every campaign, and `setup` starts a timer that somebody
stopped. `enroll JOIN.json` does neither. It adds the join, or renews the one that stands, and the timer's next pass looks for its release. So it
ends no hold and brings no other campaign a release. It takes no join with a unit, since that needs `daemon-reload`.

A host that is gone without a `remove` still counts for the publisher. `kit-store forget CHANNEL.json KEY HOST WHY` puts a
mark with the reason in the place of its report. It refuses a host whose last report is younger than 20 minutes, and one
whose next report arrives during the call. The next report of a host that comes back takes the place of the mark, and the
host counts again. The mark keeps the joins that the host had. What runs there can go on, so an `activate` of a component that it had
[names the host all the same](#a-release-of-a-communication-component). `forget CHANNEL.json KEY HOST WHY --gone` says that a host is gone for good,
also behind an earlier `forget`. No `activate` asks for that host then, unless the release names it in its `targets`, and the text for both
roles has the word on it.

One job is out of the store's sight: an interpreter that a unit of the campaign starts on a path below one
of the join's `links`. It holds no lease and names no release. So each tree of such a join stays for seven
days from the last need of it, however many there are, also behind a `leave`. End those jobs ahead of
`remove`, which keeps no release.

`CHANNEL.json` names where releases come from and whose signature a host accepts:

```json
{"source": "s3://BUCKET/PREFIX", "aws": ["--profile", "NAME"], "key": "PUBLIC KEY"}
```

**A store stays with its channel.** Each channel numbers its releases by itself, and the store keeps by number what it ran, tried and stopped. So
`setup` refuses a file with another `source` where a store stands. It compares that text alone. It takes a new `key` and other `aws` words, and it
does not see that a channel was begun anew, or lies at another endpoint, under the same `source`. To move a host to another channel, `remove` its
store and set the host up anew. The new store knows nothing of the former one:

- Give it the host's name again where `--host` set one.
- Take away each go file of its campaigns first, also one that was used, since no line there names a channel.
- Where campaigns hold releases through `words`, set the store up without a join, make that link, and `join` the campaigns then.
- Files that a `tree` join laid stay in the campaign's directory. Where the new channel's release has such a file too, and neither that release nor
  an earlier one there has it as it reads now, nothing of the release is laid until the file is moved away. `status` says so, and "A host that
  joins late" has the rule.

`JOIN.json` states what one campaign runs of one kit:

```json
{"campaign": "sample", "kit": "editor", "contract": "v1",
 "checks": {"reads": "tests/reads.sh", "starts": null},
 "units": {"sample-tick.service": "bin/editor"},
 "programs": {"/work/sample/bin/editor": "bin/editor"},
 "links": ["/work/sample/kit"]}
```

| Field | Meaning |
|---|---|
| `checks` | What a release must pass here. A path names the campaign's own test. A release brings tests as `.kit/checks/NAME`. Where both stand, both must pass. |
| `units` | A unit starts the named program of the release in place of its own. Its other words stay. |
| `programs` | A launcher takes the program's place, and the campaign's own program moves to `PATH.own`. |
| `links` | A link that leads to the whole tree in use. It moves in one step. A new link of a changed join leads there too, also while that tree does not fit the join and the launchers start the campaign's own programs. |
| `tree` | A directory that holds the release's files as its own, between the campaign's state. Such a join names no unit, program or link. The join makes it where the directory above it stands. Each directory that the store makes is open to every login to read (0755), and a standing one keeps its mode. A release that has passed its checks is laid also where the join's contract has changed since. |
| `used` | The campaign's program that says whether ordinary jobs ran well on a release on trial. Its last line is the count of the jobs that ended well since the time in `SINCE`. Where a job failed by the release, it ends with another status than 0, and its last words are the reason. It starts as `ready` does. |
| `tree_from` | In the place of `tree`: the campaign's program that prints the directory as its last line, for a kit whose directory gets another name. See "A directory that changes its name". |
| `check_seconds` | How much work all checks of one release may take together, 1 to 600 seconds. 45 where the join says nothing. See "Checks that run out of time". |
| `ready` | The campaign's test of whether a lay would cut something in hand. While it fails, the lay waits, and each pass asks again. A wait of more than a day is a fault in `status`. It starts in the campaign's own directory, so a file that it makes there stays; `TMPDIR` is an empty place that goes behind it. |
| `.kit/ready` of a release | The release's own test of the moment, for what it needs of its host, such as another kit at some version. Every join with `tree` asks it ahead of its own `ready`, also one that was made before the release and one without `ready`. It starts as `ready` does, with the names of the join, `CAMPAIGN` and `KIT_STORE_KIT`, beside the other words, its last line reads the same way, and a release without the file is asked for nothing. A build from before this field passes over the file, so a host needs this build first. Where it ends well and its last line is `hold: PATH`, by its own directory where PATH is relative, the store takes the lock of that file or directory (`flock`) alone, asks the test once more, and holds the lock until the lay is done or taken back. A program of the campaign that changes what the test looks at takes the same lock. While another one holds it, the lay waits. A tree with a file `oldest-plugins.tsv` and without this test does not ship, and one that an earlier build shipped waits at each host. A way back to it waits for nothing. |
| the last line of `ready` | How long a wait is no fault, where `ready` ends by itself with a status above 0. `later 2026-12-26T08:00Z REASON`: the day counts from that date, which is in UTC. `keeps REASON`: this wait is no fault. `never REASON`: the campaign refuses this release for good. That is no fault either, and a later release takes the place of a way back that is refused so. A wait of each of these lapses three days on ("A release that nobody answers lapses"). Behind an output of 1,900 characters or more, `never` can count as any other last line. After any other last line, the day counts from the start of the wait. `status` shows the words in each case, and each pass asks again as before. |
| `go` | The absolute path of the campaign's go file. The store lays no release ahead of a line there that names it (below). A `*` at the end takes each file whose name starts so. Its directory stands ahead of the join, and no link leads to it. |
| `go_minutes` | How old a go file may be. No limit by default. |
| `offer` | Two fields for the list of offers: `minutes`, the time that a lay takes the campaign, and `then`, what its driver does behind it. |
| `after` | The campaign's test behind each lay in `tree`. Its failure takes the lay back. It starts in the campaign's own directory with a `TMPDIR` of its own, as `ready` does. |
| `revise_after_minutes` | The campaign's changes in `tree` become its own revision once they have read the same this long. |
| `diff` | The directory that takes one patch for each release that reaches the campaign, for its driver (below). None by default. The first patch makes it where the directory above it stands. |
| `open` | A file beside the join with the paths of `tree` that the store may open, one a line (below). None by default, and the store then reads each file of a release. |
| `pins` | A file beside the join with the files of `tree` whose sum a program of the campaign holds. See "The campaign's own word". |
| `search` | `{"places": [DIRECTORY ...], "closed": [NAME ...]}`: where the store looks for such programs itself until the campaign has named them, and what stays closed there. |
| `ends` | The campaign's program that prints what a lay of the release in `TREE` would end now, one line each: a gate, a run at work, a pass that somebody still needs. The store asks it at most every five minutes while a release waits, for at most 30 seconds. `status` and the report name its lines beside the reason of the wait. |
| `renewed`, `renew` | Files that follow from the others, such as a list of digests, and the campaign's program that writes them anew. It runs in a tree that joins a release with the campaign's own changes, and `TREE` is the campaign's last revision. |

A test runs in an empty directory with `TREE`, `CAMPAIGN` and `GENERATION` set, with `BACK=1` for the way back of a stop, and the kit's checks
have 45 seconds together. `ready`, `after` and `used` run in the campaign's directory with `TREE` and `GENERATION`
set, for at most 30, 120 and 30 seconds. `used` runs at each pass while a release is on trial, also ahead of the
first use, and prints 0 then.

`ready` gets three more words. `KIT_STORE` is the program of the store. `CHANGES` is a file with each path that the release changes, one a
line. `REST` is the campaign's file that lets this release by, where one does.

**One reader takes each word that holds a lay for some hours.** A run writes such words in places of its own, and `ready` asks the store about
them: `said=$("$KIT_STORE" holds WORK/var/hold-lay WORK/var/timed) || { echo "$said"; exit 1; }`. A `PLACE` is a file or a directory of files,
and one that is absent says nothing. A file there whose text the store does not get, by its mode, its length or a write in that moment, holds too. A line `hold-lay: WHY until HH:MM` holds until the first such time in UTC from an hour ahead of the
file's last write, and `until 2026-12-28 02:00` names its day. Capitals, spaces and a time of a program ahead of the line make no difference,
and an editor can have broken the line at its `until`. A line whose hour does not read holds each lay and says so. Such a file and one whose text the store does not get
end by themselves as a hold of the campaign does (see "The campaign's own word"). With `hold-files: PATH ...` in the file it
holds only a release that changes one of these paths of the kit. So does a file `KIT-STORE-TIMED-UNTIL-...` in such a directory.

### Checks that run out of time

`check_seconds` counts work and not the clock alone. At that time by the clock the checks go on where they have used less of the processors
and still do something, since their host then gives them little. They end once they have had their seconds of work, once they stand still for 20
seconds, or at four times the limit, and at 15 minutes at the latest where the limit is lower.

**Checks that ran out of time say more on the host than on the release.** The next pass tries them once more. Where they run out of time again,
the trial of the release is `slow` at that host. The publisher then sends the release on to the others without it, `advance` names the host, and
the host goes on trying at growing intervals. A release that is slow at more hosts than it passed at is stopped, so one that runs out of time at its first
host reaches no other. A store ahead of 0.3.20 calls the first such end a failure, and the publisher reads that word as `slow` too.

## Ship a release

```sh
kit-store key KEY                                                 # once; prints the public key
kit-store ship CHANNEL.json KEY editor v1 TREE reads,starts "commit 1a2b3c"
```

Ship packs the tree, signs its description and lays both in the channel. Every host asks the channel
once a minute, so a host that was away takes the newest release when it returns. Anyone who can write
to the channel can put bytes there, and a host refuses what the key has not signed. The same tree again
ships nothing. A later release keeps every check of the earlier ones. The names `hosts`, `keys`, `revisions` and
`urgent` are places of the channel, and `ship` refuses a kit of such a name.

**A tree with a closed entry does not ship.** Each host lays a release open to every login, so a closed mode is how a publisher says that a
file stays here. `ship` and `hand-in` refuse a tree with a file that other logins may not read, or a directory below `TREE` that they
may not read or enter. They name the first five and say how many there are. The mode of `TREE` itself does not count. Take out what must
stay. `chmod -R o+rX TREE` opens the rest and keeps the digest. A tree that was made at umask 077 needs that. `--open-closed-files` takes
the tree as it is.

To take a release back, `stop` it, on trial or [behind its last stage](#stop-a-release-that-stands). An earlier tree that is shipped again
becomes the next generation, and `--urgent "WHY"` below takes it to every host at once.

## A release goes from host to host

A channel with a head takes a release to one host first. `--urgent` sends one to every host at once, and a
[communication component](#a-release-of-a-communication-component) goes by a road of its own. The head is one signed text, `head.json`. It
names for each kit the release that stands, each one on trial and the hosts that may take that one.

```sh
kit-store sign CHANNEL.json KEY editor kit-store          # once: the head; each kit stands at its newest release
kit-store ship CHANNEL.json KEY editor v1 TREE reads,starts "commit 1a2b3c" --stages "host-a / host-b host-c / *"
kit-store advance CHANNEL.json KEY                        # a timer calls this every five minutes
kit-store stop CHANNEL.json KEY editor 4 "it loses rows"  # takes release 4 back by hand
```

A release takes the first stage at once. `*` is every host with the kit. A kit that more than one host has
needs `--stages`, and its first stage is exactly one host. A kit on one host needs none: that host is its stage, and one
that joins meanwhile takes the release once it stands. `advance` moves a release to the next stage once every host of the stages so far has used it in
ordinary work, and `fleet` says what it waits for. A quiet host or one without a report of the last 20 minutes
holds the stage. Behind the last stage the release stands: every other host takes it, and so does a new one.

| What the host has | What counts as a use. `--uses N` asks for N of them, 5 by default |
|---|---|
| `used` in the join | what that program prints |
| `units` | the last start of the unit, looked at once a pass, where it ended with success |
| `programs` | a start that ended. The launcher becomes the job, so only the job's own caller learns how it ended. A crash counts as a use, so name `used` where that matters |
| `tree` without `used` | nothing. The release passes once its files have stood for `--rest MINUTES` without a fault, 60 by default |
| the store's own program | a pass that ended well: 10 by default, with one release entered among them or two hours of passes, and no fault that began under it. A campaign's `ready` that holds back a lay for more than a day is a fault of that campaign alone |

One failure at one host stops the release: a refused check or contract, files that were not laid, a unit that
ended badly, a start that fell back to the campaign's own program, a `used` that says so, or a program of the
store that failed its first pass. An archive with the signed sum that does not unpack, or that holds another tree than the release
names, fails too, at the first host and at once. No other host would get better bytes. What is no fault of the release stops nothing: the channel does not answer or refuses the
host, the archive is absent or has another sum, the host's disk does not take the release or it has no `zstd`. An archive that `tar` lists and cannot write counts for
the host's fault too, since a full disk looks the same and `ship` makes no other kind. `status` then says that the release did not arrive and why, and each pass
tries again. The head then names the way back, and `fleet` the host and its reason. The hosts
that took the release go back to the tree that they ran ahead of it, with what the campaign changed since, and `status`
calls it by its own number again. The
other hosts see nothing of it. Where a join was at fault, repair it with `setup` or `join`. Ahead of the next `advance`
the trial then goes on by itself. Behind it the release stays stopped, and the same tree ships again under its next
number. A kit's first release has nothing behind it. A host where it failed its checks goes on with the campaign's own programs. One
where it is in use keeps it until the next one or a `leave`, and `status` says so. A `leave` gives the campaign its own programs back
and keeps the files that `tree` laid. Where none of the kit has stood yet, a host goes back to the last release that ran there
ahead of the stopped one and was not stopped itself. The earlier tree shipped again takes the files away in any case.

No host lays a stopped release, except as [its own way back](#stop-a-release-that-stands). A campaign that still waits with it does not get it at a later word of its `ready`
either, and `status` says since when it is stopped and why. A stop leads to what the campaign ran, so it asks for no go. Each host keeps the last stop that it read, so it holds without the channel too. Where that file does not read, the
host lays no other release of the kit, and `status` names the file until a head reads. The same holds where
the host cannot write a new stop, for the store's own program too, until it can. A lay that a kill cut is taken
back. A revision that the campaign makes then is one of the release that its directory holds.

**A full disk holds a release at its host alone where the store itself met it.** The store's copy of a release, its record of a check, or its lay can
end for an error of the disk: no space, no quota, a read-only file system, or a failed read or write. That is no word on the release, so the release waits
at this host, with the kind `host`. An archive that did not arrive gives `channel`, and a record of the pass itself that the disk does not take can give
`hand` or `time`. A failed copy or check is tried again at growing intervals. A failed lay is tried again at each pass where the store had asked for the
campaign's go, and at growing intervals otherwise. The archive of a release on a stage is tried at each pass, and that of a direct release at growing
intervals. The go stays in force behind a lay that the disk ended ahead of its last record.

**A program that fails for want of room fails the release.** The store cannot tell a full disk from any other cause that ends a check, an `after` or a
`used`, and `fleet` names the last words of that program. Make room at the host. The next `advance` stops the release, and the same tree then ships again
under its next number.

A page of text is used by nobody that a program can count. `--rest` is the rule for such a kit: the checks and
`after` passed, the files stand, and no fault came for the time that the publisher names, or for 60 minutes. It says
nothing on whether anyone read them, and `fleet` says so too. A release that is on trial without that time gets the 60
minutes with the next `advance`, and the time that its files have stood already counts.
A stage is a host with every campaign on it, and each of them has to pass.
A host that reports a fault in `joins` holds the stage until the record of that join reads again.
**A report that does not read holds up the kits of its host alone.** `advance` and `gate` keep the last whole report of each host
beside the channel's file, in `CHANNEL.json.reports/`, and such a host counts by that one: a stage waits for it where it is named
there, and at `*` where it has the kit. The wait has no end by itself: it ends with a report that reads, or with `forget`. The same
copy says which kits a host has while the record of a join does not read there. `fleet`, `advance` and `gate` name each such host
with the reason. A new kit, a new list of open files or a new build renews the copy at once, and each hour renews it otherwise.
Where the directory is new or was lost, a host that does not read then holds up every kit until its next whole report. A host that
came later and was never read holds up no stage that does not name it, so a kit that it joined can stand without its word.
Where a campaign changed a file that the release changes as well, the stage waits and `fleet` names it: the release
has no fault, and the other campaigns keep it.

### Several releases on trial

A release that is shipped while another is on trial goes on trial beside it. Each goes through its own stages, and it
stands or is stopped by what its hosts say of it alone:

- **A host of both** takes the later one. While that one waits there for the campaign, the earlier one is what the campaign
  runs, and its trial goes on. Once the later one is in use, the word of the earlier one at that host stays as it was: one
  that had passed there has passed, and one that had not waits until the later one ends, or until it is overtaken at each host (below).
- **The later one fails.** A host that ran the earlier one ahead of it goes back to that one, or stays with it, with no new
  go. The trial of the earlier one goes on there. `status` and `fleet` name the fault, and with it that the failed release
  "was not tried without release N, which was on trial too and can be the cause". The hosts have found no fault in release N
  itself, so to take it back is the publisher's act: `stop` with its number.
- **The earlier one fails.** The later one stays on trial. A campaign whose directory still holds the files of the earlier
  one gets the ones ahead of it back, also while the later one waits for its go.
- **The later one stands first.** It takes the place of the earlier one everywhere. The same tree shipped again takes the
  place of its own trial at once.

**With `KIT_STORE_OVERTAKEN=ends` in the environment of `advance`, a trial ends by itself once a later release has overtaken it at each host of its stage.**
Without that word each trial stays until a host's word or a `stop` ends it. Turn it on at a publisher once two releases of the store in a row are from 0.3.310
on: the one that stands and the one that its `stop` leads back to. An earlier store does not know what became of the number of an ended trial, and its `stop` of
two channels by that number ends the release of the other one. To turn it off, take the word out again. What ended until then stays ended.

None of these hosts gives a word on such a trial, and it takes room in the head. The next `advance` takes it out and names the later one. It writes that one
into the signed record of the release first, behind the words on where its tree is from. So a call that is cut off in between is made good by the next one. Where the channel does not take the note, the trial stays, and
`advance` names it with the reason. Nothing changes at a host, and it is no `stop`: a candidate that waits at the gate goes on.

A `stop` of the later release leads each host past the ended one, as a rule to the release that stands. It says that the later one was not tried without the
ended one, where at most seven numbers that the head does not name lie between the two. Once the later one has stood, it was in use without the earlier one, and
a `stop` says nothing of it. Ship the tree again to try it once more.

The trial stays while one of these holds, and a `stop` with its number ends it by hand then:

- A host of its stage has no later release in use that is for each of these hosts, has no report of the last 20 minutes, or its report or the record of a
  join does not read. At `*` that is each host with the kit. A host that was removed or forgotten does not count.
- At `*`, a host with the kit whose report the channel has no more. The publisher knows it by its copy in `CHANNEL.json.reports/`. Where these copies are
  absent or younger than that stage, as at a new machine of the publisher, nothing tells which hosts there were, and the trial stays too.
- A host of its stage has a store ahead of 0.3.301, or its report names no version. Such a store can lose what the campaign changed while it ran this release.
- A host says that this release or a later one on trial failed, or that its checks ran out of time. Or the later one waits there for a hand, for the host or
  for the channel, which can be the first word of a fault.
- A campaign there has a change of its own, had one of its own revisions in use just ahead of the later release, or a later release holds one. Where this
  release had another text of that file than the one that stands, a `stop` of the later release would leave the campaign on it until a hand joins the two.
  The way back to this release takes the change along. A report does not say which of the two it is.
- The kit is frozen, or the release that stands does harm.
- No release of the kit stands, the channel has the tree of that one no more, or that one has another contract. A `stop` of the later release leads to
  this one alone then.
- It came by `--urgent`, so it cures what stands.
- Another channel of the call has a release of the kit on trial, or does not read. So a kit in two channels keeps each of its trials.

**A change can lie two releases back.** A report names the last release alone that the campaign ran ahead of the present one. So it does not show a revision
that the next release took in and named none of, once one more release is in use, and the trial ends. The host keeps the trees of the ended trial all the
same, and a `stop` of the later release [takes the change along or names the file](#stop-a-release-that-stands), as behind a `stop` of both.

`stop` needs the number of the release where more than one was shipped since the last one stood. A host with a build ahead of 0.3.8 reads
the newest release on trial alone, and a stop leads it back to the release that stands.

**With several channels a number is that of a trial first.** Each channel counts by itself, so one number can be a trial in one of them and
a release that stands in another one. Where any of them has a trial under the number, or had one that was stopped, the call ends trials
alone. Each other channel finds the trial by its tree. The number is one of a release that stands where no channel has such a trial, and the
others then find the release that stands with that tree. What the call leaves with the same tree or the same number is named with the way to
end it, at status 1. The same call again ends what an earlier one could not reach. Where nothing is left to end, its first line says so and it
ends with 0.

**The time says which shipment of a tree a `stop` means, and no number does.** What was shipped behind the first `stop` of the tree is another
shipment, and the call names it. Where the number of the call is itself such a shipment and lives, the call means it with each other one that lives,
under any number. Where the number is one tree that was stopped in one channel and another tree in the other one, nothing is ended, and the call asks
for one channel at a time. It asks for that too where the channel with the stop names no tree of that number: its record does not read, or later stops
have taken its place. And it asks for that where the number is another tree in one channel whose trial ended as [overtaken](#several-releases-on-trial). The
text names the channel where the release goes on, with its file. **Then make that second call at once, since nothing is ended yet.**

**Send a kit that is in both channels by one `ship` that names both files, with one first host.** With a call for each channel, each of them has a first host of
its own. A tree that fails at one is stopped in that channel alone. Where it is good at the other one, `advance` sends it to every host there, and
only a `stop` with the file of that channel ends it.

**In a `stop`, name one channel at a time for each kit that is in both.** Where the harm is in both, make the two calls at once. The number of a trial that
was stopped in one channel says nothing any more once a later release stands there. The same call with both files then ends the release that has that
number in the other channel, whatever its tree is.

**So a tree that a `stop` ended goes out again behind the time of that `stop`.** Where the machine that stopped it has a clock ahead of the one that
ships, `ship --direct` refuses that tree until its own clock is past that time, and says both times. A cure with another tree goes out at once.
The call asks which tree each earlier `stop` ended. A word on a later release names it, and so does the record of the stopped release. Where that
record does not read and no word names the tree, no tree goes out until the keeper of the channel has repaired the record, and the call names it.
Where the record is gone or broken for good, a `stop` whose time is still ahead holds each tree until that time, since it can be a `stop` of it.

### Stop a release that stands

A fault can show at real work alone, once the release has passed its last stage. `stop` with its number ends it then too. The release that
stood ahead of it is in force again in the same head, and each host goes back at its next pass, with what its campaign changed since. A new
host gets the earlier one. `freeze` alone ends no such harm, since each host goes on with what it has.

**A way back takes along what the campaign changed on each trial that it passes over,** also where a later release had taken that change in. So a
`stop` of release 2 and one of release 3 leave the campaign on release 1 with its change, in either order and also where its host was away in
between. A change that it took out again stays out. Where release 1 has another text of the file than the release that the campaign changed it in,
the campaign stays with the stopped release, and `status`, `advance` and `fleet` name that file. The last change counts for this. So a campaign that changed
the file again, in a release that had the text of release 1, goes back with that last change.

**A file that the campaign set by hand to the text of release 1 holds no way back,** also without a `revise`. A program has to stay one: whether the
file can be started counts, and its other rights do not.

The host learns these changes from the trees that it keeps of each trial with a change of the campaign. Where one of them does not read, the way back
waits, `status` names its path, and the next pass tries again. Where no copy of it is as it was, the way back goes on without it, and `status` names the
release of that trial: look at the campaign's files then. The channel keeps each revision. Remove a tree that never reads again, and the way back goes
on in the same way. A trial without a change holds no way back by its tree.

**A host remembers a refused way back for ten minutes at most,** and then judges it anew by the files and the trees that are there. So the wait can
outlast its cause by ten minutes, whatever that was. A `revise` of the campaign ends it at once.

**A second `stop` can still lose a repair of an earlier release.** A campaign repairs release 1. Release 2 includes the repair and comes to stand, and
release 3 takes its place later. A `stop` of 3 and a `stop` of 2 then lead to release 1 as it was shipped, since the host has the tree of release 2
alone. `stop` and `status` say nothing of the loss. The channel keeps the revision, so look there ahead of the second `stop`.

Some campaigns stay with the stopped release, each for a reason that holds: a word of the campaign, a `ready` that refuses, a file that it
changed too, a join whose contract the earlier release does not have, or a timer that rests. **`stop` names each campaign of which the
last reports say so already, and `advance` and `fleet` name each one that still has the release, with the reason that its host gives, until
none has it.** That goes on behind the next release that stands. What ends the wait is the end of the hold, a `ready` that passes, the two texts
joined by the agent that holds the campaign, a release of the join's own contract, or the next pass of the timer. `fleet --json` has each such
campaign in `stays`, with the `kind` of the one who ends it ([the list](#what-a-release-waits-for)) and `since`, the time of the stop.

**A way back that waits for `ready` comes ahead of each later release, the cure among them,** and `status` says so beside its reason. A campaign that may
never run the earlier release again says so with `never REASON` as the last line of its `ready`. It then keeps what it has, and the next release that its
host takes comes in place of the way back, joined with what the campaign changed in its files. Let such a `ready` go by what lies in `TREE`, since the
same tree can be shipped again under a later number.

Under a freeze a host goes back to what it ran, so one that ran nothing else waits for the `lift`. `stop` names it, and there `kit-store go-back
CAMPAIGN KIT RELEASE WHY` takes that campaign back at once. `go-back` ends none of the other waits.

**`stop` says first that it is in force, and then names the hosts,** since their reports can take long to read.

**A stop that reached one channel alone goes on by itself.** The next `advance` ends the release with the same tree in each other channel of its call,
for the same reason. `fleet` names it until then. Where nothing sound stood ahead of it there, `advance` leaves it, and `advance` and `fleet` name it
with the `stop` that freezes it. For a component this goes on once a later release stands in the first channel, since the word on the way back there
keeps each stop. A tree that was shipped behind the stop is another shipment. So a stop that is meant for one channel alone needs another tree in the
other one.

**A host first goes back to what its campaign ran ahead of the stopped release, and then takes the one in force.** A campaign that held for some
time can have run an earlier one there, also one that was stopped meanwhile. It then runs that one again for a pass, and under a freeze until the
`lift`. `stop` names each such host with the release, and says of a stopped one when and why.

**A tree that a stop ended is no way back, under any number.** `stop` passes over each such release, over one with the tree that it stops, and
over one whose archive a `withdraw` took, and names each of them. A tree whose last trial failed for a reason of one host is passed over too. Ship
it again: once it stands, it is a way back like any other. Where that tree was stopped behind its last stage before, `stop` says when and why.

**Where nothing is left, `stop` freezes the kit and ends at status 1.** The release goes on at the hosts that have it, and no new host takes it.
Its harm ends at one campaign by `go-back`, and everywhere by a cure, which `ship` takes behind `lift CHANNEL.json KEY KIT`. Where `way-back`
writes the word then, the same `stop` goes through and ends the freeze too.
**A later release that has passed its trial ends that freeze by itself.** The next `advance` frees the kit and moves that release on, so no hand
is needed. A host of the trial that does not have it yet waits for the `lift`, and each line on the trial says so. Where the offer lapses at each
host of its stage, `advance` frees the kit too, since the next host could not take the release under the freeze. No host has shown that release
yet, and the line of `advance` says so.
A trial with the very tree that does harm is no cure: `stop` ends it with the harm and names it, and `ship` and `gate` refuse that tree
while release N stands.
**Whoever called the `stop` ends the harm within the day,** by a cure, by `go-back` at each campaign that it hits, or by `lift` with `--right WHY` where
the release was right. The store's own release has no `go-back`. No hour ends the freeze. Where the harm stands behind that day, [the
keepers](#the-two-keepers-of-a-channel) do the same.

That freeze marks the release beside its kit, as `KIT N` in `kits` of the head, and as `KIT N +` where a hand has frozen the kit as well. A freeze by a
hand holds each later release until its own end. A `lift` without a kit leaves such a kit frozen as
long as release N stands, and names it with the two ways on. So an hour that ends a freeze lets no such release out to a new host. A freeze of
other kits that stood by then keeps its reason, its time and its hour.

**No host begins with a release that does harm.** The mark outlasts the `lift` that names the kit, so that `lift` lets a cure go on and nothing
else. A host that does not run release N yet passes over it until the cure reaches it, also where its files had come already, and `status` says
so. One that runs it goes on with it. A host with a store ahead of 0.3.42 knows no mark and begins with it, and `fleet` says so. Where the last
cure is stopped, by its own trial or by a hand, the kit is frozen again. The same holds at the `lift` of a freeze of every kit, where the cure
was stopped under it. Once another release stands, the mark is gone.

**No later `stop` leads back to a release that did harm.** As its cure comes into force, the word on the cure names the harm among the stopped
releases, with the reason. So a `stop` of the cure passes over it, freezes the kit where nothing else is left, and ends at status 1. `advance`
names each host that keeps the release behind its cure, such as one whose campaign holds.

**`lift CHANNEL.json KEY KIT --right WHY` takes such a `stop` back.** The release was right, and each host takes it again. It ends the freeze and
the mark, and the call prints the reason. It takes no check by two roles, as the `stop` did.

**`freeze` and `lift` with several kits take in each channel those that it has.** The call names the others by channel, and it ends at status 1
where no channel did anything for one of them, such as a name with a slip.

`advance` notes what stood ahead of a release in `KIT/stood/N.json` of the channel, and a second `stop` leads one release further back. A
planned `rotate` signs these words anew, each step of them. The word keeps the last 32 stops too. Where the channel has no such word, nothing
is left for `stop`, and `way-back` writes it. Where a `stop` passes over the release ahead, the word on that one can be missing, and `way-back`
writes it there. The word is missing for a release that stood ahead of version 0.3.33 of the publisher, for
one that an earlier build let stand since, for the first one of a kit, and behind `rotate --stolen`, since the thief can have signed it.

```sh
kit-store way-back CHANNEL.json                                             # names each kit that lacks the word, with its earlier releases
kit-store way-back CHANNEL.json KEY "the log of advance" editor=4 linter=2  # notes that these stood ahead of the ones that stand
```

Call it once for each channel when this build is installed. The first form changes nothing and says of each earlier release what the channel
knows: that it or its tree was stopped, that it stood, or neither. The second one refuses a release whose tree was stopped under any later number,
one with the tree that stands and one whose archive is gone, and then it notes none of them. It replaces no word of `advance`. A wrong word sends every host to a wrong release at
the next `stop`, so the reason says how you know that each of them stood.

### Take an archive out of the channel, and freeze it

```sh
kit-store withdraw CHANNEL.json KEY editor 3 "it held a file of the campaign"
```

This deletes the archive of a release that nobody should get any more, in a bucket each version of it. **No later call brings that back.** A
release that stood ahead of the present one is the way back from it, so its withdrawal takes [the check by two
roles](#the-check-by-two-roles), and so does each other release that a head can have named. The signed record
stays with the reason, which every reader of the channel reads. A host that has the release keeps it, and a stop still
brings it back there. A host that lacks it takes the next one. Each other release with the same archive gets the reason too. A
release on trial needs a `stop` first. Where the archive is of the release that stands, `withdraw` says so: a new host then gets
nothing until a later one stands. In a bucket the call needs the rights to list and to delete versions. It deletes no copy on a
host: that goes by the rules of the cleanup.

A head lasts for 72 hours, and `advance` signs it anew each hour. A host that has seen a head takes nothing without
a valid one: it runs on with what it has, and `status` says why and since when. The publisher keeps a copy of its
last head beside its key and goes on from that, in `KEY.head.*`. A change of the key adds `KEY.before.*`, which names the keys that this
one replaced. Keep these files together. `KEY.trees.*` only saves reads, so leave it behind where the publisher moves. `fleet` says LATE
where `advance` has not signed for three hours, and names the hours left where a head ends within twelve.

**The head has a limit of 65,536 bytes,** and a host reads no longer one. So `ship` refuses a release where the head would then
lack room for a stop of each release on trial and one freeze, each with 80 bytes of its reason. It says so ahead of its upload to that
channel. The reason of a stop and of a freeze takes at most 500 bytes of the head and is cut there; a quotation mark takes four of them, and a
letter with an accent two. Where the head is full, each reason in it is cut to 80 bytes, those of the earlier stops first. A head
that an earlier build filled further still takes a stop and a freeze: the reasons in it are cut to nothing then.

A stop takes the place of its trial and is no longer than that, so the head holds as many trials as have room beside one freeze. A trial whose offer lapsed
goes on to one more host, and where the head has no room for that name, it waits and `advance` says so.

**`advance` says it ahead of that,** once three quarters of the room are taken, with that freeze in it. The line is for the keeper of the
channel. It has the hosts that most of the trials wait for, each with their number, since one silent host can hold up many. `forget` takes such a host
out of the count, and `stop` ends a trial. One that is overtaken at each host ends by itself where [the publisher has that turned on](#several-releases-on-trial).

**`fleet CHANNEL.json --json` has the same as `room`, beside `head`,** for a program that ships by itself and waits until there is room. A channel without a head
has `null` there. One whose head does not read as a signed one has `fault` with the reason, and neither `head` nor `room`.

| Part of `room` | What it holds |
|---|---|
| `bytes` | the length of the signed head |
| `needs` | the length that it can come to with a stop of each release on trial and one freeze, each with 80 bytes of its reason. It can be below `bytes`, where long reasons stand in the head |
| `limit` | the most bytes that a host reads. `ship` refuses a release where `needs` would pass it |
| `trials` | the number of releases on trial |

A new release adds its own trial to `needs`: some 300 bytes, and the name of each host in its stages.

```sh
kit-store freeze CHANNEL.json KEY "a bad week" [KIT ...]   # no host takes anything new of these kits, or of any kit
kit-store lift CHANNEL.json KEY [KIT ...]                 # and the end of it, or of the part of these kits
kit-store lift CHANNEL.json KEY KIT --right WHY           # takes back a `stop` that found no way back: that release was right
```

**A freeze is a safety stop, and no hour ends it.** `advance` and `fleet` name [the keepers](#the-two-keepers-of-a-channel) and
what ends it. A harm that a `lift` leaves behind has such a line too, until its cure stands.

Under a freeze a host takes no release, tries none again, lays none that waits and changes no program of the store.
`ship` refuses the kit, and `advance` moves nothing on. A campaign's own revisions go on, and so does the way back to
what a host ran ahead of a stopped release. Each host keeps the freeze of the last valid head that it saw. So an older
head or none does not lift it; `lift` does. A freeze of every kit ends by a `lift` without a name alone. With several channels, both calls
pass by one whose head does not name the kit, and say so.

`kit-store serial CHANNEL.json` prints the number of the head. As `"least"` in the `CHANNEL.json` of a new host it
keeps an older head from that host.

One release can go through the hosts of several channels. Each of these commands takes their files as one word,
with a comma between them, and a stage names hosts of any of them. The first stage is one host of all these channels
together, so a name that two of them have cannot be it.

A channel without a head has no stages. The first release of a kit goes to every host at once there, and nothing is
logged. For a later one of a kit that more than one host has, `ship` asks for the head, which `sign` makes, or for
`--urgent`.

Where an `advance` or the `stop` of a trial reaches some of the channels alone, the next `advance` brings the others to the same
end. Where the `stop` of a release that stands does, run the same call again.
An earlier build of the store reads no head. It takes each release, an urgent one too, once
that stands, and it counts for no `*`. A build that reads a head and knows no freeze refuses a frozen head whole, so it takes nothing of any kit, and no way
back either. Its `status` says "the channel's head: unknown field `frozen`". It goes on by itself behind the lift. It
would refuse a head with `--rest` as well, so `ship` refuses that word until every host has a build that knows it. The 60
minutes stay out of the head until then.

## Ship with no hand

`gate` ships what others hand in. It runs on a timer beside `advance`, with the key, and asks nobody.

```sh
kit-store hand-in INBOX editor v1 TREE reads,starts "commit 1a2b3c" --stages "host-a / host-b host-c / *"   # a helper, with no key
kit-store gate INBOX CHANNEL.json KEY --expected EXPECTED --check PROGRAM                                   # the timer
```

Each channel of the call needs a head, which `sign` makes. `hand-in` lays a copy of the tree in `INBOX`, so a later change of
`TREE` changes no candidate. The copy keeps no closed mode, so `hand-in` refuses a tree with a closed entry, as `ship` does. It prints
the candidate's directory. Behind each pass `outcome.json` in it says what the gate did, since when and why. For one that waits, `kind`
says [who ends the wait](#what-a-release-waits-for):

| `outcome` | What it says | What comes next |
|---|---|---|
| `shipped` | it is on trial, under the number in `releases` | `advance` moves it on, as any release |
| `waits` | the kit is frozen, the head has no room, a channel or the report of a host with this kit and a list of open files does not read, an earlier candidate of the kit waits, the first release of a kit has [no join yet](#the-first-release-of-a-kit), or the publisher's own `--check` gave no answer | each later pass tries again. A wait of more than an hour makes the pass fail, unless a freeze is its cause |
| `refused` | it cannot go as it is, and `why` names what is missing | hand it in again behind the repair |

The gate refuses a candidate for one of these reasons:

- its tree has another digest than at the `hand-in`;
- it leaves out a check of the last release, or names a new one without a program for it in `.kit/checks/`;
- `--stages` names a host that has not reported, or begins at more than one;
- a release of the kit was stopped behind the `hand-in`, or the last one was shipped by hand or handed in behind it;
- one of its files is the private key;
- a release with the same tree was withdrawn behind the `hand-in`. Its archive then leaves the channel again;
- it has a file that is not on a campaign's list of open files, whether or not one stands there. The host reports the list as
  short sums of the paths. A host whose build reports none, or whose lists are too long for its report (4,000 paths), is named;
- the publisher's own `--check` refuses it.

The list of open files comes ahead of the host's own refusal, which stays. A join without a list opens every file, as before. Where
the report of a host does not read, a kit whose campaign has a list there waits, since the list can have changed. A candidate of another kit
goes on, and so does one whose campaigns there had no list by the last whole report. A kit that a channel's head does not name waits while a host was never read there, since that host
can have it. The first release of a kit waits for the join of the host at which `--stages` begins.

The candidates of one kit go in the order of their `hand-in`. One that waits holds up the later ones of its kit alone, and one that waits
for a join holds up none. The gate
holds the turn of the key only while it signs, so a `stop`, a `freeze` and an `advance` go through while an archive goes up. The
gate reads the head again behind that. Each release names its candidate. A pass that was killed finds its release by that name and
ships it once. Where the candidate is refused instead and no head has named that release, `why` says its number. Its archive stays in the channel
until `withdraw` takes it out. The withdrawal refuses the tree for this `hand-in` or approval. To ship it after all, hand it in by a
call.

The gate packs each release from a copy of the candidate that it made for itself, so a change in the inbox does not ship. It holds
one such copy at a time, below `.pass` in the inbox. So the disk of the inbox needs room for the copy and its archive together, which
is about twice the size of a tree that does not compress. Each pass removes `.pass` at its end, and what a killed one left at its
start.

With `--expected` the gate also hands in each tree that `owed` calls `owed`. Such a tree gets the contract and the checks of the
last release, so [the first tree of a kit](#the-first-release-of-a-kit) is a `hand-in` of its helper, the agent that made the tree. An owed
tree goes to the first host in
`EXPECTED` where it is owed, and then to all. Where the lines have a digest and
no path, the gate names the kit and hands none in. Where a line has both, the gate reads the path as it hands the tree in. If another
tree stands there, or the path does not read, it tries the other paths that the file has for this digest. If none has the tree, it
hands none in, and the pass fails with the kit, the approved digest, and each path with the digest or the error found there. Two lines that approve two trees at one time make neither `owed`, and the pass fails. An owed tree
that was refused is tried again behind an hour, and each pass fails until it ships or the file approves another one. A candidate
that waits with the same tree is the one that ships it. A tree that
the file approves no more is refused. It waits where a line of the file does not read, since that line can approve it.

**An approved tree with a closed entry is refused, and it fails the passes for a day at most.** The inbox gets a candidate with the refusal and without
the tree, and each pass names the entry and tries again. The agent that made the tree opens the entry with `chmod` within that day, or approves a tree
without it. Behind the `chmod` the next pass hands the tree in, also when the day is over. The approval holds, since the digest is the same. Behind the
day a pass names the entry and does not fail for it. The [keeper of the channel](#the-two-keepers-of-a-channel) then hands that line to the agent that
holds the campaign, or starts one, and that agent decides. Where the keeper is absent, the second keeper does so. No program opens the entry. A look at the
modes that ends for another reason, such as a file that goes away meanwhile, is no refusal and fails the pass. The refusal
goes behind 30 days as each finished candidate does, and where the entry is still closed a new day begins. Where a second path of the same digest is gone
or has another tree, the pass fails for that one as before. A line with the path alone does not read where the gate's login may not read the tree, and
each pass fails for that line.

A publisher can have rules of his own, such as names of files that may never ship. With `--check PROGRAM` the gate asks the program
at that path about each candidate that would ship, an owed one too. PROGRAM gets one word, a directory with `candidate.json` and
`tree/`:

| PROGRAM ends with | The candidate |
|---|---|
| status 0 | goes on |
| status 1 | is `refused`, and `why` has the last lines that PROGRAM printed |
| another status or a signal, or it does not end in time | `waits`, and the next pass asks again |
| no start, since it is missing or cannot run | `waits`, and the pass fails at once and names PROGRAM |

That directory is the copy from which the release is packed, so a tree that PROGRAM changed waits. The gate asks ahead of the upload,
and once more behind the upload to each channel, so a rule that changes while an archive goes up still counts. A `stop`, a `freeze`
and an `advance` go through during each call. The calls for one candidate have 120 seconds together, or `--within SECONDS`, and each
gets an equal part. At the end of its part PROGRAM is killed with its process group, and the next kit goes on. A kit that waits behind
a call comes behind the other kits in the next pass, so no kit is kept out for good. Keep SECONDS far below the `TimeoutStartSec` of
the unit. PROGRAM starts in an empty directory with `HOME`, `PATH` and `TMPDIR` alone. The gate gives it no path of the key. A pass
with nothing to ship starts no PROGRAM.

**The calls of a pass stay level as releases add up.** For a channel in a bucket the gate and `ship` keep in `KEY.trees.*` which tree each
release has. A later look lists the releases of the kit and reads those that are new, that changed, or that have the tree it looks for. With
200 releases of a kit in two channels of one host each, a pass that ships starts `aws` 70 times and one without a candidate 6 times. Each
further host adds the read of its report. The first pass without that file reads each release once, and so does the first one behind a change of the key. The file can be removed at any time.
[The decision](../docs/decisions/475-the-cost-of-a-pass.md) has the numbers.

An urgent release goes by a call, with `ship --urgent`, behind [the check by two roles](#the-check-by-two-roles). The gate removes the tree of a candidate that was shipped at once, and
each finished candidate behind 30 days. A timer such as this one runs it. `TimeoutStartSec` ends a pass that hangs, and a killed one
ships nothing twice:

```ini
# kit-gate.service
[Service]
Type=oneshot
TimeoutStartSec=20min
ExecStart=%h/bin/kit-store gate %h/kit-inbox %h/channel.json %h/publisher.key --expected %h/expected.tsv --check %h/bin/may-ship

# kit-gate.timer
[Timer]
OnActiveSec=1min
OnUnitInactiveSec=1min
[Install]
WantedBy=timers.target
```

**Turn it on** with `systemctl --user enable --now kit-gate.timer`. Look at `systemctl --user status kit-gate.service` behind the
first pass, and at `outcome.json` of each candidate.

**Turn it off** with `systemctl --user disable --now kit-gate.timer`, and end a pass that is at work with `systemctl --user stop
kit-gate.service`. From then on no candidate ships. Each one stays in the inbox, and the next pass goes on with it. A release that
is on trial goes on through its stages by `advance`, so take it back with `stop`. Everything is shipped by hand then, as before.

### The first release of a kit

It needs no key and no call by the publisher. The helper that made the tree does this within a day of its approval. Behind that day the
[keeper of the channel](#the-two-keepers-of-a-channel) starts an agent that does it, or the second keeper where that one is absent:

1. Write the join and enroll it with `kit-store join JOIN.json` on the campaign's host. The host reports it in the same call, and the
   campaign's own programs go on until a release has passed.
2. Build the tree with a program `.kit/checks/NAME` for each check. No earlier release has the check, so the gate asks for the program also
   where the campaign has a test of that name.
3. `kit-store hand-in INBOX KIT CONTRACT TREE CHECKS FROM --stages "HOST / *"`. CONTRACT is the one of the join, and CHECKS has each check
   of the join. A later release has to keep each of these names, so give no name that you may want to drop. A kit on one host needs no
   `--stages`.
4. Read `outcome.json`, and then `fleet` or `owed`.

**The joins say where it goes.** The gate ships it into each channel with a host that reports a join of the kit, and into no other. A
helper names hosts and no channel, since the channels' files are the publisher's.

**The order of steps 1 and 3 is free.** A candidate waits until a host has reported a join of the kit, and until the host at which `--stages`
begins has one. The first pass behind that report judges it as any other and ships it where nothing else holds or refuses it. After an hour
each pass fails and names it. After a day it is
`refused`, so a wrong name fails the passes for a day at most. Hand the tree in again behind the join then. A candidate that waits so holds
no later one back: with a wrong host in `--stages`, hand the same tree in with the right one. That one ships, and the next pass refuses the
first.

**It goes through its stages as any release.** A later stage can name a host without a join. The release goes to it when its turn comes, and
the stage waits there: `advance` and `fleet` say `no word on this release yet`. It goes on once the host has joined and used it, or once
its store was removed or forgotten. The host has to report in a channel where the kit goes, and the candidate is refused otherwise. A host that joins
while the release is on trial gets it at `*`, or once it stands.

**A channel whose first host joins behind the shipment gets the next release.** To bring this one there now, hand the same tree in again with
`--stages "NEW-HOST / *"`. The other channels then keep the release that they have. An approval in `EXPECTED` brings it there by itself.

**A stop of it leads to no earlier release.** Where it failed its checks, the campaign's own programs go on, and no other host has seen it. Where
it was in use, the host keeps it until the next release or a `leave`. So hand the next tree in behind the stop. One from ahead of it is refused.

**An approval in `EXPECTED` does not ship a kit that no channel has.** The file has no contract and no checks, and the hosts report none.
A guess would bind each later release. The row of `owed` asks for the `hand-in`, and each pass of the gate fails with the same words until
a candidate with this tree is in the inbox. The words have the two roles and the day.

## An urgent fix

```sh
kit-store ship CHANNEL.json KEY editor v1 TREE reads,starts "commit 1a2b3c" --urgent "release 7 loses rows"
```

**It goes through behind [the check by two roles](#the-check-by-two-roles).** Where release 7 does harm and is still on trial, `stop` it ahead of that.

Every host takes this release at its next pass. Its own checks run first, as for any release. The release is then on
trial at every host, and one failure at one host stops it: each host goes back to what it ran before. **Where the release that does harm stands
already, `stop` with its number is the shorter way,** since it needs no new tree, and `go-back` takes one campaign back at its host. A tree that is on
trial at some hosts goes to all of them by the same call, under a new number. On a channel without a head there is no
trial, so nothing takes the release back.

Each use is logged ahead of the release, in two places. One is a line in `KEY.urgent.jsonl` beside the key. The other
is a signed object below `urgent/` in the channel, and no later call writes over it. Both hold the time, the login and
the host name of the publisher, the channel, the kit, the number and the digest of the release, WHY, and the name of the check. Where one of
them cannot be written, `ship` ends and no host gets the release. With several channels in one call each of them has its
own entry and release. A call that fails at the second channel leaves the first one's release in force. Every reader of
the channel reads WHY, so it is no place for a secret.

`fleet` prints the uses of the last 30 days. Behind a change of the key it cannot check the entries that the old key
signed and says so for each; `OLD-KEY.urgent.jsonl` still holds them, so keep that file when the old key goes. A host's `status` gives the reason while it runs such a release. A call that
was killed can leave an entry without a release, so an entry says that someone began this and not that it arrived.

A freeze holds this road as well. `ship` then says how to go on: `lift` with the name of the kit, and ship. A freeze of every kit ends as a
whole. So there it is `lift`, `freeze` the other kits, and ship, and each host can take what waited for it between the first two.

Some releases still reach every host at once with no entry:

- the first release of a kit in a channel without a head;
- a kit that no host reports, where `ship` sends it. The publisher then knows no host to begin at. The gate waits for the first join instead;
- one call for each channel, where each channel has one host with the kit. Name the channels in one call;
- two hosts that report under one name, which count as one;
- the release that a `stop` of a later one puts in force again. The head holds the reason until the next release stands, and the word on that one
  keeps it then;
- the newest release of a kit that `sign` names for the first time;
- a release that an earlier build of the publisher's program sends, or one that it left on trial at `*`.

## The check by two roles

Some calls do what no later call takes back. Each of them goes through once two sessions that had no part in it have passed it.
[The decision](../docs/decisions/493-the-two-role-check.md) has the rule for the roles and the reason for each call:

- `ship` with `--urgent` or `--direct`, and `activate`;
- `sign --over-head-of`, and `lift` where a `stop` or a `freeze` went over the head by another key;
- `rotate` with `--gone`, and each `rotate` in a channel that has a host which `forget` took out of the count;
- `withdraw` of a release that a head can have named. One behind the last release that a host was given is free, and the call finds that out.

```sh
kit-store ship ... --urgent "release 7 loses rows" > TEXT                 # 1. the author calls. It ends with status 1 and changes nothing
kit-store looked TEXT proof passed OUTPUT > ONE                           # 2. one session verifies the proof
kit-store looked TEXT break passed OUTPUT > TWO                           #    another one tries to break it, and either can say `failed`
kit-store ship ... --urgent "release 7 loses rows" --looked ONE --looked TWO   # 3. the same call goes through
```

- **TEXT names what the call does and what it meets:** the kit with the digest of its tree, or the hosts that a rotation leaves behind, WHY, and
  for each channel what stands and what is stopped. The call compares that again under the turn of the key. After a stop or another
  release the results count no more, and the call without them prints a new text. Freeze a channel at work ahead of the check of a
  rotation, since each release that comes to stand changes the text.
- **OUTPUT has what the session ran and what that printed.** With TEXT it takes at most 24 KiB in the channel. Every reader of the channel reads
  it, so put no secret in it.
- **The program takes the session from `PI_SESSION_ID`,** which the harness sets for each agent. A plain ssh does not pass it on, so a call on
  another machine is `ssh HOST PI_SESSION_ID=$PI_SESSION_ID kit-store ...`. Without it the call ends with a fault. A result by the session that
  asked or calls does not count, and neither do two results by one session or with one output.
- **A `failed` is a result too.** Correct what it found and name it in the WHY of the next call, so that the next two sessions read of it.
- **The channel keeps both results,** signed, below `checks/`. `fleet` prints those of the last 30 days. Behind a change of the key a copy of the
  earlier `CHANNEL.json` reads the earlier ones, as with the urgent entries.
- A call that ended between two channels, or a `withdraw` that ended between two records, goes on with the same results.

A `stop`, a `freeze`, the `lift` of any other freeze and `rotate --stolen` wait for no check. A publishing machine with an earlier build
asks for none, so give each one this build first.

## A release of a communication component

A kit that carries the factory's messages between sessions has two ends, so a trial at one host would let two forms of a message meet. `ship --direct`
gives it one final release, and [the decision](../docs/decisions/493-a-direct-release.md) has the rules. Each host installs it, and nothing runs it
until `activate` lets it stand.

```sh
kit-store ship --direct SAID.json CHANNEL.json KEY guard v1 TREE reads,starts "commit 1a2b3c" --fence "host-e it sends no report" > TEXT
```

**Keep `--direct` in front.** A program ahead of 0.3.36 takes it for the file of the channel there, and stops. Behind the other words it takes it for a
revision and lets the tree out on trial.

The call takes [the check by two roles](#the-check-by-two-roles). `SAID.json` is what the author says of the release:

```json
{"speaks": 2, "hears": [1, 2], "with": ["intake"],
 "state": {"reads": [1, 2], "writes": 1},
 "recovery": {"speaks": 1, "hears": [1, 2], "reads": [1, 1], "build": "0.3.9"},
 "place": ".pi/agent/extensions/guard", "launchers": ["ops/session-start.sh"],
 "targets": {"inventory": "SHA-256", "hosts": {"host-a": ["sample"]}},
 "build": "0.4.0", "author": "the holder of the guard"}
```

- **`recovery` speaks of the release that stands,** which is the way back. The call refuses a release where the two do not understand each other: each
  hears what the other one sends, and the earlier one reads the state that the later one writes. A new version of the messages takes two releases: one
  that hears both and sends the earlier one, then one that sends the later one. **With a second channel it takes three,** since a `stop` in the other
  channel leads to the way back there: ship one more like the first of them in between, in each channel.
- **`recovery` also has the `build` of that release, and its `running` where its processes leave receipts.** A release ahead of the first direct one
  has no manifest, so this is the one place that says what it is. `published.active` gives it for as long as it stands, also behind a `stop`. Where a
  manifest has these words already, the call compares them.
- **Each release names a `build` of its own.** The call refuses the name that one of the last 32 releases has with another tree, also where only the
  `recovery` of a later one names it.
- **A manifest with `sites` is refused,** since nothing compares these with the files at a host yet.
- **`place` and each launcher have one spelling,** without `.`, `..` and empty parts, since the call compares them with those of the other components.
- **What changes while the archive goes up counts.** The call reads the reports again behind that, and each `withdraw` of this tree since it began. Where a
  store reports by then that refuses the whole head, or a host that needs a `--fence`, nothing is signed.
- **The text names each `stop` that ended this very tree,** in each channel of this key, and so does the one of `activate`. A `stop` that the head of another
  channel has let go since counts as well, where this machine had read it.
- **A host without the reader, or without a report of the last 72 hours, is named in `--fence`.** No release waits for it. The host reads no word of
  that: a store of an earlier build installs nothing ahead, and it takes the release at its next pass behind the `activate`. Until that store is
  renewed its launchers start the campaign's own program where it starts none, and `advance` names the host. Once its report shows the reader,
  `advance` ends the fence.
- **A fence for any other host is refused,** since it would hold nothing there. A file `KIT-STORE-HOLD` of the campaign keeps what the campaign has.
- **The text names each host that has the kit and is in no `targets`.** It installs the release too.
- **Each host with the kit gets the tree and runs the checks at its next pass,** for each campaign by itself. What runs there goes on, and the tree lies
  in the store until the head names it no more. `status` says of each campaign that the release is installed and not active, or why it is not
  installed. A failed install is tried again after 1 to 60 minutes. A hold of the campaign and a freeze wait ahead of it.
- **`advance` and `fleet` name the hosts where it is installed,** those with no report since the `ship`, and each other one with its reason. In
  `fleet --json` the report of a host has `communication`, the last form of a manifest that it reads, and `installed` with `campaign`, `kit`, `release`,
  `digest`, `manifest`, `ready`, `tries`, `at` and `why`, of which it has 300 letters. `failed` says that the checks ran there and failed.
- **The release ends by itself 24 hours later** where nobody has called `activate`. `advance` and `fleet` say when, and who can end it sooner. `stop`
  with its number does so at once. A tree that was stopped needs a new check. **Leave a release to its 24 hours where its tree stands under an earlier
  number.** A `stop` of it counts for that tree, so each later `ship --direct` refuses, since no way would lead back. The refusal names the `stop` that
  opens the way, which is that of the release that stands.
- The kit is a component from then on, so `gate` and `ship` without `--direct` refuse it. Where the first direct release ends ahead of its `activate`,
  the kit goes by its stages again, and a publisher of an earlier build signs that channel again. From the first activation on there is no way back
  for the publisher's program.

**Then `activate` lets it stand at every host at once,** behind the check by two roles on that text:

```sh
kit-store activate CHANNEL.json,OTHER.json KEY guard 7 "commit 1a2b3c is at each host" > TEXT
```

- **Name each channel that has the kit.** The first one gets the release. The call compares it with what stands of the kit in all of them, of each
  component in `with`, and of each one that names this kit in its own `with`. It refuses where one does not hear what another one sends, or would not
  behind a `stop`. **It refuses and names each channel that it leaves out** and that has the kit by the publisher's copies of the heads. One with the kit
  and without a head is refused too, since its hosts take the newest release and nothing says what that hears. A channel whose
  head has ended gives nobody a release, so the text names that one and the call goes on.
- **It refuses while a `stop` of this kit has not reached one of them,** the first one too. The way back of the cure would be the stopped release
  there. The same `stop` with each file ends it, and so does the next `advance`. **Where nothing leads back in one channel, neither does,** and the
  refusal says so. That channel gets the cure first: `lift` with its file and the kit, `ship --direct` there, and `activate` with its file ahead of
  the others.
- **It goes through where the last report of each host proves that every end there hears this release and is heard.** Whatever else can live there is
  named with what is missing, one line each, and the call refuses:
  - a campaign with an earlier release, with no release, with its own files, or with a file or launcher of the component that somebody changed;
  - a process of an earlier release that still lives, and one of no release that is known there;
  - a host whose last report is missing, older than 20 minutes or does not read, or comes from a store that counts no processes;
  - a target with no join of the kit;
  - a host that `forget` took out and that had the kit at its last report, until its next one. A mark of a build before 0.3.47 does not say which kits
    its host had, so that host counts for each. One with `--gone` has a line in the text alone.
- **Let each take the release that stands first.** Where that cannot wait, `--behind "HOST WHY"` leaves a host behind, and `--behind "HOST/CAMPAIGN WHY"`
  one campaign. The text of both roles has each line with the reason, or with both where the host and the campaign have one. Two reasons for one name
  are refused, and so is a name that needs none. A line that is gone when the results come voids nothing, and one more does. A `--fence` is no such name:
  it says that nobody waits for a host, and not that it can miss messages.
- **`new since the last activation` stands ahead of each line** that the text of the last activation of this kit did not have. That text lies in the
  channel for 30 days. Where none does, the text says so.
- **A component of files alone needs `running` in its manifest.** Without it no report counts its processes. The text and `advance` name each of the
  last 32 releases that leaves no receipt, and each way back that does, and say that one of them can live at each host unseen. A session of such a
  release can outlive the first one with receipts, so the line stays until 32 later releases are known at the hosts. It has no hour, since no act ends
  it sooner.
- **The text says what a report counts:** what a launcher of the store started, a release that a child of such a start still holds, and each receipt. A
  process that began another way is in no report, as a session from ahead of its join. The text has the number of the hosts where a receipt was ever
  read. None at all can mean that `running` names a wrong place.
- **A component that no host has any more is met by nobody,** and the text says so.
- **A host where the checks failed stands by name in the text.** Where they failed at half of the hosts that tried the release, or at more, the call
  refuses. A file `KIT-STORE-HOLD` of a campaign that cannot pass them keeps what that one has, and it counts for none of these from its next report on.
- **A host that has not installed the release holds the call for an hour behind the `ship`.** From then on the call goes through without it and
  names it. At least one host has to have it. The host gets the release at a later pass, once nothing keeps it.
- **A campaign that holds and has a release keeps that.** The call names it with its reason and does not wait for it. One that has no release starts
  nothing from its next pass on, held or not, and the text says so ahead of the call.
- **`advance` looks behind an activation, in each of its runs,** so nobody has to come back at a set hour. For the first 24 hours it says at which hosts
  the next start gets the release, where a live process runs it, and where work has ended on it. "No host" there means that no report says so. Behind
  that it has the lines that `activate` would refuse on, each with a time and a role, for as long as they stand, also behind a `stop`, and also for a
  party of another channel and of another component that this one meets. `fleet` says the same at any time. The author reads these lines for the first 24
  hours, or the [keeper of the channel](#the-two-keepers-of-a-channel) where the author is absent. Behind that the two keepers take turns.
  A job of a unit that ended with a fault is no work that ended, and
  `advance`, `status` and `effective` name it until one ends well. A start by a launcher leaves no word on how it ended, so `fleet` says that a start has
  ended there and nobody knows how. No line has an hour for work that does not end. Where a process runs the release and the line still says an hour behind
  the `activate` that work has ended at no host, its author looks at once, and the keeper of the channel where the author is absent.
- **`stop CHANNEL.json KEY guard 7 WHY` leads each host back** to the release that the manifest names as its way back. It waits for no check. Where an
  earlier `stop` left state or messages that this one does not understand, the call freezes the kit, says so and ends with status 1. So it does where
  nothing says what was left, since a manifest did not read.
- **A `stop` is a state to reach.** With `CHANNEL.json,OTHER.json` it ends the tree in each channel where that stands or waits for its `activate`. Where an
  answer was lost, the same call goes on from there, and so does the next `advance` over these files, which says so. **It cannot tell that from a `stop`
  that was meant for one channel alone,** so whoever ends a release that waits in one ends it where it is active too. The answer of the call says so. To
  keep a release out of one channel, call no `activate` there: it ends by itself within 24 hours.
- **Where a channel did not answer, make the same `stop` again at once,** and leave it to no `advance`. Each channel notes the time of the first call.
  What was shipped behind that time is another shipment, also of the same tree, and goes on. The call names it. A call that finds nothing left to end
  says so in its first line and ends with 0.
- **A `stop` and a `go-back` wait for no other component.** Where one leads to a release that another component or the other campaigns do not
  understand, it goes through and names the pair. `advance` and `fleet` name two such releases that stand until one of them goes on.
- A call that was cut off is in force whole or not at all, and `fleet` says which. The same call with the same results finishes it. **Status 3** of
  `ship --direct` and `activate` says that the release is in force and something behind it is not written, such as the publisher's copy of the head on
  a full disk. The same call writes it. Where the channel lost the answer to the write of the head, the call reads it again. Where that does not read
  either, it ends with status 1 and says that nobody knows whether the release is in force, and the same call again tells.
- **From then on a launcher of the kit starts a release of the store or nothing,** at each campaign with the kit, also at one that joins later or gets
  no release. What a campaign had ahead of the store speaks other messages than its peers. So a new campaign joins without a program of its own. A
  start that gets no release ends with status 127 and says why, and `status` has it. `effective` and `advance` name a launcher that somebody changed
  by hand. A `leave` gives no program back then, and says where the former one lies. A link that the campaign put in the launcher's place stays, and so
  does the program beside it. `leave` says what that link starts. `enroll` ends with status 1 while no head reads, since nothing
  says then whether the kit is a component. Where the directory of a store was lost, `setup` and `enroll` take over the launchers that it left.
- **The publisher keeps each manifest beside its copy of the head,** in `KEY.manifests.SUM/`. `advance` lays one again that the channel lost.

**Four limits**

- The results of both roles have no hour. A release that ended by its 24 hours goes out again by the same call with the same results, as long as the
  channel reads as it did then.
- The publisher knows the channels of its key by the copies beside it. A machine that never read the head of one cannot name it. Each `advance` over
  all files keeps these copies, also of a head that the other publishing machine signed, with the releases that a `stop` ended there.
- Behind `rotate --stolen` a `stop` of the active release freezes the kit, since the words on its way back are under the old key. `way-back` writes them anew.
- Of two stores under one name of a host the last report counts. Give each store a name of its own at its `setup`.

### What a host knows of a component

A release that is signed, one that lies at a host and one that a process runs are three facts. A program that hands out work asks for each:

```sh
kit-store effective CAMPAIGN KIT --json --pid PID
```

| Fact | What it is | By what |
|---|---|---|
| `published` | the release that is active, and the one that waits for its activation, with the versions of the messages and the name of the build by its manifest | the last valid head that this host read |
| `installed` | each release whose tree is here, with `ready` once it has passed its checks, or `why` not | the store's own record |
| `selected` | the release that the next start gets. It is `null` where a launcher would start nothing, and `refused` says why | the check that a launcher makes at each start: the release fits the join and its tree has not changed. For a kit of files the record of the campaign's directory |
| `loaded` | each process that lives, with its start in ticks, its release and its build. One without a `pid` is a child that a start left at work | the starts of the store's launchers, the lease that such a start and its children hold on their release, and the receipts of processes in the place that `running` of the manifest names |
| `receipt` | whether a receipt in that place was ever read here | the looks of this host |
| `uncounted` | for a kit of files: the releases here whose processes leave no receipt, so `loaded` says nothing of these | the manifests of the last 32 releases |
| `used` | how many pieces of work ended on the selected release, and in `failed` how the last one of a unit failed | `used` of the join, or the jobs of its units. Of each unit the last job alone counts, by its result |
| `ended` | the release of a start by a launcher whose process has ended. Nobody knows how, so it is no work and `used` stays `"unknown"` | the starts of the store's launchers |
| `changed` | the files of the release that somebody changed in the campaign's directory, by the look at `changed_at`. The store looks every ten minutes | the store's own record |
| `closed` | whether each launcher starts a release of the store or nothing | the store's own record |

- **A fact that nobody saw is `"unknown"`, and none is taken from another one.** Work that nobody has seen end is unknown, and so is a kit of files
  whose join has no `used`.
- **Status 0:** the active release is selected, each launcher is the one that the store laid, and PID runs it. **1:** one of these is false, and
  `why` says which. **2:** no deciding check is known to be false and at least one fact needed for the answer is unknown, such as no head for 20
  minutes, a head that was read ahead of the clock, an ended head, a kit that is no component, a `policy.json` that does not read, or a process
  without a start and a receipt. Whoever hands out work gives none at 1 or 2.
- **It answers where the store is read-only,** as in a sandbox, once one pass was there. Looks at one moment go one behind the other, and one that has
  waited five seconds says that the leases do not read, at status 2 with `loaded` `"unknown"`.
- **`beside` has what is named and changes no answer:** a file that somebody changed, which each lay carries along, a job that failed, a `used` that prints
  no number, and a receipt or a whole place of receipts that does not read, where no PID was asked for or another one says what PID is. The release is in force beside each, and a host that gets no work for them
  has no job that could end well.
- **So a yes can stand beside other bytes than those of the release.** A file that a hand changed is named in `beside` and does not turn the answer, also
  one that the release itself laid. `activate` counts that campaign as not proved, since nothing says what the changed file hears.
- `holds` has each reason that keeps the active release from this campaign. Without `--pid` the answer is on the next start alone.
- `running` is `{"place": ".local/state/factory-comms/v1/running", "build": "guard"}` for a component that leaves a JSON file for each of its
  processes, with `pid`, `start_ticks` and its build in the field `guard`. A file counts while a process with that start lives. One in a box of its
  own writes the number that it has there, and the store finds it by that. The host knows the builds of the last 32 releases that it met, and any
  other one gives `release` null. Where one tree has two numbers behind a `stop`, its processes count for the active one. A look reads the 10,000 newest
  files, and regular ones alone. Where more lie there, `loaded` is unknown. **The place is for receipts alone:** the store takes a
  file of that form away a day after it was written, once its process is gone. `place` is a path below the home of the login, and `~` is no part of
  it. **A writer uses a name that begins with a dot until the file is whole, and then renames it.** The store reads no such name, so a process that is
  killed in its write leaves nothing that counts.
- **A file there that is a minute old and does not read makes `loaded` unknown,** here and in the report, since it can be of any process, and
  `activate` then counts the campaign as not proved. The report, the refusal and `advance` name up to three such files. Whoever keeps the host removes
  one whose process is gone, and nothing else ends it ahead of the next boot. One from ahead of the last boot counts for nothing.
- A start is known by its number, its start in ticks and the boot, so no change of the clock hides it. Its line stays for as long as the process lives.
- The report of a host has the same in `components`, with the number of processes for each release and of the changed files.

## Change the publisher's key

Whoever holds the key runs code on each host. Change it on a plan, and at once where someone else may have it.

**One key signs a channel.** Each signed object names the key that signed it. Where another key signed the channel's head, `advance`, `sign`,
`ship`, `freeze`, `lift`, `stop`, `withdraw` and `gate` write nothing in that channel. They end with a fault that names both keys. The [keeper of the
channel](#the-two-keepers-of-a-channel) does one of these within a day, or the second keeper where that one is absent. No release goes out meanwhile, and
the hosts run on with what they have:

- Where `rotate` put the channel under the other key, this machine is no longer the publisher. Stop its timers and work with that key.
- Where such a `rotate` was cut off, [finish it](#a-rotate-that-was-cut-off) first.
- Where nobody changed the key, someone wrote that head into the channel. `sign CHANNEL.json KEY --over-head-of OTHER-KEY --why "WHY"` lays
  the head of this publisher again from the copy beside the key, behind [the check by two roles](#the-check-by-two-roles). Then run the
  call again.
- **Where a release has to stop now,** repeat the `stop` or the `freeze` with `--over-head-of OTHER-KEY`, as the fault says it. The call then
  goes over the head by that key and by no other, and it waits for no check. Each kit of the channel is frozen from then on, also behind a
  `stop`, and the `lift` takes the check. [The two keepers](#the-two-keepers-of-a-channel) look at that freeze each day: the keeper of the
  channel, or the second keeper where that one is absent, finds who wrote the head by the other key, ends that access to the channel, and calls the `lift`. `advance`, `gate` and the rest do not take the
  word. On a machine that was replaced it
  is a mistake: the next `advance` of the present publisher lays his head again. Behind a `rotate` that was cut off, run `rotate` to its
  end and repeat the `stop` or the `freeze` then, since `rotate` can go on from the head ahead of it.

A head by a key that `rotate` replaced gives way to the present publisher's next call, and so does a `head.json` that does not read.

### On a plan, through the channel

1. Ship `kit-store` to every host first. A host with an earlier build takes nothing behind the change.
2. `kit-store key NEW-KEY` makes the new key.
3. Stop the timers of `advance` and `gate`, and wait until no pass of theirs is at work.
4. `kit-store rotate CHANNEL.json KEY NEW-KEY`. The old key vouches for the new one in `keys/OLD-PUBLIC-KEY.json`, which
   both sign. The call signs the head and each release that a host takes now with the new key. Behind that it signs the earlier releases
   of each kit, with which a host that joins late compares its files, and writes the new public key into `CHANNEL.json` last. It lists the kits of the channel,
   so the publisher has to have that right. Where it was killed, or a channel did not answer, [the same call finishes it](#a-rotate-that-was-cut-off).
5. Start the timers again with `NEW-KEY`, and give each other copy of `CHANNEL.json` the new public key.
6. `kit-store fleet CHANNEL.json` says for each host whether it is on the present key. Keep the old key file until every
   host is. The program never deletes it. Then destroy it with its copies, and leave the object in `keys/` where it is.

Each host looks for a change at each pass. It saves the new key and refuses all that the old one signs from then on. A
host that was away through two changes follows both. A freeze stays, and a release on trial stays on trial.

#### A `rotate` that was cut off

Once the channel leads to the new key, no call with the old key signs there until the `rotate` has ended, a `stop` and a `freeze` neither. The hosts follow
the new key. They take nothing until the head is signed with it, and run on with what they have. Each step finds what an earlier call did, so the same
call goes on from there.

- **`advance` names the exact call,** with the files of the channel and of both keys and the time when its last try began, and so does each other call
  with the old key. It finds the new key's file beside the old one, and says `NEW-KEY` where that lies elsewhere. `fleet` has the line without the files
  of the keys and without that time, since the timers rest then. Both say since when the channel leads to the new key, by the time of the object in
  `keys/`. A bucket whose `aws` gives its times in another form than `2026-12-26T20:45:00+00:00` leaves that time out.
- **The session that began the `rotate` runs it again at once.** Behind an hour the [keeper of the channel](#the-two-keepers-of-a-channel) does, or the second
  keeper where that one is absent, and goes on with step 5. Whoever has to `stop` a release before that makes this call first.
- **A call with `--gone` takes the same `--gone` and `--why` again,** and its two results. Without them it changes nothing and names the hosts. So it does
  where a host has stopped reporting since the first call, and `--gone` with that host goes on behind [the check by two roles](#the-check-by-two-roles).
- **No program goes on by itself.** The timers have the old key until step 5, so an `advance` that finished the change could sign nothing behind it.

`rotate` changes nothing while a report shows an earlier build, a host that cannot read `keys/`, or no word for 20 minutes.
It names those hosts. `--gone "HOST HOST" --why "WHY"` goes on without them, behind [the check by two roles](#the-check-by-two-roles). A host that `forget` took
out of the count asks for the same check. A host with this build still follows when it returns; one
with an earlier build needs `setup` with the new `CHANNEL.json`. The reports are unsigned, so this check finds an
oversight and no lie.

### A stolen key, outside the channel

The thief can sign a change of the key too, so nothing in the channel helps. Until step 5 has reached a host, that host
takes what the thief signs.

1. Stop the timers of `advance` and `gate`, and take the thief's access to the channel away where you can. Move each
   candidate out of the gate's inbox. The call of step 3 signs no earlier release, so a withdrawal from before it counts no more.
2. `kit-store key NEW-KEY`, on a machine that the thief does not reach.
3. `kit-store rotate CHANNEL.json KEY NEW-KEY --stolen`. It signs the channel anew and vouches for nothing. It goes on
   from the publisher's own copy of the head, which lies beside `KEY`. It signs no earlier release, so a host that joins late
   compares its files with none of those.
4. Read what it printed. It names each release that it signed, with its digest and its origin. A running `advance` can have
   taken a head of the thief into that copy. Where a release is not yours, `ship` the right tree with `NEW-KEY` now. Where
   it refused a release, remove that object from the channel and ship its tree again.
5. `kit-store/on-host.sh HOST setup CHANNEL.json` for each host. It names no join: the campaigns, the freeze and the
   greatest serial seen stay.
6. `kit-store fleet CHANNEL.json`, until each host is on the present key. A host that never reported is not in that list.
7. Start the timer with `NEW-KEY`, replace each other copy of `CHANNEL.json`, and destroy the old key. A `setup` with an
   old copy would bring the stolen key back.

A new key does not clean a host. Where a host ran a release of the thief, treat the login as his. That host also stays on a
release whose number is above yours. `remove` the store there, clean the host, and set it up anew with its joins.

### A lost key, with the machine that held it

The key, the publisher's own copy of the head and `channel.json` are gone, and nobody else is known to have them. The channel
still shows the last head that the key signed. It names each release that stands or is on trial, each stop and the freeze.

**The [keeper of the channel](#the-two-keepers-of-a-channel) does this, and the second keeper where the first one was at that machine or is absent.**
Where both are gone, the session that takes over the second keeper's role in the work's record does it. `fleet` says LATE three hours behind the last
`advance`. Begin within a day of that head: it ends 72 hours behind its signature, and from then on no host takes a release. Each host runs on with what
it has meanwhile, and a freeze and each stop hold. No hour lifts one, and no program makes a new key by itself.

1. Go to another machine with the right to write in the channel and to log in to each host. Take a checkout of this repository
   there. On one host of each processor run `kit-store/build.sh DIR/kit-store-$(uname -m) COMMIT`, where COMMIT is the newest
   commit of `main`, the same on both. Lay the two programs, `kit-store-aarch64` and `kit-store-x86_64`, in one directory, and
   name it in `KIT_STORE_PROGRAMS`. Put the one for this machine on its `PATH` as `kit-store`.
2. `jq .channel ~/.local/share/systemd/kit-store/config.json` on a host that is on the present key prints the channel's file, which holds no secret. Save it
   as `CHANNEL.json`, and a second time as `OLD.json`: `kit-store fleet OLD.json` still reads the log of urgent releases that the old key signed.
3. `kit-store key NEW-KEY`.
4. `kit-store rotate CHANNEL.json NEW-KEY --lost`. It goes on from the head in the channel, signs that head and each release anew,
   and writes the new key into `CHANNEL.json`. It prints the freeze that stays. Where a host has seen a later head than the channel
   shows, it changes nothing and names the host, since a stop or a freeze can be missing. Bring the later `head.json` back from
   the bucket's earlier versions, or name the host in `--gone` with the reason in `--why`, behind [the check by two roles](#the-check-by-two-roles). A report that does
   not read holds the call in the same way.
   Where the call ends with a fault, `CHANNEL.json` still names the old key. Run the same call again, and it signs what is left.
   Where you find a later `head.json` behind a call with `--gone`, bring it back, copy `OLD.json` over `CHANNEL.json`, and run the
   call without `--gone`. Where that head says something else than the last one by `NEW-KEY`, the call changes nothing. It names each
   stop and freeze that the later head lacks, and says how to go on.
5. Repeat each `stop` and `freeze` whose call had failed at the channel. It stood beside the lost key alone.
6. `kit-store/on-host.sh HOST setup CHANNEL.json` for each host. The campaigns, the freeze and the stops stay.
7. `kit-store fleet CHANNEL.json`, until each host is on the present key. Then start the timer of `advance`, and ship.
8. Where the lost machine comes back, stop its timers. Its calls end with a fault and write nothing. An earlier build there has no such
   rule: each of its `advance` lays the old head over the new one, and the next `advance` with `NEW-KEY` lays the new one again.
9. The inbox of `gate` and the file of expected campaigns are gone too. Bring `EXPECTED` back from its copy on a second machine,
   and start the timer of `gate`. A helper hands a candidate in again only where it had not shipped. `candidate` in each
   `releases/N.json` of the kit names what has. A stopped one that is handed in again ships as a new release.

[The decision](../docs/decisions/468-a-lost-publishing-machine.md) lists what the channel cannot bring back.

`kit-store/rehearse-loss.sh PROGRAM` takes five made hosts through this. In five runs it took 7 to 17 s
from the loss to the new key on each host, and 20 to 31 s to a first new release that stands on all five. On a busy host a run took
44 s and 60 s. A `setup` took up to
3 s. A real fleet adds the time of its ssh, of its stages and of a build of the program.

If the machine can be in other hands, its holder can still sign for each host that step 6 has not reached. Take its rights to the
channel away first, and read what step 4 prints: a head or a release that you did not sign counts as yours here.

### The drill of a lost publisher

A second machine runs this recovery each day, with made hosts, a made channel and made keys. It needs a store,
`jq`, and a login whose units run without a session (`loginctl enable-linger`). Call this there, from a checkout:

```sh
kit-store/drill.sh setup     # lay the timer, and run the first drill; it takes about two minutes
kit-store/drill.sh run       # one more drill now, such as behind a repair
kit-store/drill.sh remove    # take the timer and all of its files away
```

Each drill takes the build that the store of that login runs at that time through `rehearse-loss.sh` and `rehearse-rotation.sh`. So a
new build is tried within a day. `setup PROGRAM` names another build. `setup` copies the scripts, so call it again where they change.

**What a reader checks** is one date in one file: `good_until` in `~/.local/share/kit-drill/outcome.json` lies ahead. A drill that
passed sets it two weeks ahead, and one that failed sets it to its own end. So a failed drill, two weeks without one that passed, a
missing file and a machine that does not answer all read the same. The publisher's watch can call this, and any status but 0 is for the [keeper of the
channel](#the-two-keepers-of-a-channel):

```sh
ssh HOST cat .local/share/kit-drill/outcome.json | jq -es '.[0].good_until > (now | todate)'
```

| Field | What it holds |
|---|---|
| `outcome`, `at` | `passed` or `failed`, and when the drill ended. `running` while one is at work, and when it began |
| `build`, `sum` | the number and the SHA-256 of the build |
| `seconds` | from the loss to the first new release on all five hosts |
| `why` | how the unit ended and the last lines ahead of the failure. `log` beside the file has the whole text |

A drill at work holds the `good_until` of the one before it for an hour at most, so a machine that goes down in the middle reads as bad by
then. A failure stays one until a drill has passed.

The unit runs a user manager of systemd for itself, with a `HOME` below `~/.local/share/kit-drill`. Each made host, unit and key lies there.
The login's own systemd has one unit and one timer of the drill, and a drill never reloads it. The unit removes that `HOME` at each end, also
behind a kill and the time limit of 30 minutes, and each drill begins with the same removal. A drill has the lowest priority in the
login's `background.slice`.

**A rehearsal by hand uses the login's own systemd.** `rehearse-loss.sh` and `rehearse-rotation.sh` each reload it about 44 times. A reload
arms each `OnActiveSec=` anew, so other timers of the login start too often or too late meanwhile: a store's pass came each 23 s in the
place of 60, and a job that was set for 30 s ran after 58 s. Where the login has work that hangs on its timers, call `drill.sh run`.

## A kit whose programs work inside the campaign's directory

Many kits find their campaign by the place they stand in, so their files have to lie there. `tree`
names that directory. A lay ends with every file of the release or with none. It never touches a file that
the release does not hold. A directory that holds no file at any depth gives way to a file of the release that
has its name, whoever made it. A lay that goes back renames it back as it was where its name is free. A file or a link that
a job has put in that name stays, and the directory is then removed. No file is laid through a link. One that a job puts in
the place of a file or a directory during a lay stays, also where the lay goes back.

A job can close a directory to its owner's writing while a lay has a copy or such an emptied directory in it. That name
then stays, `status` shows it, and each pass tries again. No release waits for it.

**A lay takes a moment, and the campaign's jobs go on through it.** It renames one finished copy behind the
other, the programs last. A job that starts between two renames can read files of both releases. Where a pass is
killed there, its unit takes the lay back at once. A pass that a call by hand ran, such as `setup`, and a host that
goes down leave that to the next pass: a minute later, or behind the host's next start.
While `after` runs, jobs start on the new files, and its failure takes them back. The way back of a failed `after` asks no `ready`; the one of a stop does. A campaign that cannot
bear this names its safe moment in `ready`. A program that starts through `units` or `programs` always
comes from one sealed release.

A file that the campaign has changed stays as it is, and `status` names it. Where a release changes the
same file, no file of that release is laid. `kit-store changed` copies such files out for the publisher.

A file that others may not read (600, 640 or 000) is closed, ahead of the kit's first lay as behind it. The store names it
as changed, never reads it and puts nothing in its place. It is in no copy for the publisher and in no revision, which holds
the release's own file there. So a change that the campaign wants in the kit needs a file that others can read.

Where such a file stands ahead of the first lay in the place of a file of the release, nothing is laid until the campaign
opens it to others. That covers each file that its login made at umask 077. Builds ahead of 0.3.3 read such a file on the
first lay, and a host whose first lay one of them made goes on reading the files that were closed then.

**A host that joins late.** Where another hand laid the files of an earlier release there, the first lay takes them as the
kit's: a file that an earlier release has byte for byte, as a program or not, gives way to the newest one. Each file is
judged by itself. This holds for the first lay alone; behind it such a file is the campaign's change.

- The record of a release holds one digest for its whole tree, so the store reads the archives of the earlier releases, the
  newest first, and only where a file differs from the newest release. Each campaign and kit caches the file
  list for each earlier release number. Two release numbers can refer to the same archive.
- A stopped release counts, since its files are the publisher's too. One whose archive was taken out of the channel counts
  as none, and so does a later release that is on trial elsewhere.
- A file that equals none stays the campaign's, nothing is laid, and `status` names the way out: move the file away, or
  put an earlier release's file in its place.
- A file that the newest release leaves out stays where it is, also where an earlier release had it. No lay touches a file
  that its release does not hold.

The first release of such a kit holds the campaign's files as they stand, so that nothing moves and the
store knows from what each later change starts. The publisher puts a file `.kit/as-stands` with the campaign's name in it.
A file that the campaign has changed since that copy then stays and counts as its own change, and so does a closed one.

### The campaign's own word

A campaign says in a file of its own that nothing is laid now, or that a release did harm and which one it wants back. The store reads the
names in `words/CAMPAIGN/` of its directory at each pass, ahead of every check and every test, and once more behind `ready`. `words` is a
link that the host's owner makes to the directory in which each campaign has its own. **The name of a hold counts for itself,** so it needs
no form and no open mode.

| The file's name begins with | What the store does |
|---|---|
| `KIT-STORE-HOLD`, `KIT-STORE-AT-ONCE-hold` | No check of a release and no lay of any kit of this campaign, no way back either, until the hold ends by itself: 24 hours after the last write of the file, or at the time in its line `until: 2026-12-29T06:00Z` (below). Capitals make no difference. |
| `KIT-STORE-HARM` | The same, and a way back goes on: that of a stop and the one that this file asks for. `status` says which release it asks for. |
| the line `back: KIT N` in it | **This campaign goes back to release N in the same pass**, with no word of its publisher. `back: KIT` means the release that it ran before and that nobody stopped. A line is done once for as long as its file stands, also where the file changes. A new harm needs a new name or another line, or the end of the former file in between: it was taken away, or a `FREE` that still stands came ahead of the new text. Where the clock of its writer goes ahead, a `FREE` between the two can look older than the first, and the same line is then passed over: a new name is the sure way. |
| `KIT-STORE-FREE` | It ends each hold and each harm that is older than this file. So does taking the file away. |
| `KIT-STORE-REST` | A line `rest: KIT N` lets this one release be laid, past a hold that is older than the file and past the pins. `ready` is still asked. |
| `KIT-STORE-TIMED-UNTIL-2026-12-28T02:00Z` | A hold for a timed set. It ends by itself at that minute, in UTC. Without a day it is the first such time from an hour ahead of the file's last write. `20261228T0200Z`, `02:00` and `0200Z` read as well, and more words can follow, such as `-0200Z-grade-14.md`. |
| `KIT-STORE-PINS` | Rows as in the join's `pins`. The campaign can write its own at any time. |

Of a hold and a harm that both stand, the later one counts, so a way back passes an older hold and waits for a newer one. No later release
takes its place while it waits for its checks or for its lay, also none that a `rest:` line names.

**A hold ends by itself.** It ends 24 hours after the last write of its file, and a new write of the file renews it. A file that `mv` or `cp -p`
brings to its place with an older time counts from the moment when it came there. An earlier `FREE` or `REST` that lay there does not end it. One
with a later text that comes in the same pass or behind it does, so files that arrive together count as they were written. A later change of its mode
renews nothing. A line `until: TIME` in UTC names another end, at most 7 days after that write; a later time counts as 7 days, and a line that does
not read counts as none. A name that can be meant as a word and is none, a timed hold without a time that reads, and a file whose text the store may
not read end by the same rule. `status` says when. A hold that stood before the host had build 0.3.32 gets a full day from the first pass of that
build, also where its line `until:` names an earlier time.

**One hold has no hour: that of a campaign that its owner ended.** The name of its file contains `owner-stop`, such as
`KIT-STORE-HOLD-owner-stop-20261228.md` or `KIT-STORE-HOLD-the-owner-stopped-this-campaign.md`. It is an end and no wait.

**A harm ends a day after the way back that it asked for.** The day begins with the pass that finds each line `back:` of the file done: the
store did that way back, and the campaign runs the release that it led to or an earlier one. `status` then says until when the harm holds. The store keeps
the campaign from the release that did harm by its own record, so that release stays away behind the end, and a later one is laid like any
other. A new write of the file begins that anew. A harm stands until its file is gone or a later `FREE` ends it where it has no line
`back:`, where a line does not read, or where one names a kit that this host does not have.

**These are written by hand, so each is read in any case and with other spaces, dots or low lines:** `kit store hold.md`, `**Back:** Camp release 2`. A
name that can be meant as a word and is none, such as `KIT-STORE-FREEZE`, `-STOP`, `-PAUSE`, `-RESTORE` or a `-TIMED` without a time, holds each lay, and so do a `FREE`
and a `REST` with a date to come or with `.bak`, `.orig`, `.save`, `.swp` or `.old` at the end. `KIT-STORE-camp-HOLD` holds nothing, and `status` says so. A name with `KIT-STORE-AT-ONCE-`, `-NO-`, `-DO-NOT-` or `-GO-BACK-` that is no word holds nothing and is reported for a day, so that the
agent that drives the campaign reads it: `KIT-STORE-AT-ONCE-free-disk-is-low` frees nothing. Each other name is a letter between hands, and the store passes it by.

**A word that is closed holds, and nobody opens it.** The text of a file is read where others may read it, may list and enter the campaign's
directory in this place, and may enter each directory above that one. The store asks these modes ahead of each open. A `FREE` or `REST` at mode 600, or one that is a
link, frees nothing and holds each lay, since nobody can say what stands in it. A directory at 700 holds each lay with all that lies in it, a way
back too. `status` names the place that is closed. `kit-store holds PLACE...` keeps the same rule for the places of a run, up to the home of its
login: a closed place, a closed file in it and a link hold, and the answer names the first of them on the way. Below a directory at 711 a file is
read by its name, and an absent place holds nothing. A PLACE that is a directory at 711 holds, since nobody can list the words in it. A relative PLACE can begin with `..`, from the directory of the
call. A `..` anywhere else holds, since it can lead past a closed directory.

A line `back:` or `rest:` names `KIT N`, `KIT release N`, `release N of KIT`, or for a way back `KIT` alone. The last `back:` line of a file
counts. Behind a comma, a full stop or a bracket a `back:` line can go on, such as `back: camp 2, it loses rows`, and a `rest:` line cannot.
A line that reads otherwise, that names no kit of the campaign, or that has a denial in it does nothing, and `status` names it. A `REST` with
one line that does not read lets nothing by, and such a `back:` line takes back the ones ahead of it. The number can stand alone on the next line. One that names another kit says nothing
on this one. A `FREE` or `REST` whose name puts it off, such as `KIT-STORE-FREE-not-yet` or
`-FREE-after-14-00`, holds each lay.

A file `hold-lay`, `hold-lay.md` or `hold-lay-...` in the same place with a line `hold-lay: WHY until HH:MM` holds each lay until the first such time in UTC
from an hour ahead of its last write, so an hour that has just passed is not taken for the next day. `until 2026-12-28 02:00` names its day. `status` says
until when. The last such line counts, and one that does not read holds until it does, or until the hold ends by itself. With a line `hold-files: PATH ...` in it, such a file and a
`KIT-STORE-TIMED-UNTIL-...` hold only a release that changes one of these paths of the kit. A path that nothing has counts as changed.

**The way back** leads to the tree that ran here, with what the campaign changed since, as that of a stop does. It touches no other campaign
and no head, and a freeze lets it pass. No check of a new release stands in its way in a `tree`: one that compares a release with what the
campaign holds would refuse it for each file that the later release brought. `after` judges it, and `ready` still names the moment. Behind it
the campaign takes only a release that was shipped later than its word. The same tree ships again under its next number. A release that was
on trial has failed its trial by this. A `stop` of the publisher counts there too, also one of the release that the campaign went back to.
By hand the same is `kit-store go-back CAMPAIGN KIT [RELEASE] WHY` at the host.

It needs a head that reads. A release that ran ahead of the one before it comes as the publisher shipped it, and only what the campaign changed
since is carried into it. A `leave` ends the way back, so a new join takes the newest release. A line that cannot be done, such as one with a
wrong number, is a fault in `status`, and the campaign keeps what it has.

**The pins.** A program of a campaign can hold the sum of a kit file and refuse at another one. A row names the path, the program and what
it does, with a tab between them; a path with a slash at its end stands for the directory. A release that changes such a file waits for the
line `rest: KIT N`. A pinned file of `renewed` changes with every other one, so it holds each release. A way back passes the pins.

**Until a campaign has named its pins, the store looks for them.** With `search` in the join it reads the open programs in `places` ahead of each lay,
behind a `ready` that said yes, and asks `ready` once more behind the look. A hit is the first 12 signs of the old sum of a file that the
release changes. The release then waits, and `status` names the file, the program and the line. It goes on by `rest: KIT N`, or once the campaign has a
`KIT-STORE-PINS` of its own, also one without a row. The look leaves out what others may not read or enter, the names in `closed`, files over 1 MiB,
records, copies and drafts by the names of their directories, what nobody changed for 14 days, and a program with an ending of its own, such as `tool-1.2`. It ends at two minutes, and `status` says so where it did
not reach each program. It finds no sum in another form and no program on another host, so a list of the campaign is the better half.

`status` names the file that holds, the report has it in `words`, and this wait is no fault however long it lasts. Where the place or a file
of rows does not read, nothing is laid either. A campaign without a directory in that place stands in the report under `mute`. A lay that a
kill cut is taken back under a hold too, since half a lay is worse. A join without `tree` reads the word ahead of its checks alone, so a hold
that comes while they run stops the next release. While a hold keeps a release waiting, the store looks for no change of the campaign and makes no
revision. A build ahead of 0.3.18 knows no such word: a host that goes back to one takes the release
that the campaign left again.

### Whose file it is

A lay notes each file that it brings to a place where none stood. Every other file of a release stood in the campaign
already: `.kit/as-stands`, or a later release that takes in more of the campaign's own files as they are. **Those are the
campaign's, and no lay removes one.**

| The next release, or the one that a stop leads to, lacks a file | What happens to it |
|---|---|
| a lay of this store brought it | the lay removes it. Where the campaign changed it, the lay waits as for any such file |
| it stood there ahead of the kit | it is let go: it stays as it reads now, a change of the campaign's in it too |
| it stood there, and a lay changed it since | it gets its former bytes and permissions back, and is let go. Where the campaign changed it behind that lay, it stays as it reads. Permissions to read and write that the campaign changed stay too |

`status` names each file that the last lay let go. The store then reads them no more, and a later release that has one again
finds a file of the campaign's. A build ahead of 0.3.9 noted nothing of this, so behind its lays each file counts as one that
stood there: a stop leaves what that release brought, and `status` names it. A store that ran such a build in
between has lost the former bytes too. A stop never waits for a file that the stopped release lacks: the one that stands there
stays. `leave` and `remove` keep every file. Where one of the campaign's reads otherwise than ahead of the kit, its former text goes to the directory
`former` of the archive that `leave` makes, and the call names it. No text of a file goes there that is off the campaign's list,
that `forget-paths` took out, or that is closed to others, itself or by a directory above it below the join's `tree`. The
call names each such file whose former text goes.

**To take files out without a release,** such as those that the campaign's rules withhold, name them in a file, one path
below the join's `tree` on each line:

```sh
kit-store forget-paths CAMPAIGN KIT FILE
```

It writes the store's own record alone. From then on the store opens, lays and removes none of them, and no change of one is
shown. A later release that still has one is refused whole, so the publisher takes them out of it. A `leave` ends this, and so
does a store that goes back to a build ahead of 0.3.9.

### A directory that changes its name

A campaign can copy its kit to a new directory and go on there. A fixed `tree` would then lay each release into a directory that
nothing reads, with every check green. `tree_from` names a program of the join that prints the live directory. Each pass asks it.

- **A new answer counts once two passes in a row were given it.** Until then nothing is laid in either directory, and `status` says so.
- **The store takes the new directory in as it stands and writes no file there.** A file that reads as the release has it is the
  release's. Each other one is left out, and `status` names all of them. A closed file is not opened.
- **The former directory is let go** with each of its files as it reads then. What a file was ahead of the kit goes where a lay had
  changed it, and `status` names each such file. `kit-store changed` copies the open files that were left out for the
  publisher, and no revision takes one, since it can be an earlier form of the kit's own. What the campaign's last revision took
  out of the kit stays out.
- **A release on trial waits** while the campaign goes over, and for as long as one of its files is left out.
- **The next release** lays each file that was left out and is absent there or reads as an earlier release has it, since the
  campaign can have copied its kit from before the last one. A file that the campaign changed stays, and the release waits only
  where it changes that file itself.
- **Where the program fails** or names no directory without links, that is a fault, and nothing is laid until it does.

A standing join goes from `tree` to `tree_from` by a `setup` with the new file. The store then stays at the directory that it has
until the program names another.

### Two kits in one directory

Several kits can lay files in one directory, and each file has one kit. A release that would lay a file which another kit of the
host has is refused whole, and `status` names both. The first release of a new join is refused in the same way. Take the paths out
of one of the two: the kit that no longer has them lets them go, and the other one keeps them. Where two kits share a file since a
build ahead of 0.3.11, each goes on until one of them changes it.

## A campaign's own changes

`kit-store revise CAMPAIGN KIT` makes the campaign's changes a revision of the release it runs. With a tree
behind these words, that tree becomes the revision. With `revise_after_minutes` in the join the store does
this by itself.

The lay of a revision that was copied from the directory writes no file. What the campaign changes or takes back behind
the copy stays, and `status` names it as changed. With `revise_after_minutes` it becomes the next revision once the files
have rested again. A tree that was given by hand brings its files. Where the campaign has changed one of them, no file of
it is laid. The tree then waits, or, with `revise_after_minutes`, the directory as it stands becomes the next revision and
the channel keeps the given tree.

A revision passes the checks that the join names and those that the tree in use has a test for, and the campaign stays
on the last good one where it fails them.

**What `after` builds becomes a revision in the same pass.** With `revise_after_minutes` in the join, each file that reads otherwise
behind `after` than ahead of it, such as a program built from the new source, is taken in without a rest, and its checks run at once.
Any other change of the campaign goes on resting. A later release waits for these checks, and is then joined with the new programs.
A revision that fails them holds no later release, nor does one that ended three passes, one of a stopped release, or one that has not
ended its checks within an hour. Where the campaign holds the revision, `status` names that word for the later release too. A way back
treats these files like any other change of the campaign. The store cannot tell a file that a job of the campaign writes in the minutes
of `after` from one that `after` made.

A revision of release 1 that the campaign makes while release 2 is refused is one of release 1, and `status` calls it so. A
freeze lets it pass, and no trial counts a use of it for release 2. Once its own checks have ended, the host takes release 2
again, with the campaign's changes in it.

No release takes a revision away unseen. The store sends each revision to `revisions/` in the channel. The
publisher joins it into the next release and names its digest behind the words of `ship`. The name is the
publisher's word that the release holds the change.

A release that does not name the newest revision takes it along where the two change different files. The
store joins them path by path: a file that the campaign changed and the release left as it was stays the
campaign's, and every other file is the release's. It compares with the earlier revision that the release
names, or, where it names none, with the release that the revision is of. The joined tree is the campaign's
own first revision of the new release, and it passes the same checks as any other. Where both changed one
file, or one has a file where the other has a directory, the release waits, and `status` names the file. A
file in `renewed` is written anew in place of that.

**A release that waits for files of `renewed` alone has a call that ends the wait.** The campaign wrote its list anew in the directory and made no
revision since, so nothing joins the two. `status` names the call: `kit-store revise CAMPAIGN KIT`, by the campaign, once its files are at rest. The
release then comes with the campaign's own list. A check that reads the list reads that one.

For a kit that `tree` lays, the store tests the plain error alone: where a file of the release is as it
was ahead of the campaign's change, no file is laid and `status` names it. It cannot judge a joined text. A
wrong word there costs the campaign that change; the channel keeps the revision. To drop a change on purpose, the
campaign puts the earlier file back by its own hand.

## See what runs, and why

`kit-store status` prints one sentence for each campaign, and `kit-store fleet CHANNEL.json` prints
the last report of every host. `status --json` gives the same as data. `release` is the number of the release there. A
generation is the host's own count, which goes upward alone: a host that went back holds an earlier release under a later one.
The campaign's programs get `GENERATION` as 1,000 times the release, plus the number of the campaign's own revision.

**A wait of more than an hour is the publisher's fault,** since the store finds the moment of each lay by program. `fleet` puts
a line `FAULT of ours` behind the head's for each release that has waited so long in a campaign's directory, whatever it waits
for, and for each one that has stayed so long at a stage with hosts behind it, also where it has passed there and no `advance`
moved it on or a freeze holds it. The line has the start of the wait and the reason. Two things keep a wait out of it: a line that the
campaign owes, and a timed run of the campaign that holds the lay and says until when. The last words of
`ready` then have `hold-lay` and the hour, such as `hold-lay: a run of an hour until 23:00`. Where such a run ends and another
reason holds the lay on, the line counts from the start of the whole wait.

```text
sample editor: runs release N. release N+1 failed 3 times since TIME: ... no such table
sample editor: runs release N. release N+2 does not fit: it lacks the checks starts
fault since TIME in channel: editor: aws ended with exit status: 254: ...
```

**A process that started ahead of a lay runs its former program on,** and a unit that reads active does not show it. At each pass the store
compares the program of each such process with the file of the release that lies there, by the number of their bytes and, where that is the
same, by their sums. `status` and the report name the file, how many processes run a former form of it, and since when the first one does.
`former` in the row of the directory has the same as data:

```text
editor: processes still run a former form of a file of the kit, and each one keeps it until it starts anew: bin/seats in 1 since TIME
```

The line is no fault of the release, and the store ends and starts no process for it: a long job may end on the program that it began with. A
campaign that hands a service over reads the line behind the lay.

**Where no line stands, a former program can still run.** The store compares a built program that its own login started by its path in the
campaign's directory, while a file of the release that it may open lies at that path. These do not show:

- a script that a shell or `node` runs;
- a program that was copied elsewhere first, or that runs in a box with other paths;
- a program that is closed to others and that the store may not open, as it runs or as it lies there;
- one whose file is gone from the directory, or whose path is no UTF-8.

### A release that nobody answers lapses

A release can wait for one line of the campaign alone: its go, or a line `rest: KIT N` for a file of `pins` or one whose old sum a program of
the campaign holds. **Such a wait lapses three days after the first pass in which nothing else was lacking.** A pass that finds another
reason, such as a hold of the campaign, ends the count, and a later one begins it anew.

**A wait that somebody has to end at the campaign lapses the same way,** where nothing of the release is laid there:

| The lay waits for | The three days begin with |
|---|---|
| the two texts of a file that the campaign and the release both changed | the first pass that finds it |
| a `ready` that ends with `keeps REASON` or `never REASON` | the same |
| a `ready` that was killed, ran out of its time, or gave an output too long to read its last line | the same |
| a `ready` that fails with any other last line, which is the campaign's present work | the first pass behind a day of that work, or behind a day from its `later DATE` |

They are one count: one of these reasons that gives way to another one does not begin it anew. **A job that begins behind another reason has its own day
and the three behind it,** counted from the first pass that finds the job. Nothing lapses in that day. The count of the other reason goes on meanwhile, so
where that reason comes back behind its three days, the wait lapses with that pass. A `ready` that changes between the two has its end so. A line of the
campaign and one of these reasons are two counts, so a campaign that gives its go has three new days for its `ready`. **Such a wait lapses with the first pass
behind its hour that still finds it.** So a freeze, or a host that is down, lets none lapse meanwhile, and that time counts where the wait stands
behind it.

**These never lapse:** a hold and a harm of the campaign, which have [ends of their own](#the-campaigns-own-word); a word, a go file or a `ready` that speaks of a file that nobody can
read, since it can be a no; the way back of a stop; the campaign's own revision of the release that it has; and each fault of a program or of a release.

Behind the lapse:

- **The campaign stays on what it has.** Nothing is laid, so a file whose sum one of its programs holds stays as it is.
- **The same line still opens the release,** and `offers` goes on showing it. So does the end of each other wait. The next release of the kit has its
  own three days.
- **The trial goes on without this campaign.** Where another host has shown that the release is good, it goes on to the next stage. Where
  none has, `advance` sends it to one more host alone, of those that the next stage names. Where two channels have the same shipment on
  trial, that is one host for both of them: `advance` names the host of the other channel that it waits for, and waits until that one has said
  something, has been silent for three days, or has gone three days with no new use of the release. The line has the time at which each of
  these ends the wait. A report that lies there and does not read is no silence, however old the last whole one is, and neither is a file
  that is no whole report of that host. The wait ends with a report that reads, by `forget` or by `stop`, and the line says so to the keeper of
  the channel. A stray file under `hosts/` counts as such a report, and `forget` of its name ends the wait. The same holds for the record of a
  trial of the same tree that does not read, since nothing says then whether two channels have the same shipment. Where that record is gone
  for good, `advance` with the file of this channel alone ends the wait: it goes by the hosts of this channel, so read the word of the other
  channel's hosts first. Where no other host is left, the trial stays open and is nobody's fault.

`refusal.owes` in the report has the start of such a wait as `since` and its end as `lapses`. In the day of a job it has no `lapses`, and
`refusal.busy` is the beginning of the job. The fault in `status` counts its day from the start of the whole wait. A release that came by `--urgent` lapses
like each other one. The store at the host writes both, and the publisher reads them and counts nothing by itself. From its second day until it lapses,
`fleet` has a line `WAITS for the campaign's word` for a wait for a line. It is no `FAULT of ours`, since the campaign owes the line. Each other wait has
its line `FAULT of ours` until it lapses, with `until TIME at the latest`, and `until` in the list `late`. A go file that nobody can read stays a fault behind an hour, and no such wait lapses:
the campaign can have written its word there. A directory of the go that is absent holds no word, so the wait lapses. A wait that stood
before the host had build 0.3.34 gets its three days from the first pass of that build. So does each wait that a store up to 0.3.49 gave no
end: that of an urgent release, and each one of the table.

### The two keepers of a channel

**Two agents keep a channel, and no step of either waits for a person.** The session that runs the publisher is **the keeper of the channel**, or it
names another one. That one names **the second keeper**, a session of its own. The names stand in the work's record, and a session that ends
hands its role on there.

- **Each day both read the lines of `advance`, `gate` and `fleet`.** The keeper of the channel does what a line with its role says, and the second keeper does it
  where the keeper of the channel is absent.
- **A line of a direct release past its 24 hours has the hour of the next check,** and there they take turns: the first day behind that hour is the
  keeper's, the next one the second keeper's, and so on. So a check that one of them missed is made a day later by the other one.
- **A line on a freeze and one on a wait of the kind `unknown` have a role and an act and no hour.** One freeze can hold several kits for reasons of
  different age, and the head has one time for all of them.
- **A keeper sees to a line itself, or it starts an agent with that line as its task.** What the agent whom a line names first has not done by its hour is
  the keeper's from then on.
- **A line that names a host or the channel and no hour is the keeper's within a day,** such as one of the kind `channel` or `host`. So is a fault of
  `gate` that names no other role, such as a candidate that has waited for more than an hour.
- **A keeper opens no word of a campaign and lays nothing there.** Where a campaign holds a release off, the keeper hands the line to the agent that holds
  that campaign, or starts one, and that agent decides. The keeper's own acts are the calls of the publisher: `stop`, `forget`, `lift` and a later release.
  Against a harm it also calls `go-back` at the host of a campaign that the harm hits. That leads this one campaign back to an earlier release and no
  further, `ready` still names the moment, and the store's own release has none.
- **A check that nobody makes changes nothing.** It lifts no freeze and lays no release.

### What a release waits for

`fleet CHANNEL.json --json` gives each release on trial its `waits`, one for each host, and one `kind` for the whole release. The kind
says who ends the wait:

| `kind` | Who ends it | Needs somebody |
|---|---|---|
| `time` | the clock, more uses, the next pass, or the campaign's present work | no |
| `release` | the end of a later release that is on trial at the same host | no |
| `campaign` | the campaign's driver, by a word, a pin or a go | the driver |
| `publisher` | the publisher, by `lift`, by `stop`, by `--rest` or by a later release | the publisher |
| `channel` | the [keeper of the channel](#the-two-keepers-of-a-channel): a head or an archive does not arrive or does not read | yes, where it lasts |
| `host` | the agent that keeps the host, and behind a day the keeper of the channel: its report is absent, 20 minutes old, or does not read, or its disk did not take a copy, a check or a lay | yes, where it lasts |
| `unknown` | no rule fits the reason, or it has more than one end. The keeper of the channel reads the sentence and gives it to the one whom that names, and `fleet` has a line that says so | yes, for a look |
| `hand` | the agent that holds the campaign: it joins two changes of one file, or repairs a fault. A word of the campaign that nobody can read holds until the campaign opens its own file | yes |

The list goes from the kind that can wait longest to the one that needs attention first, and the release has the last kind of its waits
in this order. A release that waits for time at one host and for a hand at another is `hand`.

**`time` and `release` stand only where nothing else is known to hold the release.** Each of these takes their place:

| What the report or the head shows | `kind` |
|---|---|
| a fault of this kit or of the store, such as `own program` or `directory of CAMPAIGN/KIT` | `hand`, and `channel` for `channel for CAMPAIGN/KIT` |
| a word of the campaign that stays, also behind a later one with an hour | `campaign` |
| a release that the campaign's `ready` refuses with `never` | `publisher` |
| a word in a place that is closed to others, or a go file of which the host says that nobody reads it | `hand` |
| a count of uses that has not passed its highest value for 36 hours, also where the release began anew in between | `publisher` |
| a later release that has been ahead for three days and the longest `--rest` among all of them | `publisher` |
| a release that has passed and that no `advance` has moved for an hour, or for its `--rest` and ten minutes where that is longer | `publisher` |
| a later release whose own kind calls somebody, at any of its hosts | the kind of that one |
| any other `time` that has lasted a day, or 36 hours and the `--rest` for a release that was in use | `unknown` |

Where a timed hold or `later DATE` of a `ready` names an end within a week of its start, that last time counts from the end.

**An hour that has passed calls nobody by itself.** `late` says where it has: it is true for a release that `fleet` calls a `FAULT of ours`
at its stage, and the list `late` beside `trials` has each lay that `fleet` calls so, with its kind. One that is late with a calm kind is
slow: it ends by itself, or its kind changes at the bounds of this table. `since` in `trial` is the time since when the release is at its
stage.

**A program that reads the kind waits until it stands in two reads some minutes apart.** A host that passes just then can show a kind that
its next pass ends, such as `channel` for an archive that is late once.

```json
{"kit": "editor", "verdict": "waits", "kind": "hand", "why": ["host-a: ...", "host-b: ..."], "trial": {},
 "waits": [
  {"host": "host-a", "kind": "time", "why": "host-a: 3 of 5 uses since TIME", "since": "TIME"},
  {"host": "host-b", "kind": "hand", "why": "host-b: its files wait: the campaign and this release both changed ...", "since": "TIME"}]}
```

`since` is null where no start is known, and `host` is null for a wait of the whole channel, such as a freeze. A frozen release that has
passed has such a wait too. A release that nothing holds has the kind null and no waits, and so has one that failed, which `advance`
stops. `why` beside `verdict` has the reasons of that verdict. Where several campaigns of one host wait, one sentence behind the name of
that host has each of their reasons once, in the order of its report, and the wait is of the campaign that needs attention most. The list
`late` also has the lays of a release that is on trial no more.

A `lapsed` verdict means the offers at this stage have lapsed and a host in this channel has been chosen to try the release next. `advance` sends
the release there if the kit is free. If the only freeze covering the kit came from a `stop` with no way back, `advance` frees the kit and sends
the cure there. Any other freeze covering the kit keeps the release at this stage.

Each host puts the kind and its start into its report, as `kind` and `begun` of a trial, the last new use as `moved`, and the end that a
hold or a `ready` names as `until`. For a report by
a build ahead of 0.3.24 the publisher takes the kind from the sentence where that has one end alone, and `unknown` otherwise.
`outcome.json` of a candidate that waits in the inbox has a `kind` of the same list.

### What each campaign is owed

`kit-store owed EXPECTED CHANNEL.json` compares a list of the campaigns that should run with the head and the reports, and
changes nothing. It prints one line for each campaign and kit, with the state, its start and the reason. `--json` gives the
rows as data, and `fleet CHANNEL.json --json` the head with its `room`, each trial and each report.

`EXPECTED` has one line for each campaign and kit, with a tab between the fields and `-` for one that is not known. A line that
starts with `#` is a comment.

| Field | What it holds |
|---|---|
| `HOST` | the name that the host reports under |
| `CAMPAIGN` | the name in its join |
| `SINCE` | when the store was to have it, such as `2026-12-26T20:45Z` |
| `KIT` | `-` for a campaign whose kit has no name yet |
| `APPROVED` | the approved tree: `DIGEST:/absolute/path`, its digest alone or its absolute path alone. `-` approves the newest release that no stop took back |
| `APPROVED_AT` | when that tree was approved |
| when and why it ended | left out while the campaign runs |

A program that writes this file should write `DIGEST:/absolute/path`. It approves the exact tree that was read, and names the place
where the gate finds it. `owed` compares by the digest and leaves the path unread. A path alone approves what stands there at each
look, and each look reads the whole tree. A digest alone gives the gate no tree to hand in. `kit-store digest TREE`
prints the digest of a tree.

| State | What it says |
|---|---|
| `current` | the campaign runs the approved tree. The reason names a later release that was stopped |
| `on its way` | its release is shipped, and a stage or the next pass brings it |
| `waiting` | the campaign holds the lay for now, a freeze holds the kit, files were left out as the campaign went to a new directory, or an error of the disk at its host holds the release |
| `failed` | it failed here, was stopped, or meets a file that the campaign changed too |
| `owed` | the approved tree is later than the last release, no other row approves a later one, and no release in the channel can have it already. The first tree of a kit needs a `hand-in` by its helper |
| `not enrolled` | the store of the host has no join of it, or that store was removed |
| `unknown` | the last report is 20 minutes old or absent, the head has ended or a host has seen a later one, or the approved tree is not known to be the next one: it has no date, an earlier date than the last release, or a rival in another row |

**Who ends each of these, and by when.** The campaign runs on with what it has meanwhile, and no hour lays or stops anything.

- **`owed`: the next pass of `gate --expected`,** which hands the tree in. Where it cannot, each pass fails and says why, and the [keeper of the
  channel](#the-two-keepers-of-a-channel) sees to that within a day, or the second keeper where that one is absent. A first tree and a tree with a closed entry
  are first the work of the agent that made the tree, for a day.
- **`failed` and `not enrolled`: the agent that holds the campaign,** within a day. Behind that the keeper of the channel hands the
  row to that agent or starts one, and that agent decides. `gate` does nothing for these two.
- **`on its way` and `waiting`** end as [a release on trial](#what-a-release-waits-for) does.
- **`unknown`: the keeper of the channel reads `why`** within a day, or the second keeper where that one is absent.

A fresh report may settle an `unknown`, while a contract refusal may need a changed join or a compatible release. When
`owed` says that the campaign runs a later release than the approved one, it appends the text of the first matching host line if that text is
nonempty. The state remains `unknown`.

A campaign leaves the list by its last field alone. A `-` there counts as empty. `--before EARLIER` takes an earlier
`EXPECTED`: a line that is in it and gone from the present file stays in the list as `unknown`. A line of the same campaign and
kit at a new host takes the place of one lost line. Where an input does not read, the list keeps each row, ends with
`INCOMPLETE` and the reason, and the call fails.

A failed release is tried again after 1, 2, 4 minutes and so on up to an hour. Its successor is tried
at once. The logs of the last five tries stand in the join's store. `uses.jsonl` in the join's store holds one line for each start: the time,
the process, the release and, where the campaign's own program started, the reason.

### The campaign's go and the list of offers

A campaign that decides itself when a release comes in has a `go` in its join. The agent that drives the campaign reads the offer and writes
the go file, or a program of the campaign does. No person writes it. Each release waits until the go file has
one of these as a whole line:

| Line | Opens |
|---|---|
| `KIT release N` | this release of this kit |
| `release N` | the same, where one kit alone reads the file |
| `all` | each release that waited when the file was last written |

- **What waits.** `status` and `fleet` say `KIT release N waits for the campaign's go in FILE since TIME`, what a file that stands
  lacks, and when the wait lapses. The host counts this wait as no fault, and it changes nothing in the campaign.
- **It lapses after three days** (below).
- **One go, one lay.** A second line for the same kit does not count. The store then calls the file `KIT-STORE-USED-KIT-release-N-TIME`. Where another kit still waits for a line
  in it, the file keeps its name until that one is laid. A lay that failed asks for a new go and says how it ended. One that a
  change of the campaign stopped goes on with the same go.
- **A go file** has at most 64 KiB. The store reads none of a longer one.
- **`ready`** is asked behind the go. The go stays good while `ready` holds a lay up, for as long as `go_minutes` allows: a driver
  who holds his work for a while holds it no longer behind that.
- **An urgent release** waits for the go too, and its offer lapses like each other one.
- **No go is needed** for a stop, for an earlier release, for the campaign's own revision, and for a lay that changes no file. A
  release that was laid by a go comes back without one where a later one fails.
- **A build ahead of 0.3.5 knows no go.** The join lays a `ready` of its own around the campaign's, and that one refuses each lay of
  such a build.

`kit-store offers CAMPAIGN` on the host prints one line for each release that waits: the text of its `ship`, how many files it
changes and where, the two fields of `offer`, the command that writes the go, and the release that stands now. A kit of the whole
host is in the list of the campaign whose name the directory of its go file has. Where a release was stopped, one more line says
so, with the time, the reason and the release that the campaign has now, until the campaign takes a later one.

To put an offer into that list:

1. Build the kit's tree and prove it on a made campaign. Its files are those that the lay may write, and no others.
2. The first time, write a join with `tree`, `go`, `offer`, a check, and `after` where the campaign has a test for it.
3. The first time, make release 1 of the files as they stand, so that its lay changes nothing and asks nobody.
4. The first time, enroll the join with `kit-store join JOIN.json` on the host.
5. Run `kit-store ship CHANNEL.json KEY KIT CONTRACT TREE CHECKS 'WHAT IT CURES'`. That last text is what the driver reads, so
   write the fault and the cure, and no name of a build.
6. Look with `kit-store offers CAMPAIGN` on the host a few minutes later, and write no letter of your own.
7. A later release of the same kit takes the place of one that still waits. Where the later one is stopped, the earlier one
   is in the list again.
8. `kit-store stop CHANNEL.json KEY KIT N WHY` takes the offer of release N out of the list, or the
   release back where it was laid.

### What a release changes

Where the join names `diff`, the store writes one patch there for each release that it compares, at mode 0644. The patch of a lay is
`CAMPAIGN.KIT.release-N.patch`, or `CAMPAIGN.KIT.release-N-revision-R.patch` where the lay brings a revision. A release that waits for its
publisher has the first name in each case. The store writes the patch ahead of the lay. `ready` and `after` get its path in `DIFF`, so a notice of
`after` can show the changed words and not the names alone. The store looks for the file ahead of each of these calls, and leaves `DIFF` unset where
it finds none. A release can also wait: where `ready` fails, where the campaign changed a file that the release changes too, or where it does not
name the campaign's own revision. `status` then names the patch. A later lay attempt reuses the saved patch path if its existence check succeeds.
Otherwise it tries to write the patch again. The patch stays behind the lay, and the campaign may delete it. `status` can name a deleted patch as
long as the release waits. A failed patch write leaves `DIFF` unset and lets the lay proceed. `status` reports that failure unless another fault of
the lay takes precedence.

- The first lay has none, since the directory holds no release before it. A revision that `revise` copied from the directory has none either.
- It goes from the release that the campaign's directory holds, or from the campaign's revision, to the one that comes.
  `patch -p1` over the text files of the first gives those of the second.
- A file that is no text, such as a built program, has one line with its two digests.
- A file that the campaign closed to others has its name and no text. That covers each file that its login made at umask 077.
- Where the campaign has an entry of a name that its release leaves out, the patch counts it and does not name it.
- The store reads its own copies of the two releases. It opens no file of the campaign for this.

### The files that the store may open

A campaign that holds files which nobody else may read gives the store a list of the others. The join copies the list, so a new
list takes another `join`.

- A release that holds a file which stands in the campaign and is off the list is refused. Nothing of it is laid. The refusal
  says how many such files there are and names none, and it counts as a failure of a release on trial.
- The store opens no file off the list: for no lay, no look at the campaign's changes, no revision and no patch. It reads the
  kind of an entry alone. `revise` with a tree that holds such a file is refused, since a revision goes to the channel.
- A path that the campaign lacks comes in. From then on the store opens that file, although the list lacks it. To close it later,
  take the reading bits of others away, as without a list.
- The list can lack a file that an earlier release brought. That file stays as it is: a release without it removes nothing, and a
  stop that brings the earlier release back leaves it. `status` counts such files.
- `status` says how many files the list has.

A build ahead of 0.3.4 reads no list. A store that goes back to one opens each file of a release again, and its next lay
forgets which files came in off the list. Behind a return to this build each of these counts as closed, so put them on the
list ahead of the next release.

Files below `.kit/` are for the store: no lay takes them. `status` names those of the last release that passed, all but
`.kit/as-stands` and `.kit/ready`.

## Cleanup

Each pass removes the releases that nothing needs. A release stays while one of these holds:

- a record names it: the release in use, the one before it, the target, the last one delivered, or the one that the
  campaign's directory holds;
- a job that started from it runs, or a child of that job;
- a process of the login refers to its path, by its program, an open file, its words or its environment. A process that does not answer within
  three seconds keeps each release here until the next pass, since nobody then knows what it reads. The self-test of a new program of the
  store passes over what such a process keeps;
- it ran here on trial, and a stop of a later one can lead back to it;
- it became unneeded less than seven days ago and is one of the last eight that did, or one of the last two.

`status` names each tree that stays, with its reason.

The last eight bound the disk: each revision of a campaign is a whole tree. They do not count a release that ran here on
trial, since each stop leads back by one of them, and none of those may be missing. All of these go into the count once the release in use
stands and no later one waits here. Where the campaign changed a file on one of them, they stay until the next release comes, since a `stop` of the
one in use takes that change along. They do not count for a join with
`links`, whose trees all stay for the seven days, nor for one that was left with `links` and stands again
without them, for seven days behind that leave.

A pass that ends inside the copy of a release leaves that copy unfinished under `releases/` or `registry/`,
beside the finished ones. It is no release: no record names it and no start takes it. A cleanup removes it
once it is more than a day old. An unfinished copy that a killed repair left under `fresh/` stays.

A pass that is killed inside a write leaves the new file beside its record, under a name such as `.state.json.new-4711`. The
number is that of the process, and the next pass removes the file once that process is gone. `remove` does so too, and it
names each entry that keeps the directory.

Each join has a store of its own. Where a record of one does not read, the cleanup removes nothing there
and says which.

## The store's own updates

The store's program is a kit of the host, under the name `kit-store`. A new build must first take a made
campaign through the whole cycle on that host. It does so twice: by its own test, and by the test of the
program in use, whose starts and passes then go through the new build. It must also read the host's records
as the program in use does. It then runs the next pass. If
that pass fails, a second unit returns to the previous program and that build is not taken again.

Behind its first pass that ended well, a new program brings the store's units to its own form, and its test of the
next build too. No pass stops for that. The second line of each unit holds the SHA-256 of the lines below it. A unit
that reads otherwise was changed by hand: `status` names it, and it stays until a `setup` lays it anew. Where an
earlier build takes the program's place again, it finds its own units ahead of its first pass.

An update leaves what follows as `setup` or `join` wrote it. Each later build has to work with it.

| What | What renews it |
|---|---|
| `config.json`: the channel, the least serial, how long and how many releases stay | `setup`. A change of the publisher's key renews the key alone |
| the search path in the unit, with the place where `setup` found `aws` | `setup` |
| a campaign's scripts and the drop-in of its unit | `setup` or `join` with its file |
| the launcher in the place of a campaign's program | `leave`, and then `join` |
| `bin/kit-store-first`, the program that the first `setup` laid | a `setup` by a later build, where the program in use cannot read the head (below), and `remove`, whose second call starts from it |

### Builds of different age

Hosts run different builds of the store for days, so each build meets files that a later one wrote.

- **A field that a build does not know** is no fault in the head, in the signed record of a release or of a change of the
  key, in `config.json`, in a report or in `state.json`. The build passes over it. In `CHANNEL.json` it stays a fault,
  since that file is written by hand, and its writer hears of a slip that way.
- **A field that an earlier build must not pass over** comes with `needs`, the number of the head's form. A build that
  reads a lower form takes the store's own next release from that head and no other. It lays no release that waits,
  since a stop or a freeze can stand in what it does not read, and it goes on so without the channel. `status` says so.
  Each form has to keep `serial`, `at`, `expires`, `source`, `frozen` and the row of `kit-store` as they are.
- **A `ready` that asks `kit-store holds`** gets no answer from a build ahead of 0.3.20 and so holds each lay, a way back too. Set such a join up
  with its former `ready` ahead of a host's way back to one. The same build refuses a join with `search` or `ends`.
- **A build that does not know the word `never` of a `ready`** takes it for any other last line. The release stays out there all the same. A way back
  keeps its turn ahead of each later release, and behind a day `status` calls that wait a fault. The `fleet` of a later build gives that wait the kind
  `publisher` all the same.
- **The publisher's program** signs no head over one with a field that it does not know, since that field would be lost.
  A `freeze` without the channel is refused so too. A release that a `stop` signs again keeps each such field.
- **A gate that goes back to a build without the wait for a join,** such as 0.3.21, looks at each waiting candidate anew. One without
  `--stages` goes to `*` where the call has one channel, so each host that joins takes it at once. With several channels it is refused. So take such
  candidates out of the inbox first. What that build refused stays refused under a later one, so hand it in again.
- **The builds up to release 18 refuse a head with any new field**, their own next release with it. So a new field waits
  until the report of every host has `form`. A host that was away meanwhile needs a `setup`.

`kit-store version` prints the number that orders the builds. `kit-store/build.sh OUT [COMMIT]` makes each program that ships, from a
commit on the first-parent line of `main`. It sets the version to `0.3.N`, where N counts the commits on that line up to and with that
commit. Each new merge raises N by one, and nobody edits it. It takes the toolchain that
the commit names, and passes none of the caller's settings to it but those of a proxy and of the certificates. Two builds of one commit have one
SHA-256 where the machines have the same C compiler and linker. A build with `KIT_STORE_VERSION` unset, as `cargo` alone makes it, says 0.3.100. No release has
that version. The program that `setup` laid stays
until the channel has a release for this host with the same number or a higher one. Its host holds the stage of an
earlier build, and `fleet` says why. A `setup` leaves the program of a standing store in place, with one exception: a
later build replaces one that cannot read the channel's head.

## Where it stands

`~/.local/share/systemd/kit-store`, at mode 0700. An agent that can write there can change what other jobs
start, so a campaign's sandbox shows this place read-only or not at all. `--top DIR` sets another place,
whose last name is also the name of its units.

`kit-store/rehearse.sh PROGRAM` takes the whole life of a store through a real login of systemd, and
`kit-store/rehearse-stages.sh PROGRAM` a good release, a bad one, a freeze, an urgent fix and its stop through five hosts.
`kit-store/rehearse-rotation.sh PROGRAM` changes the key on five hosts, on a plan and behind a theft.
`kit-store/rehearse-direct.sh PROGRAM [EARLIER]` installs, activates and stops a release of a component on five hosts, by their own timers.
`kit-store/rehearse-loss.sh PROGRAM` loses the key with its machine and ends with a new release on five hosts.
`kit-store/drill.sh setup` runs these last two each day.
`kit-store/rehearse-gate.sh PROGRAM` hands two trees in and lets two timers bring them to five hosts, with a kill of the gate between.
`kit-store/rehearse-units.sh PROGRAM EARLIER` takes a store of an earlier build to this one and back, and kills a lay
under each.
[The trust boundary](../docs/TRUST.md) says what a holder of the key or a writer of the channel can do.
