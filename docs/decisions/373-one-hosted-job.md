## 2026-12-25: A pull request takes one hosted job, which runs the parts its change can reach

**Decision:** this entry changes "A pull request takes three hosted parts on arm64,
and `main` takes amd64 as well" (docs/decisions/323-hosted-ci-in-three-parts.md). A
pull request's run is the one job `checks`, on arm64. It builds the test programs
once, and rustfmt, clippy, the plain tests, the kit store's tests, the walks and
the stack's cases run beside each other. `.github/reach.sh` reads the names of the
changed files and leaves out the stack's cases, the walks or the kit store's tests
where the change cannot reach them. A file that it does not know starts all three.
A run of `main` leaves nothing out, and runs the same job on amd64 beside it, under
the name `amd64`. That job's failure fails the run and leaves `checks` as it ended.

The walks, `tests/transitions.rs` and each `tests/*_walk.rs`, are built with the
package optimized, and so are those that `./check.sh cases` replays across two
builds. Everything else is built unoptimized. The stack's cases run eight at a
time, and the other tests run under `nice`. One walk runs at a time. Temporary
files stand in memory.

**Reason:** a run had four jobs that waited for a runner each, `checks` behind the
other three. Five such runs of 25 December took 31 to 44 minutes from the push to
the verdict, the middle one 33, and 21 to 28 minutes of work. Trials of this job
with every part took 10.6 to 15.4 minutes on arm64 (the runs 51764479917 and
51771301602), and one for a changed document 3.9 (51769018409).

- The walks of two builds took 240 seconds unoptimized and 95 optimized, on 4
  cores with the dependencies built.
- Two of the walks at once held 11 GB of memory, and one held 6 GB. The runner has 16.
- The kit store's tests took 201 seconds in the one arm64 run with the cache that had them
  on the disk, and 116, 125, 126 and 163 in the four that had them in memory. The
  runners differ by as much, so this figure is weak.
- At twelve cases at a time one case failed on each platform (the run
  51751602297). It failed at eight as well, on a slow runner (51759723088). Its
  duty of 3 seconds could end ahead of the laying that it waits for. The duty is
  10 seconds now.

**The price:** a fault that a part left out would have shown is found on `main`,
behind the merge, as one that amd64 alone shows is.

**What would change it:** a fault on `main` in a part that `.github/reach.sh` left
out of the pull request's run, or a second case of the stack that misses a deadline
in this job alone.
