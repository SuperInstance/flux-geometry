//! The semantic class vocabulary and the per-dialect opcode-to-class map.
//!
//! # The rule this module enforces
//!
//! No consumer of a trace may read meaning out of a raw opcode byte. Meaning
//! enters only through this map: a byte is looked up in the map of the
//! dialect the trace declares, and what comes back is a *class*.
//!
//! The map is **total** over the 256-byte space of every dialect: every byte
//! has exactly one class. A byte that the dialect's ISA does not define is
//! not silently `Other` — it is reported as
//! [`ClassStatus::Unmapped`], and a decode that hits one counts it
//! (see [`ClassWarnings`]).
//!
//! The map is also **versioned** (`map_version`), because a class assignment
//! is a claim that can change: a new ISA revision that reclassifies a byte
//! must not silently reclassify an old trace.
//!
//! # Where the tables come from
//!
//! The two tables are transcribed from the upstream sources, and every entry
//! carries the mnemonic it was transcribed from so a reader can check it
//! against the upstream file without running anything.

use crate::dialect::Dialect;
use std::fmt;

/// The semantic class of a step.
///
/// The vocabulary is deliberately coarse: it is the level at which two
/// dialects are comparable. See the crate README for what that coarseness
/// costs.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Class {
    /// Value-producing arithmetic, logic, shift, comparison or conversion.
    Arith,
    /// Moving a value into a register.
    Move,
    /// Reading memory into a register.
    Load,
    /// Writing a register value into memory.
    Store,
    /// Control transfer: jumps, calls, returns.
    Branch,
    /// Explicit stack traffic.
    Stack,
    /// Stopping the program.
    Halt,
    /// Agent-to-agent traffic.
    A2A,
    /// Everything the vocabulary does not model.
    Other,
}

impl Class {
    /// Every class in the vocabulary.
    pub const ALL: [Class; 9] = [
        Class::Arith,
        Class::Move,
        Class::Load,
        Class::Store,
        Class::Branch,
        Class::Stack,
        Class::Halt,
        Class::A2A,
        Class::Other,
    ];

    /// The stable name written into a trace record.
    pub const fn name(self) -> &'static str {
        match self {
            Class::Arith => "Arith",
            Class::Move => "Move",
            Class::Load => "Load",
            Class::Store => "Store",
            Class::Branch => "Branch",
            Class::Stack => "Stack",
            Class::Halt => "Halt",
            Class::A2A => "A2A",
            Class::Other => "Other",
        }
    }

    /// Parse a class name.
    pub fn from_name(name: &str) -> Option<Class> {
        Class::ALL.into_iter().find(|c| c.name() == name)
    }
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// How a byte was accounted for by the dialect's ISA.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ClassStatus {
    /// The dialect's ISA defines this byte as an opcode.
    Explicit,
    /// The dialect's ISA explicitly reserves this byte for future use.
    Reserved,
    /// The dialect's ISA says nothing about this byte.
    Unmapped,
}

impl ClassStatus {
    /// The stable name of this status.
    pub const fn name(self) -> &'static str {
        match self {
            ClassStatus::Explicit => "Explicit",
            ClassStatus::Reserved => "Reserved",
            ClassStatus::Unmapped => "Unmapped",
        }
    }
}

/// One byte of a dialect's opcode table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClassEntry {
    /// The opcode byte.
    pub byte: u8,
    /// The mnemonic the upstream table gives this byte, or `""` if the
    /// dialect's ISA does not define the byte.
    pub mnemonic: &'static str,
    /// The class the byte maps to.
    pub class: Class,
    /// How the dialect's ISA accounts for the byte.
    pub status: ClassStatus,
}

/// The result of looking a byte up in a map.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClassLookup {
    /// The class the byte maps to.
    pub class: Class,
    /// How the dialect's ISA accounts for the byte.
    pub status: ClassStatus,
}

/// How much of a dialect's byte space the map accounts for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Coverage {
    /// The size of the byte space (256).
    pub total: u32,
    /// Bytes the ISA defines as opcodes.
    pub explicit: u32,
    /// Bytes the ISA explicitly reserves.
    pub reserved: u32,
    /// Bytes the ISA says nothing about.
    pub unmapped: u32,
}

/// Counted warnings raised while looking bytes up in a map.
///
/// This is the mechanism that stops an unmapped byte from becoming
/// `Class::Other` in silence: the caller counts it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassWarnings {
    unmapped: Vec<u8>,
    reserved: Vec<u8>,
}

impl ClassWarnings {
    /// The bytes that were not accounted for by the dialect's ISA.
    pub fn unmapped_bytes(&self) -> &[u8] {
        &self.unmapped
    }

    /// The bytes the dialect's ISA explicitly reserves.
    pub fn reserved_bytes(&self) -> &[u8] {
        &self.reserved
    }

    /// How many unmapped bytes were counted.
    pub fn unmapped_count(&self) -> usize {
        self.unmapped.len()
    }

    /// How many reserved bytes were counted.
    pub fn reserved_count(&self) -> usize {
        self.reserved.len()
    }

    /// Whether any warning was counted at all.
    pub fn is_empty(&self) -> bool {
        self.unmapped.is_empty() && self.reserved.is_empty()
    }
}

/// A versioned, per-dialect map from opcode byte to semantic class.
#[derive(Clone, Debug)]
pub struct ClassMap {
    dialect: Dialect,
    version: u16,
    entries: Vec<ClassEntry>,
}

impl ClassMap {
    /// Build the map shipped for a dialect.
    pub fn for_dialect(dialect: Dialect) -> ClassMap {
        let mut entries = vec![
            ClassEntry {
                byte: 0,
                mnemonic: "",
                class: Class::Other,
                status: ClassStatus::Unmapped,
            };
            256
        ];
        let table = match dialect {
            Dialect::FluxCoreRust => FLUX_CORE_RUST,
            Dialect::FluxRuntimeSystemB => FLUX_RUNTIME_SYSTEM_B,
        };
        for (byte, mnemonic, class, status) in table {
            entries[*byte as usize] = ClassEntry {
                byte: *byte,
                mnemonic,
                class: *class,
                status: *status,
            };
        }
        for (index, entry) in entries.iter_mut().enumerate() {
            entry.byte = index as u8;
        }
        ClassMap {
            dialect,
            version: dialect.map_version(),
            entries,
        }
    }

