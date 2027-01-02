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
//! | `JNZ rd, off` | `0x06 rd off16le` | `0x3D rd off16be` |
//!
//! The encodings are taken from the published `fluxvm` crate's disassembler
//! and interpreter, and from `flux-runtime`'s `src/flux/bytecode/isa_unified.py`.
//! Two differences matter and are carried deliberately:
//!
//! * **the immediate byte order differs** — flux-core's `i16` is little-endian,
//!   System B's `imm16` is big-endian;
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

use crate::rng::Rng;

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
    /// `if rd != 0 { pc += off }`
    Jnz {
        /// Register holding the condition.
        cond: u8,
        /// Relative offset, in instruction bytes.
        off: i16,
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
    pub fn encode(self, dialect: Dialect, out: &mut Vec<u8>) {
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
            (Op::Jnz { cond, off }, Dialect::FluxCoreRust) => {
                out.push(0x06);
                out.push(cond);
                out.extend_from_slice(&off.to_le_bytes());
            }
            (Op::Jnz { cond, off }, Dialect::FluxRuntimeSystemB) => {
                out.push(0x3D);
                out.push(cond);
                out.extend_from_slice(&off.to_be_bytes());
            }
        }
    }
}

/// Encode a program for a dialect.
pub fn encode(ops: &[Op], dialect: Dialect) -> Vec<u8> {
    let mut out = Vec::new();
    for op in ops {
        op.encode(dialect, &mut out);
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
/// The declared conserved total (`CONSERVED_A + CONSERVED_B`).
pub const CONSERVED_TOTAL: i64 = 20;
/// The fuel register.
pub const FUEL: u8 = 5;
/// The winding-number register.
pub const WIND: u8 = 6;
/// The output register.
pub const OUTPUT: u8 = 3;
/// The register holding the memory address the corpus stores through.
pub const ADDRESS: u8 = 10;

/// Pick a register that is not one of the corpus's special registers.
pub fn scratch_register(rng: &mut Rng) -> u8 {
    let mut candidate = 7 + rng.below((REGISTER_COUNT - 7) as u64) as u8;
    if candidate == ADDRESS {
        candidate = 11;
    }
    candidate
}
