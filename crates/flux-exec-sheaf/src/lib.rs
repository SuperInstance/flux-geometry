//! # flux-exec-sheaf
//!
//! **A cellular sheaf on a FLUX execution graph: the coboundary, the sheaf
//! Laplacian, and the integer Dirichlet energy `H_coh` of an observed
//! section. Spectral analysis is offline-only.**
//!
//! Zero runtime dependencies. Rust 1.75. MIT OR Apache-2.0.
//!
//! ## What it computes
//!
//! A program is a graph: the steps are the vertices, the transitions are the
//! edges. Every step is observed as an integer vector of declared
//! coordinates (the conserved total, the fuel, the winding number, the
//! outputs, the observable memory window), and every edge carries a
//! restriction map that says which of those coordinates the edge's
//! *semantic class* is allowed to leave alone.
//!
//! The section of that sheaf is the observed trace. Its energy
//!
//! `H_coh(s) = s^T L0 s = || delta0 s ||^2`
//!
//! is an integer. It is zero for a program that changes nothing its class
//! forbids, and it carries the square of the defect of the declared
//! invariant at the halt:
//!
//! `(observed conserved total - declared conserved total)^2`.
//!
//! So a program that halts cleanly with a violated invariant scores strictly
//! higher than the same program with the invariant intact. That is the
//! `nondegenerate` test, and it is the test that decides whether this
//! crate measures anything.
//!
//! ## What this crate is NOT
//!
//! - It is **not** a bytecode interpreter and it executes nothing.
//! - It is **not** `sheaf-cohomology` or `lau-sheaf-cohomology`. Those
//!   crates are the *differential oracles* this one is tested against; they
//!   are dev-dependencies, never runtime dependencies, because both carry
//!   `serde` and the zero-dependency law forbids that in a published
//!   crate.
//! - It is **not** `flux-trace`. That crate owns the dialect-tagged
//!   record format; this one starts from an execution graph and a declared
//!   manifest, and it mirrors the semantic-class vocabulary by name because
//!   it may not depend on that crate at runtime.
//!
//! ## Layout
//!
//! - `graph` -- the cell complex, the incidence signs, the execution graph.
//! - `stalk` -- the manifest, the coordinates, the stalk, the section.
//! - `restriction` -- the semantic classes, the hand-audited per-class
//!   restriction table, the sheaf, the composition check.
//! - `coboundary` -- the integer sparse coboundary.
//! - `laplacian` -- the integer sparse sheaf Laplacian.
//! - `energy` -- the O(|E| * d) integer hot path.
//! - `spectrum` -- the Jacobi rotation, offline, not on the per-program path.
//! - `dense` -- dense integer matrices and exact rank arithmetic.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod coboundary;
pub mod dense;
pub mod energy;
pub mod graph;
pub mod laplacian;
pub mod restriction;
pub mod spectrum;
pub mod stalk;

pub use crate::restriction::{guarded_coordinates, Guard, RestrictionMap, SemanticClass, Sheaf};
pub use crate::stalk::{Coordinate, Manifest, ManifestError, Section, Stalk};

pub use crate::coboundary::{delta, delta0, global_section_dimension, SparseMatrix};
pub use crate::dense::DenseMatrix;
pub use crate::energy::{
    edge_energies, edge_sum_energy, energy_from_coboundary, project_energy, quadratic_form_energy,
    EdgeTerm,
};
pub use crate::graph::{Cell, CellComplex, Component, Node};
pub use crate::laplacian::{laplacian_0, laplacian_1};

pub use crate::spectrum::{eigenvalues, spectral_gap, SpectrumError};

/// Why a program could not be built.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ProgramError {
    /// The manifest declares no conserved register.
    Manifest(ManifestError),
    /// The program has no component at all.
    EmptyProgram,
    /// A component has no step.
    EmptyComponent {
        /// The index of the component.
        component: usize,
    },
    /// A link names a node that does not exist.
    LinkOutOfRange {
        /// The index of the component.
        component: usize,
        /// The node index that was named.
        node: usize,
    },
    /// A link goes from a node to itself.
    SelfLink {
        /// The index of the component.
        component: usize,
        /// The node index of the link.
        node: usize,
    },
    /// The observed vector of a step does not have the stalk's dimension.
    ObservationMismatch {
        /// The index of the component.
        component: usize,
        /// The index of the step.
        node: usize,
        /// The dimension the stalk has.
        expected: usize,
        /// The length of the observed vector.
        got: usize,
    },
}

