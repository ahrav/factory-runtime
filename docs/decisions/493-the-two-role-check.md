## 2026-12-28: Two sessions that did not make a change pass it where a person did

**Decision:** where a rule of this repository waited for a person, one of three things takes his place: a check by two roles, the agent whose
work it is, or a program that needs neither. The last table names each one.

**The check.** One role verifies the proof. The other tries to break the change. They share no context, and neither had a part in it.

- **Silence is no pass.** What is in force stays until both have passed, and other work goes on. A role that does not answer gives its half
  to another session.
- **A failed check gives the author one correction.** His next request names each earlier `failed` of the same change, with its result. After
  three failed rounds the change closes, and the author proposes a smaller one. These are rules for the author: a program knows only the
  results that somebody gives it.

**The program asks for it.** The first call prints the text of its act and ends with status 1. Each role writes a result on that text with
`kit-store looked`. The same call with both files goes through.

- **The text names what the act does and what it meets.** For a release that is the tree by its digest, the reason, and for each channel what
  stands, what is on trial and which releases are stopped. For an act on a whole channel it is what stands and is stopped for each kit.
- **The program compares that text again under the turn of the key,** right ahead of the signature. So a stop or another release since the look
  makes the results void, and a later call from the history of a session ships nothing. No clock is needed for that.
- **Two results need two sessions.** The program refuses a result by the session that asked or calls, both results by one session, and one output for both
  roles. The harness names the session, and another spelling of that name in large and small letters is no other one.
- **A program can give a result where it does the work of the role,** and its name then says that it is one. The first direct release goes that way: one
  result says that each line of the text agrees with the channel, the reports and the release file, and the other that the pair ran on made hosts with
  its `stop` at three points. What no program knows, whether the author's words on the messages and the state are true, is a question for the two
  sessions that read the release itself.
- **Both results lie in the channel,** signed, at `checks/`. `fleet` prints the checks of the last 30 days, and an urgent release names its own.
  An entry of an earlier build reads `with no check`.

**Which acts take it:** those that no later call takes back, by each road that leads there but one, which stands below the table.

| Act | The road that had no name | Now |
|---|---|---|
| [`ship --direct` and `activate`](493-a-direct-release.md) give a communication component to every host | none | the check of the tree with its manifest, then of the activation |
| `ship --urgent` puts a tree at every host at once | none for a kit that two hosts report. The README lists the releases with no first host and no entry, and they stay as they were | the check of its exact tree |
| `rotate --gone HOST` leaves a host under the old key | `forget HOST` ahead of a `rotate` | the check in both cases, with the reason in `--why`. The text says how the host reads, so one that is back makes the results void |
| `sign --over-head-of KEY` puts this publisher's head in the place of another one's | `freeze` or `stop` with `--over-head-of`, and then `lift` | a `freeze` and a `stop` still go over that head at once. Every kit is frozen from then on, and the `lift` takes the check |
| `withdraw` deletes a tree in each version | a release that stood and was replaced is in no head, and it is the way back | the check for each release up to the last one that the head gave to a host. One behind that is free, and the program finds out which it is |

**One road is open:** `rotate` to a new key, also with `--stolen`, puts the head of this publisher in the place of one by another key with no
check, as it does at `aa6d4b60`. The change behind this one closes it: `rotate` then names that head and its key in the text of its act and takes
the check. Until then the way over such a head is `sign --over-head-of`.

**What waits for no check**

- **A `stop`, a `freeze`, and the `lift` of an ordinary freeze.** Harm ends at once.
- **`rotate --stolen`.** A thief signs until it is done, and every host needs `setup` behind it, the silent ones too.
- **A campaign's own hold.** The campaign alone opens a file that it closed. Reading it cannot be undone, and until it is open it holds.

