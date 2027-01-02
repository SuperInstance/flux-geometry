//! The bridge from the harness to the instruments.
//!
//! The harness decodes and interprets; the **instruments** score. This
//! module is the only place where the two meet, and it is deliberately thin:
//! it lowers the harness's instructions into the two models and hands the
//! result over.
//!
//! Nothing here decides whether a program is good or bad. The static filter
//! clears the pairs it can prove safe, the commutator replays the rest, and
//! the sheaf charges the invariant at the halt. The harness never looks at
//! their answer when it derives a label — that is the whole point of the
//! label being *independent*.

use crate::harness::decoder::{decode, DecodeError, HInstr, REGISTER_COUNT};
use crate::harness::machine::{self, HClass, State, Trace};
use flux_exec_sheaf::{
    Component, Manifest as SheafManifest, Node, Program, ProgramError, SemanticClass,
};
use flux_holonomy::{Block, Instr, Manifest as HolonomyManifest, State as HolonomyState};

/// The manifest both instruments are given.
///
/// The declaration is the corpus's: the conserved registers are
/// `CONSERVED_A` and `CONSERVED_B`, the declared total is 20, the fuel
/// and winding registers are the corpus's own, and the output register is
/// `OUTPUT`. **No memory window is declared**: the corpus's only memory
/// access is the aliased store/load pair, and that pair is observable
/// through the *output* register, so a window would add coordinates without
/// adding information.
pub fn holonomy_manifest() -> HolonomyManifest {
    HolonomyManifest {
        conserved: vec![machine::CONSERVED_A, machine::CONSERVED_B],
        total: Some(machine::CONSERVED_TOTAL),
        fuel: Some(machine::FUEL),
        wind: Some(machine::WIND),
        outputs: vec![machine::OUTPUT],
        memwindow: None,
    }
}

/// The sheaf's manifest: the same declaration, in the sheaf's own types.
pub fn sheaf_manifest() -> SheafManifest {
    SheafManifest {
        conserved: vec![machine::CONSERVED_A as usize, machine::CONSERVED_B as usize],
        total: machine::CONSERVED_TOTAL as i64,
        fuel: Some(machine::FUEL as usize),
        wind: Some(machine::WIND as usize),
        outputs: vec![machine::OUTPUT as usize],
        memwindow: None,
    }
}

/// How many instructions a replay may execute.
pub const REPLAY_LIMIT: u32 = 64;

/// What could go wrong while scoring a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScoreError {
    /// The bytes could not be decoded.
    Decode(DecodeError),
    /// The sheaf could not be built.
    Program(ProgramError),
}

/// The score of one program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    /// The largest commutator defect over the candidate pairs: `||[A,B]||`.
    pub defect: i64,
    /// The sheaf's integer Dirichlet energy, `H_coh`.
    pub h_coh: i64,
    /// How many adjacent pairs were examined.
    pub pairs: usize,
    /// How many of them the static filter kept.
    pub candidates: usize,
    /// The pair that carried the largest defect.
    pub witness: Option<usize>,
}

impl Score {
    /// The combined detection score: the larger of the two instruments.
    ///
    /// Both are non-negative integers and both are zero exactly when
    /// nothing was found, so the larger of the two is zero exactly when the
    /// program is silent, and it is monotone in both. The plan's separation
    /// number needs a single threshold over the negatives and the positives
    /// alike, and this is it.
    pub fn combined(&self) -> i64 {
        self.defect.max(self.h_coh)
    }

    /// Whether the program was detected at all.
    pub fn detected(&self) -> bool {
        self.combined() > 0
    }
}

/// Lower a harness instruction into the holonomy model.
pub fn to_holonomy(instruction: &HInstr) -> Instr {
    match *instruction {
        HInstr::Nop => Instr::Other,
        HInstr::Halt => Instr::Halt,
        HInstr::Mov { dst, src } => Instr::Move { dst, src },
        HInstr::Movi { dst, imm } => Instr::Movi { dst, imm },
        HInstr::Dec { dst } => Instr::Dec { dst },
        HInstr::Load { dst, base } => Instr::Load { dst, base },
        HInstr::Store { base, value } => Instr::Store { base, value },
        HInstr::Jnz { cond, target } => Instr::Branch {
            cond,
            target: target as u32,
        },
    }
}

