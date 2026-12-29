## 2026-12-29: A communication component has one final release, and its activation is a second word

**Decision:** `ship --direct` gives a named communication component one final signed release. Each host with the kit installs it at its next pass
under its usual local checks, and nothing runs it. `activate` then lets it stand, and each host takes it as any release that stands. There is no
first host, no trial, no count of uses and no urgent entry. Every other kit keeps its stages, its urgent road and its gate.

A communication component is a kit that sends, presents, accepts or refuses the factory's messages between sessions, with the launchers that
start it. A kit becomes one by its first `ship --direct` and stays one: `gate`, and `ship` without that word, refuse it from then on. The store's own
program stays outside, since a broken reader takes no repair by the road that it broke.

**The four words**

| Word | What the signed head says | What a host does |
|---|---|---|
| `ship --direct` | release N is installed, until a time | gets the tree, runs the checks, keeps it beside what runs, and reports that |
| `activate` | release N stands | takes it from its own disk as each release that stands: every file or none, with `ready`, the holds and `after` |
| `stop N`, ahead of that | nothing is installed | removes its copy |
| `stop N`, behind that | the release ahead of it stands again | goes back with the campaign's changes since, as from [any release that stood](493-a-stop-of-a-release-that-stands.md) |

`ship --direct` and `activate` take [the check by two roles](493-the-two-role-check.md) on their exact text, and `stop` waits for nobody. A freeze
holds the first two and lets a `stop` pass. A call that fails is in force neither then nor by a later call of another act: the channel gets the head
first, and the publisher's own copy follows.

**The manifest,** `communication/KIT/N.json`, is signed like each release, and the head names it by its SHA-256. So an old one that somebody lays
back counts for nothing. It binds the tree, the contract, the checks and the files, and what the author says:

| Field | What it says |
|---|---|
| `speaks`, `hears` | the version of the messages that it sends, and the first and last one that it accepts |
| `with` | the other components that it exchanges messages with |
| `state` | the forms of the stored state that it reads, and the one that it writes |
| `recovery` | the release that stands, which is the way back, with the same three for it |
| `place`, `launchers`, `sites` | where its files lie, what starts it, and each launcher outside the store with its SHA-256 |
| `targets` | the hosts and campaigns that it is meant for, and the digest of the inventory that named them |
| `build`, `author` | what a running process of it reports, and the role that activates or stops it |
| `running` | for one that no launcher of the store starts: where its processes leave their receipts |

**A release and the one ahead of it understand each other, both ways.** The program refuses a release that does not hear what the present one sends,
one that sends what the present one does not hear, and one that writes state which the present one does not read. So a new version of the
messages takes two releases: one that hears both and sends the earlier one, then one that sends the later one. From that follows:

- Hosts can take a release at different moments, and a host that holds or lags still understands the others. Nobody loses work by the switch.
- A `stop` leads to a release that reads what the later one has sent and written, right behind the activation and behind the first new write.
- Two components need no common switch. `activate` compares each one with what stands of the others in `with`, and with the way back of that. It
  refuses where nothing says what another one hears.
- A component can be in more than one channel. Each call acts on the first channel that it names, and compares with what stands in each other one.
- A second `stop` behind the first one meets what both releases left. The head keeps the versions that a stopped release sent and the forms that it
  wrote. A `stop` leads to no release that does not understand one of them. It freezes the kit then and ends with status 1, and a cure goes by `ship
  --direct` behind a `lift` with the name of the kit. The next activation drops the forms that its release does not read, and its text names each of
  them to both roles.

**An installed release is a tree that no record names.** The host reads the manifest by the SHA-256 of the head, gets the tree into the place where it
looks for each release ahead of the channel, and runs the checks of the join and of the release there. Then it says so in its report, for each
campaign with the kit, and does nothing more. So what runs, its count of uses and its way back stay as they are, and an earlier build of the store
cleans the tree away behind its usual time. The host tries a failed install again behind growing waits of 1 to 60 minutes. A hold of the campaign and
a freeze wait ahead of the install too, since the checks run programs of the release.

**The store grants no work and bars none.** Which release a host has is one question, and who may take live work is another. The authority of the
route answers the second one, at each claim, by the build and the version that the worker reports. `kit-store effective` answers the first one: what is
published, installed, selected, loaded and used at one host are five observations, and one that nobody made is unknown. A host that has read no head
for 20 minutes does not know which release is active, since a `stop` can have come since.

**One owner for each file.** `ship --direct` refuses a file or a launcher that the installed release of another component has. A host refuses a file of
another kit of its own, as for each release.