    /// The dialect this map describes.
    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    /// The version of this map.
    pub fn version(&self) -> u16 {
        self.version
    }

    /// Every byte of the map, indexed by byte value.
    pub fn entries(&self) -> &[ClassEntry] {
        &self.entries
    }

    /// Look a byte up, without counting anything.
    pub fn lookup(&self, byte: u8) -> ClassLookup {
        let entry = self.entries[byte as usize];
        ClassLookup {
            class: entry.class,
            status: entry.status,
        }
    }

    /// Look a byte up and count it if the dialect's ISA did not define it.
    ///
    /// A byte the ISA does not define comes back as [`Class::Other`], but it
    /// is *also* counted in `warnings` — so it can never become `Other`
    /// silently.
    pub fn lookup_counted(&self, byte: u8, warnings: &mut ClassWarnings) -> ClassLookup {
        let lookup = self.lookup(byte);
        match lookup.status {
            ClassStatus::Unmapped => warnings.unmapped.push(byte),
            ClassStatus::Reserved => warnings.reserved.push(byte),
            ClassStatus::Explicit => {}
        }
        lookup
    }

    /// The class a byte maps to.
    pub fn class_of(&self, byte: u8) -> Class {
        self.lookup(byte).class
    }

    /// The mnemonic the dialect's ISA gives a byte, if it defines one.
    pub fn mnemonic(&self, byte: u8) -> Option<&'static str> {
        let entry = self.entries[byte as usize];
        if entry.mnemonic.is_empty() {
            None
        } else {
            Some(entry.mnemonic)
        }
    }

    /// How much of the byte space this map accounts for.
    pub fn coverage(&self) -> Coverage {
        let mut coverage = Coverage {
            total: 256,
            explicit: 0,
            reserved: 0,
            unmapped: 0,
        };
        for entry in &self.entries {
            match entry.status {
                ClassStatus::Explicit => coverage.explicit += 1,
                ClassStatus::Reserved => coverage.reserved += 1,
                ClassStatus::Unmapped => coverage.unmapped += 1,
            }
        }
        coverage
    }
}

/// flux-core (Rust) opcode table — 40 opcodes.
/// Source: SuperInstance/flux-core @ src/bytecode/opcodes.rs
/// blob sha256 prefix b59a0a326a362c30cc7e246ddd1206054f6512c1.
static FLUX_CORE_RUST: &[(u8, &str, Class, ClassStatus)] = &[
    // 0x00 NOP
    (0x00, "NOP", Class::Other, ClassStatus::Explicit),
    // 0x01 MOV
    (0x01, "MOV", Class::Move, ClassStatus::Explicit),
    // 0x02 LOAD
    (0x02, "LOAD", Class::Load, ClassStatus::Explicit),
    // 0x03 STORE
    (0x03, "STORE", Class::Store, ClassStatus::Explicit),
    // 0x04 JMP
    (0x04, "JMP", Class::Branch, ClassStatus::Explicit),
    // 0x05 JZ
    (0x05, "JZ", Class::Branch, ClassStatus::Explicit),
    // 0x06 JNZ
    (0x06, "JNZ", Class::Branch, ClassStatus::Explicit),
    // 0x07 CALL
    (0x07, "CALL", Class::Branch, ClassStatus::Explicit),
    // 0x08 IADD
    (0x08, "IADD", Class::Arith, ClassStatus::Explicit),
    // 0x09 ISUB
    (0x09, "ISUB", Class::Arith, ClassStatus::Explicit),
    // 0x0A IMUL
    (0x0A, "IMUL", Class::Arith, ClassStatus::Explicit),
    // 0x0B IDIV
    (0x0B, "IDIV", Class::Arith, ClassStatus::Explicit),
    // 0x0C IMOD
    (0x0C, "IMOD", Class::Arith, ClassStatus::Explicit),
    // 0x0D INEG
    (0x0D, "INEG", Class::Arith, ClassStatus::Explicit),
    // 0x0E INC
    (0x0E, "INC", Class::Arith, ClassStatus::Explicit),
    // 0x0F DEC
    (0x0F, "DEC", Class::Arith, ClassStatus::Explicit),
    // 0x10 IAND
    (0x10, "IAND", Class::Arith, ClassStatus::Explicit),
    // 0x11 IOR
    (0x11, "IOR", Class::Arith, ClassStatus::Explicit),
    // 0x12 IXOR
    (0x12, "IXOR", Class::Arith, ClassStatus::Explicit),
    // 0x13 INOT
    (0x13, "INOT", Class::Arith, ClassStatus::Explicit),
    // 0x14 ISHL
    (0x14, "ISHL", Class::Arith, ClassStatus::Explicit),
    // 0x15 ISHR
    (0x15, "ISHR", Class::Arith, ClassStatus::Explicit),
    // 0x20 PUSH
    (0x20, "PUSH", Class::Stack, ClassStatus::Explicit),
    // 0x21 POP
    (0x21, "POP", Class::Stack, ClassStatus::Explicit),
    // 0x22 DUP
    (0x22, "DUP", Class::Stack, ClassStatus::Explicit),
    // 0x28 RET
    (0x28, "RET", Class::Branch, ClassStatus::Explicit),
    // 0x2B MOVI
    (0x2B, "MOVI", Class::Move, ClassStatus::Explicit),
    // 0x2D CMP
    (0x2D, "CMP", Class::Arith, ClassStatus::Explicit),
    // 0x2E JE
    (0x2E, "JE", Class::Branch, ClassStatus::Explicit),
    // 0x2F JNE
    (0x2F, "JNE", Class::Branch, ClassStatus::Explicit),
    // 0x40 FADD
    (0x40, "FADD", Class::Arith, ClassStatus::Explicit),
    // 0x41 FSUB
    (0x41, "FSUB", Class::Arith, ClassStatus::Explicit),
    // 0x42 FMUL
    (0x42, "FMUL", Class::Arith, ClassStatus::Explicit),
    // 0x43 FDIV
    (0x43, "FDIV", Class::Arith, ClassStatus::Explicit),
    // 0x60 TELL
    (0x60, "TELL", Class::A2A, ClassStatus::Explicit),
    // 0x61 ASK
    (0x61, "ASK", Class::A2A, ClassStatus::Explicit),
    // 0x62 DELEGATE
    (0x62, "DELEGATE", Class::A2A, ClassStatus::Explicit),
    // 0x66 BROADCAST
    (0x66, "BROADCAST", Class::A2A, ClassStatus::Explicit),
    // 0x80 HALT
    (0x80, "HALT", Class::Halt, ClassStatus::Explicit),
    // 0x81 YIELD
    (0x81, "YIELD", Class::Other, ClassStatus::Explicit),
];

