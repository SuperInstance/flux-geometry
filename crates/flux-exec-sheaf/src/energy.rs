//! The energy: the integer Dirichlet energy of an observed section.
//!
//! # The three forms of the same number
//!
//! For a sheaf `F` on a complex and a section `s`, the energy is
//!
//! `H_coh(s) = s^T L0 s = || delta0 s ||^2 = sum over 1-cells of || (delta0 s)(tau) ||^2`.
//!
//! All three are the same integer. The middle form is the hot path: it walks
//! the edges once and accumulates squared differences. The last form is what
//! the coboundary actually computes, and it is what the
//! `energy_invariants` test compares against.
//!
//! # What the energy measures on an execution graph
//!
//! On an execution graph the restriction map of an edge is the projection
//! onto the coordinates that the edge's class provably cannot change (see
//! `crate::restriction`). So the energy of an edge is the squared
//! difference, across that edge, of the coordinates the class is not allowed
//! to change. A program that changes a register through a class that cannot
//! write registers is charged for it; a program that changes the conserved
//! total through an ordinary arithmetic step is not charged there.
//!
//! One edge is special: the **constraint edge** from the last step of a
//! component to its boundary node. Its restriction map is the projection onto
//! the conserved total alone, and the boundary node carries the *declared*
//! total as its value. The energy of that edge is therefore
//!
//! `(observed conserved total - declared conserved total)^2`,
//!
//! which is zero exactly when the program honoured its declared invariant.
//! This is what keeps the score from being a rescaled halt signal: the
//! declared total is boundary data, and a program that halts with the wrong
//! total is charged for it.

use crate::coboundary::{delta0, SparseMatrix};
use crate::laplacian::{laplacian_0, quadratic_form};
use crate::restriction::Sheaf;
use crate::stalk::Section;

/// One edge of the hot path.
///
/// The guard is the list of coordinate positions the edge's restriction map
/// keeps.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EdgeTerm {
    /// The vertex the edge starts at, as an index into the section.
    pub from: usize,
    /// The vertex the edge ends at, as an index into the section.
    pub to: usize,
    /// The coordinates the edge's restriction map keeps.
    pub guard: Vec<usize>,
}

/// The hot path: the energy of a section, in O(|E| * d).
///
/// This is the only place the per-program energy is computed on the path that
/// has to fit in five microseconds.
pub fn project_energy(terms: &[EdgeTerm], section: &Section) -> i64 {
    let mut total = 0i64;
    for term in terms {
        for &j in &term.guard {
            let d = section.value(term.to, j) - section.value(term.from, j);
            total += d * d;
        }
    }
    total
}

/// The energy in its edge-sum form: the squared norms of the coboundary.
///
/// This is the reference the hot path is checked against. It is O(nnz).
pub fn edge_sum_energy(sheaf: &Sheaf, section: &Section) -> i64 {
    let d0 = delta0(sheaf);
    energy_from_coboundary(&d0, section)
}

/// The energy of a section, computed from a coboundary matrix.
pub fn energy_from_coboundary(d0: &SparseMatrix, section: &Section) -> i64 {
    let out = d0.multiply_vec(section.values());
    out.iter().map(|v| v * v).sum()
}

/// The energy in its quadratic form: `s^T L0 s`.
pub fn quadratic_form_energy(sheaf: &Sheaf, section: &Section) -> i64 {
    quadratic_form(&laplacian_0(sheaf), section.values())
}

/// The energy of every edge separately, in the order the edges were built.
///
/// Useful for explaining a score: it says which edge charged what.
pub fn edge_energies(terms: &[EdgeTerm], section: &Section) -> Vec<i64> {
    terms
        .iter()
        .map(|term| {
            let mut total = 0i64;
            for &j in &term.guard {
                let d = section.value(term.to, j) - section.value(term.from, j);
                total += d * d;
            }
            total
        })
        .collect()
}
