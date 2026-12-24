## 2026-12-24: The last read and the merge are two consecutive operations, and a deleted report stays a stated limit

**Decision:** this entry changes "Every condition of a merge is read again at
the one head it lands". It takes nothing from that entry and only narrows what
an agent may do under it.

The last read of that entry and the merge are the merger's two consecutive
operations: behind the read's last call the merger's next act is the merge,
and a merger that did any other act in between reads every condition again.
An unchanged commit id shows that no commit was added and nothing more: a
failure of the README's checks or the hold of a review recorded at that head
moves no commit id. The host holds no condition of a merge at acceptance, so
it accepts the merge also where one of the two was recorded at that head
between the last read and the merge: the last read establishes the conditions
up to its own time, which is a limit that this entry states. Behind the merge
the merger reads every condition once more at the landed head, and reports on
the pull request each failure and each hold that the host shows as recorded
at that head in that time.

The checks of that entry on an edited and on a hidden report stand as
written. The host shows a merger the edit history and the hidden state of a
comment that stands; of a deleted one it shows no text, at most an event that
a comment was deleted. Which record or which control of the host preserves a
deleted report is the owner's rule to give, and open, recorded as the entry
"What an entry of this file may hold over in `AGENTS.md`" and every later
entry that changes it, itself or through another entry that does, ask. Until
then this entry gives no rule for a deleted report: that entry's words on a
removed failure stand as written, and nothing here lets a head count as green
where a report may have been deleted.

**Reason:** issue 82, row C19 and the third finding at high. The merge was
bound to the head's commit id alone, and on 24 December 2026 `main` carried
no protection and the repository no ruleset. No read of the host shows that a
failure was recorded and then deleted, and a rule that passes a head over
that would take from a condition of a merge, which only the owner's word
does.

**What would change it:** the owner's word.
