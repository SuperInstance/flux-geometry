//! # flux-holonomy
//!
//! Quotient-state holonomy and commutator defects on a FLUX execution trace.
//!
//! ## What this crate measures
//!
//! Two integers, both exact:
//!
//! * **`||H(gamma)||`** — the holonomy of a **pi-closed loop**: a trace window
//!   whose endpoints have the same *quotient* state. The quotient `pi` keeps
//!   the conserved total, the fuel balance, the winding number and the declared
//!   outputs; it projects out the fiber (scratch registers, the FP file, the
//!   program counter, the stack pointer, flags, and memory *layout*). A
//!   pi-closed window is one that returns to the same quotient while the fiber
//!   has moved — and the size of that fiber movement is the defect.
//! * **`||[A,B]||`** — the **commutator defect** of two instruction blocks the
//!   program treats as interchangeable, measured per coordinate by replaying
//!   `A;B` and `B;A` from the same pre-state.
//!
//! ## What this crate is NOT
//!
//! * It is **not** a bytecode interpreter and it never sees an opcode byte.
//!   It consumes *semantic classes* (`Arith`, `Move`, `Load`, `Store`,
//!   `Branch`, ...), which is what makes two dialects that disagree on bytes
//!   comparable: they agree on geometry if they agree on classes.
//! * It is **not** a measurement of `H_coh` (the cellular-shear energy) — that
//!   belongs to `flux-exec-sheaf`.
//! * It is **not** a hash-based closure test. Closure is decided by `pi`
//!   itself — a short vector of integers — so *which* coordinate failed is
//!   always reportable, and a hash would hide it.
//!
//! ## Laws
//!
//! * **Law 1 — zero runtime dependencies.** This crate has none.
//! * **Law 4 — integers only.** Floating-point registers are excluded from
//!   every magnitude and reported separately as a count of differing
//!   registers, because a float delta is not reproducible across machines.
//!
//! ## Layout
//!
//! - [`quotient`] — the manifest and the projection `pi`.
//! - [`loops`] — pi-closed window detection and the holonomy magnitude.
//! - [`static_filter`] — def/use footprints and provable disjointness.
//! - [`commutator`] — the two-order replay and the commutator defect.
//! - [`defect`] — the per-coordinate integer defect.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod commutator;
pub mod defect;
pub mod loops;
pub mod quotient;
pub mod static_filter;

pub use commutator::{replay_pair, Block, PairOutcome};
pub use defect::{CoordinateDelta, Defect};
pub use loops::{find_pi_closed_window, holonomy_defect, Window};
pub use quotient::{pi, Manifest, ManifestError, Quotient};
pub use static_filter::{footprint_of, provably_commuting, Foot, Footprint};

/// The number of general-purpose registers in the FLUX register file.
pub const REGISTER_COUNT: usize = 64;

/// The semantic class of a step.
///
/// The vocabulary matches `flux-trace`'s: a class, never a byte. Two dialects
/// that disagree on opcode bytes but agree on classes agree on geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

    /// The stable name of a class.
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
}

/// One dialect-neutral instruction.
///
/// The model is semantic, not byte-level: an instruction says *what* it does
/// to the state, never *which byte* encodes it. That is what lets the same
/// geometry be measured on two runtimes whose opcode bytes disagree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instr {
    /// `regs[dst] = regs[src]`
    Move {
        /// Destination register.
        dst: u8,
        /// Source register.
        src: u8,
    },
    /// `regs[dst] = imm`
    ///
    /// A literal move. It is `Move` class, like [`Instr::Move`], and a
    /// corpus cannot be scored without one: every program has to be able to
    /// put a value in a register.
    Movi {
        /// Destination register.
        dst: u8,
        /// The literal value.
        imm: i32,
    },
    /// `regs[dst] = regs[src] + imm`
    Add {
        /// Destination register.
        dst: u8,
        /// Source register.
        src: u8,
        /// Immediate addend.
        imm: i32,
    },
    /// `regs[dst] = regs[dst] - 1`
    Dec {
        /// Target register.
        dst: u8,
    },
    /// `regs[dst] = regs[dst] + 1`
    Inc {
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
    /// `mem[addr] = regs[value]` at a **constant** address.
    ///
    /// The constant-address form is what makes a *provably* disjoint pair
    /// expressible: two stores to different constant cells cannot alias.
    StoreConst {
        /// The constant address written.
        addr: u32,
        /// Register holding the value.
        value: u8,
    },
    /// `if regs[cond] != 0 { pc = target } else { pc += 1 }`
    Branch {
        /// Register holding the condition.
        cond: u8,
        /// The absolute target program counter.
        target: u32,
    },
    /// Stop execution.
    Halt,
    /// A step the vocabulary does not model; it has no effect on the state.
    Other,
}

impl Instr {
    /// The semantic class of this instruction.
    pub const fn class(self) -> Class {
        match self {
            Instr::Move { .. } | Instr::Movi { .. } => Class::Move,
            Instr::Add { .. } | Instr::Dec { .. } | Instr::Inc { .. } => Class::Arith,
            Instr::Load { .. } => Class::Load,
            Instr::Store { .. } | Instr::StoreConst { .. } => Class::Store,
            Instr::Branch { .. } => Class::Branch,
            Instr::Halt => Class::Halt,
            Instr::Other => Class::Other,
        }
    }
}

/// A machine state: registers, memory, floating-point registers, clock and pc.
///
/// The FP file is carried but never enters a magnitude (Law 4).
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The general-purpose register file.
    pub regs: [i32; REGISTER_COUNT],
    /// Memory, by address.
    pub mem: std::collections::BTreeMap<u32, i32>,
    /// The floating-point file, by register.
    pub fp: std::collections::BTreeMap<u8, f64>,
    /// A clock carried by the trace (a CRDT vector clock, when present).
    ///
    /// A replay never changes it: the clock is a property of the trace, not
    /// of the instruction count, so the clock delta of a commutator is zero
    /// unless the caller says otherwise.
    pub clock: u64,
    /// The program counter.
    pub pc: u32,
}

impl Default for State {
    fn default() -> Self {
        State {
            regs: [0; REGISTER_COUNT],
            mem: std::collections::BTreeMap::new(),
            fp: std::collections::BTreeMap::new(),
            clock: 0,
            pc: 0,
        }
    }
}

impl State {
    /// A fresh state with every register zero.
    pub fn new() -> Self {
        State::default()
    }

    /// This state with `register` set to `value`.
    pub fn with_reg(mut self, register: u8, value: i32) -> Self {
        if let Some(slot) = self.regs.get_mut(register as usize) {
            *slot = value;
        }
        self
    }

    /// This state with `address` set to `value`.
    pub fn with_mem(mut self, address: u32, value: i32) -> Self {
        self.mem.insert(address, value);
        self
    }

    /// The value of `register`, or `0` when the index is out of range.
    pub fn reg(&self, register: u8) -> i32 {
        self.regs.get(register as usize).copied().unwrap_or(0)
    }

    /// The value at `address`, if the cell is present.
    pub fn mem(&self, address: u32) -> Option<i32> {
        self.mem.get(&address).copied()
    }
}
