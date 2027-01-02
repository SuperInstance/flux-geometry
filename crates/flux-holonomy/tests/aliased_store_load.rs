//! `aliased_store_load` — the aliased store/load diamond.
//!
//! ```text
//! A:  STORE [R10], R1        # mem[R10] <- R1
//! B:  LOAD  R3, [R10]        # R3     <- mem[R10]
//! ```
//!
//! The static filter must **refuse** to clear them (both touch memory through
//! the same base register), and the replay must show a non-zero defect in the
//! output coordinate: `A;B` gives `R3 = R1`, `B;A` gives `R3 = R1_old`.

use flux_holonomy::{footprint_of, provably_commuting, Block, Instr, Manifest, State};

fn manifest() -> Manifest {
    Manifest {
        conserved: vec![1],
        total: Some(100),
        fuel: Some(5),
        wind: Some(6),
        outputs: vec![3],
        memwindow: None,
    }
}

fn blocks() -> (Block, Block) {
    let a = Block::new(0, vec![Instr::Store { base: 10, value: 1 }]);
    let b = Block::new(1, vec![Instr::Load { dst: 3, base: 10 }]);
    (a, b)
}

#[test]
fn the_static_filter_refuses_to_clear_the_aliased_pair() {
    let (a, b) = blocks();
    let fa = footprint_of(&a.instrs);
    let fb = footprint_of(&b.instrs);
    assert!(
        !provably_commuting(&fa, &fb),
        "the aliased pair must not be cleared: both blocks touch memory through R10"
    );
}

#[test]
fn the_aliased_diamond_has_a_non_zero_defect() {
    let m = manifest();
    let (a, b) = blocks();
    let pre = State::new()
        .with_reg(1, 42)
        .with_reg(10, 100)
        .with_reg(3, 7)
        .with_mem(100, 5);

    let defect = flux_holonomy::commutator::commutator_defect(&m, &pre, &a, &b, 64);
    assert!(!defect.is_zero(), "the aliased diamond must not be silent");
    assert!(
        defect.magnitude() > 0,
        "the defect magnitude must be positive, got {}",
        defect.magnitude()
    );
    // The disagreement is in the output coordinate: R3 is 42 in A;B and 5 in
    // B;A.
    assert_eq!(
        defect.coordinate("O[0]"),
        Some(37),
        "the output coordinate must carry the whole disagreement"
    );
}

#[test]
fn the_two_orders_really_do_differ() {
    let (a, b) = blocks();
    let pre = State::new()
        .with_reg(1, 42)
        .with_reg(10, 100)
        .with_mem(100, 5);
    let outcome = flux_holonomy::replay_pair(&pre, &a, &b, 64);
    assert_eq!(outcome.a_then_b.reg(3), 42);
    assert_eq!(outcome.b_then_a.reg(3), 5);
}
