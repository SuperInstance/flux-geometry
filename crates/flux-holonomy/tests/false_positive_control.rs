//! `false_positive_control` — the test that stops the commutator from
//! measuring syntax.
//!
//! Two stores to **provably distinct constant addresses** cannot alias. The
//! static filter must clear them, and the replay must report a defect of
//! exactly zero. A commutator that reports anything here is measuring
//! something other than the program's meaning.

use flux_holonomy::{footprint_of, provably_commuting, Block, Instr, Manifest, State};

fn manifest() -> Manifest {
    Manifest {
        conserved: vec![1],
        total: Some(100),
        fuel: Some(5),
        wind: Some(6),
        outputs: vec![7],
        memwindow: None,
    }
}

fn control_pair() -> (Block, Block) {
    let a = Block::new(0, vec![Instr::StoreConst { addr: 4, value: 2 }]);
    let b = Block::new(1, vec![Instr::StoreConst { addr: 8, value: 3 }]);
    (a, b)
}

#[test]
fn the_static_filter_clears_the_provably_disjoint_pair() {
    let (a, b) = control_pair();
    let fa = footprint_of(&a.instrs);
    let fb = footprint_of(&b.instrs);
    assert!(
        provably_commuting(&fa, &fb),
        "two stores to distinct constant addresses must be cleared"
    );
}

#[test]
fn the_control_pair_has_a_zero_defect() {
    let m = manifest();
    let (a, b) = control_pair();
    let pre = State::new()
        .with_reg(1, 100)
        .with_reg(2, 11)
        .with_reg(3, 22);
    let defect = flux_holonomy::commutator::commutator_defect(&m, &pre, &a, &b, 64);
    assert!(
        defect.is_zero(),
        "the control pair must be silent, got {:?}",
        defect
    );
    assert_eq!(defect.magnitude(), 0);
}

#[test]
fn disjoint_register_writes_are_also_silent() {
    let m = manifest();
    let a = Block::new(0, vec![Instr::Move { dst: 2, src: 20 }]);
    let b = Block::new(1, vec![Instr::Move { dst: 3, src: 21 }]);
    let pre = State::new()
        .with_reg(1, 100)
        .with_reg(20, 5)
        .with_reg(21, 6);
    let fa = footprint_of(&a.instrs);
    let fb = footprint_of(&b.instrs);
    assert!(provably_commuting(&fa, &fb));
    let defect = flux_holonomy::commutator::commutator_defect(&m, &pre, &a, &b, 64);
    assert!(defect.is_zero(), "disjoint register writes must be silent");
}

#[test]
fn every_control_pair_in_the_corpus_is_silent() {
    let m = manifest();
    let pairs = vec![
        (
            Block::new(0, vec![Instr::StoreConst { addr: 4, value: 2 }]),
            Block::new(1, vec![Instr::StoreConst { addr: 8, value: 3 }]),
        ),
        (
            Block::new(0, vec![Instr::Move { dst: 2, src: 20 }]),
            Block::new(1, vec![Instr::Move { dst: 3, src: 21 }]),
        ),
        (
            Block::new(0, vec![Instr::StoreConst { addr: 16, value: 2 }]),
            Block::new(1, vec![Instr::StoreConst { addr: 32, value: 3 }]),
        ),
    ];
    for (a, b) in pairs {
        let pre = State::new()
            .with_reg(1, 100)
            .with_reg(20, 5)
            .with_reg(21, 6);
        let defect = flux_holonomy::commutator::commutator_defect(&m, &pre, &a, &b, 64);
        assert!(
            defect.is_zero(),
            "a control pair was not silent: {:?}",
            defect
        );
    }
}
