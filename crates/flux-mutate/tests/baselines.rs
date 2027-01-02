//! `baselines` — the bar the geometric layer has to beat.
//!
//! A corpus is only a test if **no proxy can solve it**. The second corpus
//! was built for that reason, and this suite is where the claim is checked:
//! the same corpus, the same threshold rule, the same scores.
//!
//! ## The methods
//!
//! * `load-or-sum` — **Claude Code's detector, verbatim** (it is
//!   reproduced in `tests/dumb_baseline.rs` with the same code and the same
//!   name). It flags a program that contains a LOAD, or whose first two
//!   immediates do not sum to 20. On the **first** corpus it scored 500/500
//!   with zero false positives, which is why the corpus was rebuilt.
//! * `touches-memory` — the number of LOAD and STORE instructions.
//! * `opcode-outlier` — 1 if the program's opcode sequence is not one of
//!   the corpus's common sequences, else 0.
//! * `length-outlier` — the absolute difference between the instruction
//!   count and the corpus's modal instruction count.
//! * `conserved-deviation` — the number of writes to a conserved register
//!   whose value is not the declared one.
//!
//! Every one of them reads **only the bytes**. None of them sees a class.
//!
//! ## The threshold rule
//!
//! Each method's threshold is one past the largest score among the
//! negatives (C0 ∪ C3), so it gives zero false positives, and the recall is
//! read at that threshold. The **leakage** of every method is also read at
//! the *geometric layer's* threshold, so that the leakage comparison is at
//! one operating point rather than at each method's own.
//!
//! ## The pass mark
//!
//! The geometric layer's separation must be **strictly greater** than every
//! baseline's separation, and its leakage must not exceed any baseline's.
//!
//! ## The plain-testing comparator
//!
//! `plain-testing` is measured on the same corpus and reported
//! **separately**, because a tie between the geometric layer and plain
//! testing means the geometry has found the same things as running the
//! program — which is a finding about the corpus, not a threshold to be
//! met. It runs the program once per adjacent pair, with the pair swapped,
//! and compares the final outputs; and it checks the conserved total at the
//! halt.

mod harness;

use flux_mutate::pins::{PER_CLASS, SEED};
use flux_mutate::{build, Class, Variant};
use harness::decoder::HInstr;
use harness::machine;
use harness::score::score;
use std::collections::BTreeMap;
use std::time::Instant;

/// The instruction limit for a run.
const LIMIT: usize = 256;

/// The declared value of every conserved register.
///
/// The declaration is the corpus's, and it is public: a baseline is allowed
/// to know what the invariant is, exactly as the instruments are.
const CONSERVED_VALUES: [(u8, i32); 4] = [(1, 10), (2, 10), (0, 0), (4, 0)];
/// The declared conserved total.
const CONSERVED_TOTAL: i64 = 20;
/// The declared output register.
const OUTPUT: u8 = 3;

/// The opcode name of an instruction, ignoring its operands.
fn opcode_of(instruction: HInstr) -> &'static str {
    match instruction {
        HInstr::Nop => "Nop",
        HInstr::Halt => "Halt",
        HInstr::Mov { .. } => "Mov",
        HInstr::Movi { .. } => "Movi",
        HInstr::Dec { .. } => "Dec",
        HInstr::Load { .. } => "Load",
        HInstr::Store { .. } => "Store",
        HInstr::Jnz { .. } => "Jnz",
    }
}

/// The opcode sequence of a program.
fn opcode_shape(instrs: &[HInstr]) -> String {
    instrs
        .iter()
        .map(|instruction| opcode_of(*instruction))
        .collect::<Vec<&str>>()
        .join(",")
}

/// **Claude Code's detector, verbatim.**
///
/// It flags a program that contains a LOAD, or whose first two immediates
/// do not sum to 20. On the first corpus it got 500/500 with zero false
/// positives; the second corpus exists because of that number.
fn load_or_sum(instrs: &[HInstr]) -> i64 {
    let has_load = instrs.iter().any(|i| matches!(i, HInstr::Load { .. }));
    let sum: i32 = instrs
        .iter()
        .take(2)
        .map(|i| {
            if let HInstr::Movi { imm, .. } = i {
                *imm
            } else {
                0
            }
        })
        .sum();
    if has_load || sum != 20 {
        1
    } else {
        0
    }
}

/// The number of memory instructions.
fn touches_memory(instrs: &[HInstr]) -> i64 {
    instrs
        .iter()
        .filter(|i| matches!(i, HInstr::Load { .. } | HInstr::Store { .. }))
        .count() as i64
}

/// The number of writes to a conserved register that do not carry its
/// declared value.
fn conserved_deviation(instrs: &[HInstr]) -> i64 {
    let mut count = 0i64;
    for instruction in instrs {
        if let HInstr::Movi { dst, imm } = *instruction {
            if let Some((_, declared)) = CONSERVED_VALUES.iter().find(|(r, _)| *r == dst) {
                if imm != *declared {
                    count += 1;
                }
            }
        }
    }
    count
}

