//! The two-order replay and the commutator defect.
//!
//! For a candidate pair, execute `A;B` and `B;A` **from the same pre-state**
//! and compare the two end states coordinate by coordinate:
//!
//! ```text
//! ||[A,B]|| = sum_c |pi(A∘B(s))_c - pi(B∘A(s))_c|  +  (fiber term, for the two end states)
//! ```
//!
//! The replay is **semantic**: it executes classes, not bytes. A branch that
//! leaves the pair ends the replay, which is what makes the fuel/branch
//! diamond observable — in the order `B;A` the branch is taken and the rest of
//! the pair never runs.

use crate::defect::{CoordinateDelta, Defect};
use crate::quotient::{pi, Manifest};
use crate::static_filter::Footprint;
use crate::{Instr, State};

/// A block of instructions at a known program-counter base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The program counter of the block's first instruction.
    pub base: u32,
    /// The block's instructions.
    pub instrs: Vec<Instr>,
}

impl Block {
    /// A block at `base`.
    pub fn new(base: u32, instrs: Vec<Instr>) -> Block {
        Block { base, instrs }
    }

    /// The program counter just past the block.
    pub fn end(&self) -> u32 {
        self.base + self.instrs.len() as u32
    }
}

/// The two end states of a pair replay.
#[derive(Clone, Debug, PartialEq)]
pub struct PairOutcome {
    /// The end state of `A;B`.
    pub a_then_b: State,
    /// The end state of `B;A`.
    pub b_then_a: State,
    /// How many instructions each order executed.
    pub steps: (u32, u32),
}

/// Replay `a; b` and `b; a` from the same pre-state.
///
/// `limit` bounds the number of instructions either order may execute; a
/// block that loops forever is reported as hitting the limit rather than
/// hanging the caller.
pub fn replay_pair(pre: &State, a: &Block, b: &Block, limit: u32) -> PairOutcome {
    let (a_then_b, steps_a) = run(pre, a, b, limit);
    let (b_then_a, steps_b) = run(pre, b, a, limit);
    PairOutcome {
        a_then_b,
        b_then_a,
        steps: (steps_a, steps_b),
    }
}

