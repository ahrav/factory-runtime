//! factory-runtime: a portable runtime for a software factory.
//!
//! The crate is under construction and holds the parts of the runtime built so far. README.md
//! states what the runtime owns.

// The workflow is the only caller of some of the update's parts.
#![cfg_attr(not(feature = "temporal"), allow(dead_code, unused_imports))]

pub mod allocation;
pub mod checkpoint;
#[cfg(feature = "temporal")]
pub mod connection;
pub mod deployment;
pub mod lines;
pub mod update;
#[cfg(feature = "temporal")]
pub mod workflow;
