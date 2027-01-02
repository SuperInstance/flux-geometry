//! The **independent interpreter** and the label derivation.
//!
//! The harness runs the bytes itself. It does not call the generator, it
//! does not call the instruments, and it shares no state with either: it has
//! its own state, its own arithmetic and its own notion of what an
//! instruction does.
//!
//! The **label derivation** is the point of the whole crate. A corpus whose
//! labels are written by the code that made the programs proves nothing, so
//! the harness re-derives every label from the bytes alone:
//!
//! * **is the program's conserved total the declared one?** (the C2 claim)
//! * **does the order of two adjacent blocks change what the program
//!   computes?** (the C1 claim, and the C0 and C3 "must stay silent" claim)
//!
//! ## What the order comparison does and does not model
//!
//! The comparison is over **data**: the register file and memory. A branch
//! has no *data* effect, so it does not make a pair order-dependent. That is
//! the right scope for this corpus, whose C1 class is specifically about
//! *memory footprints aliasing through a register* -- a data phenomenon. The
//! corpus's own branch is never taken (its condition register is never
//! written), and the harness **checks** that: a program whose branch was
//! taken is reported as such, because for such a program the data-only
//! comparison would not be a sound stand-in for the control flow.

use crate::harness::decoder::{DecodeError, Decoded, HInstr, REGISTER_COUNT};
use std::collections::BTreeMap;

/// The register the conserved total is declared over.
pub const CONSERVED_A: u8 = 1;
/// The second conserved register.
pub const CONSERVED_B: u8 = 2;
/// The third conserved register.
pub const CONSERVED_C: u8 = 0;
/// The fourth conserved register.
pub const CONSERVED_D: u8 = 4;
/// Every conserved register, in the order the corpus writes them.
pub const CONSERVED_REGISTERS: [u8; 4] = [CONSERVED_A, CONSERVED_B, CONSERVED_C, CONSERVED_D];
/// The declared conserved total.
pub const CONSERVED_TOTAL: i32 = 20;
/// The fuel register.
pub const FUEL: u8 = 5;
/// The winding-number register.
pub const WIND: u8 = 6;
/// The output register.
pub const OUTPUT: u8 = 3;

/// The harness's own semantic class.
///
/// It mirrors the vocabulary the instruments use, but it is the harness's own
/// type: the mapping is written here, from the class names, not imported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HClass {
    /// Value-producing arithmetic.
    Arith,
    /// Moving a value into a register.
    Move,
    /// Reading memory into a register.
    Load,
    /// Writing a register value into memory.
    Store,
    /// Control transfer.
    Branch,
    /// Stopping the program.
    Halt,
    /// Everything the vocabulary does not model.
    Other,
}

impl HClass {
    /// The class of an instruction.
    pub fn of(instruction: &HInstr) -> HClass {
        match *instruction {
            HInstr::Nop => HClass::Other,
            HInstr::Halt => HClass::Halt,
            HInstr::Mov { .. } | HInstr::Movi { .. } => HClass::Move,
            HInstr::Dec { .. } => HClass::Arith,
            HInstr::Load { .. } => HClass::Load,
            HInstr::Store { .. } => HClass::Store,
            HInstr::Jnz { .. } => HClass::Branch,
        }
    }
}

/// The harness's machine state.
///
/// Registers and memory only: the harness has no floating-point file, no
/// clock and no stack, because the corpus has none either and a harness that
/// invents state invents differences.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The general-purpose register file.
    pub regs: [i32; REGISTER_COUNT],
    /// Memory, by address.
    pub mem: BTreeMap<u32, i32>,
}

impl Default for State {
    fn default() -> State {
        State {
            regs: [0; REGISTER_COUNT],
            mem: BTreeMap::new(),
        }
    }
}

impl State {
    /// A fresh state with every register zero.
    pub fn new() -> State {
        State::default()
    }

    /// The value of a register, or zero when the index is out of range.
    pub fn reg(&self, register: u8) -> i32 {
        self.regs.get(register as usize).copied().unwrap_or(0)
    }
}

/// One executed step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The instruction's index in the program.
    pub index: usize,
    /// The instruction's semantic class.
    pub class: HClass,
    /// The registers the instruction writes.
    ///
    /// The harness derives them from its own decoder, so the label of "the
    /// invariant was broken at some point" rests on the bytes alone.
    pub writes: Vec<u8>,
    /// The observed coordinates **after** the step: the conserved total, the
    /// fuel, the winding number and the output.
    pub observed: Vec<i64>,
    /// The state **before** the step.
    pub pre: State,
}

