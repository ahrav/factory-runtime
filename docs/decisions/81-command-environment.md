## 2026-12-21: A command receives no connection setting, and its output stays out of the engine's history

**Decision:** the runner's one spawn, which the applier and the verifier
share, removes `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` from a command's
environment, and every other variable passes. The message of a stage's
failure for a command that ended above status 0 or wrote no evidence holds
the command's end and the path of its attempt's `output.log`, and no line of
its output, also behind the error of an evidence sync that failed. The
runner's own failure keeps its last lines for a local caller, and a
failure's details are as they were. `docs/TRUST.md` states what a command
inherits.

**Reason:** the engine keeps a failure's message in the update's history,
which each client of the namespace can read for as long as the namespace
retains it, and the local stack's server authenticates no client: a value
that a failing command printed stood there, and a command held the settings
by which a client reaches that server (issue 81). The whole output stands in
`output.log`, which the message now names. This is one boundary and no
isolation: a command runs as the worker's user, which can read the worker's
environment by other means.

**What would change it:** a server that authenticates its clients by a
credential in the worker's environment, which would be removed as well; an
allow-list of the variables a command receives; or a reader of a failed
stage that cannot reach the worker's host and needs lines of the output.
