## 2026-12-22: A file under an access list lends its owner's bits alone, in every place that lends a mode

**Decision:** one function tells whether an open file carries an extended access
list or its list cannot be asked for, and the three places that lend a mode ask
it: a replaced read-out and a checkpoint's copy (issue 199), the request file,
through the handle that gave its bytes, and a standing instruction. Such a file
lends its owner's bits alone, and the runtime parses no list. The export's own
entries take the modes that the request file lends, as a new read-out does.

**Reason:** under a list a mode's group bits are the list's mask, so a request
file at 600 with one reader named lent 640 and 750 to a group that the list gave
nothing, and the export laid that request's text at 644 (issue 227). Lending what
the entries give would have the runtime parse lists.

**What would change it:** a request that states who may read its files.
