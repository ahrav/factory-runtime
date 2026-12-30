## 2026-12-28: Each wait of a release says who ends it

**Decision:** each release on trial has a `kind` in `fleet --json`, and so has each of its waits. There are eight kinds, and each one
names who ends the wait: `time`, `release`, `campaign`, `publisher`, `channel`, `host`, `unknown` and `hand`. The README says what each one
means and which ones need somebody.

- **The order of the list is the order of attention.** A release has the last kind of its waits in it. `unknown` is the last one but `hand`,
  so a reason that no rule fits is always looked at.
- **`time` and `release` are said last, in one place.** The publisher looks at the whole report ahead of them. A fault of the kit or of the
  store takes their place. This holds for the reports of every build.
- **`time` has a bound.** A wait that has moved nothing for a day is `unknown`, so a cause that no rule names is looked at behind a day. The
  day is that of a `ready` that holds a lay. A release that was in use has 36 hours and its `--rest`, since the publisher asked for it.
  Where a timed hold or `later DATE` names its end, the bound counts from there. An end more than a week behind the start is left out,
  so a wrong year is looked at behind a day.
- **Uses that stopped coming are the publisher's.** The host keeps the highest count and its time, and 36 hours begin with each new use,
  so a nightly job that runs late stays `time`. A new directory or a short fault begins the trial anew and leaves that time as it is:
  one of them each day would keep the trial calm for good. A repair behind a day begins it anew, since somebody was called by then. A
  release that had passed at the host begins it anew too, since its uses had come.
- **An hour that has passed is no cause by itself.** `fleet` prints `FAULT of ours` for three things. A release at a stage with hosts
  behind it and a lay that waits are slow: they keep the kind of their reason within the bounds, and `late` shows the hour. A release that
  has passed and stays where it is needs a `lift` or an `advance` that runs, so it is `publisher`.
- **`release` is as calm as the later release.** The earlier one takes the kind of the later one where that calls somebody, at any host of
  it. Where two releases wait for each other, both are `unknown`.
- **A chain of later releases has a bound of its own.** With a new release each day none of them passes its trial, and the newest one is
  always young. So a release is `publisher` once a later one has been ahead for three days and the longest `--rest` among them: its
  publisher ships more slowly or stops one. The time counts from the earlier of two: the host's start of the wait, and the time since
  when the oldest later release is at its stage. The second one outlasts a fault that begins the first one anew.
- **The host says the kind as it writes the sentence,** since it knows there which rule held the release back. It asks for the campaign's
  word behind each `time` of a release that is not in use. The report gets `kind`, `begun`, `moved` and `until` for each trial. They are
  optional, so each build reads the reports and the state of the others.
- **For a report without a kind the publisher goes by the sentence.** It does so where the sentence has one end alone. `its checks have not
  ended`, `it has not arrived`, `its files are not laid` and `its checks ran out of time and are tried once more` can hide a hold of the
  campaign, and the last line of a `ready` is not marked in the report. These are `unknown`.
- **A freeze makes `time` and `release` of a host that has not begun to use the release into `publisher`.** A word on the release that is
  older than the report comes from a pass that read no head, so it is at least `channel`.
- **Behind the stop of a later release the earlier one is `time` until the host has read that head,** and `unknown` where it has read it and
  still waits for the stopped one.
- **A hold without an end outlasts a later one with an hour.** The sentence names the later one, and the kind is `campaign`.
- **A word that is closed to others is `hand`.** The campaign may have meant it to let the release by, so its driver can believe that nothing
  waits for him. The campaign alone opens its file, and until then the word holds. The rule goes by the sentences that name such a place. A go file has the same kind where its host says that nobody reads
  it. A store that reads a closed go file takes it for a go, and then nothing waits.
- **The host's trial reasons stay as they are.** Programs read them today. Since #534, when a host's waiting trials hold a stage, `advance` and
  `fleet` list each distinct reported reason once after the host's name, in report order.
- **A report that is too long gives up the kinds for each list of open files that then fits.** The gate needs those lists, and the publisher
  can go by the sentences.

**Reason:** releases go out by themselves, and people look at the ones that wait. A watch that guesses from English sentences called people
for releases that only waited for a later one. A wait that needs somebody and reads as `time` is worse, since nobody looks at it.

**What remains:**

- A `ready` that fails without a word is `time` for a day, since the store cannot tell it from one that waits for a moment.
- Where the release of each day is stopped ahead of the next one, the release behind them stays calm: each stop begins its wait anew. Each
  stop is on record.

**What would change it:** a wait that two of these can end, or a reader that needs the cause and not only who acts.
