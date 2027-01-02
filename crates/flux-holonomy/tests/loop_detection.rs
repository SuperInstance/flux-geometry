//! `loop_detection` — a pi-closed window is found **iff** one exists.
//!
//! The reference is a brute-force scan over every pair of states; the
//! implementation must agree with it on both existence and the window it
//! picks. A hash-based closure test would pass neither: it makes "closed"
//! probabilistic and hides which coordinate failed.

use flux_holonomy::{find_pi_closed_window, holonomy_defect, pi, Manifest, State, Window};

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

/// The brute-force reference: every closed pair, shortest first.
fn reference_windows(states: &[State], manifest: &Manifest) -> Vec<Window> {
    let mut found = Vec::new();
    for i in 0..states.len() {
        for j in (i + 1)..states.len() {
            if pi(manifest, &states[i]) == pi(manifest, &states[j]) {
                found.push(Window { i, j });
            }
        }
    }
    found.sort_by_key(|w| (w.len(), w.i));
    found
}

fn trace_with_a_closed_window() -> Vec<State> {
    let m = manifest();
    let base = State::new()
        .with_reg(1, 10)
        .with_reg(5, 4)
        .with_reg(6, 2)
        .with_reg(3, 7);
    let states = vec![
        // Step 0: the starting state.
        base.clone(),
        // Step 1: the fiber moves, the quotient does not.
        base.clone().with_reg(9, 1),
        base.clone().with_reg(9, 2).with_reg(8, -1),
        // Step 3: the quotient changes (fuel drops).
        base.clone().with_reg(9, 3).with_reg(5, 3),
        // Step 4: back to the original quotient.
        base.clone().with_reg(9, 4).with_reg(8, 5),
    ];
    assert_eq!(pi(&m, &states[0]), pi(&m, &states[4]));
    states
}

fn trace_without_a_closed_window() -> Vec<State> {
    let m = manifest();
    let base = State::new()
        .with_reg(1, 10)
        .with_reg(5, 4)
        .with_reg(6, 2)
        .with_reg(3, 7);
    let states = vec![
        base.clone(),
        base.clone().with_reg(5, 3),
        base.clone().with_reg(5, 2),
        base.clone().with_reg(5, 1),
        base.clone().with_reg(5, 0),
    ];
    // No two states share a quotient here.
    assert!(reference_windows(&states, &m).is_empty());
    states
}

#[test]
fn a_closed_window_is_found_when_one_exists() {
    let m = manifest();
    let states = trace_with_a_closed_window();
    let reference = reference_windows(&states, &m);
    assert!(!reference.is_empty(), "the reference must find a window");
    let found = find_pi_closed_window(&states, &m).expect("a pi-closed window must be found");
    assert_eq!(
        found, reference[0],
        "the shortest window must be the one found"
    );
}

#[test]
fn no_window_is_found_when_none_exists() {
    let m = manifest();
    let states = trace_without_a_closed_window();
    assert_eq!(find_pi_closed_window(&states, &m), None);
}

#[test]
fn the_found_window_is_really_pi_closed() {
    let m = manifest();
    let states = trace_with_a_closed_window();
    let window = find_pi_closed_window(&states, &m).expect("a window must exist");
    assert_eq!(
        pi(&m, &states[window.i]),
        pi(&m, &states[window.j]),
        "the reported window must be pi-closed"
    );
}

#[test]
fn the_fiber_term_counts_differing_observable_memory_cells() {
    let mut m = manifest();
    m.memwindow = Some((10, 12));
    let start = State::new().with_reg(1, 10).with_mem(10, 1).with_mem(11, 2);
    let end = State::new().with_reg(1, 10).with_mem(10, 9).with_mem(11, 2);

    // The pair is deliberately **not** pi-closed: an observable cell moved, and
    // `pi` includes the window's contents, so the closure test rejects it.
    //
    // The observable-cell term of the holonomy magnitude is therefore zero on
    // every genuinely closed window -- by construction, not by accident -- so
    // it is exercised here, on a pair the magnitude is still defined for.
    assert_ne!(
        pi(&m, &start),
        pi(&m, &end),
        "a moved observable cell must break pi-closure"
    );
    let defect = holonomy_defect(&m, &[start.clone(), end.clone()], Window { i: 0, j: 1 });
    assert_eq!(
        defect.fiber, 1,
        "the differing observable cell must be counted in the fiber term"
    );
}

#[test]
fn the_holonomy_of_a_closed_window_measures_the_fiber() {
    let m = manifest();
    let states = trace_with_a_closed_window();
    let window = find_pi_closed_window(&states, &m).expect("a window must exist");
    let defect = holonomy_defect(&m, &states, window);
    // The quotient coordinates of a closed window do not move.
    for coordinate in &defect.coordinates {
        assert_eq!(
            coordinate.delta, 0,
            "coordinate {} moved in a pi-closed window",
            coordinate.name
        );
    }
    // The fiber did move: the scratch registers differ.
    assert!(
        defect.fiber > 0,
        "the holonomy must measure the fiber movement, got {}",
        defect.fiber
    );
    // The fiber term is exactly the L1 distance over the scratch registers,
    // computed here independently of the crate.
    let mut expected: i64 = 0;
    for r in m.scratch_registers() {
        expected += (states[window.j].reg(r) as i64 - states[window.i].reg(r) as i64).abs();
    }
    assert_eq!(defect.fiber, expected);
}
