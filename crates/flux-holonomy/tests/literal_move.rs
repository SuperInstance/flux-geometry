//! `literal_move` — the literal move in the model.
//!
//! A corpus cannot be scored without a way to put a *known* value into a
//! register: without a literal, every program starts from zero and the
//! commutator has nothing to be order-dependent about.
//!
//! These tests pin the three things `Instr::Movi` must do:
//!
//! * it is `Move` class, like `Instr::Move`;
//! * it **writes** its destination register and **reads nothing**;
//! * it is scored by the commutator like any other instruction: two literal
//!   moves to *different* registers commute, two to the *same* register do
//!   not, and the static filter clears the first and keeps the second.

use flux_holonomy::{
    commutator::{commutator_defect, is_candidate},
    footprint_of, Block, Class, Instr, Manifest, State,
};

fn manifest() -> Manifest {
    Manifest {
        conserved: vec![1],
        total: Some(10),
        fuel: Some(5),
        wind: Some(6),
        outputs: vec![3],
        memwindow: None,
    }
}

#[test]
fn a_literal_move_is_move_class() {
    assert_eq!(Instr::Movi { dst: 9, imm: 3 }.class(), Class::Move);
    assert_eq!(
        Instr::Movi { dst: 9, imm: 3 }.class(),
        Instr::Move { dst: 9, src: 8 }.class()
    );
}

#[test]
fn a_literal_move_writes_its_destination_and_reads_nothing() {
    let footprint = footprint_of(&[Instr::Movi { dst: 9, imm: 3 }]);
    assert_eq!(footprint.writes.len(), 1);
    assert!(footprint.writes.contains(&flux_holonomy::Foot::Register(9)));
    assert!(footprint.reads.is_empty());
}

#[test]
fn two_literal_moves_to_different_registers_commute() {
    let a = Block::new(0, vec![Instr::Movi { dst: 9, imm: 5 }]);
    let b = Block::new(1, vec![Instr::Movi { dst: 10, imm: 7 }]);

    // The static filter clears the pair: neither writes what the other reads.
    assert!(!is_candidate(
        &footprint_of(&a.instrs),
        &footprint_of(&b.instrs)
    ));

    let defect = commutator_defect(&manifest(), &State::new(), &a, &b, 64);
    assert_eq!(defect.magnitude(), 0, "distinct destinations must commute");
    assert!(defect.is_zero());
}

#[test]
fn two_literal_moves_to_the_same_register_do_not_commute() {
    let a = Block::new(0, vec![Instr::Movi { dst: 9, imm: 5 }]);
    let b = Block::new(1, vec![Instr::Movi { dst: 9, imm: 7 }]);

    // The static filter must keep the pair: it writes the same register.
    assert!(is_candidate(
        &footprint_of(&a.instrs),
        &footprint_of(&b.instrs)
    ));

    let defect = commutator_defect(&manifest(), &State::new(), &a, &b, 64);
    // The end states differ by exactly |7 - 5| in the scratch register 9.
    assert_eq!(
        defect.magnitude(),
        2,
        "the same destination is order-dependent"
    );
    assert_eq!(defect.fiber, 2);
}

#[test]
fn a_literal_move_and_a_register_move_to_the_same_destination_are_ordered() {
    // `A;B` leaves the register holding 7; `B;A` leaves it holding 5.
    let a = Block::new(0, vec![Instr::Movi { dst: 9, imm: 7 }]);
    let b = Block::new(1, vec![Instr::Move { dst: 9, src: 12 }]);
    let pre = State::new().with_reg(12, 5);

    let defect = commutator_defect(&manifest(), &pre, &a, &b, 64);
    assert_eq!(defect.magnitude(), 2);
}
