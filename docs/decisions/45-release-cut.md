## 2026-12-21: The release's cut, its recorded build sum and the fixtures of the refusals

**Decision:** ahead of the tag `v0.1.0`, the record of the clean checkout (`docs/RELEASING.md`,
"Behind the landing", step 1) states the first line of `rustc --version` and of `cc --version`
and the SHA-256 of the built binary, built with the tree, the cargo home and the target directory
mapped to fixed names for the Rust compiler (`RUSTFLAGS`) and the C compiler (`CFLAGS`), and
summed without its debug sections and its build id. A reader's build by that line, on the
record's platform with its two compilers, has the record's sum. The manifest's `build.sha256`
stays the sum of `Cargo.lock`, an input of the build. The contract's fixtures under
`docs/contract/v0` hold refusals of the two readers by their fields, four repeated fields among
them; part 9 of the contract names the refusals that no test holds. The example's applier checks
a copy of the dashboard for a NUL byte, read once.

**Reason:** the binary holds the paths of its tree, of its cargo home and of its target
directory, and the documented line named the target directory anew at every run, so no two
builds had one sum and a reader could not tell its build from the record's. With the three paths
mapped, two builds from two clones at two paths gave one sum on one host. The C compiler is no
pin of the tree, and two versions of GCC gave one build two sums, so the sum holds only beside the
compilers the record names. As an outside reader measured at
`0313fa59ee4a4bbd5bc681c8ff69e6b9c7da2a4e`, ahead of the request's address, the fixtures there
told a right reader from 37 of 87 wrong readers with one rule broken, and with the 49 added files
from 84 of 87; at this change's head the same script, whose reader is older than the address,
kills 30 of the result reader's 32 mutants.
The applier's two reads of the dashboard made a line that another update appended between them
fail that update at `application`.

**What would change it:** a pin of the C toolchain in the tree, which would let the record leave
`cc --version` out; a build that holds no path, which would let the sum be of the binary as it
stands; or a release that publishes its binaries, whose sums would then be the release's own.
