//! Dialect identity and register files.
//!
//! A *dialect* is one FLUX opcode numbering. Two dialects are implemented in
//! 0.1.0, and they disagree about the meaning of specific bytes — see
//! [`crate`](../crate/index.html) for the table.
//!
//! | dialect | source table | opcodes | `HALT` |
//! |---|---|---|---|
//! | [`Dialect::FluxCoreRust`] | `flux-core` `src/bytecode/opcodes.rs` | 40 | `0x80` |
//! | [`Dialect::FluxRuntimeSystemB`] | `flux-runtime` `src/flux/bytecode/isa_unified.py` | 247 defined + 9 reserved | `0x00` |
//!
//! The register file of each dialect is recorded here too, because a manifest
//! is validated against the register file of the dialect that owns the trace
//! (see [`crate::manifest`](../crate/manifest/index.html)).

use std::fmt;

/// The bank a register lives in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RegisterKind {
    /// General-purpose integer bank.
    Gp,
    /// Floating-point bank.
    Fp,
    /// SIMD / vector bank.
    Vec,
}

impl RegisterKind {
    /// The prefix a register of this bank is named with.
    pub const fn prefix(self) -> char {
        match self {
            RegisterKind::Gp => 'R',
            RegisterKind::Fp => 'F',
            RegisterKind::Vec => 'V',
        }
    }
}

/// What a register is allowed to be used for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RegisterRole {
    /// Free for the program to use and to name in a manifest.
    General,
    /// Reserved by the dialect's ABI: a scratch slot the program may not
    /// treat as its own conserved value.
    Reserved,
    /// Not a data register at all (`PC`, `SP`, `FLAGS`).
    Special,
}

/// One register of a dialect's register file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegisterSpec {
    /// The register's name, e.g. `"R5"`.
    pub name: String,
    /// The bank the register lives in.
    pub kind: RegisterKind,
    /// What the register may be used for.
    pub role: RegisterRole,
}

/// A register of a dialect's register file, addressed by bank and index.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RegisterId {
    /// The bank the register lives in.
    pub kind: RegisterKind,
    /// The index within the bank.
    pub index: u16,
}

impl RegisterId {
    /// The canonical name of this register, e.g. `"R5"`.
    pub fn name(self) -> String {
        format!("{}{}", self.kind.prefix(), self.index)
    }

    /// Parse a canonical register name, e.g. `"R5"` or `"F31"`.
    ///
    /// Returns `None` for a name that is not of the form
    /// `R<digits>` / `F<digits>` / `V<digits>`.
    pub fn parse(name: &str) -> Option<RegisterId> {
        let mut chars = name.chars();
        let prefix = chars.next()?;
        let kind = match prefix {
            'R' => RegisterKind::Gp,
            'F' => RegisterKind::Fp,
            'V' => RegisterKind::Vec,
            _ => return None,
        };
        let rest = name.get(1..)?;
        if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let index: u16 = rest.parse().ok()?;
        Some(RegisterId { kind, index })
    }
}

impl fmt::Display for RegisterId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.kind.prefix(), self.index)
    }
}

/// The register file of one dialect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterFile {
    specs: Vec<RegisterSpec>,
}