/// flux-runtime System B opcode table — 256 slots (247 defined, 9 explicitly reserved).
/// Source: SuperInstance/flux-runtime @ src/flux/bytecode/isa_unified.py
/// blob sha256 prefix c262d4d067a470697ba3a7f8490b07b7778cf3f8.
static FLUX_RUNTIME_SYSTEM_B: &[(u8, &str, Class, ClassStatus)] = &[
    // 0x00 HALT (system, converged)
    (0x00, "HALT", Class::Halt, ClassStatus::Explicit),
    // 0x01 NOP (system, converged)
    (0x01, "NOP", Class::Other, ClassStatus::Explicit),
    // 0x02 RET (system, oracle1)
    (0x02, "RET", Class::Branch, ClassStatus::Explicit),
    // 0x03 IRET (system, jetsonclaw1)
    (0x03, "IRET", Class::Branch, ClassStatus::Explicit),
    // 0x04 BRK (debug, converged)
    (0x04, "BRK", Class::Other, ClassStatus::Explicit),
    // 0x05 WFI (system, jetsonclaw1)
    (0x05, "WFI", Class::Other, ClassStatus::Explicit),
    // 0x06 RESET (system, jetsonclaw1)
    (0x06, "RESET", Class::Other, ClassStatus::Explicit),
    // 0x07 SYN (system, jetsonclaw1)
    (0x07, "SYN", Class::Other, ClassStatus::Explicit),
    // 0x08 INC (arithmetic, converged)
    (0x08, "INC", Class::Arith, ClassStatus::Explicit),
    // 0x09 DEC (arithmetic, converged)
    (0x09, "DEC", Class::Arith, ClassStatus::Explicit),
    // 0x0A NOT (arithmetic, converged)
    (0x0A, "NOT", Class::Arith, ClassStatus::Explicit),
    // 0x0B NEG (arithmetic, converged)
    (0x0B, "NEG", Class::Arith, ClassStatus::Explicit),
    // 0x0C PUSH (stack, converged)
    (0x0C, "PUSH", Class::Stack, ClassStatus::Explicit),
    // 0x0D POP (stack, converged)
    (0x0D, "POP", Class::Stack, ClassStatus::Explicit),
    // 0x0E CONF_LD (confidence, converged)
    (0x0E, "CONF_LD", Class::Load, ClassStatus::Explicit),
    // 0x0F CONF_ST (confidence, converged)
    (0x0F, "CONF_ST", Class::Store, ClassStatus::Explicit),
    // 0x10 SYS (system, converged)
    (0x10, "SYS", Class::Other, ClassStatus::Explicit),
    // 0x11 TRAP (system, jetsonclaw1)
    (0x11, "TRAP", Class::Other, ClassStatus::Explicit),
    // 0x12 DBG (debug, converged)
    (0x12, "DBG", Class::Other, ClassStatus::Explicit),
    // 0x13 CLF (system, oracle1)
    (0x13, "CLF", Class::Other, ClassStatus::Explicit),
    // 0x14 SEMA (concurrency, jetsonclaw1)
    (0x14, "SEMA", Class::Other, ClassStatus::Explicit),
    // 0x15 YIELD (concurrency, converged)
    (0x15, "YIELD", Class::Other, ClassStatus::Explicit),
    // 0x16 CACHE (system, jetsonclaw1)
    (0x16, "CACHE", Class::Other, ClassStatus::Explicit),
    // 0x17 STRIPCF (confidence, jetsonclaw1)
    (0x17, "STRIPCF", Class::Other, ClassStatus::Explicit),
    // 0x18 MOVI (move, converged)
    (0x18, "MOVI", Class::Move, ClassStatus::Explicit),
    // 0x19 ADDI (arithmetic, converged)
    (0x19, "ADDI", Class::Arith, ClassStatus::Explicit),
    // 0x1A SUBI (arithmetic, converged)
    (0x1A, "SUBI", Class::Arith, ClassStatus::Explicit),
    // 0x1B ANDI (logic, converged)
    (0x1B, "ANDI", Class::Arith, ClassStatus::Explicit),
    // 0x1C ORI (logic, converged)
    (0x1C, "ORI", Class::Arith, ClassStatus::Explicit),
    // 0x1D XORI (logic, converged)
    (0x1D, "XORI", Class::Arith, ClassStatus::Explicit),
    // 0x1E SHLI (shift, converged)
    (0x1E, "SHLI", Class::Arith, ClassStatus::Explicit),
    // 0x1F SHRI (shift, converged)
    (0x1F, "SHRI", Class::Arith, ClassStatus::Explicit),
    // 0x20 ADD (arithmetic, converged)
    (0x20, "ADD", Class::Arith, ClassStatus::Explicit),
    // 0x21 SUB (arithmetic, converged)
    (0x21, "SUB", Class::Arith, ClassStatus::Explicit),
    // 0x22 MUL (arithmetic, converged)
    (0x22, "MUL", Class::Arith, ClassStatus::Explicit),
    // 0x23 DIV (arithmetic, converged)
    (0x23, "DIV", Class::Arith, ClassStatus::Explicit),
    // 0x24 MOD (arithmetic, converged)
    (0x24, "MOD", Class::Arith, ClassStatus::Explicit),
    // 0x25 AND (logic, converged)
    (0x25, "AND", Class::Arith, ClassStatus::Explicit),
    // 0x26 OR (logic, converged)
    (0x26, "OR", Class::Arith, ClassStatus::Explicit),
    // 0x27 XOR (logic, converged)
    (0x27, "XOR", Class::Arith, ClassStatus::Explicit),
    // 0x28 SHL (shift, converged)
    (0x28, "SHL", Class::Arith, ClassStatus::Explicit),
    // 0x29 SHR (shift, converged)
    (0x29, "SHR", Class::Arith, ClassStatus::Explicit),
    // 0x2A MIN (arithmetic, converged)
    (0x2A, "MIN", Class::Arith, ClassStatus::Explicit),
    // 0x2B MAX (arithmetic, converged)
    (0x2B, "MAX", Class::Arith, ClassStatus::Explicit),
    // 0x2C CMP_EQ (compare, converged)
    (0x2C, "CMP_EQ", Class::Arith, ClassStatus::Explicit),
    // 0x2D CMP_LT (compare, converged)
    (0x2D, "CMP_LT", Class::Arith, ClassStatus::Explicit),
    // 0x2E CMP_GT (compare, converged)
    (0x2E, "CMP_GT", Class::Arith, ClassStatus::Explicit),
    // 0x2F CMP_NE (compare, converged)
    (0x2F, "CMP_NE", Class::Arith, ClassStatus::Explicit),
    // 0x30 FADD (float, oracle1)
    (0x30, "FADD", Class::Arith, ClassStatus::Explicit),
    // 0x31 FSUB (float, oracle1)
    (0x31, "FSUB", Class::Arith, ClassStatus::Explicit),
    // 0x32 FMUL (float, oracle1)
    (0x32, "FMUL", Class::Arith, ClassStatus::Explicit),
    // 0x33 FDIV (float, oracle1)
    (0x33, "FDIV", Class::Arith, ClassStatus::Explicit),
    // 0x34 FMIN (float, oracle1)
    (0x34, "FMIN", Class::Arith, ClassStatus::Explicit),
    // 0x35 FMAX (float, oracle1)
    (0x35, "FMAX", Class::Arith, ClassStatus::Explicit),
    // 0x36 FTOI (convert, oracle1)
    (0x36, "FTOI", Class::Arith, ClassStatus::Explicit),
    // 0x37 ITOF (convert, oracle1)
    (0x37, "ITOF", Class::Arith, ClassStatus::Explicit),
    // 0x38 LOAD (memory, converged)
    (0x38, "LOAD", Class::Load, ClassStatus::Explicit),
    // 0x39 STORE (memory, converged)
    (0x39, "STORE", Class::Store, ClassStatus::Explicit),
    // 0x3A MOV (move, converged)
    (0x3A, "MOV", Class::Move, ClassStatus::Explicit),
    // 0x3B SWP (move, converged)
    (0x3B, "SWP", Class::Move, ClassStatus::Explicit),
    // 0x3C JZ (control, converged)
    (0x3C, "JZ", Class::Branch, ClassStatus::Explicit),
    // 0x3D JNZ (control, converged)
    (0x3D, "JNZ", Class::Branch, ClassStatus::Explicit),
    // 0x3E JLT (control, converged)
    (0x3E, "JLT", Class::Branch, ClassStatus::Explicit),
    // 0x3F JGT (control, converged)
    (0x3F, "JGT", Class::Branch, ClassStatus::Explicit),
    // 0x40 MOVI16 (move, converged)
    (0x40, "MOVI16", Class::Move, ClassStatus::Explicit),
    // 0x41 ADDI16 (arithmetic, converged)
    (0x41, "ADDI16", Class::Arith, ClassStatus::Explicit),
    // 0x42 SUBI16 (arithmetic, converged)
    (0x42, "SUBI16", Class::Arith, ClassStatus::Explicit),
    // 0x43 JMP (control, converged)
    (0x43, "JMP", Class::Branch, ClassStatus::Explicit),
    // 0x44 JAL (control, converged)
    (0x44, "JAL", Class::Branch, ClassStatus::Explicit),
    // 0x45 CALL (control, jetsonclaw1)
    (0x45, "CALL", Class::Branch, ClassStatus::Explicit),
    // 0x46 LOOP (control, jetsonclaw1)
    (0x46, "LOOP", Class::Branch, ClassStatus::Explicit),
    // 0x47 SELECT (control, oracle1)
    (0x47, "SELECT", Class::Move, ClassStatus::Explicit),
    // 0x48 LOADOFF (memory, converged)
    (0x48, "LOADOFF", Class::Load, ClassStatus::Explicit),
    // 0x49 STOREOF (memory, converged)
    (0x49, "STOREOF", Class::Store, ClassStatus::Explicit),
    // 0x4A LOADI (memory, jetsonclaw1)
    (0x4A, "LOADI", Class::Load, ClassStatus::Explicit),
    // 0x4B STOREI (memory, jetsonclaw1)
    (0x4B, "STOREI", Class::Store, ClassStatus::Explicit),
    // 0x4C ENTER (stack, jetsonclaw1)
    (0x4C, "ENTER", Class::Stack, ClassStatus::Explicit),
    // 0x4D LEAVE (stack, jetsonclaw1)
    (0x4D, "LEAVE", Class::Stack, ClassStatus::Explicit),
    // 0x4E COPY (memory, jetsonclaw1)
    (0x4E, "COPY", Class::Other, ClassStatus::Explicit),
    // 0x4F FILL (memory, jetsonclaw1)
    (0x4F, "FILL", Class::Other, ClassStatus::Explicit),
    // 0x50 TELL (a2a, converged)
    (0x50, "TELL", Class::A2A, ClassStatus::Explicit),
    // 0x51 ASK (a2a, converged)
    (0x51, "ASK", Class::A2A, ClassStatus::Explicit),
    // 0x52 DELEG (a2a, converged)
    (0x52, "DELEG", Class::A2A, ClassStatus::Explicit),
    // 0x53 BCAST (a2a, converged)
    (0x53, "BCAST", Class::A2A, ClassStatus::Explicit),
    // 0x54 ACCEPT (a2a, converged)
    (0x54, "ACCEPT", Class::A2A, ClassStatus::Explicit),
    // 0x55 DECLINE (a2a, converged)
    (0x55, "DECLINE", Class::A2A, ClassStatus::Explicit),
    // 0x56 REPORT (a2a, converged)
    (0x56, "REPORT", Class::A2A, ClassStatus::Explicit),
    // 0x57 MERGE (a2a, converged)
    (0x57, "MERGE", Class::A2A, ClassStatus::Explicit),
    // 0x58 FORK (a2a, converged)
    (0x58, "FORK", Class::A2A, ClassStatus::Explicit),
    // 0x59 JOIN (a2a, converged)
    (0x59, "JOIN", Class::A2A, ClassStatus::Explicit),
    // 0x5A SIGNAL (a2a, converged)
    (0x5A, "SIGNAL", Class::A2A, ClassStatus::Explicit),
    // 0x5B AWAIT (a2a, converged)
    (0x5B, "AWAIT", Class::A2A, ClassStatus::Explicit),
    // 0x5C TRUST (a2a, converged)
    (0x5C, "TRUST", Class::A2A, ClassStatus::Explicit),
    // 0x5D DISCOV (a2a, oracle1)
    (0x5D, "DISCOV", Class::A2A, ClassStatus::Explicit),
    // 0x5E STATUS (a2a, converged)
    (0x5E, "STATUS", Class::A2A, ClassStatus::Explicit),
    // 0x5F HEARTBT (a2a, converged)
    (0x5F, "HEARTBT", Class::A2A, ClassStatus::Explicit),
    // 0x60 C_ADD (confidence, converged)
    (0x60, "C_ADD", Class::Arith, ClassStatus::Explicit),
    // 0x61 C_SUB (confidence, converged)
    (0x61, "C_SUB", Class::Arith, ClassStatus::Explicit),
    // 0x62 C_MUL (confidence, converged)
    (0x62, "C_MUL", Class::Arith, ClassStatus::Explicit),
    // 0x63 C_DIV (confidence, converged)
    (0x63, "C_DIV", Class::Arith, ClassStatus::Explicit),
    // 0x64 C_FADD (confidence, oracle1)
    (0x64, "C_FADD", Class::Arith, ClassStatus::Explicit),
    // 0x65 C_FSUB (confidence, oracle1)
    (0x65, "C_FSUB", Class::Arith, ClassStatus::Explicit),
    // 0x66 C_FMUL (confidence, oracle1)
    (0x66, "C_FMUL", Class::Arith, ClassStatus::Explicit),
    // 0x67 C_FDIV (confidence, oracle1)
    (0x67, "C_FDIV", Class::Arith, ClassStatus::Explicit),
    // 0x68 C_MERGE (confidence, converged)
    (0x68, "C_MERGE", Class::Other, ClassStatus::Explicit),
    // 0x69 C_THRESH (confidence, converged)
    (0x69, "C_THRESH", Class::Other, ClassStatus::Explicit),
    // 0x6A C_BOOST (confidence, jetsonclaw1)
    (0x6A, "C_BOOST", Class::Other, ClassStatus::Explicit),
    // 0x6B C_DECAY (confidence, jetsonclaw1)
    (0x6B, "C_DECAY", Class::Other, ClassStatus::Explicit),
    // 0x6C C_SOURCE (confidence, jetsonclaw1)
    (0x6C, "C_SOURCE", Class::Other, ClassStatus::Explicit),
    // 0x6D C_CALIB (confidence, converged)
    (0x6D, "C_CALIB", Class::Other, ClassStatus::Explicit),
    // 0x6E C_EXPLY (confidence, oracle1)
    (0x6E, "C_EXPLY", Class::Other, ClassStatus::Explicit),
    // 0x6F C_VOTE (confidence, converged)
    (0x6F, "C_VOTE", Class::Other, ClassStatus::Explicit),
    // 0x70 V_EVID (viewpoint, babel)
    (0x70, "V_EVID", Class::Other, ClassStatus::Explicit),
    // 0x71 V_EPIST (viewpoint, babel)
    (0x71, "V_EPIST", Class::Other, ClassStatus::Explicit),
    // 0x72 V_MIR (viewpoint, babel)
    (0x72, "V_MIR", Class::Other, ClassStatus::Explicit),
    // 0x73 V_NEG (viewpoint, babel)
    (0x73, "V_NEG", Class::Other, ClassStatus::Explicit),
    // 0x74 V_TENSE (viewpoint, babel)
    (0x74, "V_TENSE", Class::Other, ClassStatus::Explicit),
    // 0x75 V_ASPEC (viewpoint, babel)
    (0x75, "V_ASPEC", Class::Other, ClassStatus::Explicit),
    // 0x76 V_MODAL (viewpoint, babel)
    (0x76, "V_MODAL", Class::Other, ClassStatus::Explicit),
    // 0x77 V_POLIT (viewpoint, babel)
    (0x77, "V_POLIT", Class::Other, ClassStatus::Explicit),
    // 0x78 V_HONOR (viewpoint, babel)
    (0x78, "V_HONOR", Class::Other, ClassStatus::Explicit),
    // 0x79 V_TOPIC (viewpoint, babel)
    (0x79, "V_TOPIC", Class::Other, ClassStatus::Explicit),
    // 0x7A V_FOCUS (viewpoint, babel)
    (0x7A, "V_FOCUS", Class::Other, ClassStatus::Explicit),
    // 0x7B V_CASE (viewpoint, babel)
    (0x7B, "V_CASE", Class::Other, ClassStatus::Explicit),
    // 0x7C V_AGREE (viewpoint, babel)
    (0x7C, "V_AGREE", Class::Other, ClassStatus::Explicit),
    // 0x7D V_CLASS (viewpoint, babel)
    (0x7D, "V_CLASS", Class::Other, ClassStatus::Explicit),
    // 0x7E V_INFL (viewpoint, babel)
    (0x7E, "V_INFL", Class::Other, ClassStatus::Explicit),
    // 0x7F V_PRAGMA (viewpoint, babel)
    (0x7F, "V_PRAGMA", Class::Other, ClassStatus::Explicit),
    // 0x80 SENSE (sensor, jetsonclaw1)
    (0x80, "SENSE", Class::Other, ClassStatus::Explicit),
    // 0x81 ACTUATE (sensor, jetsonclaw1)
    (0x81, "ACTUATE", Class::Other, ClassStatus::Explicit),
    // 0x82 SAMPLE (sensor, jetsonclaw1)
    (0x82, "SAMPLE", Class::Other, ClassStatus::Explicit),
    // 0x83 ENERGY (sensor, jetsonclaw1)
    (0x83, "ENERGY", Class::Other, ClassStatus::Explicit),
    // 0x84 TEMP (sensor, jetsonclaw1)
    (0x84, "TEMP", Class::Other, ClassStatus::Explicit),
    // 0x85 GPS (sensor, jetsonclaw1)
    (0x85, "GPS", Class::Other, ClassStatus::Explicit),
    // 0x86 ACCEL (sensor, jetsonclaw1)
    (0x86, "ACCEL", Class::Other, ClassStatus::Explicit),
    // 0x87 DEPTH (sensor, jetsonclaw1)
    (0x87, "DEPTH", Class::Other, ClassStatus::Explicit),
    // 0x88 CAMCAP (sensor, jetsonclaw1)
    (0x88, "CAMCAP", Class::Other, ClassStatus::Explicit),
    // 0x89 CAMDET (sensor, jetsonclaw1)
    (0x89, "CAMDET", Class::Other, ClassStatus::Explicit),
    // 0x8A PWM (sensor, jetsonclaw1)
    (0x8A, "PWM", Class::Other, ClassStatus::Explicit),
    // 0x8B GPIO (sensor, jetsonclaw1)
    (0x8B, "GPIO", Class::Other, ClassStatus::Explicit),
    // 0x8C I2C (sensor, jetsonclaw1)
    (0x8C, "I2C", Class::Other, ClassStatus::Explicit),
    // 0x8D SPI (sensor, jetsonclaw1)
    (0x8D, "SPI", Class::Other, ClassStatus::Explicit),
    // 0x8E UART (sensor, jetsonclaw1)
    (0x8E, "UART", Class::Other, ClassStatus::Explicit),
    // 0x8F CANBUS (sensor, jetsonclaw1)
    (0x8F, "CANBUS", Class::Other, ClassStatus::Explicit),
    // 0x90 ABS (math, converged)
    (0x90, "ABS", Class::Arith, ClassStatus::Explicit),
    // 0x91 SIGN (math, converged)
    (0x91, "SIGN", Class::Arith, ClassStatus::Explicit),
    // 0x92 SQRT (math, oracle1)
    (0x92, "SQRT", Class::Arith, ClassStatus::Explicit),
    // 0x93 POW (math, oracle1)
    (0x93, "POW", Class::Arith, ClassStatus::Explicit),
    // 0x94 LOG2 (math, oracle1)
    (0x94, "LOG2", Class::Arith, ClassStatus::Explicit),
    // 0x95 CLZ (math, jetsonclaw1)
    (0x95, "CLZ", Class::Arith, ClassStatus::Explicit),
    // 0x96 CTZ (math, jetsonclaw1)
    (0x96, "CTZ", Class::Arith, ClassStatus::Explicit),
    // 0x97 POPCNT (math, jetsonclaw1)
    (0x97, "POPCNT", Class::Arith, ClassStatus::Explicit),
    // 0x98 CRC32 (crypto, jetsonclaw1)
    (0x98, "CRC32", Class::Other, ClassStatus::Explicit),
    // 0x99 SHA256 (crypto, converged)
    (0x99, "SHA256", Class::Other, ClassStatus::Explicit),
    // 0x9A RND (math, converged)
    (0x9A, "RND", Class::Arith, ClassStatus::Explicit),
    // 0x9B SEED (math, converged)
    (0x9B, "SEED", Class::Arith, ClassStatus::Explicit),
    // 0x9C FMOD (float, oracle1)
    (0x9C, "FMOD", Class::Arith, ClassStatus::Explicit),
    // 0x9D FSQRT (float, oracle1)
    (0x9D, "FSQRT", Class::Arith, ClassStatus::Explicit),
    // 0x9E FSIN (float, oracle1)
    (0x9E, "FSIN", Class::Arith, ClassStatus::Explicit),
    // 0x9F FCOS (float, oracle1)
    (0x9F, "FCOS", Class::Arith, ClassStatus::Explicit),
    // 0xA0 LEN (collection, oracle1)
    (0xA0, "LEN", Class::Other, ClassStatus::Explicit),
    // 0xA1 CONCAT (collection, oracle1)
    (0xA1, "CONCAT", Class::Other, ClassStatus::Explicit),
    // 0xA2 AT (collection, oracle1)
    (0xA2, "AT", Class::Other, ClassStatus::Explicit),
    // 0xA3 SETAT (collection, oracle1)
    (0xA3, "SETAT", Class::Other, ClassStatus::Explicit),
    // 0xA4 SLICE (collection, oracle1)
    (0xA4, "SLICE", Class::Other, ClassStatus::Explicit),
    // 0xA5 REDUCE (collection, oracle1)
    (0xA5, "REDUCE", Class::Other, ClassStatus::Explicit),
    // 0xA6 MAP (collection, oracle1)
    (0xA6, "MAP", Class::Other, ClassStatus::Explicit),
    // 0xA7 FILTER (collection, oracle1)
    (0xA7, "FILTER", Class::Other, ClassStatus::Explicit),
    // 0xA8 SORT (collection, oracle1)
    (0xA8, "SORT", Class::Other, ClassStatus::Explicit),
    // 0xA9 FIND (collection, oracle1)
    (0xA9, "FIND", Class::Other, ClassStatus::Explicit),
    // 0xAA HASH (crypto, converged)
    (0xAA, "HASH", Class::Other, ClassStatus::Explicit),
    // 0xAB HMAC (crypto, converged)
    (0xAB, "HMAC", Class::Other, ClassStatus::Explicit),
    // 0xAC VERIFY (crypto, converged)
    (0xAC, "VERIFY", Class::Other, ClassStatus::Explicit),
    // 0xAD ENCRYPT (crypto, converged)
    (0xAD, "ENCRYPT", Class::Other, ClassStatus::Explicit),
    // 0xAE DECRYPT (crypto, converged)
    (0xAE, "DECRYPT", Class::Other, ClassStatus::Explicit),
    // 0xAF KEYGEN (crypto, converged)
    (0xAF, "KEYGEN", Class::Other, ClassStatus::Explicit),
    // 0xB0 VLOAD (vector, jetsonclaw1)
    (0xB0, "VLOAD", Class::Load, ClassStatus::Explicit),
    // 0xB1 VSTORE (vector, jetsonclaw1)
    (0xB1, "VSTORE", Class::Store, ClassStatus::Explicit),
    // 0xB2 VADD (vector, jetsonclaw1)
    (0xB2, "VADD", Class::Other, ClassStatus::Explicit),
    // 0xB3 VMUL (vector, jetsonclaw1)
    (0xB3, "VMUL", Class::Other, ClassStatus::Explicit),
    // 0xB4 VDOT (vector, jetsonclaw1)
    (0xB4, "VDOT", Class::Other, ClassStatus::Explicit),
    // 0xB5 VNORM (vector, jetsonclaw1)
    (0xB5, "VNORM", Class::Other, ClassStatus::Explicit),
    // 0xB6 VSCALE (vector, jetsonclaw1)
    (0xB6, "VSCALE", Class::Other, ClassStatus::Explicit),
    // 0xB7 VMAXP (vector, jetsonclaw1)
    (0xB7, "VMAXP", Class::Other, ClassStatus::Explicit),
    // 0xB8 VMINP (vector, jetsonclaw1)
    (0xB8, "VMINP", Class::Other, ClassStatus::Explicit),
    // 0xB9 VREDUCE (vector, jetsonclaw1)
    (0xB9, "VREDUCE", Class::Other, ClassStatus::Explicit),
    // 0xBA VGATHER (vector, jetsonclaw1)
    (0xBA, "VGATHER", Class::Other, ClassStatus::Explicit),
    // 0xBB VSCATTER (vector, jetsonclaw1)
    (0xBB, "VSCATTER", Class::Other, ClassStatus::Explicit),
    // 0xBC VSHUF (vector, jetsonclaw1)
    (0xBC, "VSHUF", Class::Other, ClassStatus::Explicit),
    // 0xBD VMERGE (vector, jetsonclaw1)
    (0xBD, "VMERGE", Class::Other, ClassStatus::Explicit),
    // 0xBE VCONF (vector, jetsonclaw1)
    (0xBE, "VCONF", Class::Other, ClassStatus::Explicit),
    // 0xBF VSELECT (vector, jetsonclaw1)
    (0xBF, "VSELECT", Class::Other, ClassStatus::Explicit),
    // 0xC0 TMATMUL (tensor, jetsonclaw1)
    (0xC0, "TMATMUL", Class::Other, ClassStatus::Explicit),
    // 0xC1 TCONV (tensor, jetsonclaw1)
    (0xC1, "TCONV", Class::Other, ClassStatus::Explicit),
    // 0xC2 TPOOL (tensor, jetsonclaw1)
    (0xC2, "TPOOL", Class::Other, ClassStatus::Explicit),
    // 0xC3 TRELU (tensor, jetsonclaw1)
    (0xC3, "TRELU", Class::Other, ClassStatus::Explicit),
    // 0xC4 TSIGM (tensor, jetsonclaw1)
    (0xC4, "TSIGM", Class::Other, ClassStatus::Explicit),
    // 0xC5 TSOFT (tensor, jetsonclaw1)
    (0xC5, "TSOFT", Class::Other, ClassStatus::Explicit),
    // 0xC6 TLOSS (tensor, jetsonclaw1)
    (0xC6, "TLOSS", Class::Other, ClassStatus::Explicit),
    // 0xC7 TGRAD (tensor, jetsonclaw1)
    (0xC7, "TGRAD", Class::Other, ClassStatus::Explicit),
    // 0xC8 TUPDATE (tensor, jetsonclaw1)
    (0xC8, "TUPDATE", Class::Other, ClassStatus::Explicit),
    // 0xC9 TADAM (tensor, jetsonclaw1)
    (0xC9, "TADAM", Class::Other, ClassStatus::Explicit),
    // 0xCA TEMBED (tensor, jetsonclaw1)
    (0xCA, "TEMBED", Class::Other, ClassStatus::Explicit),
    // 0xCB TATTN (tensor, jetsonclaw1)
    (0xCB, "TATTN", Class::Other, ClassStatus::Explicit),
    // 0xCC TSAMPLE (tensor, jetsonclaw1)
    (0xCC, "TSAMPLE", Class::Other, ClassStatus::Explicit),
    // 0xCD TTOKEN (tensor, oracle1)
    (0xCD, "TTOKEN", Class::Other, ClassStatus::Explicit),
    // 0xCE TDETOK (tensor, oracle1)
    (0xCE, "TDETOK", Class::Other, ClassStatus::Explicit),
    // 0xCF TQUANT (tensor, jetsonclaw1)
    (0xCF, "TQUANT", Class::Other, ClassStatus::Explicit),
    // 0xD0 DMA_CPY (memory, jetsonclaw1)
    (0xD0, "DMA_CPY", Class::Other, ClassStatus::Explicit),
    // 0xD1 DMA_SET (memory, jetsonclaw1)
    (0xD1, "DMA_SET", Class::Other, ClassStatus::Explicit),
    // 0xD2 MMIO_R (memory, jetsonclaw1)
    (0xD2, "MMIO_R", Class::Load, ClassStatus::Explicit),
    // 0xD3 MMIO_W (memory, jetsonclaw1)
    (0xD3, "MMIO_W", Class::Store, ClassStatus::Explicit),
    // 0xD4 ATOMIC (memory, jetsonclaw1)
    (0xD4, "ATOMIC", Class::Other, ClassStatus::Explicit),
    // 0xD5 CAS (memory, jetsonclaw1)
    (0xD5, "CAS", Class::Other, ClassStatus::Explicit),
    // 0xD6 FENCE (memory, jetsonclaw1)
    (0xD6, "FENCE", Class::Other, ClassStatus::Explicit),
    // 0xD7 MALLOC (memory, oracle1)
    (0xD7, "MALLOC", Class::Other, ClassStatus::Explicit),
    // 0xD8 FREE (memory, oracle1)
    (0xD8, "FREE", Class::Other, ClassStatus::Explicit),
    // 0xD9 MPROT (memory, jetsonclaw1)
    (0xD9, "MPROT", Class::Other, ClassStatus::Explicit),
    // 0xDA MCACHE (memory, jetsonclaw1)
    (0xDA, "MCACHE", Class::Other, ClassStatus::Explicit),
    // 0xDB GPU_LD (memory, jetsonclaw1)
    (0xDB, "GPU_LD", Class::Load, ClassStatus::Explicit),
    // 0xDC GPU_ST (memory, jetsonclaw1)
    (0xDC, "GPU_ST", Class::Store, ClassStatus::Explicit),
    // 0xDD GPU_EX (compute, jetsonclaw1)
    (0xDD, "GPU_EX", Class::Other, ClassStatus::Explicit),
    // 0xDE GPU_SYNC (compute, jetsonclaw1)
    (0xDE, "GPU_SYNC", Class::Other, ClassStatus::Explicit),
    // 0xDF RESERVED_DF (reserved, none)
    (0xDF, "RESERVED_DF", Class::Other, ClassStatus::Reserved),
    // 0xE0 JMPL (control, converged)
    (0xE0, "JMPL", Class::Branch, ClassStatus::Explicit),
    // 0xE1 JALL (control, converged)
    (0xE1, "JALL", Class::Branch, ClassStatus::Explicit),
    // 0xE2 CALLL (control, converged)
    (0xE2, "CALLL", Class::Branch, ClassStatus::Explicit),
    // 0xE3 TAIL (control, oracle1)
    (0xE3, "TAIL", Class::Branch, ClassStatus::Explicit),
    // 0xE4 SWITCH (control, jetsonclaw1)
    (0xE4, "SWITCH", Class::Branch, ClassStatus::Explicit),
    // 0xE5 COYIELD (control, oracle1)
    (0xE5, "COYIELD", Class::Branch, ClassStatus::Explicit),
    // 0xE6 CORESUM (control, oracle1)
    (0xE6, "CORESUM", Class::Branch, ClassStatus::Explicit),
    // 0xE7 FAULT (system, jetsonclaw1)
    (0xE7, "FAULT", Class::Other, ClassStatus::Explicit),
    // 0xE8 HANDLER (system, jetsonclaw1)
    (0xE8, "HANDLER", Class::Other, ClassStatus::Explicit),
    // 0xE9 TRACE (debug, converged)
    (0xE9, "TRACE", Class::Other, ClassStatus::Explicit),
    // 0xEA PROF_ON (debug, jetsonclaw1)
    (0xEA, "PROF_ON", Class::Other, ClassStatus::Explicit),
    // 0xEB PROF_OFF (debug, jetsonclaw1)
    (0xEB, "PROF_OFF", Class::Other, ClassStatus::Explicit),
    // 0xEC WATCH (debug, converged)
    (0xEC, "WATCH", Class::Other, ClassStatus::Explicit),
    // 0xED RESERVED_ED (reserved, none)
    (0xED, "RESERVED_ED", Class::Other, ClassStatus::Reserved),
    // 0xEE RESERVED_EE (reserved, none)
    (0xEE, "RESERVED_EE", Class::Other, ClassStatus::Reserved),
    // 0xEF RESERVED_EF (reserved, none)
    (0xEF, "RESERVED_EF", Class::Other, ClassStatus::Reserved),
    // 0xF0 HALT_ERR (system, converged)
    (0xF0, "HALT_ERR", Class::Halt, ClassStatus::Explicit),
    // 0xF1 REBOOT (system, jetsonclaw1)
    (0xF1, "REBOOT", Class::Other, ClassStatus::Explicit),
    // 0xF2 DUMP (debug, converged)
    (0xF2, "DUMP", Class::Other, ClassStatus::Explicit),
    // 0xF3 ASSERT (debug, converged)
    (0xF3, "ASSERT", Class::Other, ClassStatus::Explicit),
    // 0xF4 ID (system, oracle1)
    (0xF4, "ID", Class::Other, ClassStatus::Explicit),
    // 0xF5 VER (system, converged)
    (0xF5, "VER", Class::Other, ClassStatus::Explicit),
    // 0xF6 CLK (system, jetsonclaw1)
    (0xF6, "CLK", Class::Other, ClassStatus::Explicit),
    // 0xF7 PCLK (system, jetsonclaw1)
    (0xF7, "PCLK", Class::Other, ClassStatus::Explicit),
    // 0xF8 WDOG (system, jetsonclaw1)
    (0xF8, "WDOG", Class::Other, ClassStatus::Explicit),
    // 0xF9 SLEEP (system, jetsonclaw1)
    (0xF9, "SLEEP", Class::Other, ClassStatus::Explicit),
    // 0xFA RESERVED_FA (reserved, none)
    (0xFA, "RESERVED_FA", Class::Other, ClassStatus::Reserved),
    // 0xFB RESERVED_FB (reserved, none)
    (0xFB, "RESERVED_FB", Class::Other, ClassStatus::Reserved),
    // 0xFC RESERVED_FC (reserved, none)
    (0xFC, "RESERVED_FC", Class::Other, ClassStatus::Reserved),
    // 0xFD RESERVED_FD (reserved, none)
    (0xFD, "RESERVED_FD", Class::Other, ClassStatus::Reserved),
    // 0xFE RESERVED_FE (reserved, none)
    (0xFE, "RESERVED_FE", Class::Other, ClassStatus::Reserved),
    // 0xFF ILLEGAL (system, converged)
    (0xFF, "ILLEGAL", Class::Other, ClassStatus::Explicit),
];
