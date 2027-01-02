//! # flux-model-corpus
//!
//! The harness of experiment **B1 (the "Geometric Turn")**: the model-facing
//! corpus, the instruments that score a model's programs, and the pins that
//! were committed before any model was loaded.
//!
//! ## What this crate is
//!
//! * **A task set** — twelve task specs, each with a prose statement, a
//!   reference program in the textual assembly, a deterministic input
//!   generator, an observable contract, and a single stated defect.
//! * **A prompt set** — six prompt templates (they differ by *wording*, not
//!   by sampling) and two dialect framings, rendered per
//!   (task, template, dialect).
//! * **A parser** — model text (untrusted) to instructions, with an error
//!   enum on every failure path and no panics.
//! * **An executor** — a bounded, deterministic run of one program on one
//!   input.
//! * **The pins** — the constants and the predictions, committed before any
//!   model is loaded.
//!
//! ## Laws
//!
//! * No `unsafe`, no panics on untrusted input, integers only, and no
//!   runtime dependency beyond the two local path crates.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod exec;
pub mod json;
pub mod parse;
pub mod pins;
pub mod prompts;
pub mod tasks;

pub use exec::{Machine, Outcome};
pub use parse::{parse_program, ParseError};
pub use pins::PINS;
pub use prompts::{render_prompt, PromptMode};
pub use tasks::{TaskInput, TaskSpec, TASKS};
