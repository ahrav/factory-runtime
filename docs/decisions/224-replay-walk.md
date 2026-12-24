## 2026-12-22: The kept line of the replay walk is how a pull request declares a break of replay

**Decision:** plain `cargo test` holds each build to one line,
`tests/replay_walk/kept`: the digest of the replay walk (`tests/replay_walk.rs`)
and, behind it, the kinds of difference from the build just ahead that the
change declares, `command`, `timer`, `handler`, `record` and `end`, each at most
once and in that order, or the word `none`. A change of a command of the update,
of a timer's length or of a text that the record keeps moves the digest, so it
changes the line in the same commit and declares its kinds there. This is the
way for a pull request to declare a break of replay that the entry "Replay is
held between a head and its base" leaves open.

The walk plays the engine over the update's record from the acceptance of two
requests, one that names its pair and one that names none, and gives every
course inside its bounds: the duty's deadline 2 seconds and the request's 4
seconds behind the acceptance, at most one transfer that the record takes, at
most 40 tasks, in one task at most two messages, or one with one end of an
activity, and 400,000 states in all, past which the walk fails. It goes on from
the first course that reaches a state in outline and drops a state reached
again; one case takes each hundredth line of the trace and, where it reaches a
state again, holds the state dropped, one task further, to the state kept for
it. It starts no engine, no store and no timer.
`tests/replay_walk/two_builds.sh <earlier> <later>` builds the walk for two
commits, replays each one's trace under the other, and names each kind of
difference with its shortest course.

What is unheld:

- The declared kinds: the case holds the digest and the line's form, and until
  the stage of `./check.sh` that builds the earlier commit calls the script
  (issue 224's second change), a reader runs it to compare them.
- The walk's model of the driver's step is held to one recorded history, which
  is fixed. A change of what `start_named`, `begin` or the first task of `run`
  commands that leaves the model as it is passes the walk; the stack's two-build
  case holds it on its schedules alone. Such a change changes the model and the
  kept line in the same commit. No field of a line carries a cancel or a marker,
  so the cancel of a timer that the record stopped naming passes.
- The recorded course takes no item at its bound, no timer started again and no
  failed reply, and the record names no item at its bound in a task of the
  walk, so the model's word for one stands in no line. The recorded course
  holds none of these things of the model; the kept line, which the model wrote,
  moves with a change of each but the install, which neither holds:
  the time to an activity's bound, since the case compares activities by name; a
  wait that the record stopped naming, since a history shows commands and no
  waits; a fired timer that is never forgotten, since the course starts no timer
  again; an install that the first task starts from the acceptance's record,
  since the walk gives no first task with a message; and the text of a
  transfer's outcome, since the case compares commands. Which transfers reach
  the handler is no model's: the walk asks the validator's own function.
- A line carries what the record names of an activity and the time to its bound,
  and neither its input, its retry policy nor its heartbeat timeout, so a change
  of one of these alone moves no digest.
- A changed reader of a start's input passes: the walk reads its own two
  requests.
- A request that holds `tell`: the walk's two requests hold none, so no task of
  the walk commands the signal by which a duty tells the namespace's allocation
  of its summary, and a change of that signal passes.
- An acceptance that is refused by its deadline, a resolved pair that the
  holders' check refuses, and an end that names an entry which an earlier event
  of its own task opened: no task of the walk holds one, so a change of what the
  record does with it passes.
- The outline: a state that differs from the kept one in what the outline
  leaves out is dropped. The case of the dropped states holds a part of them one
  task further, by the kinds of the commands, the outcome and the next outline;
  what a state so dropped gives two tasks on, and the states the case does not
  take, are held by no case.
- The rest of what the walk does not reach stands in the head comment of its
  file, a laying that the engine ended at its bound among it.

Three rules of the kept file. It is never merged by hand: two changes that both
rewrite it conflict always, and the later one takes the digest from its own run
of the case on the merged tree and keeps its own declared kinds. This change
took the digest of its merged tree so once, when `main` changed a refused
answer's reason under it, and declared no kind. A change of the
walk itself moves the digest and declares `none`, where one walk plays both
builds. And from this entry's landing each open pull request that changes a
command, a timer or a kept text fails the plain tests at its next merge of
`main` and owes the line.

**Reason:** the two-build case of the stack shows a break on the courses that
its schedules run; a wait between two attempts and a reworded refusal both
landed with that case in place. The update's control is a pure function of a
task's inputs, so every course inside the bounds can be walked with no stack,
and one digest shows that one of them changed. The digest is the walk's own
FNV-1a over 64 bits: the standard library's hasher is unspecified across its
releases, and two builds must give one digest for one text. The model is held
to the driver by a case and not by one shared function, since that would change
the driver's step for a check of it.

**What would change it:** a break that lands with an unchanged kept line; a
driver's step that the walk can call itself, which would end the model; or a
state count that reaches its bound.
