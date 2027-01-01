//! The restriction maps: the behavioural half of the sheaf.
//!
//! # What a restriction map is here
//!
//! A cellular sheaf assigns a vector space to every cell and a linear map
//! from the stalk of a cell to the stalk of each of its faces. This crate
//! stores those maps in the convention the published cohomology crates use:
//!
//! - `restrictions[(sigma, tau)]` is the map `F(tau) -> F(sigma)` for
//!   a face `sigma` of a cell `tau`, stored as a matrix with
//!   `rows = dim F(sigma)` and `cols = dim F(tau)`.
//! - the composition axiom is `rho(sigma, rho) . rho(rho, tau) == rho(sigma, tau)`
//!   for a face `sigma` of a face `rho` of a cell `tau`.
//!
//! # The per-class table
//!
//! On a FLUX execution graph the restriction map of an edge is decided by the
//! *semantic class* of the instruction at the source of that edge, because
//! the edge carries the effect of that instruction. The table below is
//! hand-audited: for each class it lists the observable coordinates that the
//! class *provably cannot change*, and the restriction map is the projection
//! onto exactly those coordinates.
//!
//! | class | what the instruction can write | guarded coordinates |
//! |---|---|---|
//! | Arith | one general-purpose register | memory window |
//! | Move | one general-purpose register | memory window |
//! | Load | one general-purpose register | memory window |
//! | Store | memory | conserved total, fuel, winding, outputs |
//! | Branch | the program counter | all |
//! | Stack | the stack pointer and memory | conserved total, fuel, winding, outputs |
//! | Halt | nothing | all |
//! | A2A | one general-purpose register | memory window |
//! | Other | unknown | none |
//!
//! Two consequences are worth stating plainly, because they are what makes
//! the measure non-decorative:
//!
//! 1. A class that may write a register may change the conserved total, so
//!    the conserved total is *not* charged on the edges of such classes. It is
//!    charged where it is decisive instead: on the constraint edge, where the
//!    declared total is compared with the observed one.
//! 2. The table is a class-level approximation. It cannot know which
//!    register an instruction wrote, so it errs on the side of charging
//!    nothing. A program that smuggles a register change through a class
//!    that cannot write registers is charged for it; a program that changes
//!    a register through an ordinary arithmetic step is not.

use crate::graph::CellComplex;
use std::collections::BTreeMap;
use std::fmt;

/// The semantic class of an instruction.
///
/// The vocabulary is the one `flux-trace` 0.1.0 writes into a step
/// record (`src/class.rs`), mirrored here by name because the
/// zero-dependency law forbids depending on that crate at runtime. A caller
/// bridges the two with `SemanticClass::from_name`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SemanticClass {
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

impl SemanticClass {
    /// Every class in the vocabulary.
    pub const ALL: [SemanticClass; 9] = [
        SemanticClass::Arith,
        SemanticClass::Move,
        SemanticClass::Load,
        SemanticClass::Store,
        SemanticClass::Branch,
        SemanticClass::Stack,
        SemanticClass::Halt,
        SemanticClass::A2A,
        SemanticClass::Other,
    ];

    /// The stable name, as `flux-trace` writes it.
    pub const fn name(self) -> &'static str {
        match self {
            SemanticClass::Arith => "Arith",
            SemanticClass::Move => "Move",
            SemanticClass::Load => "Load",
            SemanticClass::Store => "Store",
            SemanticClass::Branch => "Branch",
            SemanticClass::Stack => "Stack",
            SemanticClass::Halt => "Halt",
            SemanticClass::A2A => "A2A",
            SemanticClass::Other => "Other",
        }
    }

    /// Parse a class name.
    pub fn from_name(name: &str) -> Option<SemanticClass> {
        SemanticClass::ALL.into_iter().find(|c| c.name() == name)
    }
}

impl fmt::Display for SemanticClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A kind of observable coordinate.
///
/// The restriction table is written against these kinds rather than against
/// coordinate indices, so that it stays readable when a program declares
/// three outputs or no memory window at all.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Guard {
    /// The conserved total.
    ConservedTotal,
    /// The fuel counter.
    Fuel,
    /// The winding number.
    Winding,
    /// Any declared output register.
    Output,
    /// Any cell of the declared memory window.
    Memory,
}

/// The hand-audited per-class restriction table.
///
/// The returned list is the set of coordinate kinds the class provably cannot
/// change; the restriction map of an edge of that class is the projection onto
/// those coordinates.
pub fn guarded_coordinates(class: SemanticClass) -> &'static [Guard] {
    use Guard::*;
    match class {
        SemanticClass::Arith => &[Memory],
        SemanticClass::Move => &[Memory],
        SemanticClass::Load => &[Memory],
        SemanticClass::Store => &[ConservedTotal, Fuel, Winding, Output],
        SemanticClass::Branch => &[ConservedTotal, Fuel, Winding, Output, Memory],
        SemanticClass::Stack => &[ConservedTotal, Fuel, Winding, Output],
        SemanticClass::Halt => &[ConservedTotal, Fuel, Winding, Output, Memory],
        SemanticClass::A2A => &[Memory],
        SemanticClass::Other => &[],
    }
}

