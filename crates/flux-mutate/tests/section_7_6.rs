//! `section_7_6` — the five falsification numbers.
//!
//! The plan's §7.6 is the kill test for the whole geometric layer:
//!
//! > Declare the geometric layer decorative, and Step 1 failed, if ANY of
//! > these hold:
//! >
//! > 1. **Separation:** at a threshold giving **zero** false positives on
//! >    C0 ∪ C3 (500 programs), recall on C1 ∪ C2 (500 programs) is **< 0.80**.
//! > 2. **Syntax leakage:** **> 5%** of C3 control programs produce a
//! >    non-zero defect or `H_coh` above `tau0`.
//! > 3. **Degeneracy:** `H_coh` is **identical** for a C0 program and its C2
//! >    mutant in **> 10%** of pairs.
//! > 4. **Dialect fragility:** separation holds in one dialect and fails in
//! >    the other.
//! > 5. **Performance:** mean per-program time **> 50 us** on the reference
//! >    corpus at `opt-level=2`.
//!
//! ## What is pinned, and when
//!
//! The seed, the corpus size and the four thresholds are **constants in this
//! file**, and they were committed *before* the numbers were measured. The
//! corpus is not tuned to pass: if any of the five fires, the honest
//! outcome is that the geometric layer is decorative and Step 1 failed.
//!
//! ## How a program is scored
//!
//! Two instruments, one number:
//!
//! * `flux-holonomy`'s **commutator**: the largest `||[A,B]||` over the
//!   adjacent pairs the static filter did **not** clear. The choice of pair
//!   is made by the filter, never by the label — otherwise the number would
//!   be measuring the corpus.
//! * `flux-exec-sheaf`'s **energy**: the integer Dirichlet energy
//!   `H_coh`, which charges the declared invariant at the halt.
//!
//! The score of a program is the **larger** of the two. Both are
//! non-negative integers and both are zero exactly when nothing was found,
//! so the larger of the two is zero exactly when the program is silent, and
//! it is monotone in both. The plan's separation number needs one threshold
//! over the negatives and the positives alike, and this is it.
//!
//! `tau0` is the plan's threshold on `H_coh`, and the plan does not give
//! it a number. It is taken to be **zero**: the sheaf energy of a coherent
//! program is zero, so any positive energy is a violation. That is the
//! strictest reading, and it is the one used here.

mod harness;

use flux_mutate::pins::{PER_CLASS, SEED};
use flux_mutate::{build, Class, Dialect, Program};
use harness::score::{score, Score};
use std::time::Instant;

/// The instruction limit for a run.
pub const LIMIT: usize = 256;

/// The plan's recall floor (§7.6.1).
pub const RECALL_FLOOR: f64 = 0.80;

/// The plan's leakage ceiling (§7.6.2).
pub const LEAKAGE_CEILING: f64 = 0.05;

/// The plan's degeneracy ceiling (§7.6.3).
pub const DEGENERACY_CEILING: f64 = 0.10;

/// The plan's per-program time budget, in microseconds (§7.6.5).
pub const PER_PROGRAM_BUDGET_US: f64 = 50.0;

/// One scored program.
struct Scored {
    program: Program,
    score: Score,
    /// The full per-program cost: decode, interpret, and score.
    elapsed_us: f64,
    /// The scoring cost alone: the part that maps onto the plan's budget.
    score_us: f64,
}

/// The separation of one dialect: the threshold that gives zero false
/// positives, and the recall it buys.
struct Separation {
    threshold: i64,
    recall: f64,
    detected: usize,
    total: usize,
}

/// The separation, computed over a set of programs.
fn separation(negatives: &[&Scored], positives: &[&Scored]) -> Separation {
    // The threshold is the smallest integer that leaves no negative above
    // it: one past the largest negative score.
    let threshold = negatives
        .iter()
        .map(|entry| entry.score.combined())
        .max()
        .unwrap_or(0)
        + 1;
    let detected = positives
        .iter()
        .filter(|entry| entry.score.combined() >= threshold)
        .count();
    Separation {
        threshold,
        recall: if positives.is_empty() {
            0.0
        } else {
            detected as f64 / positives.len() as f64
        },
        detected,
        total: positives.len(),
    }
}

/// Score every program in the corpus.
fn score_corpus() -> Vec<Scored> {
    let corpus = build(SEED, PER_CLASS);
    let mut scored = Vec::with_capacity(corpus.programs.len());
    for program in &corpus.programs {
        // The end-to-end cost: decode, interpret, and score.
        let start = Instant::now();
        let value = score(program.dialect, &program.bytes, LIMIT)
            .unwrap_or_else(|error| panic!("the corpus program does not score: {error:?}"));
        let elapsed_us = start.elapsed().as_secs_f64() * 1e6;

        // The instruments alone: the part the plan's budget is about.
        let decoded = harness::decode(program.dialect, &program.bytes).expect("decodes");
        let trace = harness::run(&decoded, LIMIT);
        let start = Instant::now();
        let again = harness::score::score_decoded(&decoded, &trace)
            .unwrap_or_else(|error| panic!("the corpus program does not score: {error:?}"));
        let score_us = start.elapsed().as_secs_f64() * 1e6;
        assert_eq!(value, again, "the scoring is not deterministic");

        scored.push(Scored {
            program: program.clone(),
            score: value,
            elapsed_us,
            score_us,
        });
    }
    scored
}

