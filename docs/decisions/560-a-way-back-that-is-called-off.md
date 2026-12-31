## 2026-12-31: The end of its word calls off a way back that is not done

**Decision:** where the file with the line `back: KIT N` is taken away, or a later `KIT-STORE-FREE` ends it, a way back that is not done yet ends with it.
One that is done stays. `status` says which of the two it is.

- A way back is not done while the campaign runs a release behind its target and none that came later than the word. In a join with a `tree` the campaign
  runs the release whose files lie there. In a join without one it runs the last release that passed its checks.
- Where a later release took over ahead of the lay, the end of the file leaves the way back in effect, and a later `stop` can still lead there.
- The store saves what its state holds ahead of the first word that is not done: the last way back with its file, the words that were done, the stopped
  release that the join left last, and the tree that the trial began with. That is one write, ahead of each write of a publication. The call-off puts it
  back as it was, what was absent too.
- The file `back` of the join names the number of the way back ahead of its publication. No release and no revision gets a number up to that one, also
  where a kill or a fault kept it from ever being given. Behind a call-off no pass checks or lays it.
- The host then takes a release anew. A later one that it may take comes in directly. Else the one that runs comes in again with the very tree that the
  campaign has, under a higher number, and its checks run once more. That begins no trial.
- A later word takes the place of one that is not done. A way back that has passed its checks by then can still be laid first, also where its own file is
  gone. Where the later word is called off, the earlier one asks anew if its file still stands. Else the way back ahead of both counts again: one that is
  done, or one by `go-back`.
- A trial that the word failed stays failed. The next `advance` stops that release, and the campaign leaves it by the stop.
- All that a call-off needs stays in the host's own state, and goes once the way back is done. The host's report has what it had.
- No file ends a way back by `go-back`. A place of words that is closed or does not read calls nothing off.

**Reason:** in the case of #560 the campaign took its word back while its `ready` still refused the lay. The first quiet pass laid the earlier release all
the same, and the campaign stayed there until a later release came that it could take. A way back that is done stays, since a file can be lost, and the
release that did harm would then come back by itself.

**What it costs:**

- For a release on trial the call-off holds until the next `advance` alone.
- Where the release that runs comes in again, its checks run once more.
- The number of a campaign's own revision can go up by the call-off, with the same tree in it. A publication that failed leaves a number out.
- A way back that an earlier build noted names no word, so it is carried out as before. An earlier build that takes over the store can lay the earlier
  release. Whether the later one returns then depends on the way back that it read and on the release that it may take.
- A word that ends while its lay is under way counts as ended behind a way back that is done.

**Not taken:**

- A trial that opens again. Each job of the wait had to be judged ahead of the lay of a later release and ahead of a verdict from before the word. One
  that was missed let a release stand that had failed a job.
- The publication put back. The records of a store count upward, and three files and the state had to change as one.
- A list of each way back that a later word took the place of. A campaign that writes a new file at each pass made the report too long for its publisher.
- An end by another text in the same file. A line is done once for as long as its file stands, and a new line asks for another release.

**What would change it:** a campaign that needs its release to stay on trial behind a word that it took back.
