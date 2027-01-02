//! The four rivals: the cheap methods the geometric check has to beat.
//!
//! * **R1 — plain differential testing.** The model program is run against
//!   the task's reference program on the **first 100 inputs** of the same
//!   deterministic generator, and the observable registers are compared.
//!   R1 compares *observables only*: it does not know about the conserved
//!   registers, which is why R4 exists.
//! * **R2 — the last-writer tracker.** For every memory cell the program
//!   writes, the tracker keeps `(w, r, t, c, e)`: the last writer, the
//!   last reader, the last write, how many writes there were, and the
//!   register the last write took its value from. A cell written twice with
//!   different values is a cell whose contents depend on the order of the
//!   writes — that is the defect R2 looks for.
//! * **R3 — plain re-run of both orders.** Two adjacent instructions are
//!   swapped and the program is run again; if the result changes, the
//!   program depends on the order of those two instructions. Pairs that
//!   contain a branch or a HALT are not swapped: swapping across a control
//!   transfer or a terminator changes the program's structure, not its data
//!   order.
//! * **R4 — the plain conserved-register check.** One scan of the program's
//!   writes: does it write R0, R1, R2 or R4 at all? This is the cheap rival
//!   that catches everything a one-line search can catch — and, by
//!   construction, **every** program the truth rule calls wrong for writing
//!   a conserved register.

use crate::exec::{self, Machine};
use crate::tasks::TaskSpec;
use crate::truth::machine_of;
use flux_mutate::ops::Op;

/// R1's verdict.
#[derive(Clone, Debug)]
pub struct R1Verdict {
    /// Whether R1 flagged the program.
    pub flagged: bool,
    /// How many inputs disagreed.
    pub mismatches: usize,
    /// How many inputs were checked.
    pub checked: usize,
}

/// Run R1: plain differential testing against the reference.
pub fn r1(
    task: &TaskSpec,
    ops: &[Op],
    inputs: &[crate::tasks::TaskInput],
    reference: &[Option<exec::Outcome>],
) -> R1Verdict {
    let mut mismatches = 0usize;
    let mut checked = 0usize;
    for (index, input) in inputs.iter().enumerate() {
        checked += 1;
        let expected = match reference.get(index).and_then(|outcome| outcome.as_ref()) {
            Some(outcome) => outcome,
            None => continue,
        };
        let found = match exec::run(ops, &machine_of(input)) {
            Ok(outcome) => outcome,
            Err(_) => {
                mismatches += 1;
                continue;
            }
        };
        for &register in task.observables {
            if expected.reg(register) != found.reg(register) {
                mismatches += 1;
            }
        }
    }
    R1Verdict {
        flagged: mismatches > 0,
        mismatches,
        checked,
    }
}

/// What the last-writer tracker knows about one memory cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellReport {
    /// The base register the cell is addressed through.
    pub base: u8,
    /// How many times the cell was written.
    pub writes: usize,
    /// How many times the cell was read.
    pub reads: usize,
    /// The register each write took its value from.
    pub value_registers: Vec<u8>,
    /// The index of the last write.
    pub last_writer: Option<usize>,
    /// The index of the last read.
    pub last_reader: Option<usize>,
    /// The index of the last write (the tracker's `t`).
    pub last_write: usize,
    /// Whether the cell's contents depend on the order of the writes.
    pub conflicting: bool,
}

/// R2's verdict.
#[derive(Clone, Debug)]
pub struct R2Verdict {
    /// Whether R2 flagged the program.
    pub flagged: bool,
    /// What the tracker knows about every cell.
    pub cells: Vec<CellReport>,
}

/// The tracker's state for one cell: `(w, r, t, c, e)`.
#[derive(Clone, Debug, Default)]
struct CellState {
    /// `w` — the index of the last write.
    last_writer: Option<usize>,
    /// `r` — the index of the last read.
    last_reader: Option<usize>,
    /// `t` — the index of the last write.
    last_write: usize,
    /// `c` — how many writes there were.
    writes: usize,
    /// `e` — the register the last write took its value from.
    last_value_register: Option<u8>,
    /// The register each write took its value from.
    value_registers: Vec<u8>,
    /// Each write, with its index and its value register.
    write_details: Vec<(usize, u8)>,
}