/// A linear map between stalks, stored as a dense integer matrix.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RestrictionMap {
    rows: usize,
    cols: usize,
    data: Vec<i64>,
}

impl RestrictionMap {
    /// The zero map.
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![0; rows * cols],
        }
    }

    /// The identity map.
    pub fn identity(n: usize) -> Self {
        let mut m = Self::zeros(n, n);
        for i in 0..n {
            m.data[i * n + i] = 1;
        }
        m
    }

    /// The projection onto the listed coordinates.
    ///
    /// The map is diagonal with a one on each kept coordinate. It is the
    /// restriction map of every edge whose class guards those coordinates.
    pub fn projection(dim: usize, keep: &[usize]) -> Self {
        let mut m = Self::zeros(dim, dim);
        for &k in keep {
            if k < dim {
                m.data[k * dim + k] = 1;
            }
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
        self.data[i * self.cols + j]
    }

    /// Overwrite the entry at (i, j).
    pub fn set(&mut self, i: usize, j: usize, v: i64) {
        self.data[i * self.cols + j] = v;
    }

    /// The entries, row by row.
    pub fn data(&self) -> &[i64] {
        &self.data
    }

    /// The matrix product.
    pub fn multiply(&self, other: &RestrictionMap) -> RestrictionMap {
        assert_eq!(self.cols, other.rows, "matrix shapes do not compose");
        let mut out = RestrictionMap::zeros(self.rows, other.cols);
        for i in 0..self.rows {
            for k in 0..self.cols {
                let a = self.get(i, k);
                if a == 0 {
                    continue;
                }
                for j in 0..other.cols {
                    let b = other.get(k, j);
                    if b != 0 {
                        let cell = i * other.cols + j;
                        out.data[cell] += a * b;
                    }
                }
            }
        }
        out
    }

    /// Whether the map is the identity.
    pub fn is_identity(&self) -> bool {
        if self.rows != self.cols {
            return false;
        }
        for i in 0..self.rows {
            for j in 0..self.cols {
                let want = if i == j { 1 } else { 0 };
                if self.get(i, j) != want {
                    return false;
                }
            }
        }
        true
    }
}

/// A cellular sheaf on a cell complex.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sheaf {
    complex: CellComplex,
    stalks: BTreeMap<usize, usize>,
    restrictions: BTreeMap<(usize, usize), RestrictionMap>,
}

impl Sheaf {
    /// A sheaf on a complex, with no stalks and no restriction maps yet.
    pub fn new(complex: CellComplex) -> Self {
        Self {
            complex,
            stalks: BTreeMap::new(),
            restrictions: BTreeMap::new(),
        }
    }

    /// The complex the sheaf is on.
    pub fn complex(&self) -> &CellComplex {
        &self.complex
    }

    /// Declare the dimension of the stalk at a cell.
    pub fn set_stalk(&mut self, cell_id: usize, dim: usize) {
        self.stalks.insert(cell_id, dim);
    }

    /// Set the restriction map from the stalk of a coface to the stalk of a
    /// face.
    ///
    /// The map is given as a matrix with `rows = dim F(sigma)` and
    /// `cols = dim F(tau)`.
    pub fn set_restriction(&mut self, sigma: usize, tau: usize, map: RestrictionMap) {
        self.restrictions.insert((sigma, tau), map);
    }

    /// The dimension of the stalk at a cell; zero when none was declared.
    pub fn stalk_dimension(&self, cell_id: usize) -> usize {
        self.stalks.get(&cell_id).copied().unwrap_or(0)
    }

    /// The total stalk dimension of the cells of a dimension.
    pub fn total_stalk_dimension(&self, k: usize) -> usize {
        self.complex
            .cells_of_dimension(k)
            .iter()
            .map(|c| self.stalk_dimension(c.id))
            .sum()
    }

    /// The restriction map from a face to a coface.
    pub fn restriction(&self, sigma: usize, tau: usize) -> Option<&RestrictionMap> {
        self.restrictions.get(&(sigma, tau))
    }

    /// Every restriction map of the sheaf, with its (face, coface) key.
    pub fn restriction_maps(&self) -> impl Iterator<Item = (&(usize, usize), &RestrictionMap)> {
        self.restrictions.iter()
    }

