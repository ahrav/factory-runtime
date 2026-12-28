## 2026-12-26: The publisher keeps a list of the campaigns that it expects

**Decision:** `owed` reads a file of expected campaigns, and no program adds a row to it or takes one out. The approved tree is
in that file by its digest, its place or both, with the time of the approval. [An approval names its
tree](475-an-approval-names-its-tree.md) says what each form approves.

A tree counts as owed only where its approval is later than the last release. An earlier one, or one with no time, is `unknown`,
since a program that ships owed trees by itself would put an old tree over a later release.

Every other doubt gives `unknown` too: two rows that approve two trees at one time, a release record that the channel does not show,
a head that has ended or is behind what a host has seen, and a release that lies in the channel and is not in the head. A wrong
`owed` puts an old tree over a later one, and a wrong `unknown` costs a look.

A campaign that runs the approved release and fails with its own revision of it is `failed`. The host then keeps the approved
files, but no later change of the campaign comes into use there.

**Reason:** a host reports the campaigns that it has. A campaign that never joined is in no report, so the reports alone cannot
show that it lacks its kit.

**What would change it:** a record of campaigns that another program keeps with the same fields. The file is then written from it.
