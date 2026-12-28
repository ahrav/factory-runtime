## 2026-12-28: A communication component has one final release, and its activation is a second word

**Decision:** `ship --direct` gives a named communication component one final signed release. Each host that has the kit, and whose store reads
this class, installs it at its next pass under its usual local checks. It has no stages, no trial, no count of uses and no urgent entry.
`activate` says later, in a signed head of its own, which release may take work. Every other kit keeps its stages, its urgent road and its
gate.

**What the class covers**

- **A communication component is a kit that sends, presents, accepts or refuses the factory's messages between sessions,** with the launchers
  that start it. A kit enters the class by its first `ship --direct` and stays in it: `gate`, and `ship` without that word, refuse it from then
  on. A release of it that is on trial then goes on, and the activation ends it, as a later release that stands does.
- **The store's own program stays outside,** since a broken reader takes no repair by the road that it broke. A kit whose tree holds
  anything else stays outside too. It gives the file to a component of its own, by `takes` below.
- **A launcher outside the store is a named target of the same manifest,** with the SHA-256 that it has to read. The store lays none of these.

**The manifest and its signatures**

The manifest is an object of its own, `communication/KIT/N.json`, with a version of its own: `form`, now 1. The channel's key signs it, as it
signs the head and the record of each release. The head names the SHA-256 of its text, so a manifest counts only while the head in force names
it, and an old one that somebody lays back counts for nothing. `rotate` signs it again with the releases.

| Field | What it says |
|---|---|
| `source`, `kit`, `release`, `digest`, `contract`, `checks` | the channel, the number, the exact tree, and what each host tests it by |
| `speaks`, `hears` | the version of the messages that it sends, and the first and last one that it accepts |
| `with` | each other component that it needs, and the least version which that one has to speak |
| `state` | the first and last form of the stored state that it reads, and the one that it writes |
| `recovery` | the earlier release of this kit that takes over at a stop, with its digest, or `none` with the reason |
| `files`, `launchers`, `takes` | each path and launcher that it owns, and the paths that it takes over from another kit, by that kit's name |
| `targets`, `sites` | the hosts and campaigns that it is meant for, the digest of the inventory that named them, and the launchers outside the store |
| `build` | what a running process of this release reports as its own build |
| `author`, `looked` | who made the change, and both results of [the two-role check](493-the-two-role-check.md) |

`ship --direct` refuses where a result of the check is missing, failed, by the author, twice by one hand, or for another text. Each host
asks the same again. A manifest with a field or a form that a build does not know holds this kit at that host, and `status` says so.

**One owner for each file**

- `ship --direct` refuses a path or a launcher that the manifest in force of another component has.
- A path in `takes` leaves the named kit in the step that activates this release. That kit lets it go as `forget-paths` does, and a later
  release of it with this path is refused ahead of its upload.
- A host refuses a path that another kit of this store has, as today. It also refuses one that another store of the login has: the stores of
  one login keep one list of the paths of this class, with the store and the channel of each.

**What a host does**

1. **It installs.** It reads the manifest and the archive, and runs the checks of the join and of the release. The tree goes to a place of its
   own beside the store's releases. No file of the campaign, no launcher and no link changes, and no record that an earlier build reads as a
   release.
2. **It reports** the manifest that it has, how the checks ended, whether the recovery is here, and what holds it up.
3. **It selects** the release once the head names it as active. From here on all goes as with each release: the checks, a lay of every file or
   of none, and `after`. The tree comes from its own disk, so a channel that does not answer then holds nothing up.

**The local checks that hold it**

| Check | At the install | At the activation |
|---|---|---|
| a file that the campaign changed too | no effect | the lay waits whole, and `status` names the file |
| `KIT-STORE-HOLD`, a timed hold | no check runs | nothing is laid |
| `ready`, the pins, the list of open files, a closed file | no effect | as for each release |
| a freeze of the channel | nothing new | nothing new; the way back passes |
| an ended head, or one below the greatest serial seen | nothing new | nothing new |

A join with a `go` holds the release until it is renewed without one. The condition belongs in `ready`, which a program answers.

**The floor**

- **The reader.** A host reports the greatest manifest form that it reads. A report without that word comes from an earlier build.
- **The messages.** `activate` refuses a set of components where one speaks a version that its partner does not hear, or where a component of
  `with` is not active. It takes several kits in one call, and one signed head then switches all of them.
- **The least version that may take work** stands in the head for each component. `activate --least N` raises it, and nothing lowers it.

**The activation**

`activate CHANNEL.json KEY KIT=N ...` signs where all of this holds, and names each thing that does not:

- the two-role check passed on this activation: the exact manifests and the next turn. The two roles can look at it together with the
  manifest, since the fences below are facts of the reports and need no new result;
