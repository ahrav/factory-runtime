# factory-runtime

This repository holds the kit store of a software factory. `kit-store` brings each new release of a
kit into the campaigns of a host. A campaign stays on the last release that passed its checks, and no
person and no agent takes part in an ordinary update. It is one program with a timer. It needs no server.

[kit-store/README.md](kit-store/README.md) says how a host is set up, how a publisher ships and what the
store does in each fault.

| Place | What it holds |
|---|---|
| `kit-store/src/` | The program. `deployment/` keeps a store's records, installs a release, runs its checks and cleans up. The files beside it are the channel, the host's setup, the lay of files, the stages and the urgent road |
| `kit-store/tests/host.rs` | The store as a host runs it: the real program on a made channel |
| `kit-store/tests/` | Beside it, the rules of this repository: its workflows, the age of its crates, no Python |
| `kit-store/*.sh` | The setup of a host from the publisher's machine, and the rehearsals on a real login |
| `docs/TRUST.md` | What the kit store and the hosted checks trust |
| `docs/decisions/` | Each decision that stands, with its reason and what would change it |

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

They need the Rust toolchain that `rust-toolchain.toml` names, a C compiler, `jq`, `tar` and `zstd`. Each
pull request runs them on arm64 with the age and the advisories of its crates, and `main` runs them on
amd64 as well.

## The Temporal part

Up to 25 December 2026 this repository also held a runtime on Temporal: one duty with one owner, a
deadline, a handoff to a successor, a fenced application and a record. The factory's one task on it moved
to a script of 49 lines, and no other task needed it. It left `main`, and nobody maintains it.

- The tag `temporal-part` is the last commit that holds it, with its tests and its documents.
- The releases `v0.1.0`, `v0.2.0` and `v0.2.1` stand as they were cut. They have faults that a later commit
  repaired or that no commit did. [The decision](docs/decisions/436-temporal-part-archived.md) names them.

## Public text

Every text of this repository is public. Commits, issues, logs and release files hold no credential, no
name of a host, an account or a session, no path under a home directory and no raw trace.
