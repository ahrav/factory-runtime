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
| `kit-release/` | [The program](kit-release/README.md) that takes each merge which changes `kit-store` to the hosts |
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

## Public text

Every text of this repository is public. Commits, issues, logs and release files hold no credential, no
name of a host, an account or a session, no path under a home directory and no raw trace.
