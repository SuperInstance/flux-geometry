//! Pi-closed window detection and the holonomy magnitude.
//!
//! A trace window `[i, j)` is **pi-closed** iff `pi(s_i) = pi(s_j)` — integer
//! equality on all four quotient coordinates. Closure is decided by `pi`
//! itself and never by a hash, because a hash makes "closed" probabilistic
//! and hides which coordinate failed.
//!
//! The holonomy of a closed window is the movement of the **fiber**:
//!
//! ```text
//! ||H(gamma)|| = sum_{r in scratch} |R_j[r] - R_i[r]|   (L1 over scratch registers)
//!              + |{ a in memwindow : mem_j[a] != mem_i[a] }|
//!              + delta_clock
//! ```

use crate::defect::{CoordinateDelta, Defect};
use crate::quotient::{pi, Manifest};
use crate::State;

/// A pi-closed window of a trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// The index of the window's first state.
    pub i: usize,
    /// The index of the window's last state.
    pub j: usize,
}

impl Window {
    /// The number of steps in the window.
    pub fn len(&self) -> usize {
        self.j.saturating_sub(self.i)
    }

    /// Whether the window is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The shortest pi-closed window in a trace, if one exists.
///
/// The shortest window is the most informative one: a closed window inside a
/// closed window means the outer one is not the first return to the quotient.
/// When several windows have the same length the earliest is returned, so the
/// answer is deterministic.
pub fn find_pi_closed_window(states: &[State], manifest: &Manifest) -> Option<Window> {
    let mut best: Option<Window> = None;
    for j in 1..states.len() {
        let quotient = pi(manifest, &states[j]);
        for i in (0..j).rev() {
            if pi(manifest, &states[i]) == quotient {
                let candidate = Window { i, j };
                let better = match best {
                    None => true,
                    Some(current) => candidate.len() < current.len(),
                };
                if better {
                    best = Some(candidate);
                }
                break;
            }
        }
    }
    best
}

/// The holonomy defect of a window: the fiber movement between its endpoints.
///
/// The quotient coordinates are reported as signed deltas (`s_j - s_i`); they
/// are zero for a pi-closed window, and the magnitude that the plan defines
/// is the **fiber term** alone.
///
/// **The observable-cell term is zero on every genuinely closed window, by
/// construction.** `pi` includes the contents of the declared memory window,
/// so two states that share a quotient share those contents, and the term
/// cannot fire on a closed window. It is exercised on a deliberately
/// *non*-closed pair instead, where the magnitude is still defined.
///
/// The function does not require its window to be closed: it measures the
/// movement between two states, and it is the caller's job to say whether that
/// movement is a holonomy (a closed window) or just a difference.
pub fn holonomy_defect(manifest: &Manifest, states: &[State], window: Window) -> Defect {
    let start = &states[window.i];
    let end = &states[window.j];
    let q1 = pi(manifest, start);
    let q2 = pi(manifest, end);
    let mut defect = Defect::zero();
    defect
        .coordinates
        .push(CoordinateDelta::new("T", q2.t as i64 - q1.t as i64));
    defect
        .coordinates
        .push(CoordinateDelta::new("F", coord_delta(q2.f, q1.f)));
    defect
        .coordinates
        .push(CoordinateDelta::new("W", coord_delta(q2.w, q1.w)));
    let o_len = q1.o.len().min(q2.o.len());
    for index in 0..o_len {
        defect.coordinates.push(CoordinateDelta::new(
            &format!("O[{index}]"),
            q2.o[index] as i64 - q1.o[index] as i64,
        ));
    }
    let mut fiber: i64 = 0;
    for r in manifest.scratch_registers() {
        fiber += (end.reg(r) as i64 - start.reg(r) as i64).abs();
    }
    if let Some((lo, hi)) = manifest.memwindow {
        for address in lo..hi {
            if start.mem(address) != end.mem(address) {
                fiber += 1;
            }
        }
    }
    fiber += (end.clock as i64 - start.clock as i64).abs();
    defect.fiber = fiber;
    defect.fp_differences = fp_differences(start, end);
    defect
}

fn coord_delta(a: Option<i32>, b: Option<i32>) -> i64 {
    match (a, b) {
        (Some(x), Some(y)) => x as i64 - y as i64,
        _ => 0,
    }
}

fn fp_differences(a: &State, b: &State) -> usize {
    let mut count = 0;
    for (register, value) in &a.fp {
        match b.fp.get(register) {
            Some(other) if other.to_bits() == value.to_bits() => {}
            _ => count += 1,
        }
    }
    for register in b.fp.keys() {
        if !a.fp.contains_key(register) {
            count += 1;
        }
    }
    count
}
