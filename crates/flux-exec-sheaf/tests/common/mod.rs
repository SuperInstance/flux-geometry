#![allow(dead_code)]
//! Shared fixtures for the gate tests.
//!
//! The sweep is the differential oracle's battlefield: a deterministic list of
//! small complexes, each carrying several sheaves. It is built by hand (no
//! random numbers) so that a failure is reproducible by reading the spec.

use flux_exec_sheaf::{CellComplex, RestrictionMap, SemanticClass, Sheaf};

/// A complex to build: vertices, edges and triangles.
#[derive(Clone, Debug)]
pub struct ComplexSpec {
    /// The number of vertices.
    pub vertices: usize,
    /// The edges, as pairs of vertex indices.
    pub edges: Vec<(usize, usize)>,
    /// The triangles, as triples of edge indices.
    pub triangles: Vec<(usize, usize, usize)>,
}

impl ComplexSpec {
    /// A path of n vertices.
    pub fn path(n: usize) -> Self {
        let mut edges = Vec::new();
        for i in 0..n.saturating_sub(1) {
            edges.push((i, i + 1));
        }
        Self {
            vertices: n,
            edges,
            triangles: Vec::new(),
        }
    }

    /// A cycle of n vertices.
    pub fn cycle(n: usize) -> Self {
        let mut edges = Vec::new();
        for i in 0..n {
            edges.push((i, (i + 1) % n));
        }
        Self {
            vertices: n,
            edges,
            triangles: Vec::new(),
        }
    }

