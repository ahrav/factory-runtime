## 2026-12-29: A communication component has one final release, and its activation is a second word

**Decision:** `ship --direct` gives a named communication component one final signed release. Each host with the kit installs it at its next pass
under its usual local checks, and nothing runs it. `activate` then lets it stand, and each host takes it as any release that stands. There is no
first host, no trial, no count of uses and no urgent entry. Every other kit keeps its stages, its urgent road and its gate.

A communication component is a kit that sends, presents, accepts or refuses the factory's messages between sessions, with the launchers that start it.
A kit becomes one by its first `ship --direct`: `gate`, and `ship` without that word, refuse it from then on. It stays one from its first activation
on, also behind a head that was lost. Where that first release ends ahead of its `activate`, nothing of it is left in the head, and the kit goes by
its stages again. The store's own program stays outside, since a broken reader takes no repair by the road that it broke.

**The four words**

| Word | What the signed head says | What a host does |
|---|---|---|
| `ship --direct` | release N is installed, until a time | gets the tree, runs the checks, keeps it beside what runs, and reports that |
| `activate` | release N stands | takes it from its own disk as each release that stands: every file or none, with `ready`, the holds and `after` |
| `stop N`, ahead of that | nothing is installed | removes its copy |
| `stop N`, behind that | the release ahead of it stands again | goes back with the campaign's changes since, as from [any release that stood](493-a-stop-of-a-release-that-stands.md) |

`ship --direct` and `activate` take [the check by two roles](493-the-two-role-check.md) on their exact text, and `stop` waits for nobody. A freeze
holds the first two and lets a `stop` pass. A call that ends with status 1 is in force neither then nor by a later call of another act: the channel
gets the head first, and the publisher's own copy follows. Where that copy, or `latest.json` behind it, is not written, the call ends with status 3
and says that the release is in force. The same call writes what is open. Where the answer to the write of the head is lost, the call reads the head
again. Where that does not read either, status 1 says that nobody knows, and the same call again tells.

**The manifest,** `communication/KIT/N.json`, is signed like each release, and the head names it by its SHA-256. So an old one that somebody lays
back counts for nothing. The publisher keeps each text beside his copy of the head and lays one again that the channel lost. It binds the tree, the
contract, the checks and the files, and what the author says:

| Field | What it says |
|---|---|
| `speaks`, `hears` | the version of the messages that it sends, and the first and last one that it accepts |
| `with` | the other components that it exchanges messages with. One that names this kit there counts too, where this kit does not name it |
| `state` | the forms of the stored state that it reads, and the one that it writes |
| `recovery` | the release that stands, which is the way back, with its versions and forms, its `build` and its `running` |
| `place`, `launchers` | where its files lie, and what starts it |
| `sites` | each launcher outside the store with its SHA-256. Nothing compares these with a host yet, so a release that names one is refused |
| `targets` | the hosts and campaigns that it is meant for, and the digest of the inventory that named them |
| `build`, `author` | what a running process of it reports, which no other release of the kit has, and the role that activates or stops it |
| `running` | for one that no launcher of the store starts: where its processes leave their receipts |

**A release and the one ahead of it understand each other, both ways.** The program refuses a release that does not hear what the present one sends,
one that sends what the present one does not hear, and one that writes state which the present one does not read. So a new version of the
messages takes two releases: one that hears both and sends the earlier one, then one that sends the later one. With more than one channel it takes
three. A `stop` in the other channel leads to the way back there, so that one has to hear both as well: a second release like the first one of them goes
out in each channel, and then the one that sends the later version. From that follows:

- Hosts can take a release at different moments, and a host that lags by one release still understands the others.
- **A campaign that lags by two releases may not, so `activate` asks for proof.** A party is each campaign with a join of the kit, whatever it has
  there, each release that a live process has loaded, and each host whose report is missing, old or does not read. It counts as hearing where a report
  and a manifest prove that, for the kit and for each other component that it meets. Each other party is one line with what is missing, and the call
  refuses. `--behind "HOST WHY"` or `"HOST/CAMPAIGN WHY"` leaves one behind, in the text of both roles. A line that the last activation did not have is
  marked there, since thirty old ones hide a new one.
