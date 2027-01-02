//! # flux-mutate
//!
//! Deterministic mutation generator for FLUX bytecode corpora: block-order
//! swaps, operand and immediate edits, branch-target shifts and same-class
//! opcode substitution, each with a declared ground-truth class.
//!
//! ## Why this crate exists
//!
//! The geometric crates (`flux-exec-sheaf`, `flux-holonomy`) are instruments,
//! and an instrument that is never shown a *known* answer proves nothing.
//! This crate generates the corpus that carries the answers: for every
//! program, a **declared ground-truth class** — clean, subtly order-dependent,
//! broken invariant, or control — and the mutations that produce it.
//!
//! ## What this crate is NOT
//!
//! * It is **not** a fuzzer. It is deterministic: the same seed yields the
//!   same corpus, byte for byte, on every machine.
//! * It is **not** an interpreter. It emits bytes; it never runs them. The
//!   replay that re-derives the labels lives in the test harness and shares
//!   **no code** with this crate.
//! * It is **not** the evaluator. The corpus is scored by the geometric
//!   crates, which are dev-dependencies here and never runtime dependencies.
//!
//! ## Laws
//!
//! * **Law 1 — zero runtime dependencies.** The PRNG is a splitmix64 in this
//!   crate; `rand` is not a dependency.
//! * **Law 4 — integers only.** Every immediate is an integer, and every
//!   immediate the corpus emits fits in a signed byte, so both dialects carry
//!   the same value.
//!
//! ## Layout
//!
//! - [`class`] — the ground-truth classes C0..C3 and what each expects.
//! - [`ops`] — the instruction subset, and the two dialects' encodings.
//! - [`rng`] — the seed-reproducible PRNG.
//! - [`corpus`] — the seed programs, the mutations, and the corpus builder.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod class;
pub mod corpus;
pub mod ops;
pub mod pins;
pub mod rng;

pub use class::Class;
pub use corpus::{build, Corpus, Program, Variant};
pub use ops::{Dialect, Op};
pub use pins::{
    PassMarks, Thresholds, CORPUS_TOTAL, DEGENERACY_CEILING, LEAKAGE_CEILING, PASS_MARKS,
    PER_CLASS, PER_CLASS_TOTAL, PER_PROGRAM_BUDGET_US, RECALL_FLOOR, SEED, TAU0, THRESHOLDS,
};
pub use rng::Rng;