impl std::fmt::Display for ProgramError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProgramError::Manifest(e) => write!(f, "manifest rejected: {e}"),
            ProgramError::EmptyProgram => f.write_str("a program needs at least one component"),
            ProgramError::EmptyComponent { component } => {
                write!(f, "component {component} has no step")
            }
            ProgramError::LinkOutOfRange { component, node } => {
                write!(f, "component {component} has no node {node}")
            }
            ProgramError::SelfLink { component, node } => {
                write!(f, "component {component} links node {node} to itself")
            }
            ProgramError::ObservationMismatch {
                component,
                node,
                expected,
                got,
            } => write!(
                f,
                "component {component} step {node} observed {got} coordinates, expected {expected}"
            ),
        }
    }
}

impl std::error::Error for ProgramError {}

/// What an edge of an execution graph is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EdgeKind {
    /// A transition between two steps; it carries the effect of the class of
    /// the step it starts at.
    Transition(SemanticClass),
    /// The constraint edge from the last step of a component to its boundary
    /// node; it carries the declared invariant.
    Constraint,
}

/// A program, ready to be scored.
///
/// A program is a set of components; each component is a chain of steps plus
/// the transitions that are not fall-through. The last step of a component is
/// where the declared invariant is checked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Program {
    manifest: Manifest,
    stalk: Stalk,
    sheaf: Sheaf,
    section: Section,
    terms: Vec<EdgeTerm>,
}

impl Program {
    /// Start building a program.
    pub fn builder(manifest: Manifest) -> ProgramBuilder {
        ProgramBuilder::new(manifest)
    }

    /// The integer Dirichlet energy of the observed section.
    ///
    /// This is the per-program entry point. It walks the edges once and
    /// accumulates squared differences; it is O(|E| * d) and it does not
    /// touch the spectral path.
    pub fn h_coh(&self) -> i64 {
        project_energy(&self.terms, &self.section)
    }

    /// The sheaf on the execution graph.
    pub fn sheaf(&self) -> &Sheaf {
        &self.sheaf
    }

    /// The observed section.
    pub fn section(&self) -> &Section {
        &self.section
    }

    /// The manifest the program was declared with.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The stalk the section lives in.
    pub fn stalk(&self) -> &Stalk {
        &self.stalk
    }

    /// The energy of every edge separately, in the order the edges were built.
    pub fn edge_energies(&self) -> Vec<i64> {
        edge_energies(&self.terms, &self.section)
    }
}

/// The integer Dirichlet energy of a program's observed section.
pub fn h_coh(program: &Program) -> i64 {
    program.h_coh()
}

/// Builds a program from a manifest and its components.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProgramBuilder {
    manifest: Manifest,
    components: Vec<Component>,
}

impl ProgramBuilder {
    /// A builder for a program with the given manifest.
    pub fn new(manifest: Manifest) -> Self {
        Self {
            manifest,
            components: Vec::new(),
        }
    }

    /// Add a component.
    pub fn component(&mut self, component: Component) -> &mut Self {
        self.components.push(component);
        self
    }

