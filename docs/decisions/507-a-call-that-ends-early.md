## 2026-12-29: The next call finishes one that ended early

**Decision:** the same call finishes a `setup`, a `join`, a `leave` or a `remove` that a kill or an error ended, also where a pass comes between the
two. `leave` and `remove` also end a `join` that did not finish. Such a call leaves a mark ahead of the first step that somebody could read as
something else. Each later call goes by the mark, and what is missing without one is a fault as before.

- **`unfinished.json` in place of `config.json` marks a store that is being made or deleted.** `setup` writes the settings of a new store there
  first and gives the file its name once the store's program and its own join stand. `remove` takes that name away once every campaign has left,
  ahead of its word to the channel, and a removal that waits for a job keeps the mark. `setup` makes such a store whole and `remove` ends it. A pass,
  a `join` and a `leave` refuse it. So no campaign is enrolled where no program could judge a release, and none in a store that goes.
- **`unended` in place of `join` in the record of a join marks a campaign that has none.** A first `join` writes it ahead of its checks, and
  `leave` once the campaign has its own programs again. The next pass, `leave`, `join` or `remove` deletes the rest. No pass lays a file for such a
  campaign, and what it said of a release counts no more. Where the record was lost and what the campaign has in the store still stands, a first
  `join` writes `join` with `joining` there. Only the end of such a record keeps the starts, the linked releases and the former texts of files.
  The store's own join gets that mark too on a store that stands, since the store's program runs from a release of that join.
- **The record keeps its name, so an earlier build leaves that store alone.** The timer of a host can run an earlier build than the call by
  hand. A build without the marks, such as 0.3.35, passes over a record without `join`. Where no record stands, it deletes the releases there.
- **`joining` in a record marks a renewed `join` whose checks can be of two forms.** It stands from the first write to the last where the form of
  the join changed. Until a `join` has ended, the campaign takes no new release, no revision of its own and no other directory, since a mix of two
  forms can pass or fail what neither would. The host's report says of each release on trial that it waits for that `join`. What the channel offers
  meanwhile comes in once it has ended, and its `renew` writes the files then. A direct release that waits for its activation is not installed until
  then either. A stop still takes the campaign back to what it ran before. Where nothing stands behind the stopped release, or what stands there does
  not fit the contract and the checks of that moment, the stopped one stays in use until the `join` has ended. Each pass says so. A `join` that
  changes nothing sets no mark, and a release that failed stays failed. The store's own join sets none either when it is renewed. Its form changes with a build,
  and the next build can be what cures it.
- **A `join` looks at each new program and link ahead of its first write.** One that cannot take them changes nothing. A first `join` then lays
  its checks ahead of its launchers, and a renewed one lays the launchers first. So a launcher finds its checks, and a renewed `join` that fails
  among the campaign's places changes no check.
- **`leave` keeps its records and then gives the programs back.** Where the archive or the store does not take them, the join stays whole. It
  copies the records once more behind that, since a job can start until then. It does the same with each program of the campaign whose launcher
  somebody changed, ahead of the `leave` or while it was at work.
- **Behind an activation `leave` takes the launcher away, and the record says so until its end.** A second `leave` goes on from there, and a `join`
  in its place lays the launcher again. A launcher that a killed pass had not closed yet is the store's too, by the text that the record keeps of it.
- **The first record with `join` holds what stood at each of its links.** A pass points each link of a join at the release, and `leave` can give back
  what is on record alone.
- **A new `join` begins without a note of an earlier one.** A stop could otherwise lead back to a tree that went with the earlier join.
- **`remove` refuses a store that lost a record of a join,** one or all of them. The launchers can still stand in the campaign's places, and only
  the record says what they replaced. A pass names it as `cleanup of CAMPAIGN/KIT`, and no call for another campaign fails by it. The report says of
  each release on trial that it waits for that record, and a failure stays. The report that a host is removed goes out behind the look at the
  records. A `join` for that campaign is refused while a launcher or a link that it names still leads into the store, since a `join` that fails
  behind its first write would take the last sign of the loss away. It is refused without a `tree` too where files of the kit still lie in a
  directory of the campaign, since these would lose their former texts. It knows no place that its file does not name.