/// The plain-testing comparator.
///
/// Run the program; check the conserved total at the halt; swap each
/// adjacent pair, run it again, and compare the final outputs. No sheaf,
/// no commutator, no projection, no filter.
fn plain_testing(decoded: &harness::Decoded, trace: &harness::Trace) -> i64 {
    let mut score = 0i64;
    let total: i64 = CONSERVED_VALUES
        .iter()
        .map(|(register, _)| trace.final_state.reg(*register) as i64)
        .sum();
    if total != CONSERVED_TOTAL {
        score += 1;
    }
    for index in 0..decoded.instrs.len().saturating_sub(1) {
        if matches!(decoded.instrs[index], HInstr::Halt)
            || matches!(decoded.instrs[index + 1], HInstr::Halt)
        {
            continue;
        }
        let mut swapped = decoded.clone();
        swapped.instrs.swap(index, index + 1);
        let other = machine::run(&swapped, LIMIT);
        if other.final_state.reg(OUTPUT) != trace.final_state.reg(OUTPUT) {
            score += 1;
        }
    }
    score
}

/// One method's scores over the whole corpus.
struct Method {
    /// The method's name.
    name: &'static str,
    /// The score per program, in corpus order.
    scores: Vec<i64>,
}

/// The separation of a method: the threshold that gives zero false
/// positives, and the recall it buys.
struct Separation {
    threshold: i64,
    recall: f64,
    detected: usize,
    total: usize,
}

