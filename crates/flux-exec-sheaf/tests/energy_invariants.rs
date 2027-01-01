mod common;

use common::{build_program, manifest, reference_program};
use flux_exec_sheaf::{
    edge_sum_energy, quadratic_form_energy, Component, Node, Program, Section, SemanticClass,
};

/// A program whose observed state is constant everywhere.
fn constant_program(total: i64) -> Program {
    let m = manifest(total);
    let nodes = vec![
        (SemanticClass::Arith, vec![0, 0, 0, 0]),
        (SemanticClass::Move, vec![0, 0, 0, 0]),
        (SemanticClass::Halt, vec![0, 0, 0, 0]),
    ];
    build_program(&m, &nodes, &[])
}

#[test]
fn energy_invariants() {
    // 1. The energy of a constant section is zero.
    //
    // The constant section has to include the boundary node, whose value is
    // the declared target, so the constant is the target itself.
    let program = constant_program(0);
    assert_eq!(program.h_coh(), 0, "a constant section has zero energy");

    // The same statement on the reference path (the coboundary itself), with
    // a constant section written over every vertex of the sheaf.
    let stalk_dim = program.stalk().dim();
    let vertices = program.sheaf().complex().num_cells(0);
    let constant = Section::from_values(stalk_dim, vec![3i64; vertices * stalk_dim]);
    assert_eq!(
        edge_sum_energy(program.sheaf(), &constant),
        0,
        "a constant section has zero energy in the edge-sum form"
    );

    // 2. The energy is additive over disjoint components.
    let m = manifest(10);
    // The first component ends with a conserved total of 11, one more than
    // the declared total, so the constraint edge charges it.
    let first = vec![
        (SemanticClass::Arith, vec![10, 7, 0, 0]),
        (SemanticClass::Halt, vec![11, 7, 0, 0]),
    ];
    let second = vec![
        (SemanticClass::Arith, vec![10, 3, 1, 5]),
        (SemanticClass::Halt, vec![10, 3, 1, 5]),
    ];
    let one = build_program(&m, &first, &[]);
    let two = build_program(&m, &second, &[]);

    let mut builder = Program::builder(m.clone());
    builder.component(Component {
        nodes: first
            .iter()
            .map(|(class, observed)| Node {
                class: *class,
                observed: observed.clone(),
            })
            .collect(),
        links: Vec::new(),
    });
    builder.component(Component {
        nodes: second
            .iter()
            .map(|(class, observed)| Node {
                class: *class,
                observed: observed.clone(),
            })
            .collect(),
        links: Vec::new(),
    });
    let both = builder.build().expect("two components build");

    assert_eq!(
        both.h_coh(),
        one.h_coh() + two.h_coh(),
        "the energy is additive over disjoint components"
    );
    assert!(
        one.h_coh() > 0,
        "the first component must carry some energy"
    );

    // 3. s^T L0 s equals the edge-sum form, exactly, in integers.
    for program in [&one, &two, &both, &reference_program()] {
        let edge_sum = edge_sum_energy(program.sheaf(), program.section());
        let quadratic = quadratic_form_energy(program.sheaf(), program.section());
        assert_eq!(
            edge_sum, quadratic,
            "s^T L0 s equals the edge-sum form exactly"
        );
        assert_eq!(
            program.h_coh(),
            edge_sum,
            "the hot path equals the edge-sum form exactly"
        );
        assert!(edge_sum >= 0, "the energy is a sum of squares");
    }

    // 4. The energy of a program that changes nothing its class forbids is
    //    zero, and the constraint edge is what charges a violated invariant.
    let reference = reference_program();
    assert_eq!(reference.h_coh(), 0, "a coherent program has zero energy");
    let energies = reference.edge_energies();
    assert_eq!(energies.len(), 40, "the reference program has forty edges");
    assert!(
        energies.iter().all(|e| *e == 0),
        "no transition edge charges a coherent program"
    );
}
