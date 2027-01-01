//! The coboundary: the integer sparse operator that turns a section into
//! a 1-cochain.
//!
//! # The convention
//!
//! For a cell `tau` of dimension k+1 and a face `sigma` of dimension k,
//! the block of the coboundary `delta_k` is
//!
//! `B(tau, sigma) = sign(sigma, tau) * rho(sigma, tau)^T`,
//!
//! where `rho(sigma, tau)` is the restriction map from the stalk of
//! `tau` to the stalk of `sigma`, stored with rows
//! `dim F(sigma)` and columns `dim F(tau)`. The transpose is what
//! makes the block a map from `F(sigma)` into `F(tau)`, which is
//! the direction a coboundary goes.
//!
//! Rows of `delta_k` are the k+1-cells in the order they were added and
//! columns are the k-cells in the order they were added; the stalk of each
//! cell occupies a contiguous block of that cell's dimension. This is the
//! convention of the published cohomology crates, and the `differential`
//! test checks it entry by entry against both of them.

use crate::dense::DenseMatrix;
use crate::restriction::Sheaf;
use std::collections::{BTreeMap, HashMap};

/// A sparse matrix of i64 entries.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SparseMatrix {
    rows: usize,
    cols: usize,
    entries: BTreeMap<(usize, usize), i64>,
}

impl SparseMatrix {
    /// An empty matrix of a shape.
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            entries: BTreeMap::new(),
        }
    }

    /// The number of rows.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The number of columns.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// The entry at (i, j); zero when it is not stored.
    pub fn get(&self, i: usize, j: usize) -> i64 {
        self.entries.get(&(i, j)).copied().unwrap_or(0)
    }

    /// Overwrite the entry at (i, j). A zero is removed.
    pub fn set(&mut self, i: usize, j: usize, v: i64) {
        if v == 0 {
            self.entries.remove(&(i, j));
        } else {
            self.entries.insert((i, j), v);
        }
    }

    /// Add to the entry at (i, j).
    pub fn add_entry(&mut self, i: usize, j: usize, v: i64) {
        if v == 0 {
            return;
        }
        let current = self.get(i, j);
        let next = current + v;
        self.set(i, j, next);
    }

    /// The stored entries, in row-major order.
    pub fn entries(&self) -> impl Iterator<Item = (&(usize, usize), &i64)> {
        self.entries.iter()
    }

    /// The transpose.
    pub fn transpose(&self) -> SparseMatrix {
        let mut out = SparseMatrix::new(self.cols, self.rows);
        for (&(i, j), &v) in &self.entries {
            out.set(j, i, v);
        }
        out
    }

    /// The matrix product.
    pub fn multiply(&self, other: &SparseMatrix) -> SparseMatrix {
        assert_eq!(self.cols, other.rows, "matrix shapes do not compose");
        let mut out = SparseMatrix::new(self.rows, other.cols);
        for (&(i, k), &a) in &self.entries {
            for (&(k2, j), &b) in &other.entries {
                if k == k2 {
                    out.add_entry(i, j, a * b);
                }
            }
        }
        out
    }

    /// The sum of two matrices of the same shape.
    pub fn add(&self, other: &SparseMatrix) -> SparseMatrix {
        assert_eq!(
            (self.rows, self.cols),
            (other.rows, other.cols),
            "matrix shapes do not match"
        );
        let mut out = SparseMatrix::new(self.rows, self.cols);
        for (&(i, j), &v) in &self.entries {
            out.set(i, j, v);
        }
        for (&(i, j), &v) in &other.entries {
            let current = out.get(i, j);
            out.set(i, j, current + v);
        }
        out
    }

    /// Multiply the matrix by a column vector.
    pub fn multiply_vec(&self, v: &[i64]) -> Vec<i64> {
        assert_eq!(v.len(), self.cols, "vector length must match column count");
        let mut out = vec![0i64; self.rows];
        for (&(i, j), &value) in &self.entries {
            out[i] += value * v[j];
        }
        out
    }

    /// The dense form.
    pub fn to_dense(&self) -> DenseMatrix {
        let mut out = DenseMatrix::zeros(self.rows, self.cols);
        for (&(i, j), &v) in &self.entries {
            out.set(i, j, v);
        }
        out
    }

    /// The exact rank over the rationals.
    pub fn rank(&self) -> usize {
        self.to_dense().rank()
    }

    /// The exact nullity over the rationals.
    pub fn nullity(&self) -> usize {
        self.cols - self.rank()
    }
}

/// The sheaf coboundary of degree k: C^k(F) -> C^(k+1)(F).
pub fn delta(sheaf: &Sheaf, k: usize) -> SparseMatrix {
    let complex = sheaf.complex();
    let k_cells = complex.cells_of_dimension(k);
    let k1_cells = complex.cells_of_dimension(k + 1);

    let mut offsets_k: HashMap<usize, usize> = HashMap::with_capacity(k_cells.len());
    let mut off = 0usize;
    for cell in &k_cells {
        offsets_k.insert(cell.id, off);
        off += sheaf.stalk_dimension(cell.id);
    }
    let total_k = off;

    let mut offsets_k1: HashMap<usize, usize> = HashMap::with_capacity(k1_cells.len());
    off = 0usize;
    for cell in &k1_cells {
        offsets_k1.insert(cell.id, off);
        off += sheaf.stalk_dimension(cell.id);
    }
    let total_k1 = off;

    let mut mat = SparseMatrix::new(total_k1, total_k);

    for tau in &k1_cells {
        let tau_offset = offsets_k1.get(&tau.id).copied().unwrap_or(0);
        let d_tau = sheaf.stalk_dimension(tau.id);
        for &sigma_id in &tau.faces {
            let Some(sigma) = complex.cell(sigma_id) else {
                continue;
            };
            if sigma.dimension != k {
                continue;
            }
            let sigma_offset = offsets_k.get(&sigma_id).copied().unwrap_or(0);
            let d_sigma = sheaf.stalk_dimension(sigma_id);
            let Some(rmap) = sheaf.restriction(sigma_id, tau.id) else {
                continue;
            };
            let sign = complex.incidence_sign(tau.id, sigma_id);
            // The stored map is dim F(sigma) x dim F(tau); the block of the
            // coboundary is its transpose, dim F(tau) x dim F(sigma).
            for j in 0..d_sigma {
                for i in 0..d_tau {
                    let v = rmap.get(j, i);
                    if v != 0 {
                        mat.add_entry(tau_offset + i, sigma_offset + j, sign * v);
                    }
                }
            }
        }
    }
    mat
}

/// The coboundary of degree zero: C^0(F) -> C^1(F).
pub fn delta0(sheaf: &Sheaf) -> SparseMatrix {
    delta(sheaf, 0)
}

/// The dimension of the space of global sections: the nullity of the
/// coboundary of degree zero.
///
/// This is the `dim H^0` of the sheaf, computed exactly.
pub fn global_section_dimension(sheaf: &Sheaf) -> usize {
    delta0(sheaf).nullity()
}
