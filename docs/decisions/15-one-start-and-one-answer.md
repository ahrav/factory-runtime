## 2026-12-21: An update is started and answered by one library call each

**Decision:** `workflow::start` and `workflow::answer` of the library hold the
start of an update and the signal of an answer. The binary's `request` and
`answer` and the workload of `./bench.sh` call them, and none states the
start's options or the signal for itself.

**Reason:** `docs/PERFORMANCE.md` says an update of the workload starts as
`request` starts it, and the harness held a copy of that start and of the
answer's signal. A change of `request` would have left the copy behind with
no test failing, and both arms of a comparison would have run the old start.

**What would change it:** a start that the command and the workload have to
make differently, stated in `docs/PERFORMANCE.md`.
