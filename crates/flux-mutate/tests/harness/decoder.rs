//! The **independent decoder**.
//!
//! This module decodes FLUX bytecode from first principles: it reads the
//! opcode tables of the two dialects directly and knows nothing about the
//! generator's encoder. It shares **no code** with `flux-mutate` — the only
//! thing it borrows is the *name* of a dialect, because a name is a label and
//! not an implementation.
//!
//! The tables are the published ones:
//!
//! * flux-core: the `fluxvm` 0.1.0 crate's `bytecode/opcodes.rs` and its
//!   disassembler — `NOP 0x00`, `HALT 0x80`, `MOV 0x01`, `MOVI 0x2B`,
//!   `DEC 0x0F`, `LOAD 0x02`, `STORE 0x03`, `JNZ 0x06`;
//! * System B: `flux-runtime`'s `src/flux/bytecode/isa_unified.py` —
//!   `HALT 0x00`, `NOP 0x01`, `DEC 0x09`, `MOVI 0x18`, `LOAD 0x38`,
//!   `STORE 0x39`, `MOV 0x3A`, `JNZ 0x3D`.
//!
//! Two differences are carried deliberately, because they are what the corpus
//! is testing:
//!
//! * **the immediate byte order differs** — flux-core's `i16` is
//!   little-endian, System B's `imm16` is big-endian;
//! * **the operand shapes differ** — System B's memory ops carry a third
//!   operand (`rd, rs1, rs2`, an address of `rs1 + rs2`) and its `MOV`
//!   carries a filler byte.
//!
//! The branch displacement is a **byte** offset relative to the end of the
//! branch instruction, in both dialects; it is resolved here into an
//! **instruction index**, because the two dialects' instructions have
//! different lengths and the model is dialect-neutral.

use flux_mutate::Dialect;

/// The number of general-purpose registers in the dialect's register file.
///
/// flux-core's register file has sixteen of them (`fluxvm` 0.1.0,
/// `vm/registers.rs`: `const NUM_GP: usize = 16;`).
pub const REGISTER_COUNT: usize = 16;

/// One decoded instruction.
///
/// The harness has its own instruction type on purpose: reusing the
/// generator's would make the decoder and the encoder share a definition,
/// and a shared definition cannot disagree with itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HInstr {
    /// No operation.
    Nop,
    /// Stop execution.
    Halt,
    /// `regs[dst] = regs[src]`
    Mov {
        /// Destination register.
        dst: u8,
        /// Source register.
        src: u8,
    },
    /// `regs[dst] = imm`
    Movi {
        /// Destination register.
        dst: u8,
        /// The literal.
        imm: i32,
    },
    /// `regs[dst] = regs[dst] - 1`
    Dec {
        /// Target register.
        dst: u8,
    },
    /// `regs[dst] = mem[regs[base]]`
    Load {
        /// Destination register.
        dst: u8,
        /// Base register holding the address.
        base: u8,
    },
    /// `mem[regs[base]] = regs[value]`
    Store {
        /// Base register holding the address.
        base: u8,
        /// Register holding the value.
        value: u8,
    },
    /// `if regs[cond] != 0 { pc = target }`
    Jnz {
        /// Register holding the condition.
        cond: u8,
        /// The target, as an **instruction index**.
        target: usize,
    },
}

/// Why a byte stream could not be decoded.
///
/// Every failure is a value, never a panic: the decoder is the one place in
/// the harness that meets bytes it did not produce.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The stream ended in the middle of an instruction.
    Truncated {
        /// The byte offset the instruction started at.
        at: usize,
        /// How many more bytes the instruction needed.
        need: usize,
        /// How many bytes were left.
        have: usize,
    },
    /// The opcode byte is not in the dialect's table.
    UnknownOpcode {
        /// The byte offset the instruction started at.
        at: usize,
        /// The offending byte.
        byte: u8,
    },
    /// A register index is outside the register file.
    RegisterOutOfRange {
        /// The byte offset the instruction started at.
        at: usize,
        /// The offending register.
        register: u8,
    },
    /// A branch's displacement lands between two instructions.
    BranchOutOfRange {
        /// The index of the branch instruction.
        at: usize,
        /// The byte offset the branch pointed at.
        target_byte: usize,
    },
}

/// A decoded program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    /// The instructions, in program order.
    pub instrs: Vec<HInstr>,
    /// The byte offset of every instruction, parallel to `instrs`.
    pub offsets: Vec<usize>,
}

impl Decoded {
    /// The number of instructions.
    pub fn len(&self) -> usize {
        self.instrs.len()
    }

    /// Whether the program is empty.
    pub fn is_empty(&self) -> bool {
        self.instrs.is_empty()
    }
}

/// An instruction as it was read, before the branch's target is resolved.
#[derive(Clone, Copy, Debug)]
enum Raw {
    Nop,
    Halt,
    Mov(u8, u8),
    Movi(u8, i32),
    Dec(u8),
    Load(u8, u8),
    Store(u8, u8),
    Jnz(u8, usize),
}

