## 2026-12-22: `record` ends at status 3 where no connection to the server was made

**Decision:** `record` ends at status 3, no longer at 1, where no connection to
the server was made, with the connection's line as it was and nothing written.
This adds a case to the statuses of `record` in the entry "What `record` and
`transfer` say of an update that the engine ended or the server does not hold"
(`153-ends-of-record-and-transfer.md`), whose others stand. It changes `record`
alone: the two other reads, `export` and `allocation`, stay at 1. It ends at 3
as well where the server took the connection and answered the question for the
namespace by another status than not-found, while a namespace that the server
does not hold is the caller's misnaming and stays at 1.

**Reason:** a `request` that the server's absence ends names `record` as the
next step, and status 1 of `record` is a word about the update: the engine
ended it with no reply, or the namespace holds none of the id. A script that
branches on the status took an outage for that settled end. `export` and
`allocation` have no status that means no outcome: each ends at 1 wherever it
wrote nothing, so their 1 states no end of an update.

**What would change it:** a status of `export` or `allocation` that tells a
settled end from no answer, or a `request` that names another command.