    /// Check that the sheaf is well formed.
    ///
    /// Every cell has a stalk; every face of every cell has a restriction map
    /// of the right shape; and no map is set between cells that are not a
    /// face and a coface.
    pub fn validate(&self) -> Result<(), String> {
        for cell in &self.complex.cells {
            if !self.stalks.contains_key(&cell.id) {
                return Err(format!("cell {} has no stalk", cell.id));
            }
            for &face_id in &cell.faces {
                let d_face = self.stalk_dimension(face_id);
                let d_cell = self.stalk_dimension(cell.id);
                if d_face == 0 || d_cell == 0 {
                    continue;
                }
                let Some(map) = self.restriction(face_id, cell.id) else {
                    return Err(format!(
                        "no restriction map from face {} to cell {}",
                        face_id, cell.id
                    ));
                };
                if map.rows() != d_face || map.cols() != d_cell {
                    return Err(format!(
                        "restriction map ({face_id}, {}) has shape {}x{}, expected {d_face}x{d_cell}",
                        cell.id,
                        map.rows(),
                        map.cols()
                    ));
                }
            }
        }
        for (&(sigma, tau), map) in &self.restrictions {
            let (Some(face), Some(coface)) = (self.complex.cell(sigma), self.complex.cell(tau))
            else {
                return Err(format!(
                    "restriction map ({sigma}, {tau}) names an unknown cell"
                ));
            };
            if sigma != tau
                && (face.dimension >= coface.dimension
                    || face.vertices.iter().any(|v| !coface.vertices.contains(v)))
            {
                return Err(format!(
                    "restriction map ({sigma}, {tau}): {sigma} is not a face of {tau}"
                ));
            }
            if map.rows() != self.stalk_dimension(sigma) || map.cols() != self.stalk_dimension(tau)
            {
                return Err(format!(
                    "restriction map ({sigma}, {tau}) has a wrong shape"
                ));
            }
        }
        Ok(())
    }

    /// Verify the composition axiom.
    ///
    /// For a face `sigma` of a face `rho` of a cell `tau`, the
    /// composite `rho(sigma, rho) . rho(rho, tau)` must equal
    /// `rho(sigma, tau)`. A map from a cell to itself must be the
    /// identity.
    ///
    /// The composites are built bottom up: a cell's composites are computed
    /// from the composites of its faces, so the check is exact rather than
    /// approximate. A composite that is not set directly is not an error --
    /// it is what the chain of shorter maps says it is -- but a composite
    /// that contradicts a directly set map is.
    ///
    /// This is the check `lau-sheaf-cohomology` documents as fixed in its
    /// 0.2 line. The published 0.1.1 does not perform it correctly; see the
    /// `functoriality` test and the crate README.
    pub fn verify_functoriality(&self) -> bool {
        if self.validate().is_err() {
            return false;
        }
        for cell in &self.complex.cells {
            if let Some(map) = self.restriction(cell.id, cell.id) {
                if !map.is_identity() {
                    return false;
                }
            }
        }

        // The composites into each cell, computed in order of dimension.
        let mut cells: Vec<&crate::graph::Cell> = self.complex.cells.iter().collect();
        cells.sort_by_key(|c| c.dimension);
        let mut composites: BTreeMap<usize, BTreeMap<usize, RestrictionMap>> = BTreeMap::new();

        for tau in &cells {
            let mut here: BTreeMap<usize, RestrictionMap> = BTreeMap::new();
            for &face_id in &tau.faces {
                let (rows, cols) = (self.stalk_dimension(face_id), self.stalk_dimension(tau.id));
                let map = self
                    .restriction(face_id, tau.id)
                    .cloned()
                    .unwrap_or_else(|| RestrictionMap::zeros(rows, cols));
                here.insert(face_id, map);
            }
            for &face_id in &tau.faces {
                let Some(into_face) = composites.get(&face_id) else {
                    continue;
                };
                let Some(step) = here.get(&face_id).cloned() else {
                    continue;
                };
                for (&sigma_id, to_face) in into_face {
                    let through = to_face.multiply(&step);
                    match here.get(&sigma_id) {
                        Some(seen) => {
                            if !same_map(seen, &through) {
                                return false;
                            }
                        }
                        None => {
                            here.insert(sigma_id, through);
                        }
                    }
                }
            }
            for (&sigma_id, composite) in &here {
                if let Some(direct) = self.restriction(sigma_id, tau.id) {
                    if !same_map(direct, composite) {
                        return false;
                    }
                }
            }
            composites.insert(tau.id, here);
        }
        true
    }
}

/// Whether two restriction maps are the same map.
fn same_map(a: &RestrictionMap, b: &RestrictionMap) -> bool {
    if a.rows() != b.rows() || a.cols() != b.cols() {
        return false;
    }
    for i in 0..a.rows() {
        for j in 0..a.cols() {
            if a.get(i, j) != b.get(i, j) {
                return false;
            }
        }
    }
    true
}