- **A report proves nothing of a process that it does not count.** It counts what a launcher started, a release that a child of such a start holds, and
  the receipts. A receipt that does not read can be of any process, so that host is a party. A release without receipts is named for as long as it is
  one of the last 32, since its sessions outlive the first release that has them. For the rest the text says what is counted.
- **A host that `forget` took out is a party until its next report.** A hold can keep a host silent for days, and its processes go on. `forget` takes it
  out of the count of the trials, and an activation without a word on it would leave it deaf unseen. The mark keeps its joins, so it counts for the kits
  that it had. The words are those on a silent host, so a `forget` between the looks and the call voids no result. The line of `advance` has the
  reason of the `forget` and no hour, since only the next report ends it. `--gone` is for a host that comes back no more: a second word of its keeper,
  which both roles read. A release that names such a host in `targets` still waits for it, so its `activate` names the host in `--behind`.
- **`advance` goes by the same list,** also behind a `stop`: what `activate` would refuse on is what it names, with a time and a role, for as long as it
  stands. It names a party of another channel and of another component too. Two rounds of review had found one case after the other that a list of
  known faults had left out, and this list has none.
- A `stop` leads to a release that reads what the later one has sent and written, right behind the activation and behind the first new write.
- Two components need no common switch. `activate` compares each one with what stands of the others that it meets, and with the way back of that. It
  refuses where nothing says what another one hears.
- **A `stop` and a `go-back` go through all the same.** A second `stop` of one component, or a campaign that goes back past the way back, can leave a
  pair that does not understand each other. A harm waits for no other component, so the call names the pair, and `advance` and `fleet` name it until
  one goes on.
- A component can be in more than one channel. Each call acts on the first channel that it names, and compares with what stands in each other one.
  `activate` refuses where it leaves out one that has the kit, by the publisher's copies of the heads. `advance` keeps these at both publishing
  machines.
- **A `stop` is a state to reach:** the call looks at each channel that it names, ends the tree where that stands or waits, and is done when none has
  it. The same call goes on from any point where an answer was lost, and `advance` finishes one that stands half done. It cannot tell that from a
  `stop` meant for one channel alone, so it ends the tree in the other one too. A `stop` says that a release does harm, so the wide form is the safe
  one. Each channel notes the time of the first call. What was shipped behind that is another shipment, also of the same tree, and no later call and no
  `advance` ends it by that `stop`.
- **The time alone says which shipment a `stop` means.** A later number was taken for another shipment at first, wherever the channel had the number of
  the call. One tree can go back in force under a later number ahead of the harm, and the harm then went on in one channel with no word. Where the
  number of the call was shipped behind an earlier `stop` of its tree and lives, the call means each shipment that lives. The two times can come from two
  machines, so `ship --direct` refuses the tree while its own clock is behind the `stop`. A cure has another tree and waits for no clock.
- **A half `stop` is found behind a later release too.** The head forgets it then, and the word on the way back keeps it. So `advance` finishes it when
  the other channel answers again. Once that later one is stopped too, the head has the number again and not its tree. Then the word counts, so the
  stopped tree comes back in no channel, and a sound one under the same number stays.
- **No activation goes ahead of a `stop` that is half done,** in whichever channel it is open. In the second one the harm would go on. In the first one
  the cure would have the stopped release as its way back. Where nothing leads back in a channel, no `stop` ends it there, so that one gets the cure
  first.
- A second `stop` behind the first one meets what both releases left. The head keeps the versions that a stopped release sent and the forms that it
  wrote. A `stop` leads to no release that does not understand one of them. It freezes the kit then and ends with status 1, and a cure goes by `ship
  --direct` behind a `lift` with the name of the kit. The next activation drops the forms that its release does not read, and its text names each of
  them to both roles. Where the manifest of a stopped release did not read, nothing says what it left, so the `stop` behind it freezes the kit too.

