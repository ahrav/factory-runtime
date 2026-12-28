## 2026-12-28: Each wait of a release says who ends it

**Decision:** each release on trial has a `kind` in `fleet --json`, and so has each of its waits. There are eight kinds, and each one
names who ends the wait: `time`, `release`, `campaign`, `publisher`, `channel`, `host`, `unknown` and `hand`. The README says what each one
means and which ones need somebody.

- **The order of the list is the order of attention.** A release has the last kind of its waits in it. `unknown` is the last one but `hand`,
  so a reason that no rule fits is always looked at.
- **The host says the kind as it writes the sentence,** since it knows there which rule held the release back. The report gets `kind` and
  `begun` for each trial. Both are optional, so each build reads the reports and the state of the others.
- **For a report without a kind the publisher goes by the sentence.** It does so where the sentence has one end alone. `its checks have not
  ended`, `it has not arrived` and `its files are not laid` can hide a hold of the campaign, and the last line of a `ready` is not marked
  in the report. These are `unknown`.
- **The publisher raises a kind by what it alone knows.** A freeze makes `time` and `release` of a host that has not begun to use the
  release into `publisher`. A wait for a later release that is no longer on trial at the host is `unknown`. A word on the release that is
  older than the report comes from a pass that read no head, so it is at least `channel`.
- **A wait for the campaign's moment is `time` until it is a fault,** and `hand` from then on. A `ready` that says `keeps` is `campaign`.
- **A word of the campaign that nobody can read is `hand`,** also where its name has an hour. The campaign may have meant it to let the
  release by, so its driver can believe that nothing waits for him. A closed go file is `hand` for the same reason.
- **The sentences stay as they are.** Programs read them today, and `advance` and `fleet` print the same text as before.
- **A report that is too long gives up the kinds ahead of the lists of open files.** The sentences stay in it.

**Reason:** releases go out by themselves, and people look at the ones that wait. A watch that guesses from English sentences called people
for releases that only waited for a later one.

**What remains:** a `ready` that fails without a word is `time` for a day, since the store cannot tell it from one that waits for a moment.

**What would change it:** a wait that two of these can end, or a reader that needs the cause and not only who acts.
