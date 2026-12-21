## 2026-12-21: What the runtime creates for a request takes the request file's access bits

**Decision:** one function, `modes`, gives the modes of a request's new
entries from the metadata at the request file's carried path, read when they
are created and never from the request's text: a file takes the request
file's access bits with owner read, a directory owner `rwx` and the file's
group and other bits with search where read stands, and 600 and 700 where the
path is not absolute or resolves to no regular file. Each create call the
runtime makes for a request is handed its mode: the attempt's directories,
`instruction.md` and `output.log`; the staging files of an instruction and of
the result, each looked up behind the directories' syncs; each directory a
laying and a reply create; and the staging file of `record --out` where
nothing stood, by the path the record carries. No mode is set behind a
creation. The mode handed holds no bit that the creating thread's umask
masks, as `/proc/thread-self/status` gives it, and no group or other bit
where that gives none. `UpdateResult::write`, which has no request, hands
600.

**Reason:** a request kept at mode 600 had its id, its change and its names
copied into files of 644 under directories of 755 at the usual umask (issue
83). A chmod behind the creation would leave the text readable for a moment,
and under a parent's default ACL the kernel applies no umask to a create
call's mode. A request at 644 under umask 022 gives 644 and 755, as before.

**What would change it:** a worker that runs as another user than the
requester, for whom equal bits name other parties; or a request that states
who may read its files.
