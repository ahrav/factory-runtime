## 2026-12-28: Two sessions that did not make a change pass it where a person did, and a stop ends each release

**Decision:** where a rule of this repository waited for a person, one of three things takes his place: a check by two roles, the agent whose
work it is, or a program that needs neither. The table below names each one.

**The check.** One role verifies the proof. The other tries to break the change. They share no context, and neither had a part in it.

- **Silence is no pass.** What is in force stays until both have passed, and other work goes on. A role that does not answer gives its half
  to another session.
- **A failed check gives the author one correction.** After three failed rounds the change closes, and the author proposes a smaller one.
- **The program asks for it.** `ship --urgent`, `rotate --gone` and `sign --over-head-of` end with status 1 until both results stand in
  `KEY.checks.jsonl` beside the key. The first call writes the act there as one text: the tree by its digest or the hosts by their names,
  the channels, the reason and the last stop. `kit-store looked` adds what a session ran and printed, and computes the digest of that. No call changes or
  removes a line.
- **A result covers that text alone,** by its SHA-256, and the results stand beside the text and outside it. A pass counts for 24 hours. A
  `failed` stays the last word on its act, and the corrected act has another text.
- **The sessions are those that the harness names.** The program refuses a result by the session that asked, both results by one session,
  and one output for both roles. So the author makes the first call.

**What waits for no check**

- **A `stop` and a `freeze`.** `stop` with its number now ends a release that stands too. Each host goes back to the release that stood
  ahead of it, which the publisher notes in `KIT/stood/N.json` once release N stands. So harm ends at once, and the urgent road is for the cure alone.
- **A campaign's own hold.** The campaign alone opens a file that it closed. Reading it cannot be undone, and until it is open it holds.
- **The withdrawal of a release that no head names.** No host has it, and its author can hand the tree in again.

**The holds stay.** A hold that the owner set ends by its own end or his word, and one whose owner nobody knows counts as his. The check stands
beside the open review thread, the red check, the reviewer who wrote none of the code and each signature. The keeper of the live
channel still holds the key and makes each call there. No role widens its own rights, takes out a check, or edits the record of what it did.

**What changes,** by the lines at `aa6d4b60`:

| Where | Until now | From now on |
|---|---|---|
| `docs/TRUST.md:54`, `docs/decisions/475-one-publisher-and-closed-files.md:41,46,58,59`, `kit-store/README.md:460,464`, the fault that `kit-store/src/head.rs:664` prints | a person goes over a strange head, or removes `head.json` | `sign --over-head-of OTHER-KEY --why WHY` lays the publisher's own head again, behind the check. `stop` and `freeze` go over it at once |
| `docs/decisions/254-urgent-road.md:3`, `docs/decisions/462-one-gate-that-publishes.md:25`, `kit-store/README.md:357` | `ship --urgent` needs a person's reason | it needs the reason and the check, and its log names the check |
| `docs/decisions/254-stages-and-freeze.md:9`, `kit-store/README.md:130,141` | `stop` ends a release on trial alone | it ends one that stands too |
| `docs/decisions/468-a-lost-publishing-machine.md:7`, `kit-store/README.md:489,531`, the faults that `kit-store/src/rotate.rs:372,380` prints | `--gone HOST` says that a person has looked, and nothing records it | it takes the reason and the check, and the file names the host |
| `docs/decisions/475-a-drill-of-the-lost-publisher.md:33` | a person tries the ways of the real channel ahead of a loss | the keeper of the channel tries them, and a second session reads what they printed |
| `docs/decisions/475-the-publishers-own-check.md:34`, the advice of `kit-store/src/gate.rs:1052` | a person chooses between `sign` and `withdraw` for a release that no head names | the keeper of the channel withdraws it, as the printed advice says |
| `docs/decisions/475-what-a-release-waits-for.md:40`, `kit-store/README.md:848`, `kit-store/src/waits.rs:24` | the kind `hand` waits for a person | it waits for the agent that holds the campaign |
| `kit-store/src/words.rs:1123`, the comments at `kit-store/src/owed.rs:774` and `kit-store/src/pass.rs:32` | a person reads the file or sees the fault | the campaign's driver reads it, the author takes up his stopped release, and `fleet` names the fault |
| `kit-store/README.md:571` | an outcome of the drill that is not good needs a person | it is an item of the keeper of the channel |
| `kit-store/README.md:927` | `failed` and `not enrolled` wait for a person | for the agent that holds the campaign |
| `kit-store/README.md:940` | nothing says who writes a campaign's `go` | the agent that drives the campaign, or a program of it. A condition that would need a person stands in `ready` |

Other texts of the repository name a person who can read or write a file by hand, or tell what happened. No step waits there.

**Reason:** the owner said on 27 December 2026 that agents decide and that no human input comes. A rule that waits for one then waits for good.
One agent in the place of a person would pass its own work. Two results that nobody can find again would be worth no more than his word was, so the
program keeps them and asks for them.

**The price**

- An urgent release waits for two sessions. The harm of a release that stood does not, since `stop` ends it.
- The file is a record. Whoever has the login can write it by hand, as docs/TRUST.md says.
- A publishing machine with an earlier build asks for no check, so each one gets this build first. Hosts need nothing new: the builds 0.3.26 and
  0.3.28 went back from a release that stood, and their publishers went on over the same head.
- A release that stood ahead of this build has no word on what came ahead of it. `stop` says so, and the way is `ship --urgent`.

**What would change it:** two results that both passed a change which then did harm, by a cause that the two could have seen. The check then
gets the case that they lacked. A login of its own for each role would give each result a key of its own.
