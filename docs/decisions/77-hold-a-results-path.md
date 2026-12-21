## 2026-12-21: One update holds a result's path, from its take to its reply

**Decision:** a result's path is held by one request: the file `holds/<the result's file name>`
beside the result, whose one line is the request's id and no name of the engine's. The laying,
the application and the reply each take it ahead of their work by the writer's once-only
publication, so that of two takers one links and the other reads what stands: an equal line
counts as taken, another line ends the activity at once, and a laying or an application that
finds an entry at the result's path behind its take ends at once as well. A reply under another's
hold writes nothing, unless its own equal result stands; behind its result's link, and behind an
end at once at another entry at the path, it removes its own hold, and no other part of the
runtime removes one. `request` writes no hold: it reads the hold behind its look at the result's
path, asks the engine in its own namespace whether the holder's update is open, starts nothing,
and names the holder, or the file an operator removes where the holder's update ended or the
engine does not know its id. It also refuses an id whose instruction stands beside the result.
`holds` joins `assignments` and `runs` as a name a request's result may not take. No format's
version and no field of the record changes; a portable checkpoint passes holds over, and a
resumed duty takes its hold where it next lays, applies or replies.

**Reason:** a second request on the path of an open update was started and its instruction laid,
and with both answered ahead of the first's reply both changes were applied (issue #33's round 2,
C29). The smaller way, a look at the result's path ahead of the applier's start with the reply's
refusal named, leaves the window from the second update's start to the first's reply open: the
second instruction is laid, and both applications start ahead of the first's reply. The take in
each activity closes it for the runtime's own second request, with no lock: a taker links and
never replaces a name, and the one remover is the holder's own reply.

**What would change it:** a caller that needs `request` to join an open update, or to free an
ended update's hold itself; a deployment where one result directory is served by two namespaces,
whose window this design leaves open; or a measured case where a reply's attempt that hangs
between its read of the hold and its removal frees a later holder's path.