/// The result of running a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    /// The executed steps.
    pub steps: Vec<Step>,
    /// The state after the last step.
    pub final_state: State,
    /// Whether the program halted.
    pub halted: bool,
    /// Whether a branch was taken.
    ///
    /// The corpus's branch is never taken; a program whose branch *was*
    /// taken is reported here, because the data-only order comparison is not
    /// a sound stand-in for control flow in that case.
    pub branch_taken: bool,
}

/// The observed coordinates of a state: total, fuel, wind, output.
///
/// The conserved total is the sum of **all four** conserved registers, not
/// of two of them: the corpus writes four conserved registers, each
/// exactly once, so that a break can be placed at four distinct places in
/// the program.
pub fn observe(state: &State) -> Vec<i64> {
    let total = CONSERVED_REGISTERS
        .iter()
        .map(|register| state.reg(*register) as i64)
        .sum::<i64>();
    vec![
        total,
        state.reg(FUEL) as i64,
        state.reg(WIND) as i64,
        state.reg(OUTPUT) as i64,
    ]
}

/// The registers an instruction writes.
fn writes_of(instruction: &HInstr) -> Vec<u8> {
    match *instruction {
        HInstr::Mov { dst, .. } | HInstr::Movi { dst, .. } | HInstr::Dec { dst } => vec![dst],
        HInstr::Load { dst, .. } => vec![dst],
        HInstr::Nop | HInstr::Halt | HInstr::Jnz { .. } | HInstr::Store { .. } => Vec::new(),
    }
}

/// Apply an instruction's **data** effect.
///
/// A branch has no data effect here; see the module docs for why.
pub fn apply(instruction: &HInstr, state: &mut State) {
    match *instruction {
        HInstr::Nop | HInstr::Halt | HInstr::Jnz { .. } => {}
        HInstr::Mov { dst, src } => {
            let value = state.reg(src);
            write_reg(state, dst, value);
        }
        HInstr::Movi { dst, imm } => write_reg(state, dst, imm),
        HInstr::Dec { dst } => {
            let value = state.reg(dst).wrapping_sub(1);
            write_reg(state, dst, value);
        }
        HInstr::Load { dst, base } => {
            let address = state.reg(base) as u32;
            let value = state.mem.get(&address).copied().unwrap_or(0);
            write_reg(state, dst, value);
        }
        HInstr::Store { base, value } => {
            let address = state.reg(base) as u32;
            let stored = state.reg(value);
            state.mem.insert(address, stored);
        }
    }
}

fn write_reg(state: &mut State, register: u8, value: i32) {
    if let Some(slot) = state.regs.get_mut(register as usize) {
        *slot = value;
    }
}

/// Run a decoded program from the initial state.
///
/// `limit` bounds the number of steps; a program that never halts is
/// reported as hitting the limit rather than hanging the caller.
pub fn run(decoded: &Decoded, limit: usize) -> Trace {
    let mut state = State::new();
    let mut steps: Vec<Step> = Vec::new();
    let mut pc: usize = 0;
    let mut halted = false;
    let mut branch_taken = false;
    while steps.len() < limit {
        let Some(instruction) = decoded.instrs.get(pc) else {
            break;
        };
        let here = pc;
        let pre = state.clone();
        let class = HClass::of(instruction);
        match *instruction {
            HInstr::Halt => {
                steps.push(Step {
                    index: here,
                    class,
                    writes: Vec::new(),
                    observed: observe(&state),
                    pre,
                });
                halted = true;
                break;
            }
            HInstr::Jnz { cond, target } => {
                if state.reg(cond) != 0 {
                    branch_taken = true;
                    pc = target;
                } else {
                    pc += 1;
                }
                steps.push(Step {
                    index: here,
                    class,
                    writes: Vec::new(),
                    observed: observe(&state),
                    pre,
                });
            }
            other => {
                apply(&other, &mut state);
                pc += 1;
                steps.push(Step {
                    index: here,
                    class,
                    writes: writes_of(&other),
                    observed: observe(&state),
                    pre,
                });
            }
        }
    }
    Trace {
        steps,
        final_state: state,
        halted,
        branch_taken,
    }
}