**An installed release is a tree that no record names.** The host reads the manifest by the SHA-256 of the head, gets the tree into the place where it
looks for each release ahead of the channel, and runs the checks of the join and of the release there. Then it says so in its report, for each
campaign with the kit, and does nothing more. So what runs, its count of uses and its way back stay as they are, and an earlier build of the store
cleans the tree away behind its usual time. The host tries a failed install again behind growing waits of 1 to 60 minutes. A hold of the campaign and
a freeze wait ahead of the install too, since the checks run programs of the release.

**The release that stands is known as long as it stands.** The one ahead of the first direct release has no manifest. Its build and its versions stand
in the `recovery` of that first one, and the head names that manifest further behind its `stop`. So `published.active` of `effective` and of `fleet
--json` has them, and whoever sets the least build of a route goes back to that name.

**The store grants no work and bars none.** Which release a host has is one question, and who may take live work is another. The authority of the
route answers the second one, at each claim, by the build and the version that the worker reports. `kit-store effective` answers the first one: what is
published, installed, selected, loaded and used at one host are five observations, and one that nobody made is unknown. A host that has read no head
for 20 minutes does not know which release is active, since a `stop` can have come since.

**One owner for each file.** `ship --direct` refuses a file or a launcher that the installed release of another component has. A host refuses a file of
another kit of its own, as for each release.

**What an earlier build does.** The row of the kit gets one new field, `direct`, and `stands` and `latest.json` stay as they are until the activation.
A build with `form` in its report passes over the field. It installs nothing ahead, and it takes the release when it stands. Its launchers start the
campaign's own program where the store starts none. `ship --direct` asks the author to name each such host in `--fence "HOST WHY"`, and so for a host
without a report, since nobody knows then whether the release fits there. The host reads no word of a fence, so the call refuses one for a host whose
store reads the manifest: a hold of the campaign keeps what that has. The fence stays until the store is renewed, also where it has the release by
then. The builds up to release 18 refuse a head with any new field, so it refuses while a report of the last 72 hours comes from one. An earlier
publisher signs nothing over such a head, and it changes no key either. Its way back is open until the first activation: the `stop` of the first
direct release takes the field out again.

**No state waits for ever, and none waits for a person**

