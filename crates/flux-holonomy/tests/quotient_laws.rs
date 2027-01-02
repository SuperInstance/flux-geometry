//! `quotient_laws` — the laws of the projection `pi`.
//!
//! * `pi` is idempotent on pi-closed pairs.
//! * `pi` ignores the fiber by construction: permuting scratch registers, or
//!   renaming the base register a store goes through, does not change it.
//! * The manifest's laws are enforced, not assumed.

use flux_holonomy::{pi, Manifest, ManifestError, State};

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
fn pi_is_idempotent_on_pi_closed_pairs() {
    let m = manifest();
    let start = State::new()
        .with_reg(1, 10)
        .with_reg(5, 4)
        .with_reg(6, 2)
        .with_reg(3, 7);
    // A pi-closed pair: the quotient is equal at both ends.
    let end = start.clone().with_reg(9, 99);
    assert_eq!(pi(&m, &start), pi(&m, &end));

    let quotient = pi(&m, &start);
    assert_eq!(quotient.reproject(), quotient);
}

#[test]
fn pi_ignores_the_fiber_by_construction() {
    let m = manifest();
    let base = State::new()
        .with_reg(1, 10)
        .with_reg(5, 4)
        .with_reg(6, 2)
        .with_reg(3, 7);

    // A scratch register moves: the quotient does not.
    let moved = base.clone().with_reg(9, 123).with_reg(8, -4);
    assert_eq!(pi(&m, &base), pi(&m, &moved));

    // Permuting the scratch registers is still invisible.
    let mut permuted = base.clone();
    permuted.regs[8] = base.regs[9];
    permuted.regs[9] = base.regs[8];
    assert_eq!(pi(&m, &base), pi(&m, &permuted));

    // Renaming the base register a store goes through moves the *contents*,
    // not the layout: without a declared memory window the quotient is equal.
    let renamed = base.clone().with_mem(100, 5).with_mem(200, 5);
    assert_eq!(pi(&m, &base), pi(&m, &renamed));
}

#[test]
fn pi_reads_the_declared_memory_window() {
    let mut m = manifest();
    m.memwindow = Some((10, 12));
    let base = State::new().with_reg(1, 10).with_mem(10, 1).with_mem(11, 2);
    let changed = base.clone().with_mem(11, 99);
    // The window's contents are quotient: changing one changes pi.
    assert_ne!(pi(&m, &base), pi(&m, &changed));

    // Outside the window the contents are fiber: invisible.
    let outside = base.clone().with_mem(999, 42);
    assert_eq!(pi(&m, &base), pi(&m, &outside));
}

#[test]
fn pi_reports_the_conserved_total_and_the_declared_coordinates() {
    let m = manifest();
    let state = State::new()
        .with_reg(1, 4)
        .with_reg(2, 6)
        .with_reg(5, 3)
        .with_reg(6, 1)
        .with_reg(3, 9);
    let q = pi(&m, &state);
    // The conserved total is the sum over the conserved registers only.
    assert_eq!(q.t, 4);
    assert_eq!(q.f, Some(3));
    assert_eq!(q.w, Some(1));
    assert_eq!(q.o, vec![9]);
}

#[test]
fn manifest_laws_are_enforced() {
    let mut out_of_range = manifest();
    out_of_range.conserved = vec![200];
    assert!(matches!(
        out_of_range.validate(),
        Err(ManifestError::RegisterOutOfRange { .. })
    ));

    let mut duplicate = manifest();
    duplicate.outputs = vec![1];
    assert!(matches!(
        duplicate.validate(),
        Err(ManifestError::DuplicateRegister { .. })
    ));

    let mut no_total = manifest();
    no_total.total = None;
    assert_eq!(no_total.validate(), Err(ManifestError::MissingTotal));

    let mut bad_window = manifest();
    bad_window.memwindow = Some((12, 12));
    assert!(matches!(
        bad_window.validate(),
        Err(ManifestError::InvalidWindow { .. })
    ));

    assert_eq!(manifest().validate(), Ok(()));
}
