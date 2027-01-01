//! The cell complex, the execution graph, and the incidence signs.
//!
//! A cellular sheaf needs two things before it can compute anything: a cell
//! complex (the space) and a sheaf on it (the data). This module owns the
//! space.
//!
//! # The complex
//!
//! The complex is a simplicial complex in the strict sense used by the
//! published cohomology crates: a k-cell has exactly k+1 distinct vertices
//! and exactly k+1 faces, and each face is the cell that omits exactly one of
//! the vertices. The incidence sign of a face is
//!
//! sign(cell, face) = (-1)^(position of the omitted vertex)
//!                    * (-1)^(number of inversions between the two vertex orders),
//!
//! which is the standard simplicial orientation rule. It is implemented here
//! from that definition rather than copied from a table, and the
//! `differential` test checks the result against both published crates
//! entry by entry.
//!
//! # The execution graph
//!
//! A program is a set of components. Each component is a chain of
//! `Node`s -- one per step -- plus extra `links` for the transitions
//! that are not fall-through (a branch target). The chain is what the trace
//! gives; the links are what the control flow gives. A component's last node
//! is where the declared invariant is checked, so the constraint edge is
//! attached there (see `crate::energy`).

use crate::coboundary::SparseMatrix;
use crate::restriction::SemanticClass;

/// A cell of a cell complex.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cell {
    /// The identifier of the cell, unique inside its complex.
    pub id: usize,
    /// The dimension of the cell: 0 for a vertex, 1 for an edge, 2 for a face.
    pub dimension: usize,
    /// The vertex labels of the cell, ascending.
    pub vertices: Vec<usize>,
    /// The identifiers of the faces of the cell.
    pub faces: Vec<usize>,
}

/// A cell complex -- the underlying topological space of a cellular sheaf.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CellComplex {
    /// The cells, in the order they were added.
    pub cells: Vec<Cell>,
    /// The dimension of the complex: the largest dimension among its cells.
    pub dimension: usize,
}

impl CellComplex {
    /// An empty complex.
    pub fn new() -> Self {
        Self {
            cells: Vec::new(),
            dimension: 0,
        }
    }

    /// Add a cell.
    ///
    /// The faces of a cell must already be in the complex.
    pub fn add_cell(
        &mut self,
        id: usize,
        dimension: usize,
        vertices: Vec<usize>,
        faces: Vec<usize>,
    ) {
        self.cells.push(Cell {
            id,
            dimension,
            vertices,
            faces,
        });
        self.dimension = self.dimension.max(dimension);
    }

    /// An empty complex with room for a known number of cells.
    pub fn with_capacity(cells: usize) -> Self {
        Self {
            cells: Vec::with_capacity(cells),
            dimension: 0,
        }
    }

    /// The cell with this identifier.
    pub fn cell(&self, id: usize) -> Option<&Cell> {
        self.cells.iter().find(|c| c.id == id)
    }

    /// The cells of a dimension, in the order they were added.
    pub fn cells_of_dimension(&self, k: usize) -> Vec<&Cell> {
        self.cells.iter().filter(|c| c.dimension == k).collect()
    }

    /// The number of cells of a dimension.
    pub fn num_cells(&self, k: usize) -> usize {
        self.cells.iter().filter(|c| c.dimension == k).count()
    }

    /// The incidence sign of a face of a cell.
    ///
    /// It is +1 or -1, and it is +1 when the face cannot be distinguished
    /// from the cell (which is the case for a cell that is its own face).
    pub fn incidence_sign(&self, cell_id: usize, face_id: usize) -> i64 {
        let Some(cell) = self.cell(cell_id) else {
            return 1;
        };
        let Some(face) = self.cell(face_id) else {
            return 1;
        };
        let missing: Vec<usize> = cell
            .vertices
            .iter()
            .filter(|v| !face.vertices.contains(v))
            .copied()
            .collect();
        if missing.len() != 1 {
            return 1;
        }
        let Some(idx) = cell.vertices.iter().position(|&v| v == missing[0]) else {
            return 1;
        };
        let mut sign: i64 = if idx % 2 == 0 { 1 } else { -1 };
        // The face may list its vertices in another order than the cell does:
        // each pair that is out of order flips the sign.
        let places: Vec<Option<usize>> = face
            .vertices
            .iter()
            .map(|v| cell.vertices.iter().position(|w| w == v))
            .collect();
        for i in 0..places.len() {
            for b in &places[i + 1..] {
                if places[i] > *b {
                    sign = -sign;
                }
            }
        }
        sign
    }

    /// The topological boundary matrix of degree k: C_k -> C_{k-1}.
    ///
    /// Rows are the (k-1)-cells and columns are the k-cells, both in the order
    /// they were added.
    pub fn boundary_matrix(&self, k: usize) -> SparseMatrix {
        if k == 0 {
            return SparseMatrix::new(0, self.num_cells(0));
        }
        if k > self.cells.len() {
            return SparseMatrix::new(0, 0);
        }
        let k_cells = self.cells_of_dimension(k);
        let km1_cells = self.cells_of_dimension(k - 1);
        let mut mat = SparseMatrix::new(km1_cells.len(), k_cells.len());
        for (col, cell) in k_cells.iter().enumerate() {
            for &face_id in &cell.faces {
                if let Some(row) = km1_cells.iter().position(|c| c.id == face_id) {
                    let sign = self.incidence_sign(cell.id, face_id);
                    mat.set(row, col, sign);
                }
            }
        }
        mat
    }

    /// The topological Betti numbers of the complex.
    ///
    /// beta_k = nullity(boundary_k) - rank(boundary_{k+1}), computed exactly.
    /// These are the Betti numbers of the *space*; the cohomology of the sheaf
    /// is a different object and is computed in `crate::coboundary`.
    pub fn betti_numbers(&self) -> Vec<usize> {
        let mut betti = Vec::new();
        for k in 0..=self.dimension {
            let b_k = self.boundary_matrix(k);
            let b_k1 = self.boundary_matrix(k + 1);
            let ker = b_k.nullity();
            let im = b_k1.rank();
            betti.push(ker.saturating_sub(im));
        }
        betti
    }
}

/// One step of a program.
///
/// The class is the semantic class of the instruction the step executed; the
/// observed vector is the observable state at that step, in the coordinate
/// order the manifest declares.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Node {
    /// The semantic class of the instruction at this step.
    pub class: SemanticClass,
    /// The observed observable vector at this step.
    pub observed: Vec<i64>,
}

/// A connected piece of a program.
///
/// The nodes are the steps in execution order; the links are the extra
/// transitions (branch targets) that are not fall-through.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Component {
    /// The steps, in execution order.
    pub nodes: Vec<Node>,
    /// The extra transitions, as pairs of node indices.
    pub links: Vec<(usize, usize)>,
}