    /// The boundary of a tetrahedron: four vertices, six edges, four faces.
    pub fn tetrahedron() -> Self {
        let edges = vec![(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
        // The four faces, given by the edge indices above:
        // {0,1,2}, {0,1,3}, {0,2,3} and {1,2,3}.
        let triangles = vec![(0, 3, 1), (0, 4, 2), (1, 5, 2), (3, 5, 4)];
        Self {
            vertices: 4,
            edges,
            triangles,
        }
    }

    /// Two disjoint paths.
    pub fn two_paths(a: usize, b: usize) -> Self {
        let mut edges = Vec::new();
        for i in 0..a.saturating_sub(1) {
            edges.push((i, i + 1));
        }
        for i in 0..b.saturating_sub(1) {
            edges.push((a + i, a + i + 1));
        }
        Self {
            vertices: a + b,
            edges,
            triangles: Vec::new(),
        }
    }

    /// Build the complex. Vertices come first, then edges, then faces.
    pub fn build(&self) -> CellComplex {
        let mut complex = CellComplex::new();
        for v in 0..self.vertices {
            complex.add_cell(v, 0, vec![v], Vec::new());
        }
        let edge_base = self.vertices;
        for (i, &(a, b)) in self.edges.iter().enumerate() {
            complex.add_cell(edge_base + i, 1, vec![a, b], vec![a, b]);
        }
        let face_base = edge_base + self.edges.len();
        for (i, &(e0, e1, e2)) in self.triangles.iter().enumerate() {
            let verts = {
                let mut v = Vec::new();
                for e in [e0, e1, e2] {
                    let (a, b) = self.edges[e];
                    v.push(a);
                    v.push(b);
                }
                v.sort_unstable();
                v.dedup();
                v
            };
            complex.add_cell(
                face_base + i,
                2,
                verts,
                vec![edge_base + e0, edge_base + e1, edge_base + e2],
            );
        }
        complex
    }
}

/// The mask families: the coordinates kept by the restriction map of a face
/// of dimension 0, 1 and 2.
///
/// They are nested, which is what makes the composition axiom hold:
/// M0 * M1 = M0 and M1 * M2 = M1.
pub fn mask_families(d: usize) -> Vec<Vec<Vec<usize>>> {
    let all: Vec<usize> = (0..d).collect();
    let mut families = Vec::new();
    families.push(vec![Vec::new(), all.clone(), all.clone()]);
    families.push(vec![vec![0], all.clone(), all.clone()]);
    if d >= 2 {
        families.push(vec![vec![0], vec![0, 1], all.clone()]);
        families.push(vec![vec![0, 1], all.clone(), all.clone()]);
    }
    if d >= 3 {
        families.push(vec![vec![1], vec![1, 2], all.clone()]);
    }
    families
}

/// One case of the sweep: a complex and a sheaf on it.
#[derive(Clone, Debug)]
pub struct Case {
    /// A human-readable name.
    pub name: String,
    /// The complex.
    pub complex: CellComplex,
    /// The sheaf on it.
    pub sheaf: Sheaf,
}

/// Build the sheaf of a complex: one stalk dimension, and a mask family.
pub fn build_sheaf(complex: &CellComplex, d: usize, masks: &[Vec<usize>]) -> Sheaf {
    let mut sheaf = Sheaf::new(complex.clone());
    for cell in &complex.cells {
        sheaf.set_stalk(cell.id, d);
    }
    for cell in &complex.cells {
        for &face_id in &cell.faces {
            let face = complex.cell(face_id).expect("face exists");
            let mask = &masks[face.dimension.min(masks.len() - 1)];
            let map = RestrictionMap::projection(d, mask);
            sheaf.set_restriction(face_id, cell.id, map);
        }
    }
    sheaf
}

/// The deterministic sweep: every complex with every sheaf on it.
pub fn sweep() -> Vec<Case> {
    let specs: Vec<(&str, ComplexSpec)> = vec![
        ("path-2", ComplexSpec::path(2)),
        ("path-3", ComplexSpec::path(3)),
        ("path-4", ComplexSpec::path(4)),
        ("path-5", ComplexSpec::path(5)),
        ("cycle-3", ComplexSpec::cycle(3)),
        ("cycle-4", ComplexSpec::cycle(4)),
        ("cycle-5", ComplexSpec::cycle(5)),
        ("tetrahedron", ComplexSpec::tetrahedron()),
        ("two-paths", ComplexSpec::two_paths(3, 4)),
    ];
    let mut cases = Vec::new();
    for (name, spec) in specs {
        let complex = spec.build();
        for (index, masks) in mask_families(3).iter().enumerate() {
            cases.push(Case {
                name: format!("{name}/d3/m{index}"),
                complex: complex.clone(),
                sheaf: build_sheaf(&complex, 3, masks),
            });
        }
        for (index, masks) in mask_families(1).iter().enumerate() {
            cases.push(Case {
                name: format!("{name}/d1/m{index}"),
                complex: complex.clone(),
                sheaf: build_sheaf(&complex, 1, masks),
            });
        }
    }
    cases
}

/// Mirror a case into the `sheaf-cohomology` oracle.
pub fn mirror_sheaf_cohomology(case: &Case) -> sheaf_cohomology::CellularSheaf {
    let mut complex = sheaf_cohomology::CellComplex::new();
    for cell in &case.complex.cells {
        complex.add_cell(
            cell.id,
            cell.dimension,
            cell.vertices.clone(),
            cell.faces.clone(),
        );
    }
    let mut sheaf = sheaf_cohomology::CellularSheaf::new(complex);
    for cell in &case.complex.cells {
        sheaf.set_stalk(cell.id, case.sheaf.stalk_dimension(cell.id));
    }
    for (&(face_id, cell_id), map) in case.sheaf.restriction_maps() {
        let rows = map.rows();
        let cols = map.cols();
        let data: Vec<f64> = map.data().iter().map(|&v| v as f64).collect();
        sheaf.set_restriction(
            face_id,
            cell_id,
            sheaf_cohomology::DenseMatrix::from_vec(rows, cols, data),
        );
    }
    sheaf
}

/// Mirror a case into the `lau-sheaf-cohomology` oracle.
pub fn mirror_lau(case: &Case) -> lau_sheaf_cohomology::CellularSheaf {
    let mut complex = lau_sheaf_cohomology::CellComplex::new();
    for cell in &case.complex.cells {
        complex.add_cell(
            cell.id,
            cell.dimension,
            cell.vertices.clone(),
            cell.faces.clone(),
        );
    }
    let mut sheaf = lau_sheaf_cohomology::CellularSheaf::new(complex);
    for cell in &case.complex.cells {
        sheaf.set_stalk(cell.id, case.sheaf.stalk_dimension(cell.id));
    }
    for (&(face_id, cell_id), map) in case.sheaf.restriction_maps() {
        let rows = map.rows();
        let cols = map.cols();
        let data: Vec<f64> = map.data().iter().map(|&v| v as f64).collect();
        sheaf.set_restriction(
            face_id,
            cell_id,
            lau_sheaf_cohomology::DenseMatrix::from_vec(rows, cols, data),
        );
    }
    sheaf
}

/// A sheaf whose restriction maps do not compose.
///
/// The map from a vertex to a face is replaced by one that does not equal the
/// composite of the two shorter maps. It still passes the shape checks, so
/// only a real composition check can reject it.
pub fn broken_sheaf(case: &Case) -> Sheaf {
    let mut sheaf = case.sheaf.clone();
    let complex = case.complex.clone();
    // Find a face of a face: vertex -> edge -> triangle.
    for triangle in complex.cells_of_dimension(2) {
        for &edge_id in &triangle.faces {
            let edge = complex.cell(edge_id).expect("edge exists");
            let Some(&vertex_id) = edge.faces.first() else {
                continue;
            };
            let d = case.sheaf.stalk_dimension(vertex_id);
            let mask: Vec<usize> = (0..d).collect();
            let map = RestrictionMap::projection(d, &mask);
            sheaf.set_restriction(vertex_id, triangle.id, map);
            return sheaf;
        }
    }
    panic!("the sweep needs a complex with a face of a face");
}

/// The manifest every fixture uses: four observable coordinates.
pub fn manifest(total: i64) -> flux_exec_sheaf::Manifest {
    flux_exec_sheaf::Manifest {
        conserved: vec![0, 1],
        total,
        fuel: Some(2),
        wind: Some(3),
        outputs: vec![4],
        memwindow: None,
    }
}

/// Build a one-component program from steps and links.
pub fn build_program(
    manifest: &flux_exec_sheaf::Manifest,
    nodes: &[(SemanticClass, Vec<i64>)],
    links: &[(usize, usize)],
) -> flux_exec_sheaf::Program {
    let component = flux_exec_sheaf::Component {
        nodes: nodes
            .iter()
            .map(|(class, observed)| flux_exec_sheaf::Node {
                class: *class,
                observed: observed.clone(),
            })
            .collect(),
        links: links.to_vec(),
    };
    let mut builder = flux_exec_sheaf::Program::builder(manifest.clone());
    builder.component(component);
    builder.build().expect("the fixture program builds")
}

/// The reference program of the performance budget.
///
/// Forty steps, one component, a stalk of dimension four. The state changes
/// only at the arithmetic steps, which is what keeps the program
/// class-coherent: an arithmetic step may change a register, so the fuel
/// counter is allowed to move there, and nowhere else.
pub fn reference_program() -> flux_exec_sheaf::Program {
    let m = manifest(10);
    build_program(&m, &reference_nodes(), &[])
}

/// The steps of the reference program.
pub fn reference_nodes() -> Vec<(SemanticClass, Vec<i64>)> {
    let mut nodes: Vec<(SemanticClass, Vec<i64>)> = Vec::new();
    let mut fuel = 100i64;
    for i in 0..40usize {
        let class = match i % 5 {
            0 => SemanticClass::Arith,
            1 => SemanticClass::Move,
            2 => SemanticClass::Load,
            3 => SemanticClass::Store,
            _ => SemanticClass::Branch,
        };
        nodes.push((class, vec![10, fuel, 0, 0]));
        // The edge out of an arithmetic step carries that step's effect, so
        // the fuel counter moves there and nowhere else.
        if i % 5 == 0 {
            fuel -= 1;
        }
    }
    nodes
}

/// The semantic classes, in the order the reference program uses them.
pub const CLASS_CYCLE: [SemanticClass; 6] = [
    SemanticClass::Arith,
    SemanticClass::Move,
    SemanticClass::Load,
    SemanticClass::Store,
    SemanticClass::Branch,
    SemanticClass::Halt,
];
