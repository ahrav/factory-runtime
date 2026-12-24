## 2026-12-24: The last read and the merge are two consecutive operations, and a deleted report stays a stated limit

**Decision:** this entry changes "Every condition of a merge is read again at
the one head it lands". It takes nothing from that entry and only narrows what
an agent may do under it.

The last read of that entry and the merge are the merger's two consecutive
operations: behind the read's last call the merger's next act is the merge,
and a merger that did any other act in between reads every condition again.
An unchanged commit id shows that no commit was added and nothing more: a
failure of the README's checks or the hold of a review recorded at that head
moves no commit id. While `main` carries no protection and the repository no
ruleset, as on 24 December 2026, the host holds at acceptance the commit id
that the merge names and no other condition of a merge, so it can accept a
merge at an unchanged head whatever was recorded there: the last read
establishes each condition up to the call that read it and no later, which is
a limit that this entry states. Behind the merge the merger reads every
condition once more at the commit id the merge named, and reports on the pull
request what that read shows and the last read did not, a failure, a hold or
another condition unmet, or that it shows none, or that it was not whole.

The checks of the entry this one changes on an edited, a hidden and a removed
report stand as written. The host shows a merger the edit history and the
hidden state of a comment that stands; of a deleted comment, and of a
revision deleted from a comment's history, it shows no text, at most an event
or a mark that one was deleted. Which record or which control of the host
preserves a deleted report is the owner's rule to give, and open, recorded as
the entry "What an entry of this file may hold over in `AGENTS.md`" and every
later entry that changes it, itself or through another entry that does, ask;
an event of a deletion is a record that the owner could name, and this entry
names none. Until then this entry gives no rule for a deleted report, and
nothing here lets a head count as green where one may have been deleted.

**Reason:** issue 82, row C19 and the third finding at high: the merge was
bound to the head's commit id alone, and no read showed a removed failure.
What the host shows of a deletion rests on its documentation as read on 24
December 2026, which has a deleted comment leave a timeline event and a
deleted revision its author and time, and on REST reads of that day, on which
no deletion showed. A rule that passes a head over a deleted report would
take from a condition of a merge, which only the owner's word does.

**What would change it:** the owner's word.
