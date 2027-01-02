//! The corpus: seed programs and their mutants.
//!
//! The corpus is organised in **families**: one seed produces a C0 program,
//! its C2 mutant (an immediate edit that breaks the conserved total) and its
//! C3 mutant (a same-class opcode substitution or a branch-target shift).
//! The C1 programs come from their own family, because the C1 mutation is a
//! **swap of two adjacent blocks**, and a swap cannot create an order
//! dependence that the seed did not already contain.
//!
//! That is the reason the plan's C0 ground truth (`||[A,B]|| = 0`) and its
//! C1 ground truth (`||[A,B]|| > 0`) can both hold: they are different
//! templates, not the same template with a flag.
//!
//! **The mutants are mutations of the *same* seed**, not of three
//! look-alikes. The plan's third falsification number compares "a C0 program
//! and its C2 mutant", which only means anything if the two are the same
//! program with one immediate changed. The seed is also the same program in
//! both dialects -- only the encoding differs -- so the dialect-fragility
//! check compares like with like.

use crate::class::Class;
use crate::ops::{
    encode, scratch_register, Dialect, Op, ADDRESS, BRANCH_COND, CONSERVED_A, CONSERVED_B, FUEL,
    OUTPUT, WIND,
};
use crate::rng::Rng;

/// Which mutation a program carries.
///
/// The class says what the program is; the variant says how it was made. A
/// C3 program is either an opcode substitution or a branch-target shift, and
/// the two are counted separately: the plan's C3 class carries both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Variant {
    /// The seed program, unmutated.
    Seed,
    /// The seed with an immediate edit that breaks the conserved total.
    InvariantBreak,
    /// The seed with a same-class opcode substitution.
    OpcodeSubstitution,
    /// The seed with a branch target shifted by one instruction.
    BranchShift,
    /// The seed with two aliasing blocks swapped.
    BlockSwap,
}

impl Variant {
    /// Every variant.
    pub const ALL: [Variant; 5] = [
        Variant::Seed,
        Variant::InvariantBreak,
        Variant::OpcodeSubstitution,
        Variant::BranchShift,
        Variant::BlockSwap,
    ];

    /// The variant's short name.
    pub const fn name(self) -> &'static str {
        match self {
            Variant::Seed => "seed",
            Variant::InvariantBreak => "invariant-break",
            Variant::OpcodeSubstitution => "opcode-substitution",
            Variant::BranchShift => "branch-shift",
            Variant::BlockSwap => "block-swap",
        }
    }
}

/// One generated program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The dialect the bytes are encoded in.
    pub dialect: Dialect,
    /// The ground-truth class.
    pub class: Class,
    /// Which mutation produced it.
    pub variant: Variant,
    /// The program's bytes.
    pub bytes: Vec<u8>,
    /// The seed of the family it came from.
    pub family: u64,
    /// Its index within its class.
    pub index: usize,
}

/// A corpus of programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Corpus {
    /// The programs, in class order.
    pub programs: Vec<Program>,
}

impl Corpus {
    /// The programs of one class.
    pub fn of_class(&self, class: Class) -> Vec<&Program> {
        self.programs.iter().filter(|p| p.class == class).collect()
    }

    /// The programs of one dialect.
    pub fn of_dialect(&self, dialect: Dialect) -> Vec<&Program> {
        self.programs
            .iter()
            .filter(|p| p.dialect == dialect)
            .collect()
    }

    /// The programs of one variant.
    pub fn of_variant(&self, variant: Variant) -> Vec<&Program> {
        self.programs
            .iter()
            .filter(|p| p.variant == variant)
            .collect()
    }
}

