## 2026-12-25: A pull request takes three hosted parts on arm64, and `main` takes amd64 as well

**Decision:** this entry changes "Hosted CI runs the README's checks on each pull
request" (docs/decisions/323-hosted-ci.md). A pull request's run has the parts
`lint`, `tests-arm64` and `stack-arm64`, and `checks` behind them. A run of `main`
has `tests-amd64` and `stack-amd64` as well. On `main` one run is at work and one
waits, for the newest commit. The parts build the package `factory-runtime`
unoptimized, except for the two long walks. Runs of `main` save the compiled
dependencies and the earlier build of the stack's cases, and every run reads them.

**Reason:** a run had nine jobs. In three whole runs of 25 December the eight
parts waited 1.5 to 32 minutes each for a runner, and a run took 34 to 52
minutes. On a machine of 4 arm64 cores the test programs took 263 seconds to
build with the package optimized and the dependencies already built. On 4 cores
of a larger machine the same build took 58 seconds unoptimized.

**The price:** a fault that amd64 alone shows is found on `main`, behind the
merge. The merge queue then starts the failed run once more, and where it fails
again takes the landings back that stand behind the last green commit. A release
is tagged only where the run of `main` at its commit passed (docs/RELEASING.md,
"Behind the landing").

**What would change it:** a second fault on `main` within a month that only the
amd64 parts found.