| State | It ends by itself | Who ends it sooner, and by what | Who hears of it then |
|---|---|---|---|
| A release is installed and not active | 24 hours behind its `ship`. `advance` takes it out of the head, also under a freeze, and nothing that ran has changed | its author, by `activate` or `stop` | the keeper of the channel, by the log of `advance` and by `fleet` |
| A target has no reader or sends no report | once its report shows the reader. No release waits for it | whoever keeps the host repairs it, within 24 hours of the `ship` or of the `activate` | the [two keepers of the channel](579-each-line-names-a-role.md) in turn, whom `advance` names with the hour of the next check. That one sees to it, itself or by an agent, or calls `forget` for a host that is gone |
| The checks fail at a host | once they pass there at a later try. Where they fail at half of the hosts that tried it, or at more, no `activate` goes through, and the release ends with its 24 hours | whoever keeps the host, or the author by a cure | both roles, by the name in their text, and the author |
| No report proves that a campaign, a process or a host hears the active release: it has an earlier release, none, or files and launchers of its own; it is a target with no join or no report | once a report proves it. No other campaign waits for it | whoever holds it there, within 24 hours of the `activate` or of the `stop` | the two keepers of the channel in turn, whom `advance` names with the hour of the next check. That one hands a campaign to the agent that holds it, and sees to a host itself or by an agent |
| A job of the active release failed | once one ends well, or a later release is there. `effective` stays at 0, so the next job goes there | its author looks first within 24 hours, and can `stop` | the same |
| A start of it has ended, and nobody knows how | the line goes with the first day | the join names a program `used`, or its author looks at one start | the author, who reads the lines of `advance` |
| A `stop` reached one channel of two | the next `advance` over both ends it in the other one | the same `stop` again, at once. Where nothing leads back there, the cure goes to that channel first, behind a `lift` | `advance` and `fleet` name it until then, and `activate` refuses |
| Nothing counts the processes of a release | once 32 later ones are known at the hosts | nobody, so the line has no hour. It holds nothing up. The author gives the next one `running`, so that the time begins | both roles, by their text, and `advance` says it |
| `forget` took a host out, and it had the kit | with its next report | the keeper of the channel, by `--gone` where the host is gone for good. An activation names it in `--behind` | both roles, by the line on the host, and `advance` says it |
| The head has less than a quarter of its room left | as the trials end | the keeper of the channel, by `forget` for the host that most trials wait for, or by `stop` | the keeper, by the line of `advance` in each pass |
| The `stop` of a tree has a time ahead of the clock that ships it again | once that clock is past it | whoever keeps the two machines sets the clocks | the author, by the refusal with both times |
| A `stop` ended a release that waited, and its tree stands | with the `stop` of the release that stands | the author, by that `stop` | the author, by the refusal of the next `ship --direct`, which names it |
| A receipt does not read | with the next boot of the host | whoever keeps the host removes the file that the line names once its process is gone, within 24 hours | both roles, by the line on the host, and the keeper of the channel |
| The call leaves out a channel that has the kit | once the head of that one has ended | the author names its file | the author, by the refusal |
| Two releases that stand do not understand each other behind a `stop` | once one of them goes on | the author of one, by a cure, or by a `stop` of the other, within 24 hours | the keeper of the channel. `advance` and `fleet` name the pair until then |
| A target reports and has not installed the release | an hour behind the `ship`. `activate` goes through without it from then on and names it | whoever keeps the host, by the reason in its report | the author, who ships a cure |
| A host does not take the active release | with what holds it: a word of the campaign ends by its own hour, a changed file by its next revision | whoever the kind of the wait in `fleet` names | the author, who reads the lines of `advance` for the first 24 hours and can `stop`, and then the two keepers of the channel in turn |
| A campaign keeps a stopped release | with what holds it | whoever the reason names, or `go-back` at the host | `advance` names it until none is left |
| A call was cut off | it is in force whole or not at all, by the last write to the head. `fleet` says which | the same call again | the caller |

**`activate` asks for four things:** nothing froze the kit, the way back in the manifest is what stands and a `stop` would lead there, both archives
are in the channel, and each host with the kit has installed the release. It names each campaign that something holds and does not wait for one. The
text that both roles see names the hosts where the checks failed and those that the release leaves behind. The others are no part of it, since each
report would change it. Behind it, `advance` and `fleet` say where the next start gets the release, where a live process runs it and where work has
ended on it, for the first day, and name each host that lacks it until none does: a target without a report or a join, and a campaign that never had a
release, too. They name each host where the last job of a unit failed. A trial would have ended by that, and here the author looks and can `stop`.
`effective` names it and stays at 0: a "no" would keep the next job away, and nothing else ends that word.

**From the first active release on, a launcher of the component starts a release of the store or nothing.** What the campaign had ahead of the store
speaks other messages than its peers. The host closes its launchers in the first pass that reads this, whether the campaign has a release or not. A
campaign that joins later gets closed ones, so it needs no program of its own. A later `stop` leaves them closed, since the way back is a release too.
A start that gets none ends with status 127, says why, and stands in `status`. A launcher that somebody changed stays as it is. `effective` ends at 1
there, and `advance` names it. `enroll` changes nothing while no head reads, since nothing says then whether the kit is a component. `leave` puts the
campaign's former program into its records and nothing in its place. A `leave` by a build ahead of this one brings that program back.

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
checks of each host and an install that changes nothing stand ahead of it. A new version of the messages takes two releases, or three with a second
channel. What an author says of his versions is his word, and the two roles have to try it. A host that is off keeps each `activate` waiting for a
`--behind`, for as long as the channel counts it.

**What would change it:** a component whose fault shows at real work alone, which no check on made hosts can find. That one goes by the stages.