- **What does not read is not taken for absent.** `leave` looks at each launcher, link and drop-in ahead of its first change and at each launcher
  again ahead of giving it back. `join` looks at each program whose place it takes, and `setup` and `remove` at each unit of the store's name. A
  call that cannot read one of these ends there.
- **`remove` takes the units that carry the mark of its own store.** It stops the service ahead of its turn, since the unit of a pass ends with
  `undo`, which waits for that turn. It stops the timer in its turn. Another store can lay units of that name only once these are gone. Two `setup`
  calls for stores of one name take turns on the directory of the units.
- **`remove` deletes the link `words` just ahead of the settings.** So a directory without settings is no store. `setup` and `remove` take one
  that is empty or holds an empty `pass.lock` alone, with or without the file of a first write that was killed.
- **Fifty-six cases need no tracer.** They give the real program a real error, end it by a limit of the system or in the middle of a long read,
  or lay the state of a kill. They take about 14 s on 48 processors.
- **The count of every place is run by hand,** behind a change of one of these four calls. It kills the first call ahead of each of its file
  changes. The calls behind it have to end well, or say that no such join or no store stands any more. It then looks at what the campaign starts,
  what `status` and the host's report say, which files stand in the store and beside the campaign's program, where the links lead, and what a file
  reads that the campaign changed. All of that has to be as it is where the first call was never made, or was made whole. For `remove` it may also
  be as behind a `leave`, and for a pass alone as it is where `joining` stands and nothing else changed.
  `cargo test -p kit-store --test host kills::count -- --ignored --nocapture` needs `strace` and takes about an hour and a half of processor time.

**What was measured,** on aarch64 Linux with a debug build and without units. The first call is killed at each place, once. A file that is left
over counts as a wrong end too, and so does a report that is not up to date.

| Killed | Then | Places | Wrong ends before | Now |
|---|---|---|---|---|
| `setup` on a new host | `setup`; `remove` | 324 | 18; 41 | 0 |
| `setup` on a standing store | `setup` | 135 | 0 | 0 |
| `setup` on a store that lost the record of its own join | `setup`; a pass and `setup` | 149 | 0; 0 | 0 |
| a `join` with a `tree` whose record was lost | `join`; a pass, `join` and `leave` | 93 | 0; 0 | 0 |
| a `join` that changes a check, while the release in use is on trial | the same `join`; a pass and the same `join`; a pass; a stop, a pass and the same `join` | 76 | 0; 0; 11; 0 | 0 |
| the first `join` of a campaign with a link | `join`; a pass and `join`; `leave`; a pass and `leave`; `remove` | 237 | 0; 0; 32; 48; 25 | 0 |
| the first `join` of a campaign with a `tree` | `join`; a pass and `leave` | 317 | 3; 29 | 0 |
| a `join` that adds a link | the same `join`; a pass and the same `join`; a pass and `leave` | 77 | 0; 0; 7 | 0 |
| a `join` that changes a check, while a release waits that the earlier check refuses | the same `join`; a pass and the same `join`; a pass | 197 | 0; 13; 11 | 0 |
| a `join` that changes the contract, while a release for the new one waits | the same `join`; a pass and the same `join` | 200 | 0; 0 | 0 |
| a `join` that changes `renew` and a check, while a release waits | the same `join`; a pass and the same `join` | 393 | 4; 17 | 0 |
| `leave` where no release has arrived | `leave`; `join` | 47 | 0; 0 | 0 |
| `leave` | `leave`; a pass and `leave`; `join`; a pass and `join` | 103 | 0; 0; 2; 2 | 0 |
| `leave` of a campaign that went back a release | `leave` and `join`; `join`; a pass and `join` | 132 | 41; 70; 28 | 0 |
| `leave` of a campaign with a `tree` and a change of its own | `leave`; a pass and `leave`; `join`; a pass and `join` | 167 | 0; 19; 91; 42 | 0 |
| `leave` of a component behind an activation | `leave`; a pass and `leave`; `remove` | 128 | 0; 0; 0 | 0 |
| `remove` with such a component | `remove` | 245 | 25 | 0 |
| `remove` | `remove`; `setup` | 219 | 25; 61 | 0 |
| `remove` where a campaign went back a release | `setup` | 261 | 171 | 0 |

