# flux-exec-sheaf

**A cellular sheaf on a FLUX execution graph: the coboundary, the sheaf
Laplacian, and the integer Dirichlet energy `H_coh` of an observed
section. Spectral analysis is offline-only.**

Zero runtime dependencies. Rust 1.75. MIT OR Apache-2.0.

## Why it exists

The geometric turn asks for a number that says how far a program's observed
behaviour is from a globally consistent one. That number has to be an
integer, it has to be cheap enough to compute per rollout, and it has to be
about the program rather than about its syntax.

The risk that makes this crate worth building is specific: **nothing in this
fleet implements the conservation invariant that the original design builds
its reward on.** Without a declared conserved quantity, any sheaf-shaped
score on a program collapses into a rescaled "did it halt" -- a label on a
scalar the virtual machine already computes. So this crate refuses to score a
program that declares no conserved register, and it makes the declared total
the boundary data of the sheaf. A program that halts cleanly with a violated
invariant then scores strictly higher than the same program with the
invariant intact, by exactly the square of the defect.

What is measured here, on this machine (NVIDIA Thor, aarch64, Rust 1.101.0):

| measurement | value | how |
|---|---|---|
| energy path, per program | **0.18 us** | `perf_budget`, 50,000 calls, asserted at 5 us (0.17-0.20 us over four runs) |
| coboundary assembly | 16.5 us | offline path (Laplacian, cohomology) |
| sheaf build | 17.8 us | allocation bound; one small allocation per cell and per map |
| differential sweep | **63 cases** | `differential`, against two published crates |
| non-degenerate margin | **+1** for a defect of 1 | `nondegenerate`, the score is the square of the defect |

The energy path is the only number on the per-rollout path, and it is 26
times inside its budget.

### Prior-art check (2027-01-01)

``
$ curl -s -o /dev/null -w '%{http_code}' -H 'User-Agent: flux-geometry-lane/0.1' \
    https://crates.io/api/v1/crates/flux-exec-sheaf
404   # the name is free
$ curl -s -H 'User-Agent: flux-geometry-lane/0.1' \
    https://crates.io/api/v1/crates/sheaf-cohomology | grep max_version
0.4.1
$ curl -s -H 'User-Agent: flux-geometry-lane/0.1' \
    https://crates.io/api/v1/crates/lau-sheaf-cohomology | grep max_version
0.1.1
``

The nearest neighbours are **not** the same thing, and their feature sets were
not audited, so no feature comparison is claimed:

- `sheaf-cohomology` 0.4.1 is a general cellular-sheaf library: cell
  complexes, sheaves, Laplacians, Betti numbers. It carries `serde` and
  `serde_json`, so it cannot be a runtime dependency of a published
  zero-dependency crate. It is used here as a **differential oracle**.
