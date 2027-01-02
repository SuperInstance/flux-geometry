//! The corpus: seed programs and their mutants.
//!
//! The corpus is organised in **families**: one seed produces a C0 program,
//! its C2 mutant (an immediate edit that breaks the conserved total) and its
//! C3 mutant (a same-class opcode substitution). The C1 programs come from
//! their own family, because the C1 mutation is a **swap of two adjacent
//! blocks**, and a swap cannot create an order dependence that the seed did
//! not already contain.
//!
//! That is the reason the plan's C0 ground truth (`||[A,B]|| = 0`) and its C1
//! ground truth (`||[A,B]|| > 0`) can both hold: they are different
//! templates, not the same template with a flag.

use crate::class::Class;
use crate::ops::{
    encode, scratch_register, Dialect, Op, ADDRESS, CONSERVED_A, CONSERVED_B, FUEL, OUTPUT, WIND,
};
use crate::rng::Rng;

/// One generated program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The dialect the bytes are encoded in.
    pub dialect: Dialect,
    /// The ground-truth class.
    pub class: Class,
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
}

/// The clean seed of a family.
///
/// No two adjacent blocks of this template are order-dependent: every write
/// goes to a register nothing else reads, and there is no memory access at
/// all. The conserved registers hold 10 each, so the conserved total is the
/// declared 20.
pub fn clean_seed(rng: &mut Rng, family: u64) -> Vec<Op> {
    let scratch = scratch_register(rng);
    let spare = scratch_register(rng);
    vec![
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
        Op::Halt,
    ]
}

/// The C2 mutant of a clean seed: the conserved total is broken.
///
/// One immediate is edited, so the program still halts the same way and still
/// runs the same number of steps — only the declared total no longer holds.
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
/// `MOVI rd, imm` is replaced by `MOV rd, rs`, where `rs` already holds the
/// same value. Both are `Move` class, so the class map cannot tell them
/// apart — which is the point: a score that moves here is measuring syntax.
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

/// The C1 template: two adjacent blocks whose memory footprints alias
/// through a register.
///
/// `STORE [R10], R1` and `LOAD R3, [R10]` touch the same cell through the
/// same base register, so a filter that compares only register footprints
/// would call them commuting — and they are not. The C1 mutation swaps them.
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
pub fn build(seed: u64, per_class: usize) -> Corpus {
    let mut programs = Vec::with_capacity(per_class * 4 * 2);
    for dialect in Dialect::ALL {
        for index in 0..per_class {
            let family = seed ^ ((index as u64) << 32) ^ (dialect.name().len() as u64);
            let mut rng = Rng::new(family);
            let clean = clean_seed(&mut rng, family);

            programs.push(Program {
                dialect,
                class: Class::Clean,
                bytes: encode(&clean, dialect),
                family,
                index,
            });

            let mut rng = Rng::new(family ^ 0x1111_2222_3333_4444);
            let clean2 = clean_seed(&mut rng, family);
            programs.push(Program {
                dialect,
                class: Class::BrokenInvariant,
                bytes: encode(&broken_invariant_mutant(&clean2), dialect),
                family,
                index,
            });

            let mut rng = Rng::new(family ^ 0x5555_6666_7777_8888);
            let clean3 = clean_seed(&mut rng, family);
            programs.push(Program {
                dialect,
                class: Class::Control,
                bytes: encode(&same_class_mutant(&clean3), dialect),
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
            // The seed's tail is `MOV spare, scratch` then `HALT`; the two
            // aliasing blocks are inserted before the halt, and the C1
            // mutation swaps them.
            let halt = ops.pop();
            ops.extend(store);
            ops.extend(load);
            if let Some(halt) = halt {
                ops.push(halt);
            }
            let (store_len, load_len) = (1usize, 1usize);
            let mut swapped = ops.clone();
            // The two aliasing blocks are the last two operations before the
            // halt: the store, then the load.
            let store_at = swapped.len() - (store_len + load_len);
            let block_a: Vec<Op> = swapped[store_at..store_at + store_len].to_vec();
            let block_b: Vec<Op> =
                swapped[store_at + store_len..store_at + store_len + load_len].to_vec();
            swapped.splice(store_at..store_at + store_len + load_len, block_b);
            swapped.extend_from_slice(&block_a);

            programs.push(Program {
                dialect,
                class: Class::OrderDependent,
                bytes: encode(&swapped, dialect),
                family,
                index,
            });
        }
    }
    Corpus { programs }
}
