## 2026-12-21: A comparison keeps the trees of three base arms

**Decision:** `./bench.sh --against` keeps under `bench/` of the cache
directory the trees of 3 commits, each with its build: the one it compares
against and the 2 compared against last before it. Each comparison marks its
tree as used and removes the older ones without crossing a file system. A
directory there whose name is no commit's stays, and a tree that does not go
is named while the run goes on. This changes the first definitions of the
benchmark, under which every tree and its build stayed.

**Reason:** each tree holds a release build of the runtime with its
dependencies, one more for every commit compared against, and nothing removed
one. The builds stay apart, one in each tree: one target directory for every
base arm would hold one worker binary for all of them, so a comparison that
runs beside another would change the binary the other's arm runs. Three trees
hold the base a pull request is compared against, the base behind it once the
base branch has moved, and the base of a comparison that runs beside.

**What would change it:** a host where three builds are too many, or work that
compares against more than three commits by turns, which builds one again at
each turn.
