mod common;

use flux_exec_sheaf::delta0;
use std::time::Instant;

/// The budget of the per-program energy path, in microseconds.
const BUDGET_US: f64 = 5.0;

#[test]
fn perf_budget() {
    let program = common::reference_program();
    assert_eq!(
        program.sheaf().complex().num_cells(0),
        41,
        "the reference program has forty steps and a boundary node"
    );
    assert_eq!(program.edge_energies().len(), 40, "forty edges");

    // Warm the caches and the branch predictors.
    for _ in 0..2_000 {
        std::hint::black_box(program.h_coh());
    }

    // The energy path: the per-program score.
    let iterations = 50_000u64;
    let start = Instant::now();
    let mut total = 0i64;
    for _ in 0..iterations {
        total = total.wrapping_add(std::hint::black_box(program.h_coh()));
    }
    let elapsed = start.elapsed();
    let per_call = elapsed.as_secs_f64() * 1e6 / iterations as f64;
    eprintln!(
        "energy path: {per_call:.4} us per call over {iterations} calls \
         ({:.1} ns per call, total {total})",
        per_call * 1_000.0
    );

    assert!(
        per_call <= BUDGET_US,
        "the energy path took {per_call:.4} us per call, the budget is {BUDGET_US} us"
    );

    // The coboundary assembly, which is the other half of the per-program
    // path and is what the sheaf Laplacian is built from.
    let start = Instant::now();
    for _ in 0..20_000 {
        std::hint::black_box(delta0(program.sheaf()));
    }
    let delta_us = start.elapsed().as_secs_f64() * 1e6 / 20_000.0;
    eprintln!(
        "delta0 assembly: {delta_us:.4} us per program -- this is the offline \
         path (the Laplacian and the cohomology); the energy path does not \
         build a coboundary"
    );

    // The build of the sheaf. It is measured and reported, not asserted: it
    // is allocation bound -- one small allocation per cell and per
    // restriction map -- and it is not the path the gate is about.
    let manifest = common::manifest(10);
    let nodes = common::reference_nodes();
    for _ in 0..100 {
        std::hint::black_box(common::build_program(&manifest, &nodes, &[]));
    }
    let start = Instant::now();
    for _ in 0..2_000 {
        std::hint::black_box(common::build_program(&manifest, &nodes, &[]));
    }
    let elapsed = start.elapsed();
    let per_build = elapsed.as_secs_f64() * 1e6 / 2_000.0;
    eprintln!("sheaf build: {per_build:.4} us per program");
}