/// The clean seed of a family.
///
/// No two adjacent blocks of this template are order-dependent: every write
/// goes to a register nothing else reads, and there is no memory access at
/// all. The conserved registers hold 10 each, so the conserved total is the
/// declared 20.
///
/// The template ends with a branch that is **never taken** -- its condition
/// register is never written, so it is zero from the start -- and the
/// instruction it skips is a no-op. The branch exists so that the plan's
/// second C3 mutation, a branch-target shift, has a branch to move.
pub fn clean_seed(rng: &mut Rng, family: u64) -> Vec<Op> {
    let scratch = scratch_register(rng);
    let spare = scratch_register(rng);
    let mut ops = vec![
        Op::Movi {
            dst: CONSERVED_A,
            imm: 10,
        },
        Op::Movi {
            dst: CONSERVED_B,
            imm: 10,
        },
        Op::Movi { dst: FUEL, imm: 4 },
        Op::Movi { dst: WIND, imm: 0 },
        Op::Movi {
            dst: OUTPUT,
            imm: 0,
        },
        Op::Movi {
            dst: scratch,
            imm: rng.between(-8, 8) as i32,
        },
        Op::Movi {
            dst: ADDRESS,
            imm: (100 + family as i64 % 64) as i32,
        },
        Op::Mov {
            dst: spare,
            src: scratch,
        },
    ];
    // The branch, and the no-op it skips. The branch's target is the no-op;
    // the condition is never written, so the branch is never taken.
    let branch = ops.len();
    ops.push(Op::Jnz {
        cond: BRANCH_COND,
        target: branch + 1,
    });
    ops.push(Op::Nop);
    ops.push(Op::Halt);
    ops
}

/// The C2 mutant of a clean seed: the conserved total is broken.
///
/// One immediate is edited, so the program still halts the same way and still
/// runs the same number of steps -- only the declared total no longer holds.
pub fn broken_invariant_mutant(seed: &[Op]) -> Vec<Op> {
    let mut ops = seed.to_vec();
    for op in ops.iter_mut() {
        if let Op::Movi { dst, imm } = op {
            if *dst == CONSERVED_B {
                *imm -= 1;
                break;
            }
        }
    }
    ops
}

/// The C3 mutant of a clean seed: a same-class opcode substitution.
///
/// `MOVI rd, imm` is replaced by `MOV rd, rs`, where `rs` already holds
/// the same value. Both are `Move` class, so the class map cannot tell them
/// apart -- which is the point: a score that moves here is measuring syntax.
pub fn same_class_mutant(seed: &[Op]) -> Vec<Op> {
    // `MOVI OUTPUT, 0` is replaced by `MOV OUTPUT, WIND`, and the winding
    // register holds 0 -- so the value is identical, both instructions are
    // `Move` class, and the program means the same thing. A score that
    // moves here is measuring the opcode spelling.
    let mut rebuilt = Vec::with_capacity(seed.len());
    let mut substituted = false;
    for op in seed.iter() {
        match op {
            Op::Movi { dst, imm } if *dst == OUTPUT && *imm == 0 && !substituted => {
                rebuilt.push(Op::Mov {
                    dst: OUTPUT,
                    src: WIND,
                });
                substituted = true;
            }
            other => rebuilt.push(*other),
        }
    }
    if !substituted {
        return seed.to_vec();
    }
    rebuilt
}

/// The C3 mutant of a clean seed: a branch target shifted by one instruction.
///
/// The seed's branch targets a no-op; the mutant targets the instruction
/// after it. The two targets are equivalent: the branch is never taken (its
/// condition register is never written), and even if it were, the
/// instruction it skips does nothing. So the program's meaning is unchanged
/// and only its bytes are different.
pub fn branch_target_mutant(seed: &[Op]) -> Vec<Op> {
    let mut ops = seed.to_vec();
    let mut shifted = false;
    for op in ops.iter_mut() {
        if let Op::Jnz { target, .. } = op {
            *target += 1;
            shifted = true;
            break;
        }
    }
    if !shifted {
        return seed.to_vec();
    }
    ops
}

/// The C1 template: two adjacent blocks whose memory footprints alias
/// through a register.
///
/// `STORE [R10], R1` and `LOAD R3, [R10]` touch the same cell through the
/// same base register, so a filter that compares only register footprints
/// would call them commuting -- and they are not. The C1 mutation swaps them.
pub fn aliasing_blocks() -> (Vec<Op>, Vec<Op>) {
    let store = vec![Op::Store {
        base: ADDRESS,
        value: CONSERVED_A,
    }];
    let load = vec![Op::Load {
        dst: OUTPUT,
        base: ADDRESS,
    }];
    (store, load)
}

