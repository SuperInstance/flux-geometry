//! The instruction model and the two dialects' encoders.
//!
//! The corpus is **bytecode**: every program is emitted as real FLUX bytes
//! for a named dialect, so the two dialects' encodings are the thing under
//! test, not an afterthought.
//!
//! | instruction | flux-core (rust) | flux-runtime System B |
//! |---|---|---|
//! | `NOP` | `0x00` | `0x01` |
//! | `HALT` | `0x80` | `0x00` |
//! | `MOV rd, rs1` | `0x01 rd rs1` | `0x3A rd rs1 0x00` |
//! | `MOVI rd, imm` | `0x2B rd imm16le` | `0x18 rd imm8` |
//! | `DEC rd` | `0x0F rd` | `0x09 rd` |
//! | `LOAD rd, [rs1]` | `0x02 rd rs1` | `0x38 rd rs1 0x00` |
//! | `STORE [rs1], rd` | `0x03 rs1 rd` | `0x39 rd rs1 0x00` |
//! | `JNZ rd, target` | `0x06 rd off16le` | `0x3D rd off16be` |
//!
//! The encodings are taken from the published `fluxvm` crate's disassembler
//! and interpreter, and from `flux-runtime`'s `src/flux/bytecode/isa_unified.py`.
//! Two differences matter and are carried deliberately:
//!
//! * **the immediate byte order differs** — flux-core's `i16` is little-endian,
//!   System B's `imm16` is big-endian;
//! * **the branch displacement is resolved per dialect** — both dialects take a
//!   *byte* offset relative to the end of the branch instruction (flux-core's
//!   interpreter adds the displacement to the pc it has already advanced past
//!   the instruction), and the two dialects' instructions have different
//!   lengths, so the same target is a different displacement in each. The
//!   model therefore carries the target as an **instruction index** and the
//!   encoder resolves it against the layout of the program it is encoding.
//! * **the operand shapes differ** — System B's memory ops are `rd, rs1, rs2`
//!   (an address of `rs1 + rs2`), so the corpus always passes `rs2 = 0` and
//!   the two dialects agree on the meaning.
//!
//! **The memory semantics are declared by this crate.** The published
//! `fluxvm` 0.1.0 interpreter implements `NOP`, `MOV`, `IADD`, `INC`, `DEC`,
//! `MOVI`, the branches and `HALT`, but **not** `LOAD`/`STORE` — its opcode
//! table defines them and its interpreter does not execute them. The corpus
//! therefore declares `mem[rs1] = rd` and `rd = mem[rs1]`, and the corpus is
//! a model corpus for the geometric layer, not one that runs on the published
//! VM today. That gap is stated here, in the README and in the receipts.

/// The two bytecode dialects the corpus is generated for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// The Rust `flux-core` table: 40 opcodes, `NOP = 0x00`, `HALT = 0x80`.
    FluxCoreRust,
    /// The Python `flux-runtime` System B table: `HALT = 0x00`, `NOP = 0x01`,
    /// big-endian immediates.
    FluxRuntimeSystemB,
}

impl Dialect {
    /// Every dialect.
    pub const ALL: [Dialect; 2] = [Dialect::FluxCoreRust, Dialect::FluxRuntimeSystemB];

    /// The dialect's stable name.
    pub const fn name(self) -> &'static str {
        match self {
            Dialect::FluxCoreRust => "flux-core-rust",
            Dialect::FluxRuntimeSystemB => "flux-runtime-system-b",
        }
    }
}

/// One instruction of the corpus's instruction subset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// No operation.
    Nop,
    /// Stop execution.
    Halt,
    /// `rd = rs1`
    Mov {
        /// Destination register.
        dst: u8,
        /// Source register.
        src: u8,
    },
    /// `rd = imm`
    Movi {
        /// Destination register.
        dst: u8,
        /// Immediate value, in `[-128, 127]` so both dialects can carry it.
        imm: i32,
    },
    /// `rd = rd - 1`
    Dec {
        /// Target register.
        dst: u8,
    },
    /// `rd = mem[rs1]`
    Load {
        /// Destination register.
        dst: u8,
        /// Base register holding the address.
        base: u8,
    },
    /// `mem[rs1] = rd`
    Store {
        /// Base register holding the address.
        base: u8,
        /// Register holding the value.
        value: u8,
    },
    /// `if rd != 0 { pc = target }`
    ///
    /// `target` is an **instruction index**, not a byte offset: the two
    /// dialects' instructions have different lengths, so a byte offset
    /// would mean a different target in each. The encoder resolves the
    /// index against the program's layout and writes the dialect's own
    /// displacement.
    Jnz {
        /// Register holding the condition.
        cond: u8,
        /// The target, as an instruction index.
        target: usize,
    },
}