/// Decode a byte stream in a dialect.
pub fn decode(dialect: Dialect, bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let mut raw: Vec<Raw> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let start = at;
        offsets.push(start);
        let opcode = bytes[at];
        at += 1;
        let instruction = match dialect {
            Dialect::FluxCoreRust => read_flux_core(opcode, bytes, &mut at, start)?,
            Dialect::FluxRuntimeSystemB => read_system_b(opcode, bytes, &mut at, start)?,
        };
        raw.push(instruction);
    }

    // The branch targets are byte offsets until now; they become instruction
    // indices once the whole stream has been laid out.
    let mut instrs = Vec::with_capacity(raw.len());
    for (index, instruction) in raw.iter().enumerate() {
        let resolved = match *instruction {
            Raw::Nop => HInstr::Nop,
            Raw::Halt => HInstr::Halt,
            Raw::Mov(dst, src) => HInstr::Mov { dst, src },
            Raw::Movi(dst, imm) => HInstr::Movi { dst, imm },
            Raw::Dec(dst) => HInstr::Dec { dst },
            Raw::Load(dst, base) => HInstr::Load { dst, base },
            Raw::Store(base, value) => HInstr::Store { base, value },
            Raw::Jnz(cond, target_byte) => {
                let target = offsets
                    .iter()
                    .position(|offset| *offset == target_byte)
                    .ok_or(DecodeError::BranchOutOfRange {
                        at: index,
                        target_byte,
                    })?;
                HInstr::Jnz { cond, target }
            }
        };
        instrs.push(resolved);
    }
    Ok(Decoded { instrs, offsets })
}

fn need(bytes: &[u8], at: &mut usize, count: usize, start: usize) -> Result<(), DecodeError> {
    let have = bytes.len().saturating_sub(*at);
    if have < count {
        return Err(DecodeError::Truncated {
            at: start,
            need: count,
            have,
        });
    }
    *at += count;
    Ok(())
}

fn read_u8(bytes: &[u8], at: &mut usize, start: usize) -> Result<u8, DecodeError> {
    need(bytes, at, 1, start)?;
    Ok(bytes[*at - 1])
}

fn check_register(register: u8, start: usize) -> Result<(), DecodeError> {
    if (register as usize) >= REGISTER_COUNT {
        return Err(DecodeError::RegisterOutOfRange {
            at: start,
            register,
        });
    }
    Ok(())
}

/// Read one flux-core instruction.
fn read_flux_core(
    opcode: u8,
    bytes: &[u8],
    at: &mut usize,
    start: usize,
) -> Result<Raw, DecodeError> {
    match opcode {
        0x00 => Ok(Raw::Nop),
        0x80 => Ok(Raw::Halt),
        0x01 => {
            let dst = read_u8(bytes, at, start)?;
            let src = read_u8(bytes, at, start)?;
            check_register(dst, start)?;
            check_register(src, start)?;
            Ok(Raw::Mov(dst, src))
        }
        0x2B => {
            let dst = read_u8(bytes, at, start)?;
            check_register(dst, start)?;
            need(bytes, at, 2, start)?;
            let raw = i16::from_le_bytes([bytes[*at - 2], bytes[*at - 1]]);
            Ok(Raw::Movi(dst, raw as i32))
        }
        0x0F => {
            let dst = read_u8(bytes, at, start)?;
            check_register(dst, start)?;
            Ok(Raw::Dec(dst))
        }
        0x02 => {
            let dst = read_u8(bytes, at, start)?;
            let base = read_u8(bytes, at, start)?;
            check_register(dst, start)?;
            check_register(base, start)?;
            Ok(Raw::Load(dst, base))
        }
        0x03 => {
            let base = read_u8(bytes, at, start)?;
            let value = read_u8(bytes, at, start)?;
            check_register(base, start)?;
            check_register(value, start)?;
            Ok(Raw::Store(base, value))
        }
        0x06 => {
            let cond = read_u8(bytes, at, start)?;
            check_register(cond, start)?;
            need(bytes, at, 2, start)?;
            let raw = i16::from_le_bytes([bytes[*at - 2], bytes[*at - 1]]);
            let end = *at;
            Ok(Raw::Jnz(cond, (end as i64 + raw as i64) as usize))
        }
        other => Err(DecodeError::UnknownOpcode {
            at: start,
            byte: other,
        }),
    }
}

/// Read one System B instruction.
fn read_system_b(
    opcode: u8,
    bytes: &[u8],
    at: &mut usize,
    start: usize,
) -> Result<Raw, DecodeError> {
    match opcode {
        0x01 => Ok(Raw::Nop),
        0x00 => Ok(Raw::Halt),
        0x3A => {
            let dst = read_u8(bytes, at, start)?;
            let src = read_u8(bytes, at, start)?;
            let _filler = read_u8(bytes, at, start)?;
            check_register(dst, start)?;
            check_register(src, start)?;
            Ok(Raw::Mov(dst, src))
        }
        0x18 => {
            let dst = read_u8(bytes, at, start)?;
            check_register(dst, start)?;
            let raw = read_u8(bytes, at, start)?;
            Ok(Raw::Movi(dst, (raw as i8) as i32))
        }
        0x09 => {
            let dst = read_u8(bytes, at, start)?;
            check_register(dst, start)?;
            Ok(Raw::Dec(dst))
        }
        0x38 => {
            let dst = read_u8(bytes, at, start)?;
            let base = read_u8(bytes, at, start)?;
            let _filler = read_u8(bytes, at, start)?;
            check_register(dst, start)?;
            check_register(base, start)?;
            Ok(Raw::Load(dst, base))
        }
        0x39 => {
            // System B's STORE is `rd, rs1, rs2` with the semantics
            // `mem[rs1 + rs2] = rd`, so the *value* comes first.
            let value = read_u8(bytes, at, start)?;
            let base = read_u8(bytes, at, start)?;
            let _filler = read_u8(bytes, at, start)?;
            check_register(base, start)?;
            check_register(value, start)?;
            Ok(Raw::Store(base, value))
        }
        0x3D => {
            let cond = read_u8(bytes, at, start)?;
            check_register(cond, start)?;
            need(bytes, at, 2, start)?;
            let raw = i16::from_be_bytes([bytes[*at - 2], bytes[*at - 1]]);
            let end = *at;
            Ok(Raw::Jnz(cond, (end as i64 + raw as i64) as usize))
        }
        other => Err(DecodeError::UnknownOpcode {
            at: start,
            byte: other,
        }),
    }
}