/// The label the harness derives for a program, from the bytes alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedLabel {
    /// Whether the program halted.
    pub halted: bool,
    /// Whether a branch was taken.
    pub branch_taken: bool,
    /// The conserved total at the halt.
    pub conserved_total: i32,
    /// Whether the conserved total is the declared one **at the halt**.
    pub total_intact: bool,
    /// Whether the conserved total was ever different from the declared one.
    ///
    /// The judgement starts once every conserved register has been written
    /// at least once — that is, once the initialisation is complete. Before
    /// that the total is legitimately partial, and a program that writes
    /// the conserved registers one at a time would otherwise look broken
    /// from its first instruction.
    pub ever_broken: bool,
    /// Whether two adjacent blocks change the program's result when their
    /// order is swapped.
    pub order_dependent: bool,
    /// The index of the first order-dependent pair, when there is one.
    pub witness: Option<usize>,
}

/// Derive a program's label from its bytes.
///
/// This is the whole point of the harness: the ground truth is re-derived by
/// code that shares nothing with the generator that produced the bytes.
pub fn derive_label(decoded: &Decoded, limit: usize) -> DerivedLabel {
    let trace = run(decoded, limit);
    let conserved_total = CONSERVED_REGISTERS
        .iter()
        .map(|register| trace.final_state.reg(*register))
        .sum::<i32>();
    let ever_broken = ever_broken(&trace);
    let (order_dependent, witness) = first_order_dependent_pair(decoded, &trace);
    DerivedLabel {
        halted: trace.halted,
        branch_taken: trace.branch_taken,
        conserved_total,
        total_intact: conserved_total == CONSERVED_TOTAL,
        ever_broken,
        order_dependent,
        witness,
    }
}

/// Whether the conserved total was ever different from the declared one.
///
/// The judgement begins once every conserved register has been written at
/// least once. From that point on, any total other than the declared one
/// is a break of the invariant — including one that is later **restored**,
/// which is a break that happened and was put right again.
///
/// The label is derived from the bytes and the trace alone: the harness
/// never looks at the class.
pub fn ever_broken(trace: &Trace) -> bool {
    let mut written: Vec<u8> = Vec::new();
    let mut initialised = false;
    for step in &trace.steps {
        for register in &step.writes {
            if CONSERVED_REGISTERS.contains(register) && !written.contains(register) {
                written.push(*register);
            }
        }
        if written.len() == CONSERVED_REGISTERS.len() {
            initialised = true;
        }
        if initialised && step.observed.first().copied() != Some(CONSERVED_TOTAL as i64) {
            return true;
        }
    }
    false
}

/// The first adjacent pair whose two orders disagree.
///
/// A pair that includes a halt is not a reorderable pair: a halt ends the
/// program, so swapping it with the instruction before it is a change of
/// *control flow*, not a change of order inside the program. The pair is
/// skipped for that reason, and the reason is stated rather than assumed.
pub fn first_order_dependent_pair(decoded: &Decoded, trace: &Trace) -> (bool, Option<usize>) {
    let pairs = order_dependent_pairs(decoded, trace);
    (!pairs.is_empty(), pairs.first().copied())
}

/// **Every** adjacent pair whose two orders disagree.
///
/// The corpus's claim is that a C0 program carries **no** order dependence
/// and a C1 program carries **exactly one**, so the count matters as much
/// as the witness.
pub fn order_dependent_pairs(decoded: &Decoded, trace: &Trace) -> Vec<usize> {
    let mut out = Vec::new();
    for index in 0..decoded.instrs.len().saturating_sub(1) {
        let first = decoded.instrs[index];
        let second = decoded.instrs[index + 1];
        if matches!(first, HInstr::Halt) || matches!(second, HInstr::Halt) {
            continue;
        }
        let Some(step) = trace.steps.iter().find(|step| step.index == index) else {
            // The step never ran, so the pair is not in the program's
            // executed part.
            continue;
        };
        let mut left = step.pre.clone();
        apply(&first, &mut left);
        apply(&second, &mut left);
        let mut right = step.pre.clone();
        apply(&second, &mut right);
        apply(&first, &mut right);
        if left != right {
            out.push(index);
        }
    }
    out
}

/// Decode and label a program in one step.
pub fn label(
    dialect: flux_mutate::Dialect,
    bytes: &[u8],
    limit: usize,
) -> Result<DerivedLabel, DecodeError> {
    let decoded = crate::harness::decoder::decode(dialect, bytes)?;
    Ok(derive_label(&decoded, limit))
}
