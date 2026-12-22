# Declared breaks of replay

A worker carries an update on by replaying its history, so an update crosses from one build to
another only where each build gives the commands that the other's history holds and reads the
messages that the other wrote. Until a release promises replay across builds, a change may break
that, and it says so here. [UPGRADING.md](UPGRADING.md) states the rule of every move, under which
no update crosses: every open update ends under the build that started it. This table says what a
crossing against that rule meets, change by change, with which read-outs of ended updates the later
build no longer gives, since `record` and `export` replay a history as well.

One row states one break. `Issue` is the number of the issue whose change made it, and `Unit` the
unit of that issue, or `whole` where the issue had one; an issue whose change made two breaks has
two rows. `What does not cross` names the histories or the workers, `What the one who upgrades does`
the act, and `Two-build case` one word: `refused` where the case of a replay across two builds of
`./check.sh` ([VERIFICATION.md](VERIFICATION.md), "Replay across two builds") fails on a pair that
spans the break, and `unseen` where it passes, since its one schedule does not reach the break, or
where no run of the case has spanned it. A pull request that changes a command or a message of a
workflow adds its row at the table's end in the same change, with the word that `./check.sh` with
no argument shows at its commit. The first rows were written together, in no order of landing.
`cargo test --locked --test replay_breaks` holds the table's form.

"The first release" is v0.1.0.

| Issue | Unit | What does not cross | What the one who upgrades does | Two-build case |
|---|---|---|---|---|
| 22 | whole | Ahead of the first release: a history whose verification ended under a build that returned the evidence's path alone. A later build reads an object there and takes the end for a failed read (issue 65, pull request 35, round 1, C14). | Ends the update under the build that started it. No released build wrote such a history. | unseen |
| 28 | first task | Ahead of the first release: a history whose first task held a message, since the first task now starts what the acceptance names ahead of what the message changed (issue 90, pull request 43, later round, C6). | Ends the update under the build that started it. No released build wrote such a history. | unseen |
| 28 | answer | Ahead of the first release: a history that holds an answer as one JSON string, which a later build refuses, so the application behind it is no command of the replay; and a laying scheduled with no version, which a later build's worker cannot decode (issue 90, pull request 43, the hosted reviewer's thread). | Ends the update under the build that started it. No released build wrote such a history. | unseen |
| 31 | whole | Ahead of the first release: a history started under another id than its request's, which a later build fails at the first task (issue 90, pull request 49, later round, run 1, C3 and run 2, C29). The `request` command starts each update under its own id. | Ends an update that another client started so under the build that started it, or from outside. | unseen |
| 29 | whole | Ahead of the first release: a history whose first task held a transfer, since a later build starts no install that the record no longer names; and one whose request names an owner or a successor of over 200 bytes, which a later build's reader refuses (issue 90, pull request 54, later round, C14). | Ends the update under the build that started it. No released build wrote such a history. | unseen |
| 75 | whole | Ahead of the first release: a history whose request's text holds over 196,608 bytes, or whose request file's path holds over 4,096, which a later build's reader refuses at the first task (issue 107, pull request 79, C1). | Ends the update under the build that started it. No released build wrote such a history. | unseen |
| 30 | moved over an open stage | Between the first release and a later build, in either direction: an update that one of them moved by a transfer over an open application or an open verification, once that move's install had ended at the crossing. One whose install had not ended can still cross. The two builds differ in what an update reads ahead of a retry. | Starts a worker of the build that moved it, as "Two builds serve one queue" of UPGRADING.md has it. The crossing's case is issue 188's (https://github.com/ahrav/factory-runtime/issues/188). | unseen |
| 30 | one activity an attempt | Between the first release and a later build: a duty left `moving` behind an install that failed three times. From the first release to a later build it counts as one attempt spent, and the later build runs the install again at the update's next task; moved over an open verification it does not replay. From a later build to the first release it does not replay. | Forward: expects the install to run again, up to twice, or moves the duty on first. Back: starts a worker of the later build, or ends the update there ahead of the rollback. | unseen |
| 30 | the failed reply | From the first release to a later build: a reply scheduled for a failed application or a failed verification, whose form states no effect. A later build's worker writes no result for it. | Lets each update end with its reply under the first release ahead of the move. | unseen |
| 71 | names of over 200 bytes | From the first release to a later build: a holders file that names an owner or a successor of over 200 bytes. A later build's worker refuses the file at its start, so it resolves no address by it. An update that the first release resolved to such a name replays, as the README states from one run. | Shortens the name in the holders file ahead of the move. | unseen |
| 77 | whole | From the first release to a later build: a history whose request's `result` holds a line feed or a carriage return in its path, which a later build's reader refuses at the first task. | Ends the update under the first release, and takes its read-outs there. | unseen |
| 135 | whole | A history in which an install, an application or a read ended `failed` by the runner's report and a further attempt followed. A build ahead of the change opens that attempt in the task that read the end; a later one starts a timer there. Neither replays the other's. | Ends the update under the build that started it, or starts a worker of the build that wrote the failed end. | unseen |
| 149 | whole | A history whose request's `result` begins with `.result-staging-` in another letter case than the lower one, which a later build's reader refuses at the first task. | Ends the update under the build that started it, and takes its read-outs there. | unseen |
| 185 | c | A history that holds a cancel request. A build ahead of the change cancels what is open there and ends the update with no reply; a later one closes the open stage and replies. From a later build to an earlier one it does not replay. From an earlier build to a later one, an update that kept nothing open but its timers and the awaited answer replays, and the later build's worker ends it with its reply at the update's next task; one that the request ended under the earlier build is closed, and a later build's `record` does not read it out. A request that comes behind the crossing is taken by the build that then holds the update. | Back: starts a worker of the later build, which ends the update with its reply. Forward: takes the read-outs of the updates that a cancel request ended ahead of the move. | unseen |
