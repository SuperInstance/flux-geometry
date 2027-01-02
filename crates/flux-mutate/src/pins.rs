//! The pinned configuration of the corpus.
//!
//! Everything here is a **declaration**, not a default: the seed the corpus
//! is built from, how many programs it holds, the plan's five falsification
//! thresholds, and the pass mark that the geometric layer has to beat.
//!
//! These constants are committed **with the corpus's design**, before the
//! second corpus is implemented and before any number is measured. That is
//! the whole point of pinning them: a threshold that can be moved after the
//! measurement is not a threshold.
//!
//! See `CORPUS-DESIGN.md` for the design these constants belong to.

/// The corpus's seed.
///
/// A different seed gives a different corpus; the corpus's digest is pinned
/// alongside it.
pub const SEED: u64 = 0x5CA1_AB1E_0000_0002;

/// The number of programs per class, **per dialect**.
///
/// With four classes and two dialects this is the plan's 1,000-program
/// corpus: 500 per dialect, 250 per class across the two.
pub const PER_CLASS: usize = 125;

/// The plan's declared share of a class, across both dialects.
pub const PER_CLASS_TOTAL: usize = 250;

/// The plan's whole corpus.
pub const CORPUS_TOTAL: usize = 1_000;

/// §7.6.1 — the recall floor, at a threshold giving zero false positives on
/// the negatives.
pub const RECALL_FLOOR: f64 = 0.80;

/// §7.6.2 — the syntax-leakage ceiling: the share of control programs that
/// must stay silent.
pub const LEAKAGE_CEILING: f64 = 0.05;

/// §7.6.3 — the degeneracy ceiling: the share of C0/C2 pairs whose `H_coh`
/// may be identical.
pub const DEGENERACY_CEILING: f64 = 0.10;

/// §7.6.5 — the mean per-program time budget, in microseconds.
pub const PER_PROGRAM_BUDGET_US: f64 = 50.0;

/// The plan's threshold on `H_coh`.
///
/// The plan gives it no number; the strictest reading is taken, which is
/// zero: the sheaf's energy of a coherent program is zero, so any positive
/// energy is a violation.
pub const TAU0: i64 = 0;

/// The plan's five falsification thresholds, as one value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    /// The recall floor.
    pub recall_floor: f64,
    /// The syntax-leakage ceiling.
    pub leakage_ceiling: f64,
    /// The degeneracy ceiling.
    pub degeneracy_ceiling: f64,
    /// The per-program time budget, in microseconds.
    pub per_program_budget_us: f64,
    /// The threshold on `H_coh`.
    pub tau0: i64,
}

impl Thresholds {
    /// The thresholds as the plan states them.
    pub const fn new() -> Thresholds {
        Thresholds {
            recall_floor: RECALL_FLOOR,
            leakage_ceiling: LEAKAGE_CEILING,
            degeneracy_ceiling: DEGENERACY_CEILING,
            per_program_budget_us: PER_PROGRAM_BUDGET_US,
            tau0: TAU0,
        }
    }
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds::new()
    }
}

/// The thresholds as the plan states them.
pub const THRESHOLDS: Thresholds = Thresholds::new();

/// The pass mark that the geometric layer has to beat.
///
/// This is the point of the second edition of the corpus. The plan's own
/// thresholds say what "good enough" is; this one says what "better than a
/// proxy" is, and it is the one the first corpus's numbers could not be
/// checked against.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassMarks {
    /// The geometric layer's separation must be **strictly greater** than
    /// every baseline's separation at zero false positives.
    pub must_beat_every_baseline: bool,
    /// The geometric layer's leakage must not exceed any baseline's leakage.
    pub leakage_no_worse_than_any_baseline: bool,
}

impl PassMarks {
    /// The pass marks as they stand.
    pub const fn new() -> PassMarks {
        PassMarks {
            must_beat_every_baseline: true,
            leakage_no_worse_than_any_baseline: true,
        }
    }
}

impl Default for PassMarks {
    fn default() -> Self {
        PassMarks::new()
    }
}

/// The pass marks as they stand.
pub const PASS_MARKS: PassMarks = PassMarks::new();
