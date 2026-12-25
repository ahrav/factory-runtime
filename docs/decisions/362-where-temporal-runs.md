## 2026-12-25: One Temporal server runs on the host that holds the records of its first task

**Decision:** the factory runs one Temporal server, made by `stack/keep.sh`, on
the host that holds the records of the first task: the decisions that fall due
on the factory's incidents. The server, its PostgreSQL cluster, the worker and
the caller stand on that one host as services of one login, and every listener
stands on the loopback address. The hosts of the campaigns run no server and
no worker. A dump of both databases is written each hour. The public text names
neither the host nor its account; the maintainers' notes do.

**Reason:** the runtime's worker reads and writes the request's files, the
holders' file and the target on its own disk, so it stands beside the records
that it changes. The records of this task stand on one host, and so do most of
the sessions that decide. A server on each campaign's host would be some thirty
databases to keep for a task that none of them holds. A server that several
hosts reach needs a login and encryption, which the pinned set-up leaves out
(docs/TRUST.md). With the server, the database and the worker killed five
seconds ahead of a due time on that host, the decision passed on time.

**The price:** that host is a single point of failure. While it is down no
decision passes, and a lost disk loses what the last dump lacks. A rule of the
factory that opens an incident where a due decision stays with its holder reads
the same records without the runtime, and it tells of a runtime that stands
still.

**What would change it:** a second task whose records stand on another host; a
move of the records, which takes the server along by `dump` and `psql`; or a
measured loss of decisions behind an outage of the host.