    /// Build the program.
    ///
    /// The build is the O(|E| * d^2) half: it lays the cells out, writes the
    /// restriction maps and the section, and precomputes the guard of every
    /// edge for the hot path.
    pub fn build(self) -> Result<Program, ProgramError> {
        let ProgramBuilder {
            manifest,
            components,
        } = self;
        if manifest.conserved.is_empty() {
            return Err(ProgramError::Manifest(ManifestError::NoConservedRegisters));
        }
        if components.is_empty() {
            return Err(ProgramError::EmptyProgram);
        }
        let stalk = Stalk::from_manifest(&manifest);
        let dim = stalk.dim();
        let coordinates = stalk.coordinates().to_vec();

        // The vertices, in order: the steps of each component, then its
        // boundary node. The boundary node carries the declared target.
        let mut complex = CellComplex::with_capacity(2 * components.len() + 64);
        let mut section_values: Vec<i64> = Vec::with_capacity(64 * dim);
        let mut bases: Vec<usize> = Vec::with_capacity(components.len());
        let mut boundaries: Vec<usize> = Vec::with_capacity(components.len());
        let mut next_vertex = 0usize;
        for (ci, component) in components.iter().enumerate() {
            if component.nodes.is_empty() {
                return Err(ProgramError::EmptyComponent { component: ci });
            }
            for (ni, node) in component.nodes.iter().enumerate() {
                if node.observed.len() != dim {
                    return Err(ProgramError::ObservationMismatch {
                        component: ci,
                        node: ni,
                        expected: dim,
                        got: node.observed.len(),
                    });
                }
            }
            let base = next_vertex;
            bases.push(base);
            for node in &component.nodes {
                let id = next_vertex;
                complex.add_cell(id, 0, vec![id], Vec::new());
                section_values.extend_from_slice(&node.observed);
                next_vertex += 1;
            }
            let boundary = next_vertex;
            complex.add_cell(boundary, 0, vec![boundary], Vec::new());
            section_values.extend_from_slice(&manifest.target());
            next_vertex += 1;
            boundaries.push(boundary);
        }

        // The edges, in order: the chain, the extra links, and the constraint
        // edge that carries the declared invariant.
        let mut edges: Vec<(usize, usize, EdgeKind)> = Vec::new();
        for (ci, component) in components.iter().enumerate() {
            let base = bases[ci];
            let count = component.nodes.len();
            for (i, node) in component
                .nodes
                .iter()
                .enumerate()
                .take(count.saturating_sub(1))
            {
                edges.push((base + i, base + i + 1, EdgeKind::Transition(node.class)));
            }
            for &(from, to) in &component.links {
                if from >= count || to >= count {
                    return Err(ProgramError::LinkOutOfRange {
                        component: ci,
                        node: from.max(to),
                    });
                }
                if from == to {
                    return Err(ProgramError::SelfLink {
                        component: ci,
                        node: from,
                    });
                }
                let chained = from + 1 == to;
                if !chained {
                    edges.push((
                        base + from,
                        base + to,
                        EdgeKind::Transition(component.nodes[from].class),
                    ));
                }
            }
            edges.push((base + count - 1, boundaries[ci], EdgeKind::Constraint));
        }

        // The 1-cells, after the 0-cells, so that every face exists when its
        // coface is added.
        for (position, (from, to, _)) in edges.iter().enumerate() {
            let id = next_vertex + position;
            complex.add_cell(id, 1, vec![*from, *to], vec![*from, *to]);
        }

        let mut sheaf = Sheaf::new(complex);
        let cell_ids: Vec<usize> = sheaf.complex().cells.iter().map(|c| c.id).collect();
        for id in cell_ids {
            sheaf.set_stalk(id, dim);
        }

        let mut terms: Vec<EdgeTerm> = Vec::with_capacity(edges.len());
        for (position, (from, to, kind)) in edges.iter().enumerate() {
            let edge_id = next_vertex + position;
            let guard = match kind {
                EdgeKind::Transition(class) => {
                    guarded_indices(&coordinates, guarded_coordinates(*class))
                }
                EdgeKind::Constraint => coordinates
                    .iter()
                    .position(|c| *c == Coordinate::ConservedTotal)
                    .map(|pos| vec![pos])
                    .unwrap_or_default(),
            };
            let map = RestrictionMap::projection(dim, &guard);
            sheaf.set_restriction(*from, edge_id, map.clone());
            sheaf.set_restriction(*to, edge_id, map);
            terms.push(EdgeTerm {
                from: *from,
                to: *to,
                guard,
            });
        }

        let section = Section::from_values(dim, section_values);

        Ok(Program {
            manifest,
            stalk,
            sheaf,
            section,
            terms,
        })
    }
}

/// The coordinate positions kept by a set of guard kinds.
fn guarded_indices(coordinates: &[Coordinate], guards: &[Guard]) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, coordinate) in coordinates.iter().enumerate() {
        let guarded = match coordinate {
            Coordinate::ConservedTotal => guards.contains(&Guard::ConservedTotal),
            Coordinate::Fuel => guards.contains(&Guard::Fuel),
            Coordinate::Winding => guards.contains(&Guard::Winding),
            Coordinate::Output(_) => guards.contains(&Guard::Output),
            Coordinate::Memory(_) => guards.contains(&Guard::Memory),
        };
        if guarded {
            out.push(i);
        }
    }
    out
}