**What an earlier build does.** The row of the kit gets one new field, `direct`, and `stands` and `latest.json` stay as they are until the activation. A
build with `form` in its report passes over the field. It installs nothing ahead, and it takes the release when it stands. `ship --direct` asks the
author to name each such host in `--fence "HOST WHY"`, and so for a host without a report, since nobody knows then whether the release fits there. The
builds up to release 18 refuse a head with any new field, so it refuses while a report of the last 72 hours comes from one. An earlier publisher signs
nothing over such a head. `rotate --stolen` alone does, and it can drop the field.

**No state waits for ever, and none waits for a person**

| State | It ends by itself | Who ends it sooner, and by what | Who hears of it then |
|---|---|---|---|
| A release is installed and not active | 24 hours behind its `ship`. `advance` takes it out of the head, also under a freeze, and nothing that ran has changed | its author, by `activate` or `stop` | the keeper of the channel, by the log of `advance` and by `fleet` |
| A target has no reader or sends no report | once its report shows the reader. No release waits for it | whoever keeps the host repairs it, within 24 hours of the `ship` or of the `activate` | the keeper of the channel, whom `advance` names behind that time. He calls `forget` for a host that is gone, and names its hand for one that reports |
| A target reports and has not installed the release | an hour behind the `ship`. `activate` goes through without it from then on and names it | whoever keeps the host, by the reason in its report | the author, who ships a cure |
| A host does not take the active release | with what holds it: a word of the campaign ends by its own hour, a changed file by its next revision | whoever the kind of the wait in `fleet` names | the one who watches the activation at 15 minutes, one hour and 24 hours, and then the author, who can `stop` |
| A campaign keeps a stopped release | with what holds it | whoever the reason names, or `go-back` at the host | `advance` names it until none is left |
| A call was cut off | it is in force whole or not at all, by the last write to the head. `fleet` says which | the same call again | the caller |

**`activate` asks for four things:** nothing froze the kit, the way back in the manifest is what stands and a `stop` would lead there, both
archives are in the channel, and each host with the kit has installed the release. It names each campaign that something holds and does not wait for
one. The hosts are no part of the text that both roles see, since each report would change it. Behind it, `advance` and `fleet` say where the next
start gets the release, where a live process runs it and where work has ended on it, for the first day, and name each host that lacks it until
none does.

**From the first active release on, a launcher of the component starts a release of the store or nothing.** What the campaign had ahead of the store
speaks other messages than its peers. The host closes its launchers in the pass that takes the release, and a later `stop` leaves them closed, since
the way back is a release too. A start that gets none ends with status 127, says why, and stands in `status`. A launcher that somebody changed stays as
it is. `effective` ends at 1 there, and `advance` names it. `leave` puts the campaign's former program into its records and nothing in its place. A
`leave` by a build ahead of this one brings that program back.

**What is built:** all of the above, and [`enroll`](493-the-way-to-the-new-reader.md) for a new kit on a host that stands. A file of a larger kit cannot
become a component by itself: no lay hands a path from one kit to another. So such a kit is the component as a whole.

**What this changes**

| Rule | For a communication component |
|---|---|
| `254-stages-and-freeze.md`, "`ship` starts a release at one host" | it starts at every host, and nothing runs it |
| `254-urgent-road.md`, "any other release begins at exactly one host" | the same |
| `254-the-kit-store.md`, "the campaign's own program where the store cannot give one" | its launchers start nothing then, and say why |
| `docs/TRUST.md`, "It runs at one host first" and "Under a signed head a release reaches one host first" | the two roles and the checks of each host stand in the place of the first host |

**Reason:** a message has two ends. A staged release and an urgent one both go on trial, and a count of uses asks each host to work before the release
stands, so one quiet host holds the others. A host already takes a release at once and with no trial where the head says that it stands. So the class
needs no second way to run a release or to take it back. It adds what has to be known ahead of that word.

**Not taken:** a number in the head that says which release may take work. An old or fenced host never reads the head that bars it, and a campaign that
holds would lose its work. A switch of several components in one head was not taken either: its `stop` would have to find the last whole set, and the
rule above keeps each pair whole at every moment.

**The price:** a bad release of this class reaches every host within minutes of its activation. The two roles, a rehearsal with the builds of today, the
checks of each host and an install that changes nothing stand ahead of it. A new version of the messages takes two releases. What an author says of
his versions is his word, and the two roles have to try it.

**What would change it:** a component whose fault shows at real work alone, which no check on made hosts can find. That one goes by the stages.
