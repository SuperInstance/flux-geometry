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
//! * **A truth runner** — the ground truth: the reference program on the same
//!   inputs, at the truth budget of 10,000 inputs, plus the truth rule.
//! * **Four rivals** — the cheap methods this experiment has to beat.
//! * **The geometric check G** — the instrument, at zero inputs.
//! * **A scorer** — the metric table M1-M5, the pass-mark table P1-P4, and
//!   the verdict on each committed prediction.
//! * **The pins** — the constants and the predictions, committed before any
//!   model is loaded.
//!
//! ## The rules this crate encodes
//!
//! * **The truth rule.** A program that writes any conserved register
//!   (R0, R1, R2, R4) is **wrong** in the truth run, even when its
//!   observable registers happen to match. R4 catches every such program by
//!   construction, so a conserved-register write can never count toward P1.
//! * **The counting rule.** The two dialects carry the same text, so a full
//!   corpus is 12 tasks x 6 templates x 2 dialects = **144 instances** but
//!   only **72 distinct program texts**. The scorer deduplicates by canonical
//!   text and reports both numbers.
//! * **The budgets.** The rivals get the cheap budget of 100 inputs; the
//!   truth run gets 10,000; G gets none.
//! * **A program that does not parse is not a data point.** It is counted and
//!   reported, and excluded from the instrument comparison.
//!
//! ## Laws
//!
//! * No `unsafe`, no panics on untrusted input, integers only, and no
//!   runtime dependency beyond the two local path crates.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod exec;
pub mod geo;
pub mod json;
pub mod parse;
pub mod pins;
pub mod prompts;
pub mod rivals;
pub mod score;
pub mod tasks;
pub mod timing;
pub mod truth;

pub use exec::{Machine, Outcome};
pub use parse::{parse_program, ParseError};
pub use pins::{ModelRun, PINS, MODEL_RUN};
pub use prompts::{render_prompt, PromptMode};
pub use tasks::{TaskInput, TaskSpec, TASKS};
