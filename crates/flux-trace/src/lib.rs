//! # flux-trace
//!
//! Dialect-tagged FLUX execution-trace records: a neutral step format plus an
//! opcode-to-semantic-class map, so geometry can be measured across runtimes
//! that disagree on opcode bytes.
//!
//! ## Why this exists
//!
//! The Rust FLUX VM (`flux-core`) and the Python FLUX VM (`flux-runtime`, System B)
//! do not agree on what an opcode byte means:
//!
//! | byte | flux-core (Rust) | flux-runtime System B |
//! |---|---|---|
//! | `0x00` | `NOP` | `HALT` |
//! | `0x01` | `MOV` | `NOP` |
//! | `0x08` | `IADD` | `INC` |
//! | `HALT` | `0x80` | `0x00` |
//!
//! An evaluator that consumes the other runtime's bytecode is therefore not
//! measuring the program that runtime ran. This crate fixes that at the
//! contract level: **the trace is the contract, and the trace is
//! dialect-tagged**.
//!
//! No consumer of this crate decodes a raw opcode byte to mean anything. A
//! step record carries a *semantic class*; the class is produced by a
//! versioned, per-dialect map ([`ClassMap`]). Decoding a trace with the wrong
//! dialect's map is an error, not a reinterpretation
//! (see `Trace::decode` and the `dialect_mismatch` test).
//!
//! ## What this crate is NOT
//!
//! - It is **not** a bytecode interpreter and it executes nothing.
//! - It is **not** `fluxvm` (the published Rust FLUX VM crate) — it never
//!   assembles, disassembles or runs FLUX bytecode.
//! - It is **not** a measurement crate: it computes no energy, no holonomy
//!   defect and no obstruction. Those crates consume these records.
//!
//! ## Layout
//!
//! - [`dialect`] — dialect identity and the register file of each dialect.
//! - [`class`] — the semantic class vocabulary and the per-dialect
//!   opcode-to-class map.
//! - [`record`] — the step record, the trace, and the `flux-trace/v1` text
//!   format.
//! - [`manifest`] — the declared manifest (conserved / fuel / wind / outputs
//!   / window) and its laws.
//! - [`parse`] — a reader for the documented subset of
//!   `FluxTracer.to_json()`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod class;
pub mod dialect;
pub mod manifest;
pub mod parse;
pub mod record;

pub use class::{Class, ClassEntry, ClassLookup, ClassMap, ClassStatus, ClassWarnings, Coverage};
pub use dialect::{Dialect, RegisterFile, RegisterId, RegisterKind, RegisterRole, RegisterSpec};
pub use manifest::{Manifest, ManifestError, ManifestField};
pub use parse::{parse_fluxtracer, parse_fluxtracer_with, ParseError, ParseOptions};
pub use record::{
    decode, Decoded, Flags, MemWrite, RegisterValue, RegisterWrite, StepRecord, Trace, TraceError,
};
