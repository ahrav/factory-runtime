## 2026-12-22: A file under an access list lends its owner's bits alone, in every place that lends a mode

**Decision:** one function tells whether an open file carries an extended access
list or its list cannot be asked for, and the three places that lend a mode ask
it: a replaced read-out and a checkpoint's copy (issue 199), the request file,
through the handle that gave its bytes, and a standing instruction. Such a file
lends its owner's bits alone, and the runtime parses no list. Where the directory
in which a request's entry or a replaced instruction is made, or the deepest
above it that stands, holds a default list, the file's mode is lent as it reads;
where that directory cannot be asked, the owner's bits alone; a replaced read-out
does not ask it. The export's own entries take the modes that the request file
lends, as a new read-out does, each by the directory in which it is made.

**Reason:** under a list a mode's group bits are the list's mask, so a request
file at 600 with one reader named lent 640 and 750 to a group that the list gave
nothing, and the export laid that request's text at 644 (issue 227). A file made
under a default list carries a list by its directory's rule and by no act of its
owner, and there the kernel puts the lent bits on that list's mask, so a shared
directory stays shared. Lending what the entries give would have the runtime
parse lists.

**What would change it:** a request that states who may read its files.
