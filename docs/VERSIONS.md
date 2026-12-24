# Versions and licenses

The pinned versions of the components that the runtime builds and runs on, each with its license.
`./check.sh` looks up each pin of the tree in this document as the string between backquotes, the
SDK's core apart, and ends above status 0 with the pin named where such a pin is missing here. The
pins stand in the tree in one place each: the toolchain in `rust-toolchain.toml`, the SDK's crates
in `Cargo.lock`, the core's in `Cargo.toml` as well, and the server's version, the sums of its two
Linux archives and the PostgreSQL major at the head of `check.sh`.

| Component | Pin | License | Read from | OSI name |
|---|---|---|---|---|
| Rust toolchain, with rustfmt and clippy | `rust 1.99.0` | MIT or Apache 2.0, at the user's choice | https://github.com/rust-lang/rust/blob/1.99.0/COPYRIGHT | The MIT License; Apache License, Version 2.0 |
| Temporal server, from its release archive | `temporal-server 1.32.4`; linux_arm64 `d6888a596f677a4b73bdba975a696c3f94a83d8254e5f92b0d760d5c3d9b5715`, linux_amd64 `ea538f63d02a457e00780411768fd0eedaef4077b8c232db2293c7ce6b8250d4` | MIT | https://github.com/temporalio/temporal/blob/v1.32.4/LICENSE | The MIT License |
| Temporal Rust SDK, the crates `temporalio-sdk`, `temporalio-client` (with its feature `vendored-protox`) and `temporalio-sdk-core` (with its feature `disable_workflow_task_chunking`) | `temporalio-sdk 1.4.0`, `temporalio-client 1.4.0`, `temporalio-sdk-core 0.13.0` | MIT | https://github.com/temporalio/sdk-rust/blob/v1.4.0/LICENSE.txt | The MIT License |
| PostgreSQL, the server programs of the major | `postgresql 19` | PostgreSQL License | https://www.postgresql.org/about/licence/ | The PostgreSQL License |

The sums are those that the release's `checksums.txt` names. `./check.sh` ran on the Linux arm64
archive, and holds it to its sum on every run; the Linux amd64 archive rests on its sum alone,
with no run on that platform.

The build also takes the host's C compiler, assembler and linker, for the crate `aws-lc-sys`
that the SDK's client brings; no pin holds them. An outside reader measured on Linux arm64 that
GCC 11.5.0 and GCC 14.2.1 gave one build two sums, so a stated sum of the binary holds for the
record's Rust toolchain and C compiler together.

## The PostgreSQL major

The major is 19, the newest stable one when it was pinned (19.0, released on 2026-11-19).
Temporal's self-hosted guide, on the page of the PostgreSQL visibility store
(https://docs.temporal.io/self-hosted-guide/visibility/postgresql, read on 2026-12-20), reads:
"PostgreSQL v9.6 and later. Advanced Visibility is available on PostgreSQL v12 and later with
Temporal Server v1.20 and later." Its page on persistence
(https://docs.temporal.io/temporal-service/persistence, read on 2026-12-20) names the versions
of its test pipelines: "PostgreSQL 13.18, 14.15, 15.10 and 16.6". No page read names a version
for v1.32.4, and none names 19 as tested upstream. The evidence for 19 is this project's own:
`./check.sh` sets up both schemas and passes its stack tests on PostgreSQL 19.0. The pin on 19 is
the project's decision, recorded under "The PostgreSQL major is the newest stable one", which takes
the place of the major in "The pinned stack, and the local stack as processes of the caller"
(`docs/DECISIONS.md`).

The schema of the visibility store creates the extension `btree_gin`; the README's prerequisites
name the package that holds it.

A host holds one major by the distribution's packages: on Amazon Linux 2023 the packages of two
majors conflict with each other, and each set lays `initdb`, `pg_ctl` and `postgres` at one path.
A reader that needs a second major on that host, as for a record of a release whose commit pins
another one than `main` does, lays that major's four packages, `postgresql<major>`,
`postgresql<major>-private-libs`, `postgresql<major>-server` and `postgresql<major>-contrib`, in
a directory of its own with `rpm2cpio` and `cpio`, and runs the command with that directory's
`usr/bin` first on the `PATH` and its `usr/lib64` in `LD_LIBRARY_PATH`. `./check.sh` passed so on
PostgreSQL 19.0 laid beside an installed 17.12.
