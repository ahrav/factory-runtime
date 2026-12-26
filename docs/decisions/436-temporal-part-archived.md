## 2026-12-25: The Temporal part leaves `main`, and the kit store stays

**Decision:** the runtime on Temporal is archived. The tag `temporal-part` is the last commit that holds it.
`main` holds the kit store as its one package. The part of the library that the kit store uses, about 2,000
lines, moves into that package.

**Reason:** nothing in the factory needs it.

- Its one task was the decision that falls due. While the runtime refused a late answer of the session that
  held a decision, 29% of the late ones were decided within 7 hours. In the time ahead of it, with the holder's
  right kept, 66% were. In each of the 441 late cases read, the holder was at work inside the hour. So a
  decision now stays with its holder, and a script passes it on where the holder is away.
- A workflow engine resumes a job of several steps behind a crash. Of 160 fault records drawn at random from
  four kinds of such jobs, 3 told of a job left half done. 97 told of a wrong rule, wrong code or a wrong
  setting, which an engine repeats. The factory's programs for kits, landings and sessions read the state anew
  at each pass and go on from it.
- The part had about 18,000 lines outside its tests, a server, a database and a worker, for that one task.

**What this leaves behind.** A release has each of these faults, and no further release follows. Read the
issues with the label `temporal-part` ahead of any use.

| Fault | Issue | Repaired |
|---|---|---|
| A failed run of the activities' worker takes an application that nothing runs | #247 | in `v0.2.1` |
| A closed record of a resumed duty does not read in | #332 | at the tag |
| `resume` takes a working file that a copy cut short | #359 | at the tag |
| A target can resolve into one of the runtime's own directories | #286 | at the tag |
| A stored version that was cut short reads as a smaller one | #413 | no, #425 holds a repair |
| A handoff strands where three installs reach nobody | #394 | no, the branch `frt/frt-1/help/22-installs-go-on` holds a repair that nobody reviewed |
| `request` can print `completed` for an update that failed, where another hand replaces the result as it reads | #438 | no, the issue names a branch |
| Under a limit of its host the runner loses a started command | #439 | no, the issue names a branch |

**What would change it:** jobs of several steps left half done by a crash reach about five a day, or one of
them costs more than the few hours that a repair by hand takes. The work then begins with a plain workflow
on Temporal, or with a library that keeps its steps in PostgreSQL, and not with this part.
