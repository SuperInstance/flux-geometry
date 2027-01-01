//! The sheaf Laplacian: the positive operator the energy is built from.
//!
//! `L0 = delta0^T . delta0` is the Laplacian on the 0-cochains and
//! `L1 = delta1^T . delta1 + delta0 . delta0^T` is the Laplacian on the
//! 1-cochains. Both are built here as integer sparse matrices.
//!
//! The Laplacian is the reason the energy is a Dirichlet energy: for a section
//! `s`, the quadratic form `s^T L0 s` is the sum of the squared
//! norms of the coboundary of `s`, one term per 1-cell. That identity
//! is what the `energy_invariants` test asserts, in exact integers.

use crate::coboundary::{delta, delta0, SparseMatrix};
use crate::restriction::Sheaf;

/// The Laplacian on the 0-cochains: `L0 = delta0^T . delta0`.
pub fn laplacian_0(sheaf: &Sheaf) -> SparseMatrix {
    let d0 = delta0(sheaf);
    d0.transpose().multiply(&d0)
}

/// The Laplacian on the 1-cochains: `L1 = delta1^T . delta1 + delta0 . delta0^T`.
pub fn laplacian_1(sheaf: &Sheaf) -> SparseMatrix {
    let d0 = delta0(sheaf);
    let d1 = delta(sheaf, 1);
    d1.transpose()
        .multiply(&d1)
        .add(&d0.multiply(&d0.transpose()))
}

/// The quadratic form `s^T L s` for a section, in exact integers.
pub fn quadratic_form(laplacian: &SparseMatrix, section: &[i64]) -> i64 {
    let lv = laplacian.multiply_vec(section);
    section.iter().zip(lv.iter()).map(|(&a, &b)| a * b).sum()
}
