mod common;

use common::{build_program, manifest};
use flux_exec_sheaf::SemanticClass;

/// The same program, with the declared invariant intact and with it broken.
///
/// The two differ in exactly one observed vector: the last step. Everything
/// else -- the classes, the step count, the fuel, the winding number, the
/// output -- is identical, so any difference in the score is attributable to
/// the invariant and to nothing else.
fn twins(violated_total: i64) -> (i64, i64) {
    let m = manifest(10);
    // The break happens at an arithmetic step, which is a class that is
    // allowed to move a register, so the break itself is not charged as
    // incoherence: it is charged at the constraint edge, where the declared
    // total is compared with the observed one.
    let steps = vec![
        (SemanticClass::Arith, vec![10, 9, 0, 1]),
        (SemanticClass::Move, vec![10, 9, 0, 1]),
        (SemanticClass::Arith, vec![violated_total, 9, 0, 1]),
        (SemanticClass::Store, vec![violated_total, 9, 0, 1]),
        (SemanticClass::Branch, vec![violated_total, 9, 0, 1]),
        (SemanticClass::Halt, vec![violated_total, 9, 0, 1]),
    ];
    let program = build_program(&m, &steps, &[]);
    (program.h_coh(), violated_total - 10)
}

#[test]
fn nondegenerate() {
    // A program that halts cleanly with a violated invariant must score
    // strictly higher than the same program with the invariant intact.
    let (intact, _) = twins(10);
    let (violated, defect) = twins(11);

    assert_eq!(
        intact, 0,
        "the intact program honours the declared total and scores zero"
    );
    assert!(
        violated > intact,
        "the violated program must score strictly higher: {violated} against {intact}"
    );
    assert_eq!(
        violated,
        defect * defect,
        "the score is the square of the invariant defect"
    );

    // The margin is the square of the defect, and it stays positive.
    for extra in 1..=4i64 {
        let (intact, _) = twins(10);
        let (violated, defect) = twins(10 + extra);
        assert!(
            violated > intact,
            "defect {extra}: {violated} against {intact}"
        );
        assert_eq!(violated, defect * defect, "defect {extra}");
    }

    // The charge is the constraint edge and nothing else.
    let m = manifest(10);
    let steps = vec![
        (SemanticClass::Arith, vec![10, 9, 0, 1]),
        (SemanticClass::Halt, vec![13, 9, 0, 1]),
    ];
    let program = build_program(&m, &steps, &[]);
    let energies = program.edge_energies();
    assert_eq!(
        energies.len(),
        2,
        "two edges: one transition, one constraint"
    );
    assert_eq!(energies[0], 0, "the transition edge charges nothing");
    assert_eq!(energies[1], 9, "the constraint edge charges the defect");
    assert_eq!(program.h_coh(), 9);
}