/// Build the corpus.
///
/// `per_class` is the number of programs per class **per dialect**; the plan
/// asks for 125, which with two dialects and four classes is the plan's
/// 1,000-program corpus (500 per dialect).
///
/// The C3 class is split between the plan's two C3 mutations: the same-class
/// opcode substitution and the branch-target shift. The split is
/// deterministic, and both halves are counted separately.
pub fn build(seed: u64, per_class: usize) -> Corpus {
    let mut programs = Vec::with_capacity(per_class * 4 * 2);
    // The opcode substitution takes the larger half, the branch shift the
    // smaller. `per_class - per_class / 2` keeps the split exact for an odd
    // count.
    let opcode_substitutions = per_class - per_class / 2;
    for dialect in Dialect::ALL {
        for index in 0..per_class {
            // The family does not depend on the dialect: the same program is
            // generated in both encodings, so the dialect-fragility check
            // compares like with like.
            let family = seed ^ ((index as u64) << 32);
            let mut rng = Rng::new(family);
            let clean = clean_seed(&mut rng, family);

            programs.push(Program {
                dialect,
                class: Class::Clean,
                variant: Variant::Seed,
                bytes: encode(&clean, dialect),
                family,
                index,
            });

            programs.push(Program {
                dialect,
                class: Class::BrokenInvariant,
                variant: Variant::InvariantBreak,
                bytes: encode(&broken_invariant_mutant(&clean), dialect),
                family,
                index,
            });

            let (mutant, variant) = if index < opcode_substitutions {
                (same_class_mutant(&clean), Variant::OpcodeSubstitution)
            } else {
                (branch_target_mutant(&clean), Variant::BranchShift)
            };
            programs.push(Program {
                dialect,
                class: Class::Control,
                variant,
                bytes: encode(&mutant, dialect),
                family,
                index,
            });
        }

        // C1 comes from its own template: a swap cannot create an order
        // dependence the seed did not have.
        for index in 0..per_class {
            let family = seed ^ ((index as u64) << 32) ^ 0xABCD_EF01_2345_6789;
            let mut rng = Rng::new(family);
            let mut ops = clean_seed(&mut rng, family);
            let (store, load) = aliasing_blocks();
            // The seed's tail is the branch, the no-op it skips and the
            // halt; the two aliasing blocks are inserted before the halt,
            // and the C1 mutation swaps them.
            let halt = ops.pop();
            ops.extend(store);
            ops.extend(load);
            if let Some(halt) = halt {
                ops.push(halt);
            }
            let (store_len, load_len) = (1usize, 1usize);
            let mut swapped = ops.clone();
            // The two aliasing blocks are the last two operations **before
            // the halt**: the store, then the load. The mutation exchanges
            // them in place.
            //
            // An earlier version of this code took the two blocks to be the
            // last two operations *of the program*, which put the halt in
            // the middle of the pair: the load ended up after the halt,
            // never executed, and the whole C1 class was silently dead.
            // The independent label harness is what caught it -- 250
            // programs whose label said "order-dependent" and whose bytes
            // said nothing of the sort.
            let store_at = swapped.len() - (store_len + load_len + 1);
            let block_a: Vec<Op> = swapped[store_at..store_at + store_len].to_vec();
            let block_b: Vec<Op> =
                swapped[store_at + store_len..store_at + store_len + load_len].to_vec();
            swapped.splice(store_at..store_at + store_len + load_len, Vec::new());
            swapped.splice(store_at..store_at, block_b);
            swapped.splice(store_at + load_len..store_at + load_len, block_a);

            programs.push(Program {
                dialect,
                class: Class::OrderDependent,
                variant: Variant::BlockSwap,
                bytes: encode(&swapped, dialect),
                family,
                index,
            });
        }
    }
    Corpus { programs }
}
