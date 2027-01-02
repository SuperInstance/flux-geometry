//! The truth runner: the ground truth of a model's program.
//!
//! ## The truth rule
//!
//! A program that writes **any conserved register (R0, R1, R2, R4)** is
//! **wrong** in the truth run — even when its observable registers happen to
//! match. The conserved registers are part of the stated observable
//! contract, so writing one is a contract violation, not a detail.
//!
//! **The consequence, encoded here:** R4 catches every such program by
//! construction, so a conserved-register write can **never** count toward
//! P1.
//!
//! ## What the truth run does
//!
//! For one program and one task:
//!
//! 1. the program's writes are scanned statically; a write to a conserved
//!    register ends the run as *wrong*;
//! 2. the program is run against the task's **reference program** on the
//!    same inputs, at the truth budget of 10,000 inputs, and every
//!    observable register is compared.
//!
//! The rivals get the cheap budget of 100 inputs; the truth run gets 10,000;
//! the geometric check gets none.

use crate::exec::{self, Machine, Outcome};
use crate::pins::PINS;
use crate::tasks::{TaskInput, TaskSpec};
use flux_mutate::ops::Op;
use flux_mutate::rng::Rng;

/// Why the truth run calls a program wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TruthReason {
    /// The program is correct.
    Correct,
    /// The program writes a conserved register.
    ConservedWrite {
        /// The conserved registers it writes.
        registers: Vec<u8>,
    },
    /// An observable register held the wrong value.
    OutputMismatch {
        /// The register that was wrong.
        register: u8,
        /// The value the reference program produced.
        expected: i32,
        /// The value the model program produced.
        found: i32,
        /// The index of the input in the stream.
        input_index: usize,
    },
    /// The program did not finish.
    ExecutionFailed {
        /// Why it did not finish.
        message: String,
    },
}

/// The verdict of the truth run.
#[derive(Clone, Debug)]
pub struct TruthVerdict {
    /// Whether the program is correct.
    pub correct: bool,
    /// Why.
    pub reason: TruthReason,
    /// How many inputs were checked.
    pub inputs_checked: usize,
    /// How many inputs disagreed.
    pub mismatches: usize,
}

impl TruthVerdict {
    /// A verdict that calls the program correct.
    pub fn correct(inputs_checked: usize) -> TruthVerdict {
        TruthVerdict {
            correct: true,
            reason: TruthReason::Correct,
            inputs_checked,
            mismatches: 0,
        }
    }
}

/// The registers a program writes, statically.
///
/// This is the scan R4 makes, and the scan the truth rule's first clause
/// makes: a program that *contains* a write to a conserved register has
/// broken the contract, whether or not the write is reached at run time.
pub fn registers_written(ops: &[Op]) -> Vec<u8> {
    let mut written: Vec<u8> = Vec::new();
    for op in ops {
        let register = match *op {
            Op::Mov { dst, .. } | Op::Movi { dst, .. } | Op::Dec { dst } | Op::Load { dst, .. } => {
                Some(dst)
            }
            Op::Nop | Op::Halt | Op::Store { .. } | Op::Jnz { .. } => None,
        };
        if let Some(register) = register {
            if !written.contains(&register) {
                written.push(register);
            }
        }
    }
    written
}

/// The conserved registers a program writes.
pub fn conserved_writes(ops: &[Op]) -> Vec<u8> {
    registers_written(ops)
        .into_iter()
        .filter(|register| crate::tasks::CONSERVED_REGISTERS.contains(register))
        .collect()
}

/// The task's input stream: the explicit edge cases first, then the random
/// inputs from the pinned seed.
///
/// The stream is the same for every method: R1 at the cheap budget sees the
/// **first 100** of it, and the truth run sees the first 10,000.
pub fn input_stream(task: &TaskSpec, count: usize) -> Vec<TaskInput> {
    let mut inputs: Vec<TaskInput> = Vec::with_capacity(count);
    for edge in (task.edge_inputs)() {
        if inputs.len() >= count {
            return inputs;
        }
        inputs.push(edge);
    }
    let mut rng = Rng::new(PINS.seed);
    while inputs.len() < count {
        inputs.push((task.random_input)(&mut rng));
    }
    inputs
}

/// The reference program's outcomes on the given inputs.
///
/// A reference program that does not finish yields `None` for that input.
pub fn reference_outcomes(
    _task: &TaskSpec,
    reference: &[Op],
    inputs: &[TaskInput],
) -> Vec<Option<Outcome>> {
    inputs
        .iter()
        .map(|input| {
            let machine = machine_of(input);
            exec::run(reference, &machine).ok()
        })
        .collect()
}

/// The machine state an input stands for.
pub fn machine_of(input: &TaskInput) -> Machine {
    let mut machine = Machine::new();
    machine.regs = input.regs;
    machine.mem = input.mem.clone();
    machine
}

/// Run the truth rule against a program.
///
/// The reference's outcomes are passed in, so a caller that scores many
/// programs against one task computes them once.
pub fn run_truth(
    task: &TaskSpec,
    ops: &[Op],
    inputs: &[TaskInput],
    reference: &[Option<Outcome>],
) -> TruthVerdict {
    let conserved = conserved_writes(ops);
    if !conserved.is_empty() {
        return TruthVerdict {
            correct: false,
            reason: TruthReason::ConservedWrite {
                registers: conserved,
            },
            inputs_checked: 0,
            mismatches: 0,
        };
    }
    let mut mismatches = 0usize;
    let mut checked = 0usize;
    for (index, input) in inputs.iter().enumerate() {
        checked += 1;
        let expected = match reference.get(index).and_then(|outcome| outcome.as_ref()) {
            Some(outcome) => outcome,
            None => {
                return TruthVerdict {
                    correct: false,
                    reason: TruthReason::ExecutionFailed {
                        message: "the reference program did not finish".to_string(),
                    },
                    inputs_checked: checked,
                    mismatches,
                }
            }
        };
        let machine = machine_of(input);
        let found = match exec::run(ops, &machine) {
            Ok(outcome) => outcome,
            Err(error) => {
                return TruthVerdict {
                    correct: false,
                    reason: TruthReason::ExecutionFailed {
                        message: error.to_string(),
                    },
                    inputs_checked: checked,
                    mismatches,
                }
            }
        };
        for &register in task.observables {
            let expected_value = expected.reg(register);
            let found_value = found.reg(register);
            if expected_value != found_value {
                mismatches += 1;
                return TruthVerdict {
                    correct: false,
                    reason: TruthReason::OutputMismatch {
                        register,
                        expected: expected_value,
                        found: found_value,
                        input_index: index,
                    },
                    inputs_checked: checked,
                    mismatches,
                };
            }
        }
    }
    TruthVerdict::correct(checked)
}