fn run(pre: &State, first: &Block, second: &Block, limit: u32) -> (State, u32) {
    // The pair is executed as a *sequence*: first's instructions, then
    // second's. The program counter of each instruction is its own block's
    // base plus its offset, so a branch that leaves the pair ends the replay
    // and a branch that targets a block jumps inside it.
    let mut state = pre.clone();
    let first_len = first.instrs.len() as u32;
    let mut position: u32 = 0;
    let mut executed: u32 = 0;
    'outer: loop {
        if executed >= limit {
            break;
        }
        let (instruction, program_pc) = if position < first_len {
            (first.instrs[position as usize], first.base + position)
        } else {
            let index = position - first_len;
            match second.instrs.get(index as usize) {
                Some(instruction) => (*instruction, second.base + index),
                None => break,
            }
        };
        executed += 1;
        match instruction {
            Instr::Move { dst, src } => {
                let value = state.reg(src);
                set_reg(&mut state, dst, value);
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
            Instr::Movi { dst, imm } => {
                set_reg(&mut state, dst, imm);
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
            Instr::Add { dst, src, imm } => {
                let value = state.reg(src).wrapping_add(imm);
                set_reg(&mut state, dst, value);
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
            Instr::Dec { dst } => {
                let value = state.reg(dst).wrapping_sub(1);
                set_reg(&mut state, dst, value);
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
            Instr::Inc { dst } => {
                let value = state.reg(dst).wrapping_add(1);
                set_reg(&mut state, dst, value);
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
            Instr::Load { dst, base } => {
                let address = state.reg(base) as u32;
                let value = state.mem(address).unwrap_or(0);
                set_reg(&mut state, dst, value);
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
            Instr::Store { base, value } => {
                let address = state.reg(base) as u32;
                let stored = state.reg(value);
                state.mem.insert(address, stored);
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
            Instr::StoreConst { addr, value } => {
                let stored = state.reg(value);
                state.mem.insert(addr, stored);
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
            Instr::Branch { cond, target } => {
                if state.reg(cond) == 0 {
                    position += 1;
                    state.pc = program_pc.wrapping_add(1);
                    continue;
                }
                // The branch is taken.
                state.pc = target;
                if target >= first.base && target < first.end() {
                    position = target - first.base;
                } else if target >= second.base && target < second.end() {
                    position = first_len + (target - second.base);
                } else {
                    // The branch left the pair: the rest of the pair never
                    // runs, which is exactly what makes the fuel/branch
                    // diamond observable.
                    break 'outer;
                }
            }
            Instr::Halt => break 'outer,
            Instr::Other => {
                position += 1;
                state.pc = program_pc.wrapping_add(1);
            }
        }
    }
    (state, executed)
}

fn set_reg(state: &mut State, register: u8, value: i32) {
    if let Some(slot) = state.regs.get_mut(register as usize) {
        *slot = value;
    }
}

/// The commutator defect of two blocks, per coordinate.
///
/// The fiber term is the L1 distance over the scratch registers, plus the
/// count of differing observable cells, plus the clock delta.
///
/// The coordinate deltas are **absolute**: the commutator reports the size of
/// the disagreement in each coordinate, not its sign, because the sign of
/// `A;B` against `B;A` is an artefact of the order the pair was written in.
pub fn commutator_defect(
    manifest: &Manifest,
    pre: &State,
    a: &Block,
    b: &Block,
    limit: u32,
) -> Defect {
    let outcome = replay_pair(pre, a, b, limit);
    let q1 = pi(manifest, &outcome.a_then_b);
    let q2 = pi(manifest, &outcome.b_then_a);
    let mut defect = Defect::zero();
    push_coordinate(&mut defect, "T", (q1.t as i64 - q2.t as i64).abs());
    push_coordinate(&mut defect, "F", coord_delta(q1.f, q2.f).abs());
    push_coordinate(&mut defect, "W", coord_delta(q1.w, q2.w).abs());
    let o_len = q1.o.len().min(q2.o.len());
    for index in 0..o_len {
        push_coordinate(
            &mut defect,
            &format!("O[{index}]"),
            (q1.o[index] as i64 - q2.o[index] as i64).abs(),
        );
    }
    let scratch = manifest.scratch_registers();
    let mut fiber: i64 = 0;
    for r in scratch {
        let delta = outcome.a_then_b.reg(r) as i64 - outcome.b_then_a.reg(r) as i64;
        fiber += delta.abs();
    }
    if let Some((lo, hi)) = manifest.memwindow {
        for address in lo..hi {
            let x = outcome.a_then_b.mem(address).unwrap_or(0);
            let y = outcome.b_then_a.mem(address).unwrap_or(0);
            if x != y {
                fiber += 1;
            }
        }
    }
    let clock_delta = outcome.a_then_b.clock as i64 - outcome.b_then_a.clock as i64;
    fiber += clock_delta.abs();
    defect.fiber = fiber;
    defect.fp_differences = fp_differences(&outcome.a_then_b, &outcome.b_then_a);
    defect
}

fn coord_delta(a: Option<i32>, b: Option<i32>) -> i64 {
    match (a, b) {
        (Some(x), Some(y)) => x as i64 - y as i64,
        _ => 0,
    }
}

fn push_coordinate(defect: &mut Defect, name: &str, delta: i64) {
    defect.coordinates.push(CoordinateDelta::new(name, delta));
}

fn fp_differences(a: &State, b: &State) -> usize {
    let mut count = 0;
    for (register, value) in &a.fp {
        match b.fp.get(register) {
            Some(other) if other.to_bits() == value.to_bits() => {}
            _ => count += 1,
        }
    }
    for register in b.fp.keys() {
        if !a.fp.contains_key(register) {
            count += 1;
        }
    }
    count
}

/// Whether a pair is worth replaying: the static filter clears the provably
/// commuting pairs, and everything else is a candidate.
///
/// The filter never claims a pair is non-commuting; it only clears the ones
/// that are provably safe.
pub fn is_candidate(a: &Footprint, b: &Footprint) -> bool {
    !crate::static_filter::provably_commuting(a, b)
}
