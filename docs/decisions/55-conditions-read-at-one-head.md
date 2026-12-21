## 2026-12-21: Every condition of a merge is read again at the one head it lands

**Decision:** this entry changes "The independent run has passed, and every
expected check is present". It takes away no condition of that entry or of
"What "CI is green" means while no hosted check runs the project's checks",
and only narrows what an agent may merge under them.

Immediately before the merge an agent reads again, at one commit id, every
condition of the two entries: the README's checks with each command and its
result in the pull request's body, the same checks in the independent
party's run, each hosted check and commit status reported, and each one
expected. The merge names that commit id as the head it lands
and is refused where the pull request's head has moved from that commit id;
where the merge cannot carry that condition, the agent does not merge.

A failure of the README's checks recorded on the pull request at a head
blocks the merge of that head for good; a pass recorded later counts at a new
head alone. Editing, hiding or removing a recorded failure does not clear it,
and where the merger cannot establish whether a failure was recorded at the
head, the head is not green.

A hosted check, once one runs the README's checks, lifts no condition of the
two entries: it is one more expected check.

A source that names nothing has not said that nothing is expected. The hold
of a review is expected on every head, and where no entry that records the
owner's word, as the entry "What an entry of this file may hold over in
`AGENTS.md`" and every later entry that changes it, itself or through
another entry that does, ask, names the review
process, the head is not green. This entry names none.

Three rules are the owner's to give and open: which account shows a result
as another party's, who the change's author is, and who beside the people
who hold the repository has standing as the independent party. Meanwhile an
agent reads the two entries as follows. An identity is an account that the
host authenticates and from which the author's runs cannot post; a name
written in a comment, a body or a commit is none. A merger that cannot tell
whether the author's runs can post from an account finds the head not green,
and while both sides post from one account no record meets the condition of
an identity other than the author's. A record counts only as its posting
account left it: one that an account the author's runs can post from has
edited, hidden or replaced yields no pass, and a record whose edit history
the merger cannot read yields no pass.
The change's author is every person or run that wrote any part of the change
and every run that started or instructed one of them, itself or through
another. A
pass counts only from a party that the merger can verify on the host as one
of the people who hold the repository: the repository's owner that the host
shows does; which other fact of the host shows a person as one of them is
the owner's to name, and until an entry names it, a pass from any other
account counts for nothing.
The owner's word on each rule will stand where an entry names the place, as
the entry "What an entry of this file may hold over in `AGENTS.md`" and
every later entry that changes it, itself or through another entry that
does, ask.
On a public repository any account can record a failure at a head and so hold
it for good; a rule that tells such a claim from a failure with standing is
the owner's to give, recorded as the entry "What an entry of this file may
hold over in `AGENTS.md`" and every later entry that changes it, itself or
through another entry that does, ask, and until then a recorded failure
blocks, whoever recorded it.

**Reason:** the review of the entry this one changes found that its last
read bound the merge to no head and left out the independent party's
record, that a pass behind a failure at one head and a hosted check or an
empty source could each be read as enough, and that the identity, the
author and the standing of the parties were undefined.

**What would change it:** the owner's word.