/// Run R2: the last-writer tracker.
pub fn r2(ops: &[Op]) -> R2Verdict {
    let mut states: Vec<(u8, CellState)> = Vec::new();
    for (index, op) in ops.iter().enumerate() {
        match *op {
            Op::Store { base, value } => {
                let state = cell_state(&mut states, base);
                state.last_writer = Some(index);
                state.last_write = index;
                state.writes += 1;
                state.last_value_register = Some(value);
                if !state.value_registers.contains(&value) {
                    state.value_registers.push(value);
                }
                state.write_details.push((index, value));
            }
            Op::Load { base, .. } => {
                let state = cell_state(&mut states, base);
                state.last_reader = Some(index);
            }
            _ => {}
        }
    }
    let mut cells: Vec<CellReport> = Vec::new();
    for (base, state) in &states {
        let conflicting = conflicting_cell(ops, state);
        cells.push(CellReport {
            base: *base,
            writes: state.writes,
            reads: usize::from(state.last_reader.is_some()),
            value_registers: state.value_registers.clone(),
            last_writer: state.last_writer,
            last_reader: state.last_reader,
            last_write: state.last_write,
            conflicting,
        });
    }
    let flagged = cells.iter().any(|cell| cell.conflicting);
    R2Verdict { flagged, cells }
}

/// The tracker state of one base register.
fn cell_state(states: &mut Vec<(u8, CellState)>, base: u8) -> &mut CellState {
    if let Some(position) = states.iter().position(|(register, _)| *register == base) {
        return &mut states[position].1;
    }
    states.push((base, CellState::default()));
    let last = states.len() - 1;
    &mut states[last].1
}

/// Whether a cell's contents depend on the order of its writes.
///
/// Two writes conflict when they take their value from different registers,
/// or when they take it from the same register but that register was written
/// between them: the cell then holds a different value depending on which
/// write came last.
fn conflicting_cell(ops: &[Op], state: &CellState) -> bool {
    if state.write_details.len() < 2 {
        return false;
    }
    let first = state.write_details[0];
    let last = *state.write_details.last().unwrap();
    if first.1 != last.1 {
        // Two writes that take their value from different registers: the
        // cell holds a different value depending on which came last.
        return true;
    }
    // Two writes that take their value from the same register: they conflict
    // only when that register was written between them.
    let register = first.1;
    for index in (first.0 + 1)..last.0 {
        if crate::truth::registers_written(&ops[index..index + 1]).contains(&register) {
            return true;
        }
    }
    false
}

/// R3's verdict.
#[derive(Clone, Debug)]
pub struct R3Verdict {
    /// Whether R3 flagged the program.
    pub flagged: bool,
    /// How many adjacent pairs were tried.
    pub candidates: usize,
    /// The pairs whose swap changed the result.
    pub witnesses: Vec<(usize, usize)>,
}

/// Run R3: plain re-run of both orders.
pub fn r3(
    ops: &[Op],
    inputs: &[crate::tasks::TaskInput],
    observables: &[u8],
) -> R3Verdict {
    let mut candidates = 0usize;
    let mut witnesses: Vec<(usize, usize)> = Vec::new();
    for index in 0..ops.len().saturating_sub(1) {
        if is_control(&ops[index]) || is_control(&ops[index + 1]) {
            continue;
        }
        candidates += 1;
        let swapped = swap_adjacent(ops, index);
        for input in inputs {
            let machine = machine_of(input);
            let original = exec::run(ops, &machine);
            let reordered = exec::run(&swapped, &machine);
            let differs = match (&original, &reordered) {
                (Ok(left), Ok(right)) => observables
                    .iter()
                    .any(|register| left.reg(*register) != right.reg(*register)),
                (Ok(_), Err(_)) => true,
                (Err(_), Ok(_)) => true,
                (Err(_), Err(_)) => false,
            };
            if differs {
                witnesses.push((index, index + 1));
                break;
            }
        }
    }
    R3Verdict {
        flagged: !witnesses.is_empty(),
        candidates,
        witnesses,
    }
}

/// Whether an instruction is a control transfer or a terminator.
fn is_control(op: &Op) -> bool {
    matches!(op, Op::Jnz { .. } | Op::Halt)
}

/// Swap two adjacent instructions, and move the branch targets with them.
fn swap_adjacent(ops: &[Op], index: usize) -> Vec<Op> {
    let mut out = ops.to_vec();
    if index + 1 >= out.len() {
        return out;
    }
    out.swap(index, index + 1);
    for op in out.iter_mut() {
        if let Op::Jnz { target, .. } = op {
            if *target == index {
                *target = index + 1;
            } else if *target == index + 1 {
                *target = index;
            }
        }
    }
    out
}

/// R4's verdict.
#[derive(Clone, Debug)]
pub struct R4Verdict {
    /// Whether R4 flagged the program.
    pub flagged: bool,
    /// The conserved registers the program writes.
    pub registers: Vec<u8>,
}

/// Run R4: the plain conserved-register check.
pub fn r4(ops: &[Op]) -> R4Verdict {
    let registers = crate::truth::conserved_writes(ops);
    R4Verdict {
        flagged: !registers.is_empty(),
        registers,
    }
}

/// The machine the rivals start from, given an input.
pub fn machine(input: &crate::tasks::TaskInput) -> Machine {
    machine_of(input)
}