impl Op {
    /// The instruction's length in bytes, for a dialect.
    ///
    /// The lengths differ between the dialects (System B's `MOV` and its
    /// memory ops carry a third operand), which is exactly why the corpus is
    /// generated per dialect rather than translated between them.
    pub fn len_in(self, dialect: Dialect) -> usize {
        match (self, dialect) {
            (Op::Nop, _) | (Op::Halt, _) => 1,
            (Op::Dec { .. }, _) => 2,
            (Op::Movi { .. }, Dialect::FluxCoreRust) => 4,
            (Op::Movi { .. }, Dialect::FluxRuntimeSystemB) => 3,
            (Op::Mov { .. }, Dialect::FluxCoreRust) => 3,
            (Op::Mov { .. }, Dialect::FluxRuntimeSystemB) => 4,
            (Op::Load { .. }, Dialect::FluxCoreRust) => 3,
            (Op::Load { .. }, Dialect::FluxRuntimeSystemB) => 4,
            (Op::Store { .. }, Dialect::FluxCoreRust) => 3,
            (Op::Store { .. }, Dialect::FluxRuntimeSystemB) => 4,
            (Op::Jnz { .. }, _) => 4,
        }
    }

    /// The instruction's encoding in a dialect.
    ///
    /// The bytes are the dialect's own encoding: the same instruction is not
    /// the same bytes in the two dialects, which is the point of generating
    /// per dialect.
    ///
    /// A branch is the one instruction whose encoding depends on the rest of
    /// the program, so it is encoded by [`encode`] rather than here.
    fn encode_body(self, dialect: Dialect, out: &mut Vec<u8>) {
        match (self, dialect) {
            (Op::Nop, Dialect::FluxCoreRust) => out.push(0x00),
            (Op::Nop, Dialect::FluxRuntimeSystemB) => out.push(0x01),
            (Op::Halt, Dialect::FluxCoreRust) => out.push(0x80),
            (Op::Halt, Dialect::FluxRuntimeSystemB) => out.push(0x00),
            (Op::Mov { dst, src }, Dialect::FluxCoreRust) => {
                out.extend_from_slice(&[0x01, dst, src]);
            }
            (Op::Mov { dst, src }, Dialect::FluxRuntimeSystemB) => {
                out.extend_from_slice(&[0x3A, dst, src, 0x00]);
            }
            (Op::Movi { dst, imm }, Dialect::FluxCoreRust) => {
                out.push(0x2B);
                out.push(dst);
                out.extend_from_slice(&(imm as i16).to_le_bytes());
            }
            (Op::Movi { dst, imm }, Dialect::FluxRuntimeSystemB) => {
                out.push(0x18);
                out.push(dst);
                out.push((imm as i8) as u8);
            }
            (Op::Dec { dst }, Dialect::FluxCoreRust) => out.extend_from_slice(&[0x0F, dst]),
            (Op::Dec { dst }, Dialect::FluxRuntimeSystemB) => out.extend_from_slice(&[0x09, dst]),
            (Op::Load { dst, base }, Dialect::FluxCoreRust) => {
                out.extend_from_slice(&[0x02, dst, base]);
            }
            (Op::Load { dst, base }, Dialect::FluxRuntimeSystemB) => {
                out.extend_from_slice(&[0x38, dst, base, 0x00]);
            }
            (Op::Store { base, value }, Dialect::FluxCoreRust) => {
                out.extend_from_slice(&[0x03, base, value]);
            }
            (Op::Store { base, value }, Dialect::FluxRuntimeSystemB) => {
                out.extend_from_slice(&[0x39, value, base, 0x00]);
            }
            (Op::Jnz { .. }, _) => {
                // Encoded by `encode`, which knows the program's layout.
            }
        }
    }
}

