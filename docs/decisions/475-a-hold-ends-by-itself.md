## 2026-12-28: A campaign's hold ends by itself

**Decision:** a file `KIT-STORE-HOLD...` of a campaign holds its lays for 24 hours after the last write of the file. A line `until: TIME`
names another end, at most 7 days after that write. A new write renews the hold.

- **The same rule ends each file that holds because it does not read:** a name that is no word, a timed hold without a time that reads,
  and a file that is closed or too long. The store takes the time of the write from the entry and opens no closed file. A closed timed hold
  stands until the time in its name where that is later.
- **A file counts from the moment when it came to its place,** by the first pass that saw it. `mv` and `cp -p` keep the time of the text, so a
  prepared file would have ended as it came. `state.json` keeps that moment as `holds_seen`, for each text of a file. So a later change of the mode
  renews nothing, also where the join of the campaign did not read for some time. Such a hold is later than a `FREE` or a `REST` that lay there as it
  came. Where both came in one go, or the `FREE` came behind the hold, the times of the texts decide. A driver on another host sends his files
  together, and an intake that is copied with its times comes so too. By arrival alone, his `FREE` ended nothing there. `state.json` keeps the pass
  that saw each file first as `seen`, and what an earlier build noted counts by its arrival. `kit-store holds` has no such record of a place that a
  run names, and takes the time of the text there.
- **`status`, the reason of a wait and `kit-store holds` compute one end,** and each of them says it with the way to renew it. `status`
  names an ended hold for a day.
- **A hold that stood before this build gets its time from the first pass of this build.** It stands for a full day from then, also
  where its line `until:` has passed, since the build before did not read that line. `state.json` keeps that time as `holds_since`.
  An earlier build drops the field, so a host that comes back from one counts anew.
- **A hold whose end has come is looked at once more.** The campaign can have written the file again since the first look, and that write
  renews it.
- **The hold of a campaign that its owner ended has no hour.** Its name contains `owner-stop`. It is an end and no wait.
- **`KIT-STORE-HARM` stays as it was.** It has no end by time.

**Reason:** no state of the factory may need a person to leave it. A hold over a remark on one release kept every kit of a campaign back for
34 hours, and nothing but a hand could end it.

**What stays:** a directory of words that is closed to others holds each lay without an end, since the store may not look for the files in it.

**What would change it:** a campaign that lost work because its hold ended while its writer was still at the reason for it. The 24 hours
then grow.