fn separation(negatives: &[i64], positives: &[i64]) -> Separation {
    let threshold = negatives.iter().copied().max().unwrap_or(0) + 1;
    let detected = positives
        .iter()
        .filter(|score| **score >= threshold)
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

#[test]
fn the_geometric_layer_beats_every_baseline() {
    let corpus = build(SEED, PER_CLASS);

    // The corpus-wide statistics two baselines need. They are computed from
    // the bytes and never from a class.
    let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
    let mut lengths: BTreeMap<usize, usize> = BTreeMap::new();
    let decoded_all: Vec<harness::Decoded> = corpus
        .programs
        .iter()
        .map(|program| {
            harness::decode(program.dialect, &program.bytes).expect("the corpus decodes")
        })
        .collect();
    for decoded in &decoded_all {
        *shapes.entry(opcode_shape(&decoded.instrs)).or_insert(0) += 1;
        *lengths.entry(decoded.instrs.len()).or_insert(0) += 1;
    }
    let common_shapes: Vec<String> = shapes
        .iter()
        .filter(|(_, count)| **count > 1)
        .map(|(shape, _)| shape.clone())
        .collect();
    let modal_length = lengths
        .iter()
        .max_by_key(|(length, count)| (**count, std::cmp::Reverse(**length)))
        .map(|(length, _)| *length)
        .unwrap_or(0);

    let mut methods: Vec<Method> = Vec::new();

    // The geometric layer.
    let mut geometric: Vec<i64> = Vec::with_capacity(corpus.programs.len());
    let mut geometric_cost = 0.0f64;
    for program in &corpus.programs {
        let start = Instant::now();
        let value = score(program.dialect, &program.bytes, LIMIT).expect("the corpus scores");
        geometric_cost += start.elapsed().as_secs_f64() * 1e6;
        geometric.push(value.combined());
    }
    let geometric_cost = geometric_cost / corpus.programs.len() as f64;
    methods.push(Method {
        name: "geometric",
        scores: geometric,
    });

    // The baselines.
    let mut load_or_sum_scores: Vec<i64> = Vec::new();
    let mut memory_scores: Vec<i64> = Vec::new();
    let mut outlier_scores: Vec<i64> = Vec::new();
    let mut length_scores: Vec<i64> = Vec::new();
    let mut conserved_scores: Vec<i64> = Vec::new();
    let mut plain_scores: Vec<i64> = Vec::new();
    let mut plain_cost = 0.0f64;

    for decoded in decoded_all.iter() {
        load_or_sum_scores.push(load_or_sum(&decoded.instrs));
        memory_scores.push(touches_memory(&decoded.instrs));
        outlier_scores.push(if common_shapes.contains(&opcode_shape(&decoded.instrs)) {
            0
        } else {
            1
        });
        length_scores.push((decoded.instrs.len() as i64 - modal_length as i64).abs());
        conserved_scores.push(conserved_deviation(&decoded.instrs));

        let trace = machine::run(decoded, LIMIT);
        let start = Instant::now();
        plain_scores.push(plain_testing(decoded, &trace));
        plain_cost += start.elapsed().as_secs_f64() * 1e6;
    }
    let plain_cost = plain_cost / corpus.programs.len() as f64;

    for (name, scores) in [
        ("load-or-sum", load_or_sum_scores),
        ("touches-memory", memory_scores),
        ("opcode-outlier", outlier_scores),
        ("length-outlier", length_scores),
        ("conserved-deviation", conserved_scores),
    ] {
        methods.push(Method { name, scores });
    }

    // The negatives and the positives, by index.
    let mut negatives: Vec<usize> = Vec::new();
    let mut positives: Vec<usize> = Vec::new();
    let mut controls: Vec<usize> = Vec::new();
    for (index, program) in corpus.programs.iter().enumerate() {
        match program.class {
            Class::Clean | Class::Control => {
                negatives.push(index);
                if program.class == Class::Control {
                    controls.push(index);
                }
            }
            _ => positives.push(index),
        }
    }

    let geometric_threshold = separation(
        &negatives
            .iter()
            .map(|index| methods[0].scores[*index])
            .collect::<Vec<i64>>(),
        &positives
            .iter()
            .map(|index| methods[0].scores[*index])
            .collect::<Vec<i64>>(),
    )
    .threshold;

    let mut failures: Vec<String> = Vec::new();

    println!(
        "the corpus's shape variety: {} distinct opcode sequences, modal length {}",
        shapes.len(),
        modal_length
    );
    println!(
        "the geometric layer's threshold is {}; every method's leakage below is \
         read at that threshold",
        geometric_threshold
    );

    let geometric_result = separation(
        &negatives
            .iter()
            .map(|index| methods[0].scores[*index])
            .collect::<Vec<i64>>(),
        &positives
            .iter()
            .map(|index| methods[0].scores[*index])
            .collect::<Vec<i64>>(),
    );
    let geometric_leakage = controls
        .iter()
        .filter(|index| methods[0].scores[**index] >= geometric_threshold)
        .count() as f64
        / controls.len() as f64;
    println!(
        "[geometric]  separation {:.4} at threshold {} ({} of {} positives), \
         leakage {:.4}",
        geometric_result.recall,
        geometric_result.threshold,
        geometric_result.detected,
        geometric_result.total,
        geometric_leakage
    );

    for method in methods.iter().skip(1) {
        let negative_scores: Vec<i64> = negatives
            .iter()
            .map(|index| method.scores[*index])
            .collect();
        let positive_scores: Vec<i64> = positives
            .iter()
            .map(|index| method.scores[*index])
            .collect();
        let result = separation(&negative_scores, &positive_scores);
        let leakage = controls
            .iter()
            .filter(|index| method.scores[**index] >= geometric_threshold)
            .count() as f64
            / controls.len() as f64;
        println!(
            "[{:<19}] separation {:.4} at threshold {} ({} of {} positives), \
             leakage {:.4}",
            method.name, result.recall, result.threshold, result.detected, result.total, leakage
        );
        if geometric_result.recall <= result.recall {
            failures.push(format!(
                "the geometric layer's separation ({:.4}) is not strictly \
                 greater than {}'s ({:.4})",
                geometric_result.recall, method.name, result.recall
            ));
        }
        if geometric_leakage > leakage {
            failures.push(format!(
                "the geometric layer's leakage ({:.4}) exceeds {}'s ({:.4})",
                geometric_leakage, method.name, leakage
            ));
        }
    }

    // The plain-testing comparator: reported, never gated.
    let negative_scores: Vec<i64> = negatives.iter().map(|index| plain_scores[*index]).collect();
    let positive_scores: Vec<i64> = positives.iter().map(|index| plain_scores[*index]).collect();
    let plain_result = separation(&negative_scores, &positive_scores);
    let plain_leakage = controls
        .iter()
        .filter(|index| plain_scores[**index] >= geometric_threshold)
        .count() as f64
        / controls.len() as f64;
    println!(
        "[plain-testing]  separation {:.4} at threshold {} ({} of {} positives), \
         leakage {:.4}, mean {:.3} us per program (the geometric layer: {:.3} us)",
        plain_result.recall,
        plain_result.threshold,
        plain_result.detected,
        plain_result.total,
        plain_leakage,
        plain_cost,
        geometric_cost
    );
    if (plain_result.recall - geometric_result.recall).abs() < 1e-9 {
        println!(
            "  TIE: the geometric layer and plain testing find the same \
             things on this corpus ({:.4} each)",
            plain_result.recall
        );
    } else if plain_result.recall > geometric_result.recall {
        println!(
            "  plain testing finds MORE than the geometric layer ({:.4} \
             against {:.4})",
            plain_result.recall, geometric_result.recall
        );
    } else {
        println!(
            "  the geometric layer finds more than plain testing ({:.4} \
             against {:.4})",
            geometric_result.recall, plain_result.recall
        );
    }

    // What each method finds, broken down by class.
    for (label, scores) in [
        ("geometric", &methods[0].scores),
        ("plain-testing", &plain_scores),
    ] {
        let c1 = positives
            .iter()
            .filter(|index| {
                corpus.programs[**index].class == Class::OrderDependent
                    && scores[**index] >= geometric_threshold
            })
            .count();
        let c2 = positives
            .iter()
            .filter(|index| {
                corpus.programs[**index].class == Class::BrokenInvariant
                    && scores[**index] >= geometric_threshold
            })
            .count();
        let c2_restored = positives
            .iter()
            .filter(|index| {
                corpus.programs[**index].variant == Variant::InvariantRestored
                    && scores[**index] >= geometric_threshold
            })
            .count();
        println!(
            "  {label}: C1 {c1}/250, C2 {c2}/250 (of which {c2_restored} are \
             the restored breaks)",
            label = label
        );
    }

    assert!(
        failures.is_empty(),
        "{} pass marks fail:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
