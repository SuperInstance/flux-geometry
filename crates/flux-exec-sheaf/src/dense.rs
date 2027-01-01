//! Dense integer matrices and the exact rank arithmetic they need.
//!
//! Every number this crate computes on the per-program path is an integer, so
//! the linear algebra here is integer linear algebra: no floating point
//! reaches `crate::energy` or `crate::laplacian`. Rank is computed by
//! fraction-free (Bareiss) elimination, which is exact over the integers --
//! a pivot is never "nearly" zero.
//!
//! Floating point appears in exactly one place, `crate::spectrum`, and only
//! because the Jacobi rotation is an iterative eigenvalue method. That module
//! is offline and is not reachable from the per-program entry point.

/// A dense matrix of i64 entries in row-major order.
///
/// The rank arithmetic uses i128 intermediates so that the Bareiss numerators
/// cannot overflow for the small matrices this crate builds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DenseMatrix {
    rows: usize,
    cols: usize,
    data: Vec<Vec<i64>>,
}

impl DenseMatrix {
    /// A matrix of zeros.
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![vec![0; cols]; rows],
        }
    }

    /// A matrix from a row-major list of values.
    pub fn from_vec(rows: usize, cols: usize, data: Vec<i64>) -> Self {
        assert_eq!(data.len(), rows * cols, "the data must fill the matrix");
        Self {
            rows,
            cols,
            data: data.chunks(cols.max(1)).map(|c| c.to_vec()).collect(),
        }
    }

    /// The identity matrix of size n.
    pub fn identity(n: usize) -> Self {
        let mut m = Self::zeros(n, n);
        for (i, row) in m.data.iter_mut().enumerate() {
            row[i] = 1;
        }
        m
    }

    /// The number of rows.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The number of columns.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// The entry at (i, j).
    pub fn get(&self, i: usize, j: usize) -> i64 {
        self.data[i][j]
    }

    /// Overwrite the entry at (i, j).
    pub fn set(&mut self, i: usize, j: usize, v: i64) {
        self.data[i][j] = v;
    }

    /// The entries, row by row.
    pub fn rows_of(&self) -> &[Vec<i64>] {
        &self.data
    }

    /// Multiply the matrix by a column vector.
    pub fn multiply_vec(&self, v: &[i64]) -> Vec<i64> {
        assert_eq!(v.len(), self.cols, "vector length must match column count");
        let mut out = vec![0i64; self.rows];
        for (i, row) in self.data.iter().enumerate() {
            let mut acc = 0i64;
            for (j, &x) in row.iter().enumerate() {
                acc += x * v[j];
            }
            out[i] = acc;
        }
        out
    }

    /// The transpose.
    pub fn transpose(&self) -> Self {
        let mut out = Self::zeros(self.cols, self.rows);
        for (i, row) in self.data.iter().enumerate() {
            for (j, &x) in row.iter().enumerate() {
                out.data[j][i] = x;
            }
        }
        out
    }

    /// The exact rank over the rationals, by fraction-free elimination.
    ///
    /// Exactness matters: the comparison against the published cohomology
    /// crates is a comparison of integers, and a tolerance-based rank would
    /// make "equal" a matter of floating point luck.
    pub fn rank(&self) -> usize {
        if self.rows == 0 || self.cols == 0 {
            return 0;
        }
        let mut a: Vec<Vec<i128>> = self
            .data
            .iter()
            .map(|row| row.iter().map(|&v| v as i128).collect())
            .collect();
        let mut rank = 0usize;
        let mut previous_pivot: i128 = 1;
        for col in 0..self.cols {
            let pivot_row = (rank..self.rows).find(|&r| a[r][col] != 0);
            let Some(pr) = pivot_row else { continue };
            if pr != rank {
                a.swap(rank, pr);
            }
            let pivot = a[rank][col];
            for i in (rank + 1)..self.rows {
                if a[i][col] == 0 {
                    continue;
                }
                let factor = a[i][col];
                for j in (col + 1)..self.cols {
                    let numerator = a[i][j] * pivot - factor * a[rank][j];
                    a[i][j] = numerator / previous_pivot;
                }
                a[i][col] = 0;
            }
            previous_pivot = pivot;
            rank += 1;
        }
        rank
    }

    /// The exact nullity: columns - rank.
    pub fn nullity(&self) -> usize {
        self.cols - self.rank()
    }
}

#[cfg(test)]
mod tests {
    use super::DenseMatrix;

    #[test]
    fn rank_is_exact() {
        // A singular matrix with an exact dependence: [1 2; 2 4].
        let mut m = DenseMatrix::zeros(2, 2);
        m.set(0, 0, 1);
        m.set(0, 1, 2);
        m.set(1, 0, 2);
        m.set(1, 1, 4);
        assert_eq!(m.rank(), 1);
        assert_eq!(m.nullity(), 1);
    }

    #[test]
    fn rank_of_identity_is_full() {
        assert_eq!(DenseMatrix::identity(4).rank(), 4);
        assert_eq!(DenseMatrix::identity(4).nullity(), 0);
    }

    #[test]
    fn rank_of_zero_is_zero() {
        let m = DenseMatrix::zeros(3, 5);
        assert_eq!(m.rank(), 0);
        assert_eq!(m.nullity(), 5);
    }
}
