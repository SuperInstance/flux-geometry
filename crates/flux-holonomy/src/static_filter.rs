//! The static filter: def/use footprints and *provable* disjointness.
//!
//! Two stages are required, and both are needed:
//!
//! * the **static filter** is cheap and conservative — it *clears* pairs that
//!   are provably commuting and never claims a pair is non-commuting;
//! * the **replay** is authoritative — it decides the actual defect.
//!
//! Static-only misses aliasing through a register; replay-only cannot
//! distinguish a *provably safe* reorder from an unsafe one, and the
//! false-positive control needs the provably-safe class.

use crate::Instr;
use std::collections::BTreeSet;

/// A location a block touches.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Foot {
    /// A register.
    Register(u8),
    /// Memory *through* a base register — the contents at an unknown address.
    MemoryBase(u8),
    /// A memory cell at a constant address.
    MemoryCell(u32),
    /// The program counter.
    ProgramCounter,
}

/// What a block reads and what it writes.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Footprint {
    /// The locations the block reads.
    pub reads: BTreeSet<Foot>,
    /// The locations the block writes.
    pub writes: BTreeSet<Foot>,
}

/// The footprint of a block of instructions.
///
/// The memory model is deliberately conservative: a store through a base
/// register may land on any address, so it overlaps every constant cell.
pub fn footprint_of(instructions: &[Instr]) -> Footprint {
    let mut footprint = Footprint::default();
    for instruction in instructions {
        match *instruction {
            Instr::Move { dst, src } => {
                footprint.writes.insert(Foot::Register(dst));
                footprint.reads.insert(Foot::Register(src));
            }
            Instr::Movi { dst, .. } => {
                footprint.writes.insert(Foot::Register(dst));
            }
            Instr::Add { dst, src, .. } => {
                footprint.writes.insert(Foot::Register(dst));
                footprint.reads.insert(Foot::Register(src));
            }
            Instr::Dec { dst } | Instr::Inc { dst } => {
                footprint.writes.insert(Foot::Register(dst));
                footprint.reads.insert(Foot::Register(dst));
            }
            Instr::Load { dst, base } => {
                footprint.writes.insert(Foot::Register(dst));
                footprint.reads.insert(Foot::MemoryBase(base));
            }
            Instr::Store { base, value } => {
                footprint.writes.insert(Foot::MemoryBase(base));
                footprint.reads.insert(Foot::Register(base));
                footprint.reads.insert(Foot::Register(value));
            }
            Instr::StoreConst { addr, value } => {
                footprint.writes.insert(Foot::MemoryCell(addr));
                footprint.reads.insert(Foot::Register(value));
            }
            Instr::Branch { cond, .. } => {
                footprint.writes.insert(Foot::ProgramCounter);
                footprint.reads.insert(Foot::Register(cond));
            }
            Instr::Halt | Instr::Other => {}
        }
    }
    footprint
}

/// Whether two locations may alias.
///
/// The filter is conservative in the safe direction:
///
/// * a register-based access may reach any cell, so it overlaps every
///   constant cell;
/// * **two accesses through different base registers may still reach the same
///   address** — the registers are only known to hold *some* address — so two
///   `MemoryBase` locations always overlap. The only memory pair the filter
///   clears is two *distinct constant* cells.
///
/// Clearing a pair that might alias would be a false negative: the pair would
/// never be replayed, and a real defect in it would go unseen.
fn may_alias(a: &Foot, b: &Foot) -> bool {
    match (a, b) {
        (Foot::Register(x), Foot::Register(y)) => x == y,
        (Foot::MemoryBase(_), Foot::MemoryBase(_)) => true,
        (Foot::MemoryCell(x), Foot::MemoryCell(y)) => x == y,
        (Foot::MemoryBase(_), Foot::MemoryCell(_)) => true,
        (Foot::MemoryCell(_), Foot::MemoryBase(_)) => true,
        (Foot::ProgramCounter, Foot::ProgramCounter) => true,
        _ => false,
    }
}

/// Whether a set of locations may alias any location in another set.
fn sets_may_alias(left: &BTreeSet<Foot>, right: &BTreeSet<Foot>) -> bool {
    left.iter().any(|a| right.iter().any(|b| may_alias(a, b)))
}

/// Whether two blocks are **provably** commuting.
///
/// `A` and `B` are provably commuting iff
///
/// * `W(A) ∩ (R(B) ∪ W(B)) = ∅`,
/// * `W(B) ∩ (R(A) ∪ W(A)) = ∅`,
///
/// and neither block is control-dependent on a value the other writes. In this
/// model the third clause is subsumed by the register analysis: a branch reads
/// a register, so a branch that reads a register the other block writes is
/// already caught by the first two clauses.
pub fn provably_commuting(a: &Footprint, b: &Footprint) -> bool {
    if sets_may_alias(&a.writes, &b.reads) || sets_may_alias(&a.writes, &b.writes) {
        return false;
    }
    if sets_may_alias(&b.writes, &a.reads) || sets_may_alias(&b.writes, &a.writes) {
        return false;
    }
    true
}