836 wrong ends in 7,408 places before, and none in 8,296 now. The small numbers before change with the order in which a directory lists its files.
With each pass behind the kill by the build before this one, 25 of 8,515 places end otherwise. That count has one row more than the
table: `remove`, with `setup` and `remove` behind it. In eleven the directory of a lay's copies is left, which a pass of this build takes away. In
fourteen that pass joins a release by the earlier `renew`, a fault of the build before by itself.

`strace -e inject=SET:when=N` counts each system call of SET by itself. A test that raises one N for the whole set therefore passes over most
places. This count takes each system call by its name and its number.

**Reason:** a `join` with two links, whose second path held a file, could not be undone. `leave`, `remove` and a corrected `join` all refused,
and the host sent no report any more. That took no kill. The other wrong ends take one. In some of them a hand had to delete a directory. In
others nobody saw it: a campaign lost the target of its own link or a change of its own in a file, or stayed at an earlier release that
`status` called the newest. A pass behind a killed `join` could also find a check without its test and fail a good release, and one failure
stops a release on every host.

**What stays:**

- A `leave` that fails among the campaign's own places, such as a program in a directory that takes no new file, leaves the join standing with some
  of the programs given back. A stop still reaches that campaign, and the next `leave` goes on. The same holds where the record does not take the
  mark: all programs are back then, and a pass leads the links into the store again until that next `leave`.
- `on-host.sh HOST remove` starts the program of the store. Where a `remove` was killed behind the removal of that program, it says that no
  store stands. `setup` takes the place, and so does `remove` by another copy of the program.
- A kill inside a write can leave a hidden file beside a campaign's program or in the unit directories of the login. One inside a `leave` can leave
  a second name of that program, or a second record of it in the archive.
- A renewed `join` that is killed right ahead of its write of a changed drop-in, with a `leave` behind it: the former drop-in stays, and `leave`
  names it as changed by hand.
- A `setup` with several joins undoes the one that failed. The settings and the joins ahead of it stay, and its message names them.
- A directory whose `unfinished.json` holds the settings of a store is a store for `setup` and `remove`, as it is with `config.json`.
- Where the directory holds a file of another hand too, a `remove` that is killed between the settings and `pass.lock` leaves that empty file. The
  next `remove` says that no settings stand.
- A build without the marks takes `unfinished.json` for another hand's file, and its `setup` refuses that directory. It passes over `joining`, so its
  pass takes new releases by the checks that stand, and it drops that mark where `tree_from` leads to another directory. It goes on counting what a
  campaign with `unended` said of a release.
- What a killed call of such a build left has no mark. A half-deleted store ends by `setup` and then `remove` where its `config.json` stands.
  Without that file `setup` refuses the directory, and it refuses what a killed first `setup` of that build left. A `join` behind a killed `leave`
  of that build ends at `missing previous publication`, and `leave` ends that.

**What was not taken:**

- To read a removal that was cut off from what is missing. The first form of this change did. It deleted a store whose records had been moved
  aside, with the launchers still in place.
- `config.json` ahead of the directories without a mark. A `join` in that moment let a store without a program judge a release. The trial failed,
  and `advance` stopped that release for every host.
- A record with another name, `CAMPAIGN.KIT.left`, for a campaign that has left. A pass by build 0.3.35 found no record beside that store and
  deleted a release under a job that read from it.
- New releases for a join whose renewal was cut off. The policy of one form beside the tests of the other let a release in that both forms
  refuse, and a `used` of the earlier form failed a trial, which stops the release on every host.
- The count in CI. It would add a package to what a job trusts (docs/TRUST.md), and its processor time to a job of about seven minutes on
  four processors.

**What would change it:** a wrong end that the count finds and the cases pass over, in a call that ordinary use kills often.
