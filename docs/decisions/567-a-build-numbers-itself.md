## 2026-12-31: The version of a build comes from its commit

**Decision:** `kit-store/build.sh OUT [COMMIT]` makes the program that ships. It sets the version to `0.3.N`, where N counts the commits on the
first-parent line of `main` up to COMMIT. Each new merge raises N by one. The first such version is above 0.3.49, the last one that an edit gave.

- **It builds the merge of #568 and each later one.** An earlier commit lacks `kit-store` or says another version, and the script writes no program.
- **It takes a commit on that line alone.** A commit of a branch is refused, also behind its merge, since its count can be above that of the merge.
- **It builds in a new clone with an empty target directory.** So no file of an earlier build gives its version to a later commit. A clone that lacks
  a part of its history is refused.
- **The settings of the caller do not reach the compiler.** Cargo gets an environment of its own, a home of its own, the toolchain that the commit names
  and `/` as its directory. Another toolchain is refused, and so is a file of settings below `/`. The paths of the build and of the toolchain have fixed
  names in the program. With the settings of the caller one commit had two sums: a toolchain with `rust-src`, a debug profile and `CFLAGS` each changed
  the bytes. Those of a proxy and of the certificates go on, since `Cargo.lock` has the sum of each crate.
- **The C compiler and the linker are those of the machine,** as they are found in `PATH`, and have to work without settings. Two machines with other
  ones can still make two sums, so whoever ships compares two builds.
- **It asks the program for its version** ahead of writing it to OUT, and prints the version, the commit and the SHA-256. It fails where OUT stands
  already.
- **A build with `KIT_STORE_VERSION` unset says 0.3.100,** as `cargo` alone makes it. No release has that version. It is above 0.3.49, so the tests and
  the rehearsals take such a program for a later build, and below each version of `build.sh`.
- The versions have gaps on the hosts, since not each merge ships. Nothing reads the distance between two of them.

**Reason:** by the owner's word of 31 December 2026 no step of an ordinary release is made by hand. The edit of the version was one. A change
that was merged without it had the version of the build ahead of it.

**What it costs:** each build for a release fetches the repository and its crates, and compiles everything.

**Not taken:**

- A build script of Cargo that counts in each build. Its review found a warm target directory that gave the version of another commit, and builds that
  failed for want of a clone.
- A commit by a program that raises the version on `main`. It needs a right to write there, and it starts the checks once more for each merge.
- The number of a run of the hosted checks. A build at another place could not find it from the commit.

**What would change it:** a second line of releases beside `main`.
