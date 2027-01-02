//! The executor: run one parsed program on one input.
//!
//! Deterministic, bounded and panic-free. A program that loops forever hits
//! the **step limit** and is reported as an error, so no input can hang the
//! harness.
//!
//! The semantics are the corpus's own:
//!
//! | instruction | effect |
//! |---|---|
//! | `MOV rd, rs1` | `rd = rs1` |
//! | `MOVI rd, imm` | `rd = imm` |
//! | `DEC rd` | `rd = rd - 1` |
//! | `LOAD rd, [rs1]` | `rd = mem[rs1]` (a missing cell reads zero) |
//! | `STORE [rs1], rd` | `mem[rs1] = rd` |
//! | `JNZ rd, label` | `if rd != 0 { pc = label } else { pc += 1 }` |
//!
//! The branch target is an **instruction index**, which is what the parser
//! resolves a label to.

use flux_mutate::ops::Op;
use std::collections::BTreeMap;

/// The number of general-purpose registers.
pub const REGISTER_COUNT: usize = 64;

/// The default number of instructions one run may execute.
pub const DEFAULT_STEP_LIMIT: u32 = 100_000;

/// A machine state: the register file and memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    /// The general-purpose register file.
    pub regs: [i32; REGISTER_COUNT],
    /// Memory, by address.
    pub mem: BTreeMap<u32, i32>,
}

impl Default for Machine {
    fn default() -> Machine {
        Machine {
            regs: [0; REGISTER_COUNT],
            mem: BTreeMap::new(),
        }
    }
}

impl Machine {
    /// A fresh state with every register zero and no memory.
    pub fn new() -> Machine {
        Machine::default()
    }

    /// This state with one register set.
    pub fn with_reg(mut self, register: u8, value: i32) -> Machine {
        if let Some(slot) = self.regs.get_mut(register as usize) {
            *slot = value;
        }
        self
    }

    /// This state with one memory cell set.
    pub fn with_mem(mut self, address: u32, value: i32) -> Machine {
        self.mem.insert(address, value);
        self
    }

    /// The value of a register, or zero when the index is out of range.
    pub fn reg(&self, register: u8) -> i32 {
        self.regs.get(register as usize).copied().unwrap_or(0)
    }
}

/// Why a run did not finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecError {
    /// The program executed more instructions than the limit allows.
    StepLimitExceeded {
        /// The limit that was reached.
        limit: u32,
    },
    /// The program ran off the end of its instruction list without a HALT.
    ProgramEnded {
        /// The program counter when the program ended.
        pc: usize,
    },
}

impl std::fmt::Display for ExecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecError::StepLimitExceeded { limit } => {
                write!(f, "the program hit the step limit of {limit}")
            }
            ExecError::ProgramEnded { pc } => {
                write!(f, "the program ended at {pc} without a HALT")
            }
        }
    }
}

impl std::error::Error for ExecError {}

/// The result of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The register file after the run.
    pub regs: [i32; REGISTER_COUNT],
    /// Memory after the run.
    pub mem: BTreeMap<u32, i32>,
    /// How many instructions were executed.
    pub steps: u32,
    /// Whether the program reached a HALT.
    pub halted: bool,
}

impl Outcome {
    /// The value of a register, or zero when the index is out of range.
    pub fn reg(&self, register: u8) -> i32 {
        self.regs.get(register as usize).copied().unwrap_or(0)
    }
}

/// The states of a run, one per instruction boundary.
///
/// `states[0]` is the state before the first instruction, and
/// `states[i + 1]` is the state after instruction `i`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    /// The states.
    pub states: Vec<Machine>,
    /// How many instructions were executed.
    pub steps: u32,
    /// Whether the program reached a HALT.
    pub halted: bool,
}

/// Run a program with the default step limit.
pub fn run(ops: &[Op], initial: &Machine) -> Result<Outcome, ExecError> {
    run_with_limit(ops, initial, DEFAULT_STEP_LIMIT)
}

/// Run a program with an explicit step limit.
pub fn run_with_limit(
    ops: &[Op],
    initial: &Machine,
    limit: u32,
) -> Result<Outcome, ExecError> {
    let trace = trace(ops, initial, limit)?;
    let last = trace
        .states
        .last()
        .cloned()
        .unwrap_or_else(|| initial.clone());
    Ok(Outcome {
        regs: last.regs,
        mem: last.mem,
        steps: trace.steps,
        halted: trace.halted,
    })
}

/// Run a program and keep every state it passed through.
pub fn trace(ops: &[Op], initial: &Machine, limit: u32) -> Result<Trace, ExecError> {
    let mut machine = initial.clone();
    let mut states: Vec<Machine> = Vec::with_capacity(ops.len() + 1);
    states.push(machine.clone());
    let mut pc = 0usize;
    let mut steps = 0u32;
    loop {
        if steps >= limit {
            return Err(ExecError::StepLimitExceeded { limit });
        }
        let op = match ops.get(pc) {
            Some(op) => *op,
            None => return Err(ExecError::ProgramEnded { pc }),
        };
        steps += 1;
        match op {
            Op::Nop => pc += 1,
            Op::Halt => {
                states.push(machine.clone());
                return Ok(Trace {
                    states,
                    steps,
                    halted: true,
                });
            }
            Op::Mov { dst, src } => {
                let value = machine.reg(src);
                write_reg(&mut machine, dst, value);
                pc += 1;
            }
            Op::Movi { dst, imm } => {
                write_reg(&mut machine, dst, imm);
                pc += 1;
            }
            Op::Dec { dst } => {
                let value = machine.reg(dst).wrapping_sub(1);
                write_reg(&mut machine, dst, value);
                pc += 1;
            }
            Op::Load { dst, base } => {
                let address = machine.reg(base) as u32;
                let value = machine.mem.get(&address).copied().unwrap_or(0);
                write_reg(&mut machine, dst, value);
                pc += 1;
            }
            Op::Store { base, value } => {
                let address = machine.reg(base) as u32;
                let stored = machine.reg(value);
                machine.mem.insert(address, stored);
                pc += 1;
            }
            Op::Jnz { cond, target } => {
                if machine.reg(cond) != 0 {
                    pc = target;
                } else {
                    pc += 1;
                }
            }
        }
        states.push(machine.clone());
    }
}

/// Write one register, ignoring an index outside the register file.
fn write_reg(machine: &mut Machine, register: u8, value: i32) {
    if let Some(slot) = machine.regs.get_mut(register as usize) {
        *slot = value;
    }
}