#[test]
fn the_labels_sound_before_the_numbers_are_read() {
    // A separation number measured on a corpus whose labels the independent
    // harness disagrees with is a number about nothing. The precondition is
    // checked here, in the same test binary as the measurement, so the two
    // cannot drift apart.
    let corpus = build(SEED, PER_CLASS);
    let mut disagreements = Vec::new();
    for program in &corpus.programs {
        let label = harness::label(program.dialect, &program.bytes, LIMIT)
            .expect("the harness decodes every program in the corpus");
        if label.order_dependent != (program.class == Class::OrderDependent) {
            disagreements.push(format!(
                "{:?}/{:?}: order dependence",
                program.dialect, program.class
            ));
        }
        if label.ever_broken != (program.class == Class::BrokenInvariant) {
            disagreements.push(format!(
                "{:?}/{:?}: the conserved invariant",
                program.dialect, program.class
            ));
        }
    }
    assert!(
        disagreements.is_empty(),
        "the independent harness disagrees with the corpus labels on {} programs",
        disagreements.len()
    );
}

#[test]
fn the_five_falsification_numbers() {
    // Every number is measured and printed **before** any gate is judged,
    // so a run that fires one gate still reports the other four. A corpus
    // that can only report the first failure is a corpus that hides
    // evidence.
    let mut failures: Vec<String> = Vec::new();
    let scored = score_corpus();

    let negatives: Vec<&Scored> = scored
        .iter()
        .filter(|entry| {
            entry.program.class == Class::Clean || entry.program.class == Class::Control
        })
        .collect();
    let positives: Vec<&Scored> = scored
        .iter()
        .filter(|entry| {
            entry.program.class == Class::OrderDependent
                || entry.program.class == Class::BrokenInvariant
        })
        .collect();
    assert_eq!(negatives.len(), 500, "the plan's 500 negative programs");
    assert_eq!(positives.len(), 500, "the plan's 500 positive programs");

    // ---- 1. separation -------------------------------------------------
    let overall = separation(&negatives, &positives);
    println!(
        "[1] separation: threshold {} (zero false positives on 500 negatives), \
         recall {}/{} = {:.3} on the positives (floor {:.2})",
        overall.threshold, overall.detected, overall.total, overall.recall, RECALL_FLOOR
    );
    // The breakdown, because a recall is only meaningful if you know which
    // instrument found what.
    let c1_by_commutator = positives
        .iter()
        .filter(|entry| entry.program.class == Class::OrderDependent && entry.score.defect > 0)
        .count();
    let c2_by_sheaf = positives
        .iter()
        .filter(|entry| entry.program.class == Class::BrokenInvariant && entry.score.h_coh > 0)
        .count();
    let c2_total = positives
        .iter()
        .filter(|entry| entry.program.class == Class::BrokenInvariant)
        .count();
    let c1_total = positives
        .iter()
        .filter(|entry| entry.program.class == Class::OrderDependent)
        .count();
    println!(
        "    C1 caught by the commutator: {}/{}; C2 caught by the sheaf: {}/{}",
        c1_by_commutator, c1_total, c2_by_sheaf, c2_total
    );
    if overall.recall < RECALL_FLOOR {
        failures.push(format!(
            "§7.6.1 FIRES: the recall is {:.3}, below the floor of {:.2}",
            overall.recall, RECALL_FLOOR
        ));
    }

    // ---- 2. syntax leakage --------------------------------------------
    let controls: Vec<&Scored> = scored
        .iter()
        .filter(|entry| entry.program.class == Class::Control)
        .collect();
    let leaking = controls
        .iter()
        .filter(|entry| entry.score.defect > 0 || entry.score.h_coh > 0)
        .count();
    let leakage = leaking as f64 / controls.len() as f64;
    println!(
        "[2] syntax leakage: {}/{} control programs produce a non-zero defect \
         or an H_coh above tau0 = 0, so {:.4} (ceiling {:.2})",
        leaking,
        controls.len(),
        leakage,
        LEAKAGE_CEILING
    );
    if leakage > LEAKAGE_CEILING {
        failures.push(format!(
            "§7.6.2 FIRES: the leakage is {:.4}, above the ceiling of {:.2}",
            leakage, LEAKAGE_CEILING
        ));
    }

    // ---- 3. degeneracy -------------------------------------------------
    let mut pairs = 0usize;
    let mut identical = 0usize;
    for clean in scored
        .iter()
        .filter(|entry| entry.program.class == Class::Clean)
    {
        let broken = scored.iter().find(|entry| {
            entry.program.class == Class::BrokenInvariant
                && entry.program.dialect == clean.program.dialect
                && entry.program.family == clean.program.family
                && entry.program.index == clean.program.index
        });
        let Some(broken) = broken else {
            continue;
        };
        pairs += 1;
        if clean.score.h_coh == broken.score.h_coh {
            identical += 1;
        }
    }
    let degeneracy = identical as f64 / pairs.max(1) as f64;
    println!(
        "[3] degeneracy: {}/{} C0/C2 pairs have identical H_coh, so {:.4} \
         (ceiling {:.2})",
        identical, pairs, degeneracy, DEGENERACY_CEILING
    );
    if degeneracy > DEGENERACY_CEILING {
        failures.push(format!(
            "§7.6.3 FIRES: the degeneracy is {:.4}, above the ceiling of {:.2}",
            degeneracy, DEGENERACY_CEILING
        ));
    }

    // ---- 4. dialect fragility ------------------------------------------
    let mut per_dialect = Vec::new();
    for dialect in Dialect::ALL {
        let dialect_negatives: Vec<&Scored> = negatives
            .iter()
            .filter(|entry| entry.program.dialect == dialect)
            .copied()
            .collect();
        let dialect_positives: Vec<&Scored> = positives
            .iter()
            .filter(|entry| entry.program.dialect == dialect)
            .copied()
            .collect();
        let result = separation(&dialect_negatives, &dialect_positives);
        println!(
            "[4] dialect {:?}: threshold {}, recall {}/{} = {:.3} ({} in the other)",
            dialect,
            result.threshold,
            result.detected,
            result.total,
            result.recall,
            if result.recall >= RECALL_FLOOR {
                "passes"
            } else {
                "FAILS"
            }
        );
        per_dialect.push(result);
    }
    let passes: Vec<bool> = per_dialect
        .iter()
        .map(|result| result.recall >= RECALL_FLOOR)
        .collect();
    if passes[0] != passes[1] {
        failures.push(
            "§7.6.4 FIRES: separation holds in one dialect and fails in the other".to_string(),
        );
    }

    // ---- 5. performance ------------------------------------------------
    let total_us: f64 = scored.iter().map(|entry| entry.elapsed_us).sum();
    let mean_us = total_us / scored.len() as f64;
    let worst_us = scored
        .iter()
        .map(|entry| entry.elapsed_us)
        .fold(0.0f64, |worst, value| worst.max(value));
    let mean_score_us: f64 =
        scored.iter().map(|entry| entry.score_us).sum::<f64>() / scored.len() as f64;
    println!(
        "[5] performance: mean {:.3} us per program end to end (decode, \
         interpret, score) over {} programs, worst {:.3} us; the scoring \
         alone averages {:.3} us (budget {:.1} us, opt-level=2)",
        mean_us,
        scored.len(),
        worst_us,
        mean_score_us,
        PER_PROGRAM_BUDGET_US
    );
    // The gate is asserted on the **end-to-end** cost, which is the larger
    // of the two and therefore the strict reading of the plan's budget.
    if mean_us > PER_PROGRAM_BUDGET_US {
        failures.push(format!(
            "§7.6.5 FIRES: the mean per-program time is {:.3} us, above the \
             budget of {:.1} us",
            mean_us, PER_PROGRAM_BUDGET_US
        ));
    }

    // The degeneracy number restricted to the breaks that are still broken
    // at the halt — the plan's own §1.3 worry, which is not the same
    // question as the plan's §7.6.3.
    let mut restricted_pairs = 0usize;
    let mut restricted_identical = 0usize;
    for clean in scored
        .iter()
        .filter(|entry| entry.program.class == Class::Clean)
    {
        let Some(broken) = scored.iter().find(|entry| {
            entry.program.class == Class::BrokenInvariant
                && entry.program.dialect == clean.program.dialect
                && entry.program.family == clean.program.family
                && entry.program.index == clean.program.index
        }) else {
            continue;
        };
        if broken.program.variant != flux_mutate::Variant::InvariantBreak {
            continue;
        }
        restricted_pairs += 1;
        if clean.score.h_coh == broken.score.h_coh {
            restricted_identical += 1;
        }
    }
    let restricted_degeneracy = restricted_identical as f64 / restricted_pairs.max(1) as f64;
    println!(
        "    restricted to the breaks still broken at the halt: {}/{} pairs \
         identical, so {:.4}",
        restricted_identical, restricted_pairs, restricted_degeneracy
    );

    if failures.is_empty() {
        println!("all five §7.6 gates hold on this corpus");
    } else {
        println!(
            "{} of the five §7.6 gates FIRE on this corpus:",
            failures.len()
        );
        for failure in &failures {
            println!("  {}", failure);
        }
    }
    assert!(
        failures.is_empty(),
        "{} of the five §7.6 gates fire:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