**The holds stay.** A hold ends by its own end, as [A campaign's hold ends by itself](475-a-hold-ends-by-itself.md) says. One that has no end, or
whose owner nobody knows, is decided by the sessions, as [A hold on a merge](463-a-hold-on-a-merge.md) says. A campaign that the owner ended stays
ended. The check stands
beside the open review thread, the red check, the reviewer who wrote none of the code and each signature. The keeper of the live
channel still holds the key and makes each call there. No role widens its own rights, takes out a check, or edits the record of what it did.

**What changes in the texts,** by the lines at `aa6d4b60`:

| Where | Until now | From now on |
|---|---|---|
| `docs/TRUST.md:54`, `docs/decisions/475-one-publisher-and-closed-files.md:41,46,58,59`, `kit-store/README.md:460,464`, the fault that `kit-store/src/head.rs:664` prints | a person goes over a strange head, or removes `head.json` | `sign --over-head-of OTHER-KEY --why WHY`, behind the check |
| `docs/decisions/254-urgent-road.md:3`, `docs/decisions/462-one-gate-that-publishes.md:25`, `kit-store/README.md:357` | `ship --urgent` needs a person's reason | the reason and the check |
| `docs/decisions/468-a-lost-publishing-machine.md:7`, `kit-store/README.md:489,531`, the faults that `kit-store/src/rotate.rs:372,380` prints | `--gone HOST` says that a person has looked | the reason and the check |
| `docs/decisions/475-the-publishers-own-check.md:34`, the advice of `kit-store/src/gate.rs:1052` | a person chooses between `sign` and `withdraw` for a release that no head names | the keeper of the channel withdraws one that no head has named. For one that a head can have named, the advice is gone |
| `docs/decisions/475-one-publisher-and-closed-files.md:10`, `kit-store/README.md:328` | nobody is named for the `chmod` of an approved tree with a closed file | the agent that made the tree |
| `kit-store/README.md:847` | nobody ends a wait of the kind `unknown` | the keeper of the channel reads its sentence and gives it to the one whom that names |
| `docs/decisions/475-what-a-release-waits-for.md:40`, `kit-store/README.md:848`, `kit-store/src/waits.rs:24` | the kind `hand` waits for a person | the agent that holds the campaign |
| `docs/decisions/475-a-drill-of-the-lost-publisher.md:33` | a person tries the ways of the real channel ahead of a loss | the keeper of the channel |
| `kit-store/README.md:571` | an outcome of the drill that is not good needs a person | the keeper of the channel |
| `kit-store/README.md:927` | `failed` and `not enrolled` wait for a person | the agent that holds the campaign |
| `kit-store/README.md:666,940`, `kit-store/src/words.rs:115,1123,1158` | a person reads a file of the campaign, and nobody is named for its `go` | the agent that drives the campaign |
| the comments at `kit-store/src/owed.rs:774`, `kit-store/src/pass.rs:32` and `kit-store/src/head.rs:704` | a person | the author of the release, `fleet`, and whoever calls |

Other texts name a person who can read or write a file by hand, or tell what happened. No step waits there.

**Reason:** the owner said on 27 December 2026 that agents decide and that no human input comes. A rule that waits for one then waits for good.
One agent in the place of a person would pass its own work.

**What was not taken:** a file of checks beside the key, with a pass that counts for 24 hours. A stop or a later release did not end such a
pass, a second publishing machine did not know of a `failed`, and one torn line closed every act.

**The price**

- An urgent release waits for two sessions, and a stop or a release of that kit meanwhile asks for a new look. A channel at work changes what
  stands by the hour, so freeze it ahead of the check of a rotation.
- A tree with a secret that a head has named stays in the channel until both roles have looked. A `freeze` keeps it from each host meanwhile.
- One forgotten host makes each later `rotate` take the check.
- The check is a record. Whoever has the login can name another session or sign with the key and no check, as docs/TRUST.md says.
- A publishing machine with an earlier build asks for no check, so each one gets this build first. Hosts need nothing new.
- A head by another key that names no key gives way to each call, as before. An earlier build signs such a head.
- Where a head was lost and an earlier one came back, a release of the lost head can read as one that no head has named.

**What would change it:** two results that both passed a change which then did harm, by a cause that the two could have seen. The check then
gets the case that they lacked. A login of its own for each role would give each result a key of its own.
