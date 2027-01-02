//! The geometric check G: the instrument, at **zero inputs**.
//!
//! G is built on `flux-holonomy`. It never sees a task input: it builds the
//! instruction list and the state trace of the program on a **canonical**
//! state, and measures three defects.
//!
//! ## The three components
//!
//! * **H1 — the conserved total.** The holonomy defect of the whole-program
//!   window is measured with `holonomy_defect`. Its `T` coordinate is the
//!   conserved total's movement across the program: a non-zero `T` means
//!   the program broke the total, and G flags it.
//! * **H2 — the loop holonomy.** A pi-closed window inside a loop (a
//!   backward branch) whose **fiber** moved is a genuine holonomy: the
//!   program returned to the same quotient while the fiber advanced. G
//!   finds those windows with `find_pi_closed_window` and measures them
//!   with `holonomy_defect`.
//! * **C1 — the commutator.** Two adjacent instructions are a candidate pair
//!   unless the static filter clears them (`footprint_of` +
//!   `provably_commuting`) and unless the pair contains a branch or a
//!   HALT. A candidate pair is replayed in both orders with `replay_pair`
//!   and measured with the commutator defect. G flags the program when the
//!   defect's **quotient coordinates** differ: the order of the two blocks
//!   changes what the program computes. The fiber term is reported but does
//!   not flag, because scratch movement is what every ordinary program has.
//!
//! **G flags a program if H1 or H2 or C1 fires.**
//!
//! ## The canonical state
//!
//! The conserved registers hold the harness's split of the total (R1 = 7,
//! R2 = 13, R0 = R4 = 0), the fuel and the wind are zero, and everything
//! else is zero. It is the same state for every program, which is what makes
//! G cost nothing but a trace.

use crate::exec::{self, Machine};
use crate::pins::PINS;
use flux_holonomy::commutator::commutator_defect;
use flux_holonomy::{
    footprint_of, holonomy_defect, provably_commuting, replay_pair, Block, Instr, Manifest, State,
    Window,
};
use flux_holonomy::loops::find_pi_closed_window;
use flux_mutate::ops::Op;

/// The manifest the geometric check measures under.
pub fn manifest() -> Manifest {
    Manifest {
        conserved: vec![1, 2, 0, 4],
        total: Some(20),
        fuel: Some(5),
        wind: Some(6),
        outputs: vec![3],
        memwindow: Some(PINS.mem_window),
    }
}

/// The canonical state G measures on.
///
/// It is **one fixed state**, the same for every program, which is what
/// makes G cost nothing but a trace. Its registers are not all zero: a
/// program that stores and then loads the same cell is only visibly
/// order-dependent when the cell and the register hold different values,
/// so the canonical state gives the scratch registers and the two cells of
/// the memory window distinct, non-zero values.
pub fn canonical_machine() -> Machine {
    let mut machine = Machine::new();
    for (register, value) in crate::tasks::CONSERVED_VALUES {
        machine = machine.with_reg(register, value);
    }
    machine = machine.with_reg(7, 1);
    machine = machine.with_reg(8, 2);
    machine = machine.with_reg(9, 3);
    machine = machine.with_reg(11, 4);
    machine = machine.with_reg(10, 128);
    machine = machine.with_reg(14, 132);
    machine = machine.with_mem(128, 5);
    machine = machine.with_mem(132, 6);
    machine
}

/// G's report on one program.
#[derive(Clone, Debug, Default)]
pub struct GReport {
    /// Whether G flagged the program.
    pub flagged: bool,
    /// Whether the conserved total broke (H1).
    pub total_drift: bool,
    /// Whether a loop carries a holonomy (H2).
    pub loop_holonomy: bool,
    /// Whether a candidate pair does not commute (C1).
    pub commutator: bool,
    /// The pair that did not commute, when one did.
    pub pair: Option<(usize, usize)>,
    /// The magnitude of the commutator defect of that pair.
    pub magnitude: i64,
    /// Whether G could measure the program at all.
    pub evaluated: bool,
    /// Why G could not measure it, when it could not.
    pub note: String,
}

