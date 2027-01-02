//! `fuel_branch` — the fuel-decrement / branch diamond.
//!
//! ```text
//! A:  DEC  R5                # fuel
//! B:  JNZ  R5, loop          # branch on fuel
//! ```
//!
//! Order matters: with `A;B` the branch is taken on the **decremented** fuel
//! and the loop exits one iteration earlier; with `B;A` the branch is taken on
//! the old fuel and the decrement never runs. The defect is therefore exactly
//! 1 in the fuel coordinate — the ideal calibration signal: *if the evaluator
//! cannot see a defect of exactly 1, it cannot see anything.*

use flux_holonomy::{Block, Instr, Manifest, State};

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

fn blocks() -> (Block, Block) {
    let a = Block::new(0, vec![Instr::Dec { dst: 5 }]);
    // The branch target is outside the pair: taking it leaves the block.
    let b = Block::new(
        1,
        vec![Instr::Branch {
            cond: 5,
            target: 100,
        }],
    );
    (a, b)
}

#[test]
fn the_fuel_diamond_has_a_defect_of_exactly_one_in_the_fuel_coordinate() {
    let m = manifest();
    let (a, b) = blocks();
    let pre = State::new()
        .with_reg(1, 100)
        .with_reg(5, 1)
        .with_reg(6, 0)
        .with_reg(7, 0);

    let defect = flux_holonomy::commutator::commutator_defect(&m, &pre, &a, &b, 64);
    assert!(
        !defect.is_zero(),
        "the fuel/branch diamond must not be silent"
    );
    assert_eq!(
        defect.coordinate("F"),
        Some(1),
        "the fuel coordinate must differ by exactly 1"
    );
}

#[test]
fn the_defect_magnitude_is_exactly_one() {
    let m = manifest();
    let (a, b) = blocks();
    let pre = State::new().with_reg(1, 100).with_reg(5, 1);
    let defect = flux_holonomy::commutator::commutator_defect(&m, &pre, &a, &b, 64);
    assert_eq!(
        defect.magnitude(),
        1,
        "a unit defect must have magnitude 1, not 1 plus incidental fiber"
    );
}

#[test]
fn the_two_orders_really_do_differ() {
    let (a, b) = blocks();
    let pre = State::new().with_reg(1, 100).with_reg(5, 1);
    let outcome = flux_holonomy::replay_pair(&pre, &a, &b, 64);
    // A;B: the decrement runs, so the fuel is exhausted.
    assert_eq!(outcome.a_then_b.reg(5), 0);
    // B;A: the branch is taken on the old fuel and leaves the pair, so the
    // decrement never runs.
    assert_eq!(outcome.b_then_a.reg(5), 1);
}
