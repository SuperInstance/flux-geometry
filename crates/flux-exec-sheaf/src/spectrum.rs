//! The spectrum of the sheaf Laplacian -- offline only.
//!
//! # Why this module is off the per-program path
//!
//! The eigenvalues of a Laplacian are found by a cyclic Jacobi rotation:
//! O(n^3) per sweep, several sweeps, on a dense matrix. For a 64-node
//! execution graph that is milliseconds, two orders of magnitude over the
//! five-microsecond budget of the per-program path. So the spectrum lives
//! here, it is driven by a matrix the caller builds explicitly, and nothing
//! in `crate::energy` calls it. The `spectrum_is_offline_only`
//! test checks that claim against the source of the crate itself.
//!
//! This is the one place floating point is allowed: the rotation is an
//! iterative method on real numbers. The eigenvalues it returns are
//! therefore approximations, and they are not used by any other module.

use crate::dense::DenseMatrix;

/// Why a spectrum could not be computed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SpectrumError {
    /// The matrix is not square.
    NotSquare {
        /// The number of rows.
        rows: usize,
        /// The number of columns.
        cols: usize,
    },
    /// The rotation did not settle.
    NoConvergence {
        /// The number of sweeps that were run.
        sweeps: usize,
    },
}

/// The maximum number of sweeps the rotation will run.
const MAX_SWEEPS: usize = 100;

/// The eigenvalues of a symmetric matrix, by cyclic Jacobi rotation.
///
/// The matrix is symmetrised first, because the Jacobi rotation is only
/// defined for a symmetric matrix and the Laplacian is symmetric by
/// construction.
// The Jacobi rotation rewrites two coordinates of a matrix at a time, so
// the loops index the matrix rather than iterate over it.
#[allow(clippy::needless_range_loop)]
pub fn eigenvalues(matrix: &DenseMatrix) -> Result<Vec<f64>, SpectrumError> {
    let n = matrix.rows();
    if n != matrix.cols() {
        return Err(SpectrumError::NotSquare {
            rows: matrix.rows(),
            cols: matrix.cols(),
        });
    }
    if n == 0 {
        return Ok(Vec::new());
    }
    let mut a = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            a[i][j] = matrix.get(i, j) as f64;
        }
    }
    for i in 0..n {
        for j in 0..i {
            let mean = 0.5 * (a[i][j] + a[j][i]);
            a[i][j] = mean;
            a[j][i] = mean;
        }
    }

    let mut sweeps = 0usize;
    for sweep in 0..MAX_SWEEPS {
        sweeps = sweep + 1;
        let mut off = 0.0f64;
        for p in 0..n {
            for q in (p + 1)..n {
                off += a[p][q] * a[p][q];
            }
        }
        if off.sqrt() <= 1e-12 * (1.0 + a[0][0].abs()) {
            break;
        }
        for p in 0..n.saturating_sub(1) {
            for q in (p + 1)..n {
                let apq = a[p][q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = if theta >= 0.0 {
                    1.0 / (theta + (1.0 + theta * theta).sqrt())
                } else {
                    -1.0 / (-theta + (1.0 + theta * theta).sqrt())
                };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = t * c;
                for k in 0..n {
                    let akp = a[k][p];
                    let akq = a[k][q];
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let apk = a[p][k];
                    let aqk = a[q][k];
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
            }
        }
    }
    if sweeps == MAX_SWEEPS {
        let mut off = 0.0f64;
        for p in 0..n {
            for q in (p + 1)..n {
                off += a[p][q] * a[p][q];
            }
        }
        if off.sqrt() > 1e-8 * (1.0 + a[0][0].abs()) {
            return Err(SpectrumError::NoConvergence { sweeps });
        }
    }

    let mut values: Vec<f64> = (0..n).map(|i| a[i][i]).collect();
    values.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    Ok(values)
}

/// The smallest eigenvalue above zero, relative to the largest.
///
/// This is the spectral gap of the Laplacian, and it measures the expansion
/// of the *graph*, not the correctness of the program. It is not a robustness
/// score and the crate does not offer it as one.
pub fn spectral_gap(matrix: &DenseMatrix) -> Result<Option<f64>, SpectrumError> {
    let values = eigenvalues(matrix)?;
    let largest = values.iter().fold(0.0f64, |x, v| x.max(v.abs()));
    Ok(values.into_iter().find(|&e| e > 1e-10 * largest))
}
