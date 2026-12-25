## 2026-12-25: The worker's line of an attempt tells a refusal at the target and a read's finding from a failure, and names the evidence, the program and the refused path

**Decision:** the line that a worker writes for an attempt that its own code
failed has one of three heads:

- `<what> failed[ at attempt <n>][, tried no more]`, for every end but the two
  below;
- `<what> at attempt <n> was refused at the target`, for an install or an
  application whose command ended at status 3 with evidence, also where the
  record holds it `unknown` since the duty moved while it was open, and the
  later version's install then had the target refuse it;
- `verify at attempt <n> found the change absent`, for a read that did not
  pass and whose evidence states so.

The head says a refusal or a finding only where the evidence reads and its
syncs passed, as the record takes one from it. A failed read that states
`present` is inconclusive to the record and reads `failed`. A refusal whose
evidence fails its sync is one the record keeps and the line calls `failed`,
since it can name no evidence.

What stands behind the head is still the message that the engine's history
keeps, and that message names more: the evidence file beside the output log,
the program that cannot start with its log, the limit in seconds to one
decimal place, and the path at which the system refused a making of the
attempt's directory or files, where several directories could not be made the
first level that the runner cannot see standing when it looks behind the
refusal. A path stands ahead of the system's words and the error keeps its
kind, which decides whether the making is made again. The tail `; the attempt
left no directory` is the line's own. Of a program's name the message holds
the first 1,024 bytes, the bound that the record sets a failure's reason, and
the attempt's log holds it whole where that write succeeds: the worker is
given that word with no bound of its own, and each failed attempt adds its
message to the history.

Three of these texts are built in one function each, which the commands of the
binary can call: `refused_at_target` of `factory_runtime::workflow`, and
`unstartable` and `named` of `factory_runtime::update`.

This changes "The worker says why an attempt failed, and which build it is"
(`156-worker-lines.md`), whose line has the first head alone. The rest of that
entry holds, and it stays as written. It also changes one sentence of the
entry of 2026-12-21, "A command receives no connection setting, and its output
stays out of the engine's history": the message of a stage's failure, which
held the command's end and the path of its `output.log`, gains the path of
evidence that reads. It still holds no line of the output, and that entry
stays as written too.

**Reason:** a read that finds the change absent is the usual end behind a
delayed reply, and a refusal the usual end of a former holder's late action.
Both read as failures, beside an output log that held nothing of the cause,
while the evidence that states it was not named. The system's words alone, as
`Permission denied (os error 13)`, left an operator to guess which of an
attempt's paths or programs they were about. One text for the line and the
history keeps the two from telling different stories.

Not built: the first directory that could not be made in the reason of a
laying. The record keeps that reason, so it waits for the next change of the
read-out's form.

**What would change it:** a caller that needs the head in a form a program
reads, or a record that takes a finding from a failed read that states
`present`.