- no freeze covers the kits, and none of the releases is stopped or withdrawn;
- each target has reported within 20 minutes that it holds this manifest, that the checks passed and that the recovery is here;
- each target without such a report is named in `--fence "HOST ..."` with the reason. It takes the release by itself once it can.

Each activation has a number, the `turn`, which goes upward alone. The program that hands out work asks for the turn and the version of a worker
ahead of each assignment, and a process with other bytes, an earlier turn or none known gets no next one. So files can arrive at the hosts at
different moments, and the right to take work changes at that question.

**No way back to an unguarded program**

A launcher of today starts the campaign's own program where the store gives none. It does so in two places: `--else` of `run`, and its own last
lines where the store's program does not start. For this class both go. A new join says `"fallback": "none"`, and a kit that enters the class
gets new launchers in the step that activates it. A start without a selected release ends with status 127 and says why. `leave` moves the
campaign's earlier program into the archive of that campaign and puts none in its place.

**How an earlier build fails safely**

- **It never sees the release as one to take.** The row of the kit gets one new field, `direct`. `stands`, `staged` and `latest.json` never name
  a direct release. A build whose report has `form` passes over the field and keeps the release that it runs.
- **It does not know that it lacks something, so the publisher says it.** `fleet` names each host with the kit whose report lacks the reader's
  form, and `activate` asks for its fence.
- **It refuses the join.** `fallback` is a field that it does not know, so no launcher of this class comes under it.
- **An earlier publisher signs nothing over such a head,** no `stop` and no `freeze` either. So each machine that can publish gets the new
  program first. [The way there](493-the-way-to-the-new-reader.md) has the order.
- **A host that goes back to an earlier build keeps what is selected.** An installed tree lies where that build does not look, so it lays none.
- **A build up to release 18 refuses a head with any new field.** `ship --direct` refuses while a report of the last 72 hours has no `form`.
- The head's `needs` stays as it is, since it would hold every other kit at each earlier host too.

**How it is reversed**

`stop CHANNEL.json KEY KIT N WHY` works at once. It asks for no check, and a freeze lets it pass.

| When | What `stop` does |
|---|---|
| ahead of the activation | the head names the release no more, and each host removes its installed tree. What runs did not change |
| behind it, where the recovery reads each form that an active release writes | the same signed head makes the recovery active under the next turn. Each host goes back as from any stop, with the campaign's changes since |
| behind it, where the recovery does not read that form | the component stops where all can see it: launchers start nothing, the turn ends, and no assignment goes out. The way on is a later release that reads the state |

- **The state counts as written from the activation on,** since the store sees no write. The head keeps the greatest form that any active release
  writes. So one rule holds right behind the activation and behind the first write.
- **A fault at a host reverses nothing by itself.** It stands in the report, and `stop` is a word that somebody gives.
- **The store touches no state.** Identities, holds, deadlines and open effects stay with their owner, and the recovery reads them.
- A campaign's own `back:` leads to a release that reads that form, and to none other. The host then holds an earlier turn and gets no work.

**A publisher that ends in the middle**

| Where | What is in force | The way on |
|---|---|---|
| ahead of the head of `ship --direct` | what was. The archive and the manifest are objects that no head names | the same call again |
| between the install and the activation | what was, for as long as it takes | `activate` or `stop` |
| ahead of the head of `activate` | what was | the same call again |
| behind it | the new turn, at each host that reads the head | `rotate --lost` goes on with the row as it stands |

**What each stage says**

`fleet --json`, and `kit-store effective CAMPAIGN KIT --json` on a host, give five facts apart, each with its time, and `unknown` where nobody saw
it: published, installed, selected, loaded by a running process, and used by a real transaction. The store knows the first three. A process
says the fourth, by its build and its start time. The fifth is the count of the join's `used`. A host without work can be ready and unused.

**Reason:** a message has two ends. A staged release and an urgent one both go on trial, and for that time two forms of one message meet. The
count of uses asks each host to work before the release stands, so a quiet host holds the others. The owner's order of 28 December
2026 asks for one final release for this class, with the activation apart from it. A host already takes a release at once where the head says
that it stands. So the class changes what the publisher signs, and adds what a host has to know ahead of it.

**The price**

- **A bad release of this class reaches every compatible host within minutes.** No first host stands ahead of them. What limits it is the
  two-role check on the exact tree, a rehearsal on made hosts with the build of today beside the new one, the checks of each host, and an
  install that changes nothing which runs.
- The two results are records. Under one login each role can read the key, as docs/TRUST.md says of the gate.
- Readiness goes by the hosts' reports, which nobody signs.
- Where a component is files alone, the store cannot keep a process from starting on them behind a `stop`. The question ahead of each
  assignment does.

**What would change it:** a login of its own for each of the two roles, whose results then carry a key of their own. Or a component whose fault
shows at real work alone, which no check on made hosts can find. That one goes by the stages.