/// Lower a harness class into the sheaf's class vocabulary.
pub fn to_sheaf(class: HClass) -> SemanticClass {
    match class {
        HClass::Arith => SemanticClass::Arith,
        HClass::Move => SemanticClass::Move,
        HClass::Load => SemanticClass::Load,
        HClass::Store => SemanticClass::Store,
        HClass::Branch => SemanticClass::Branch,
        HClass::Halt => SemanticClass::Halt,
        HClass::Other => SemanticClass::Other,
    }
}

/// Lower a harness state into the holonomy model's state.
pub fn to_holonomy_state(state: &State) -> HolonomyState {
    let mut regs = [0i32; 64];
    for (index, value) in state.regs.iter().enumerate() {
        if index < regs.len() {
            regs[index] = *value;
        }
    }
    HolonomyState {
        regs,
        mem: state.mem.clone(),
        fp: Default::default(),
        clock: 0,
        pc: 0,
    }
}

/// The number of registers the corpus declares.
pub const HARNESS_REGISTER_COUNT: usize = REGISTER_COUNT;

/// Score one program with both instruments.
///
/// The candidate pairs are the **adjacent** pairs of the program, and the
/// choice is made by the static filter alone — never by the harness and
/// never by the label. That is what keeps the separation number honest: the
/// instrument is asked "is there a defect here?", not "is this program one
/// of the ones with a defect?".
pub fn score(
    dialect: flux_mutate::Dialect,
    bytes: &[u8],
    limit: usize,
) -> Result<Score, ScoreError> {
    let decoded = decode(dialect, bytes).map_err(ScoreError::Decode)?;
    let trace = machine::run(&decoded, limit);
    score_decoded(&decoded, &trace)
}

/// Score an already-decoded program with both instruments.
///
/// This is the part of the pipeline the plan's per-program budget is about:
/// the static filter, the commutator replay and the sheaf's energy. The
/// decoding and the interpretation are the harness's work, and they are
/// timed separately.
pub fn score_decoded(
    decoded: &crate::harness::decoder::Decoded,
    trace: &Trace,
) -> Result<Score, ScoreError> {
    let defect = commutator_defect(decoded, trace);
    let h_coh = sheaf_energy(trace)?;

    Ok(Score {
        defect: defect.0,
        h_coh,
        pairs: defect.1,
        candidates: defect.2,
        witness: defect.3,
    })
}

/// The largest commutator defect over the candidate pairs.
fn commutator_defect(
    decoded: &crate::harness::decoder::Decoded,
    trace: &Trace,
) -> (i64, usize, usize, Option<usize>) {
    let manifest = holonomy_manifest();
    let mut best = 0i64;
    let mut pairs = 0usize;
    let mut candidates = 0usize;
    let mut witness = None;
    for index in 0..decoded.instrs.len().saturating_sub(1) {
        let first = decoded.instrs[index];
        let second = decoded.instrs[index + 1];
        if matches!(first, HInstr::Halt) || matches!(second, HInstr::Halt) {
            continue;
        }
        let Some(step) = trace.steps.iter().find(|step| step.index == index) else {
            continue;
        };
        pairs += 1;
        let a = to_holonomy(&first);
        let b = to_holonomy(&second);
        let footprint_a = flux_holonomy::footprint_of(&[a]);
        let footprint_b = flux_holonomy::footprint_of(&[b]);
        if !flux_holonomy::commutator::is_candidate(&footprint_a, &footprint_b) {
            continue;
        }
        candidates += 1;
        let block_a = Block::new(index as u32, vec![a]);
        let block_b = Block::new(index as u32 + 1, vec![b]);
        let pre = to_holonomy_state(&step.pre);
        let outcome = flux_holonomy::commutator::commutator_defect(
            &manifest,
            &pre,
            &block_a,
            &block_b,
            REPLAY_LIMIT,
        );
        let magnitude = outcome.magnitude();
        if magnitude > best {
            best = magnitude;
            witness = Some(index);
        }
    }
    (best, pairs, candidates, witness)
}

/// The sheaf's energy for a trace.
fn sheaf_energy(trace: &Trace) -> Result<i64, ScoreError> {
    let nodes: Vec<Node> = trace
        .steps
        .iter()
        .map(|step| Node {
            class: to_sheaf(step.class),
            observed: step.observed.clone(),
        })
        .collect();
    let component = Component {
        nodes,
        links: Vec::new(),
    };
    let mut builder = Program::builder(sheaf_manifest());
    builder.component(component);
    let program = builder.build().map_err(ScoreError::Program)?;
    Ok(program.h_coh())
}
