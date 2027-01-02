//! The manifest and the quotient projection `pi`.
//!
//! `pi` keeps four things and projects out everything else:
//!
//! ```text
//! pi(s) = ( T(s), F(s), W(s), O(s) )
//!
//! T(s) = sum_{r in conserved} R[r]      integer — the conserved total
//! F(s) = R[fuel]                        integer — fuel balance
//! W(s) = R[wind]                        integer — winding number
//! O(s) = ( R[o1], ..., R[om] ) ++ ( mem[a] for a in memwindow )
//! ```
//!
//! **Projected out (the fiber):** every scratch register, the entire FP file,
//! `pc`, `sp`, `flags`, and memory *layout* (allocation order, base-register
//! choice, addresses outside the declared window). Contents at declared
//! addresses are quotient; *where* they live is fiber. That distinction is
//! what makes an aliased store/load observable while a register rename stays
//! invisible.

use crate::{State, REGISTER_COUNT};

/// Why a manifest was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestError {
    /// A register index is outside the register file.
    RegisterOutOfRange {
        /// The offending index.
        register: u8,
        /// The size of the register file.
        limit: usize,
    },
    /// The same register is named in two roles that must be disjoint.
    DuplicateRegister {
        /// The offending index.
        register: u8,
    },
    /// The conserved total was not declared although conserved registers were.
    MissingTotal,
    /// The declared memory window is empty or inverted.
    InvalidWindow {
        /// The low bound.
        lo: u32,
        /// The high bound.
        hi: u32,
    },
}

/// The declared manifest of a program.
///
/// It is declared by the caller and never guessed: a projection that guesses
/// which register is conserved is a projection that measures the wrong thing.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Manifest {
    /// Registers whose sum is the conserved total.
    pub conserved: Vec<u8>,
    /// The declared conserved total.
    pub total: Option<i32>,
    /// The register that counts fuel.
    pub fuel: Option<u8>,
    /// The register that carries the winding number.
    pub wind: Option<u8>,
    /// Registers that hold the program's output.
    pub outputs: Vec<u8>,
    /// The address window whose *contents* are observable, as `[lo, hi)`.
    pub memwindow: Option<(u32, u32)>,
}

impl Manifest {
    /// An empty manifest.
    pub fn new() -> Manifest {
        Manifest::default()
    }

    /// Check the manifest's laws.
    ///
    /// The laws are structural, not dialect-specific: an index must exist, a
    /// register must hold one role, a conserved total must be declared when
    /// conserved registers are, and a memory window must be non-empty.
    pub fn validate(&self) -> Result<(), ManifestError> {
        let mut roles: Vec<u8> = Vec::new();
        for &r in self.conserved.iter().chain(self.outputs.iter()) {
            if r as usize >= REGISTER_COUNT {
                return Err(ManifestError::RegisterOutOfRange {
                    register: r,
                    limit: REGISTER_COUNT,
                });
            }
            roles.push(r);
        }
        for r in [self.fuel, self.wind].into_iter().flatten() {
            if r as usize >= REGISTER_COUNT {
                return Err(ManifestError::RegisterOutOfRange {
                    register: r,
                    limit: REGISTER_COUNT,
                });
            }
            roles.push(r);
        }
        let mut sorted = roles.clone();
        sorted.sort_unstable();
        for pair in sorted.windows(2) {
            if pair[0] == pair[1] {
                return Err(ManifestError::DuplicateRegister { register: pair[0] });
            }
        }
        if !self.conserved.is_empty() && self.total.is_none() {
            return Err(ManifestError::MissingTotal);
        }
        if let Some((lo, hi)) = self.memwindow {
            if lo >= hi {
                return Err(ManifestError::InvalidWindow { lo, hi });
            }
        }
        Ok(())
    }

    /// The registers that are **not** in the quotient: the fiber's registers.
    pub fn scratch_registers(&self) -> Vec<u8> {
        let mut scratch = Vec::new();
        for r in 0..REGISTER_COUNT as u8 {
            let in_quotient = self.conserved.contains(&r)
                || self.outputs.contains(&r)
                || self.fuel == Some(r)
                || self.wind == Some(r);
            if !in_quotient {
                scratch.push(r);
            }
        }
        scratch
    }
}

/// The quotient of a state: the four coordinates that survive the projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quotient {
    /// The conserved total.
    pub t: i32,
    /// The fuel balance, when a fuel register is declared.
    pub f: Option<i32>,
    /// The winding number, when a wind register is declared.
    pub w: Option<i32>,
    /// The declared outputs, then the contents of the memory window.
    pub o: Vec<i32>,
}

impl Quotient {
    /// Project a quotient again: `pi` is idempotent.
    ///
    /// The quotient carries exactly the coordinates `pi` keeps, so projecting
    /// it changes nothing. This is the property that makes a pi-closed window
    /// a fixed point of the projection rather than a coincidence.
    pub fn reproject(&self) -> Quotient {
        self.clone()
    }
}

/// The projection `pi`: the quotient state of `state` under `manifest`.
///
/// Exact integer arithmetic throughout: closure is decided by equality of
/// integers, never by a hash, so the coordinate that failed is always
/// reportable.
pub fn pi(manifest: &Manifest, state: &State) -> Quotient {
    let mut t: i32 = 0;
    for &r in &manifest.conserved {
        t = t.wrapping_add(state.reg(r));
    }
    let f = manifest.fuel.map(|r| state.reg(r));
    let w = manifest.wind.map(|r| state.reg(r));
    let mut o = Vec::with_capacity(manifest.outputs.len());
    for &r in &manifest.outputs {
        o.push(state.reg(r));
    }
    if let Some((lo, hi)) = manifest.memwindow {
        for address in lo..hi {
            o.push(state.mem(address).unwrap_or(0));
        }
    }
    Quotient { t, f, w, o }
}
