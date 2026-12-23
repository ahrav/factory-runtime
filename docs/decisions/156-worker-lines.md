## 2026-12-22: The worker says why an attempt failed, and which build it is

**Decision:** for each engine attempt that an activity's own code failed, the
worker writes one line on its standard error: `request <id>: <what> failed at
attempt <n>[, tried no more]: <why>`. `<what>` is the word of the record's
read-out: `lay`, `resolve` and `reply` for the workflow's own writes, which go
by the engine's attempt, and `install`, `apply` and `verify` for the actions
on the target, which go by the number of their attempt's directory: of the
making that started a command, else of the last making whose directory stands,
else none, which the line says. `tried no more` stands for an own write alone,
where no try cures the failure; how many attempts an action has is the
record's count, which the line does not claim to know. The runner writes the
first line of an attempt's `output.log`: the worker's process id and working
directory.

The program reads its commit at compile time from one variable of the build's
environment, `FACTORY_RUNTIME_COMMIT`, an empty value read as unset. One text,
`<version>` or `<version>+<commit>`, stands in `--version`, in the worker's
line at its start and as its build id. No build script reads it and no build
calls Git: the release's steps set it by the full commit id, and `./check.sh`
gives its earlier build that build's commit and leaves the variable as its
caller set it for the head's.

The worker's lines go through one thread and a bound of 256 waiting lines, a
working value, in place of a thread for the start's line and one for the
stop's. A line past that bound is lost.

**Reason:** an attempt's cause stood in the engine's history alone, so an
operator needed the engine's tools to learn why a laying was refused. The
record's words lead from a line to the attempt's directory and to the
read-out's entry. An action is one engine attempt each, so the engine's number
would read 1 on every line. An activity that writes the line itself would wait
behind a stream that takes no byte, and its report with it; a thread a line
would leave one more thread waiting at each failure.

**What would change it:** a caller that needs the lines in a form a program
reads, a stream whose lost lines matter, or an engine whose worker versioning
the project adopts, for which the build id would need a form of its own.
