# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this crate
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2027-01-01

### Added
- `CellComplex`: the simplicial complex of an execution graph, with the
  standard incidence signs and the exact Betti numbers.
- `Sheaf`: a cellular sheaf with integer restriction maps, the
  composition check (the corrected semantics, not the published 0.1.1's), and
  the validation of shapes and face relations.
- `SemanticClass`: the nine semantic classes, mirrored by name from
  `flux-trace` 0.1.0, with the hand-audited per-class restriction
  table.
- `Manifest`: the declared conserved set, total, fuel, winding, outputs
  and memory window, with the laws it obeys -- including the law that a
  manifest with no conserved register is rejected.
- `Program`: the per-program entry point, `Program::h_coh()`, the
  integer Dirichlet energy of the observed section.
- `delta`, `laplacian_0`, `laplacian_1`: the integer sparse
  coboundary and sheaf Laplacians.
- `eigenvalues`, `spectral_gap`: the cyclic Jacobi rotation,
  offline, and not reachable from the per-program path.

### Known gaps
- The sheaf build is allocation bound and costs about 18 us on the reference
  program; the energy path itself is 0.18 us.
- The execution complex is a graph: there are no 2-cells, so the composition
  axiom is vacuous on a program's sheaf.
- The spectral path is approximate (an iterative rotation) and is not covered
  by the performance gate.