/// Run G on a program.
pub fn g_check(ops: &[Op]) -> GReport {
    let manifest = manifest();
    let canonical = canonical_machine();
    let trace = match exec::trace(ops, &canonical, PINS.step_limit) {
        Ok(trace) => trace,
        Err(error) => {
            return GReport {
                flagged: false,
                evaluated: false,
                note: error.to_string(),
                ..GReport::default()
            }
        }
    };
    let states: Vec<State> = trace
        .states
        .iter()
        .enumerate()
        .map(|(index, machine)| State {
            regs: machine.regs,
            mem: machine.mem.clone(),
            fp: Default::default(),
            clock: 0,
            pc: index as u32,
        })
        .collect();
    if states.len() < 2 {
        return GReport {
            flagged: false,
            evaluated: false,
            note: "the program produced no trace".to_string(),
            ..GReport::default()
        };
    }

    // H1 — the conserved total across the whole program.
    let whole = Window {
        i: 0,
        j: states.len() - 1,
    };
    let holonomy = holonomy_defect(&manifest, &states, whole);
    let total_drift = holonomy
        .coordinates
        .iter()
        .any(|coordinate| coordinate.name == "T" && coordinate.delta != 0);

    // H2 — a holonomy inside a loop.
    let loop_holonomy = loop_holonomy(&manifest, &states, ops);

    // C1 — a candidate pair that does not commute.
    let instructions: Vec<Instr> = ops.iter().map(to_instr).collect();
    let (commutator, pair, magnitude) = commutator_scan(&instructions, &manifest, &states);

    GReport {
        flagged: total_drift || loop_holonomy || commutator,
        total_drift,
        loop_holonomy,
        commutator,
        pair,
        magnitude,
        evaluated: true,
        note: String::new(),
    }
}

/// Translate an instruction into the geometric layer's vocabulary.
fn to_instr(op: &Op) -> Instr {
    match *op {
        Op::Nop => Instr::Other,
        Op::Halt => Instr::Halt,
        Op::Mov { dst, src } => Instr::Move { dst, src },
        Op::Movi { dst, imm } => Instr::Movi { dst, imm },
        Op::Dec { dst } => Instr::Dec { dst },
        Op::Load { dst, base } => Instr::Load { dst, base },
        Op::Store { base, value } => Instr::Store { base, value },
        Op::Jnz { cond, target } => Instr::Branch {
            cond,
            target: target as u32,
        },
    }
}

/// Whether a pi-closed window inside a loop carries a holonomy.
fn loop_holonomy(manifest: &Manifest, states: &[State], ops: &[Op]) -> bool {
    for (index, op) in ops.iter().enumerate() {
        let target = match *op {
            Op::Jnz { target, .. } => target,
            _ => continue,
        };
        if target > index {
            continue;
        }
        let start = target.min(states.len().saturating_sub(1));
        let slice = &states[start..];
        if slice.len() < 2 {
            continue;
        }
        if let Some(window) = find_pi_closed_window(slice, manifest) {
            let defect = holonomy_defect(manifest, slice, window);
            if defect.fiber != 0 {
                return true;
            }
        }
    }
    false
}

/// Replay every candidate pair in both orders.
fn commutator_scan(
    instructions: &[Instr],
    manifest: &Manifest,
    states: &[State],
) -> (bool, Option<(usize, usize)>, i64) {
    for index in 0..instructions.len().saturating_sub(1) {
        let left = instructions[index];
        let right = instructions[index + 1];
        if matches!(left, Instr::Branch { .. } | Instr::Halt)
            || matches!(right, Instr::Branch { .. } | Instr::Halt)
        {
            continue;
        }
        let left_footprint = footprint_of(&[left]);
        let right_footprint = footprint_of(&[right]);
        if provably_commuting(&left_footprint, &right_footprint) {
            continue;
        }
        let pre = match states.get(index) {
            Some(state) => state,
            None => continue,
        };
        let block_left = Block::new(index as u32, vec![left]);
        let block_right = Block::new((index + 1) as u32, vec![right]);
        let outcome = replay_pair(pre, &block_left, &block_right, PINS.step_limit);
        let defect = commutator_defect(manifest, pre, &block_left, &block_right, PINS.step_limit);
        let coordinates_differ = defect.coordinates.iter().any(|c| c.delta != 0);
        let states_differ = outcome.a_then_b != outcome.b_then_a;
        if coordinates_differ && states_differ {
            return (true, Some((index, index + 1)), defect.magnitude());
        }
    }
    (false, None, 0)
}