/// Encode a program for a dialect.
///
/// The branch's displacement is resolved here, because it depends on the
/// layout of the whole program: both dialects take a **byte** offset relative
/// to the end of the branch instruction — flux-core's interpreter adds the
/// displacement to the pc it has already advanced past the instruction — and
/// the two dialects' instructions have different lengths, so the same target
/// is a different displacement in each.
///
/// A target outside the program encodes a zero displacement, which is a
/// self-loop. The corpus never produces one.
pub fn encode(ops: &[Op], dialect: Dialect) -> Vec<u8> {
    let mut offsets = Vec::with_capacity(ops.len());
    let mut total = 0usize;
    for op in ops {
        offsets.push(total);
        total += op.len_in(dialect);
    }
    let mut out = Vec::with_capacity(total);
    for (index, op) in ops.iter().enumerate() {
        match op {
            Op::Jnz { cond, target } => {
                let end = offsets[index] + op.len_in(dialect);
                let target_byte = offsets.get(*target).copied().unwrap_or(end);
                let raw = target_byte as i64 - end as i64;
                let displacement = raw.clamp(i16::MIN as i64, i16::MAX as i64) as i16;
                match dialect {
                    Dialect::FluxCoreRust => {
                        out.push(0x06);
                        out.push(*cond);
                        out.extend_from_slice(&displacement.to_le_bytes());
                    }
                    Dialect::FluxRuntimeSystemB => {
                        out.push(0x3D);
                        out.push(*cond);
                        out.extend_from_slice(&displacement.to_be_bytes());
                    }
                }
            }
            other => other.encode_body(dialect, &mut out),
        }
    }
    out
}

/// A register in the corpus's register file.
///
/// The corpus uses sixteen general-purpose registers, like `flux-core`.
pub const REGISTER_COUNT: u8 = 16;

/// The register the conserved total is declared over.
pub const CONSERVED_A: u8 = 1;
/// The second conserved register.
pub const CONSERVED_B: u8 = 2;
/// The third conserved register.
///
/// The corpus declares **four** conserved registers, each written exactly
/// once in a base program, so that a break can be placed at four distinct
/// places in the program and no break can be undone by a later write.
pub const CONSERVED_C: u8 = 0;
/// The fourth conserved register.
pub const CONSERVED_D: u8 = 4;
/// The declared value of every conserved register, in the order the
/// corpus writes them.
///
/// The conserved total is their sum, 20.
pub const CONSERVED_VALUES: [(u8, i32); 4] = [
    (CONSERVED_A, 10),
    (CONSERVED_B, 10),
    (CONSERVED_C, 0),
    (CONSERVED_D, 0),
];
/// The declared conserved total (the sum of the four conserved registers).
pub const CONSERVED_TOTAL: i64 = 20;
/// The fuel register.
pub const FUEL: u8 = 5;
/// The winding-number register.
pub const WIND: u8 = 6;
/// The output register.
pub const OUTPUT: u8 = 3;
/// The register holding the memory address the corpus stores through.
pub const ADDRESS: u8 = 10;
/// The second address register the corpus's memory section uses.
///
/// The corpus's non-aliased memory pair stores through [`ADDRESS`] and
/// loads through this one, so that the two accesses provably touch
/// different cells.
pub const ADDRESS_B: u8 = 14;
/// The register a load in the corpus's memory section writes.
///
/// It is reserved: nothing else in the corpus writes it, so a load's
/// destination is never also the target of its neighbour.
pub const LOAD_DST: u8 = 13;
/// The register the corpus's **pair slot** uses as its value.
///
/// It is reserved, and the corpus sets it once in the initialisation and
/// once more at the head of the memory section. The pair slot's value is
/// what makes a commuting pair commute and a non-commuting pair not: with
/// the value zero the cell and the register agree, with the value one they
/// do not.
pub const PAIR_VALUE: u8 = 12;
/// The registers the corpus's body steps may use.
///
/// They exclude every register the corpus gives a role: the four conserved
/// registers, the output, the fuel, the winding number, the two address
/// registers, the load's destination, the pair slot's value register and
/// the branch's condition.
pub const SCRATCH_POOL: [u8; 4] = [7, 8, 9, 11];
/// The register the corpus's branch reads.
///
/// It is **never written** by any seed, so it holds zero from the start and
/// the branch is never taken. That is what makes the branch's two targets
/// equivalent: a branch that cannot be taken cannot distinguish them, and a
/// branch that *were* taken would still not, because the instruction it
/// skips is a no-op.
pub const BRANCH_COND: u8 = 15;