impl RegisterFile {
    fn build(
        gp: u16,
        fp: u16,
        vec: u16,
        reserved_gp: &[u16],
        specials: &[&'static str],
    ) -> RegisterFile {
        let mut specs = Vec::new();
        for i in 0..gp {
            let role = if reserved_gp.contains(&i) {
                RegisterRole::Reserved
            } else {
                RegisterRole::General
            };
            specs.push(RegisterSpec {
                name: format!("R{i}"),
                kind: RegisterKind::Gp,
                role,
            });
        }
        for i in 0..fp {
            specs.push(RegisterSpec {
                name: format!("F{i}"),
                kind: RegisterKind::Fp,
                role: RegisterRole::General,
            });
        }
        for i in 0..vec {
            specs.push(RegisterSpec {
                name: format!("V{i}"),
                kind: RegisterKind::Vec,
                role: RegisterRole::General,
            });
        }
        for name in specials {
            specs.push(RegisterSpec {
                name: (*name).to_string(),
                kind: RegisterKind::Gp,
                role: RegisterRole::Special,
            });
        }
        RegisterFile { specs }
    }

    /// Every register of the file, in bank order.
    pub fn specs(&self) -> &[RegisterSpec] {
        &self.specs
    }

    /// How many registers the file has.
    pub fn len(&self) -> usize {
        self.specs.len()
    }

    /// Whether the file has no registers.
    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    /// Look a register up by name.
    pub fn spec(&self, name: &str) -> Option<&RegisterSpec> {
        self.specs.iter().find(|s| s.name == name)
    }

    /// Look a register up by bank and index.
    pub fn spec_by_id(&self, id: RegisterId) -> Option<&RegisterSpec> {
        self.specs
            .iter()
            .find(|s| s.kind == id.kind && s.name == id.name())
    }

    /// Whether the named register is a data register of the file.
    pub fn is_data_register(&self, name: &str) -> bool {
        matches!(self.spec(name).map(|s| s.role), Some(RegisterRole::General))
    }

    /// Whether the named register is an ABI-reserved (scratch) slot.
    pub fn is_scratch(&self, name: &str) -> bool {
        matches!(
            self.spec(name).map(|s| s.role),
            Some(RegisterRole::Reserved)
        )
    }

    /// Whether the named register exists in this file at all.
    pub fn contains(&self, name: &str) -> bool {
        self.spec(name).is_some()
    }
}

/// A FLUX opcode numbering.
///
/// The dialects disagree: the same byte means different things in each, and
/// `HALT` lives in a different place. That disagreement is the reason this
/// crate exists, and the reason every trace names its dialect.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Dialect {
    /// The Rust `flux-core` table: 40 opcodes, `NOP = 0x00`, `HALT = 0x80`.
    FluxCoreRust,
    /// The Python `flux-runtime` System B table: 256 slots
    /// (247 defined, 9 explicitly reserved), `HALT = 0x00`.
    FluxRuntimeSystemB,
}

impl Dialect {
    /// Every dialect this crate implements.
    pub const ALL: [Dialect; 2] = [Dialect::FluxCoreRust, Dialect::FluxRuntimeSystemB];

    /// The stable numeric id written into a trace header.
    pub const fn id(self) -> u16 {
        match self {
            Dialect::FluxCoreRust => 1,
            Dialect::FluxRuntimeSystemB => 2,
        }
    }

    /// The stable name written into a trace header.
    pub const fn name(self) -> &'static str {
        match self {
            Dialect::FluxCoreRust => "flux-core-rust",
            Dialect::FluxRuntimeSystemB => "flux-runtime-system-b",
        }
    }

    /// The version of the opcode-to-class map shipped for this dialect.
    pub const fn map_version(self) -> u16 {
        1
    }

    /// Look a dialect up by its header name.
    pub fn from_name(name: &str) -> Option<Dialect> {
        Dialect::ALL.into_iter().find(|d| d.name() == name)
    }

    /// Look a dialect up by its header id.
    pub fn from_id(id: u16) -> Option<Dialect> {
        Dialect::ALL.into_iter().find(|d| d.id() == id)
    }

    /// The register file of this dialect.
    ///
    /// `flux-core`: 16 general-purpose integers (`R0`-`R15`), 16 floats
    /// (`F0`-`F15`), and a separate `pc` / `sp` / flags — so 32 data
    /// registers and no ABI-reserved general-purpose slot.
    ///
    /// `flux-runtime` System B: 16 integers (`R0`-`R15`), 32 floats
    /// (`F0`-`F31`) and 16 vector registers (`V0`-`V15`) — 64 data
    /// registers. `R11` is the stack pointer, `R12` a region id, `R13` a
    /// trust token, `R14` the frame pointer and `R15` the link register:
    /// those five are ABI-reserved and are the scratch slots a manifest may
    /// not name as conserved.
    pub fn register_file(self) -> RegisterFile {
        match self {
            Dialect::FluxCoreRust => RegisterFile::build(16, 16, 0, &[], &["PC", "SP", "FLAGS"]),
            Dialect::FluxRuntimeSystemB => {
                RegisterFile::build(16, 32, 16, &[11, 12, 13, 14, 15], &["PC", "SP", "FLAGS"])
            }
        }
    }
}

impl fmt::Display for Dialect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