- `lau-sheaf-cohomology` 0.1.1 is the same family of thing with a
  cyclic Jacobi eigensolver and a `verify_functoriality`. Also
  `serde@-bearing, also an oracle only.
- `lau-sheaf-spectrum` 0.1.0 is the spectral sibling; it carries
  `nalgebra`, so it is not used even as an oracle.
- `flux-trace` 0.1.0 is the sibling crate of this repository: it owns
  the dialect-tagged step record and the opcode-to-class map. This crate
  mirrors its class vocabulary **by name** and does not depend on it, because
  the zero-dependency law forbids a runtime dependency.

## Theory

### The complex

The space is a simplicial complex in the strict sense the published cohomology
crates use: a k-cell has exactly k+1 distinct vertices and exactly k+1 faces,
and each face is the cell that omits exactly one of the vertices. The
incidence sign of a face is

`sign(cell, face) = (-1)^(position of the omitted vertex)`
`                  * (-1)^(number of inversions between the two vertex orders),`

which is the standard simplicial orientation rule, implemented here from that
definition and checked entry by entry against both published crates.

### The sheaf

Each cell carries a stalk, and each face of a cell carries a restriction map
`rho(sigma, tau) : F(tau) -> F(sigma)`. The maps of this crate are
**behavioural**: on an execution graph, the restriction map of an edge is the
projection onto the coordinates that the edge's *semantic class* provably
cannot change. The table is hand-audited, one row per class:

| class | what the instruction can write | guarded coordinates |
|---|---|---|
| Arith | one general-purpose register | memory window |
| Move | one general-purpose register | memory window |
| Load | one general-purpose register | memory window |
| Store | memory | conserved total, fuel, winding, outputs |
| Branch | the program counter | all |
| Stack | the stack pointer and memory | conserved total, fuel, winding, outputs |
| Halt | nothing | all |
| A2A | one general-purpose register | memory window |
| Other | unknown | none |

The edge carries the effect of the instruction at its source, so the class of
an edge is the class of its source step. Two consequences follow, and both
matter:

1. A class that may write a register may change the conserved total, so the
   conserved total is **not** charged on the edges of such classes. It is
   charged where it is decisive: on the constraint edge.
2. The table is a class-level approximation. It cannot know which register an
   instruction wrote, so it errs on the side of charging nothing. A program
   that smuggles a register change through a class that cannot write
   registers is charged for it; a program that changes a register through an
   ordinary arithmetic step is not.

### The energy

For a section `s` of the sheaf, the energy is

`H_coh(s) = s^T L0 s = || delta0 s ||^2 = sum over edges of || (delta0 s)(tau) ||^2`,

and all three are the same integer. The coboundary block for a face `sigma`
of a cell `tau` is `sign(sigma, tau) * rho(sigma, tau)^T`, so
`(delta0 s)(tau)` is the difference of the two endpoint values, taken
in the coordinates the edge guards.

The **constraint edge** is the one special edge. It runs from the last step
of a component to that component's boundary node, and its restriction map is
the projection onto the conserved total alone. The boundary node carries the
*declared* total as its value, so the energy of that edge is

`(observed conserved total - declared conserved total)^2`,

which is zero exactly when the program honoured its declared invariant, and
which grows as the square of the defect. The constraint edge is the boundary
condition of a Dirichlet problem: the declared invariant is boundary data, and
the energy measures the interior's inconsistency with it.

A corollary worth stating: the energy of a *constant* section is zero, and
the energy is additive over disjoint components. Both are asserted, in exact
integers, together with `s^T L0 s == || delta0 s ||^2`.

### The spectrum, offline

The eigenvalues of the Laplacian are found by a cyclic Jacobi rotation. That
is O(n^3) per sweep on a dense matrix, so it is milliseconds for a 64-node
execution graph and two orders of magnitude over the budget. The spectral
path therefore lives in its own module, is driven by a matrix the caller
builds explicitly, and is **not reachable from the per-program entry point**;
the `spectrum_is_offline_only` test checks that claim against the
source of the crate itself. A second supporting test, `readme_example`, keeps the
worked example below honest: it is the example, compiled and run.

A spectral gap of `L0` measures the expansion of the *graph*. It is
not a robustness score of a program, and this crate does not offer it as one.

## Worked examples

Score a program, given the steps of a trace and a declared manifest:

``
use flux_exec_sheaf::{Component, Node, Program, SemanticClass};

let manifest = flux_exec_sheaf::Manifest {
    conserved: vec![0, 1],      // the conserved register set
    total: 10,                  // the declared conserved total
    fuel: Some(2),
    wind: Some(3),
    outputs: vec![4],
    memwindow: None,
};

// The observed state at each step, in the coordinate order the manifest
// declares: conserved total, fuel, winding, output.
let steps = vec![
    (SemanticClass::Arith, vec![10, 9, 0, 1]),
    (SemanticClass::Move,  vec![10, 9, 0, 1]),
    (SemanticClass::Halt,  vec![11, 9, 0, 1]),   // the invariant is broken
];

let component = Component {
    nodes: steps.iter().map(|(class, observed)| Node {
        class: *class,
        observed: observed.clone(),
    }).collect(),
    links: Vec::new(),
};

let mut builder = Program::builder(manifest);
builder.component(component);
let program = builder.build().expect("the program builds");

assert_eq!(program.h_coh(), 1);   // the defect is one, so the score is one
``

The same program with the last step reading `vec![10, 9, 0, 1]` scores
zero: it honoured the declared total.

## API guide

| item | what it is |
|---|---|
| `Program::builder(manifest)` | starts a program |
| `ProgramBuilder::component(component)` | adds a connected piece of a program |
| `Program::h_coh() -> i64` | **the per-program entry point**: the integer energy |
| `Program::sheaf()` | the cellular sheaf on the execution graph |
| `Program::section()` | the observed section |
| `Program::edge_energies() -> Vec<i64>` | what each edge charged, in order |
| `Manifest` | the declared conserved set, total, fuel, winding, outputs, window |
| `SemanticClass` | the nine semantic classes, mirrored from `flux-trace` |
| `CellComplex`, `Sheaf` | the generic layer: any complex, any sheaf |
| `delta0`, `laplacian_0`, `laplacian_1` | the integer sparse operators |
| `eigenvalues`, `spectral_gap` | the offline spectral path |

## Honest limitations

- **The sheaf build is not inside the energy budget.** Measured at 17.8 us
  for the reference program, against the design plan's 1-2 us target for
  assembly. It is allocation bound: one small allocation per cell and one per
  restriction map. The fix is arena storage of the cell data, which would
  change the public `Cell` shape. A caller that scores many rollouts
  of one program builds the sheaf once and calls `h_coh()` per rollout;
  at 0.18 us per call, the energy is not the bottleneck.
- **The class-level restriction table is an approximation.** It cannot know
  which register an instruction wrote. It is deliberately conservative: it
  charges nothing for a change a class is allowed to make.
- **The execution complex is a graph.** Vertices are steps, edges are
  transitions, and there are no 2-cells, so the composition axiom is vacuous
  on a program's sheaf. The generic layer does carry 2-cells, and the
  `functoriality` gate exercises them.
- **The energy is a sum of squares, so it is coarse.** It says how far a
  program is from the declared total, not how it got there.
- **The differential oracles are not a proof.** They are two implementations
  of the same mathematics; agreeing with both is evidence, not certainty.
- **Floating point appears only in the spectral path.** The eigenvalues are
  approximations of an iterative rotation.

## What would make this decorative

The threshold is numeric, because a vague threshold is a wish:

- **The non-degenerate margin must stay strictly positive.** A program that
  halts cleanly with a violated invariant must score **strictly higher** than
  its intact twin. Today the margin is **+1** for a defect of 1, and it is
  the square of the defect: 1, 4, 9, 16. If the margin ever reaches zero,
  the score has become a rescaled halt signal and this crate is a label.
- **The energy must stay zero for programs that honour their invariant.**
  Today a class-coherent program with an intact invariant scores exactly 0.
  If it did not, the measure would be reading ordinary activity rather than
  the invariant.
- **The energy path must stay under 5 us.** Today 0.18 us.
- **The differential agreement must hold** over the 63-case sweep, on
  `delta0`, `delta1`, `L0`, `dim H0` and the Betti
  numbers, against both published crates.

## Corrections in the 0.1 line

- The 0.1 line computes the **energy only**. The spectral path is offline and
  is not covered by the performance gate.
- The per-class restriction table is seeded with the nine classes of
  `flux-trace` 0.1.0. A new class in that crate will need a row here
  or the table will fall back to charging nothing.
- The published `lau-sheaf-cohomology` **0.1.1 does not check the
  composition axiom correctly**. Its `verify_functoriality` walks the
  complex downwards and therefore looks up maps that are not stored, so it
  always agrees. Its own README records that the 0.2 line fixed it because it
  "always agreed". This crate implements the corrected semantics (the
  composite of the shorter maps must equal the longer map, in both
  directions), and the `functoriality` test asserts that this crate
  rejects a sheaf that does not compose -- and that
  `sheaf-cohomology` 0.4.1 rejects it too, while the 0.1.1 does not.

## Interconnections

- `flux-trace` 0.1.0 -- the dialect-tagged step record and the
  opcode-to-class map this crate mirrors by name.
- The design plan for this repository, section 4.4, and its gate table,
  section 6.1.
- `sheaf-cohomology` 0.4.1 and `lau-sheaf-cohomology` 0.1.1 -- the
  differential oracles, dev-dependencies only.

## References

- B. Keller, *A remark on the generalized spectral radius of graphs in
  Banach spaces*, and the cellular-sheaf formulation of the sheaf Laplacian
  used here: the coboundary block `sign(sigma, tau) * rho(sigma, tau)^T`
  and the Laplacian `L0 = delta0^T delta0`.
- The prior art of this repository's own design: "The Geometric Turn -- Repo
  Plan and crates.io Additions" (2027-01-01), sections 1.3, 3.4, 4.4, 6.1
  and 7.5.

## Not this? Look next

- Not `sheaf-cohomology` and not `lau-sheaf-cohomology`: those
  are the general libraries, and they are this crate's oracles rather than its
  subject.
- Not `fluxvm`: this crate executes nothing and decodes no bytecode.
- Not `flux-trace`: that crate is the record format; this one is the
  measurement.
- For the quotient-state holonomy and the commutator defect of a FLUX
  execution trace: `flux-holonomy` (planned, not published).

## Goes with

- `flux-trace` 0.1.0, in the same repository.
- A declared manifest: without the conserved register set and the target
  total, there is nothing to measure.
