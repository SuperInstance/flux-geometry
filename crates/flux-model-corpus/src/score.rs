//! The scorer: the metric table M1-M5, the pass-mark table P1-P4, and the
//! verdict on each committed prediction.
//!
//! ## The counting rule
//!
//! The two dialects carry the **same text**, so a full corpus is 144
//! instances but only **72 distinct program texts**. The scorer
//! deduplicates by canonical text and reports both numbers.
//!
//! ## The tables
//!
//! * **M1** — the parse rate, over instances and over distinct texts.
//! * **M2** — the share of distinct programs the truth run calls correct.
//! * **M3** — G's recall on the truth-wrong set.
//! * **M4** — G's precision: the share of G's alarms that are true
//!   positives.
//! * **M5** — the cost: G's median per-program wall clock against R1's,
//!   on the same machine, at the same effort, as the median of five clean
//!   runs.
//!
//! A program that does not parse is **not a data point**: it is counted and
//! reported, and excluded from the instrument comparison.

use crate::exec::Outcome;
use crate::geo::{g_check, GReport};
use crate::json::Json;
use crate::parse::{canonical_text, parse_program};
use crate::pins::{Pins, PINS};
use crate::rivals::{r1, r2, r3, r4};
use crate::tasks::{TaskInput, TaskSpec};
use crate::timing::{measure, measure_corpus, CoreMode, TimingStats};
use crate::truth::{input_stream, reference_outcomes, run_truth, TruthReason};
use flux_mutate::ops::Op;
use std::collections::BTreeMap;

/// One model output: what the model answered for one prompt.
#[derive(Clone, Debug)]
pub struct Instance {
    /// The task the model was asked.
    pub task_id: String,
    /// The prompt template the model was given.
    pub variant: String,
    /// The dialect framing the model was given.
    pub dialect: String,
    /// The model's answer, in the textual assembly.
    pub program: String,
}

/// Read the model outputs from a JSONL file.
///
/// A line that is not a JSON object with a task id and a program is counted
/// as an issue and skipped: an unreadable line is not a data point either.
pub fn parse_instances(text: &str) -> (Vec<Instance>, Vec<String>) {
    let mut instances = Vec::new();
    let mut issues = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let value = match crate::json::parse(trimmed) {
            Ok(value) => value,
            Err(error) => {
                issues.push(format!("line {}: not JSON ({})", number + 1, error));
                continue;
            }
        };
        let task_id = value
            .get("task_id")
            .or_else(|| value.get("task"))
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();
        let program = value
            .get("program")
            .or_else(|| value.get("text"))
            .or_else(|| value.get("output"))
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();
        if task_id.is_empty() {
            issues.push(format!("line {}: no task id", number + 1));
            continue;
        }
        let variant = value
            .get("variant")
            .or_else(|| value.get("template"))
            .and_then(|value| value.as_str())
            .unwrap_or("unknown")
            .to_string();
        let dialect = value
            .get("dialect")
            .and_then(|value| value.as_str())
            .unwrap_or("unknown")
            .to_string();
        instances.push(Instance {
            task_id,
            variant,
            dialect,
            program,
        });
    }
    (instances, issues)
}

/// The instruments' verdict on one distinct program.
#[derive(Clone, Debug)]
pub struct ProgramReport {
    /// The task the program was written for.
    pub task_id: String,
    /// The prompt template the program answers.
    pub variant: String,
    /// The dialect framing the program answers.
    pub dialect: String,
    /// How many instances carry this text.
    pub instances: usize,
    /// The canonical text of the program.
    pub canonical: String,
    /// Whether the program parsed.
    pub parsed: bool,
    /// Why it did not parse.
    pub parse_error: Option<String>,
    /// Whether the truth run calls it correct.
    pub truth_correct: bool,
    /// Why the truth run called it what it called it.
    pub truth_reason: String,
    /// Whether R1 flagged it.
    pub r1: bool,
    /// Whether R2 flagged it.
    pub r2: bool,
    /// Whether R3 flagged it.
    pub r3: bool,
    /// Whether R4 flagged it.
    pub r4: bool,
    /// Whether G flagged it.
    pub g: bool,
    /// What G measured.
    pub g_detail: String,
}

/// The metric table.
#[derive(Clone, Debug, Default)]
pub struct Metrics {
    /// M1: the parse rate over the instances.
    pub m1_instances: f64,
    /// M1: the parse rate over the distinct texts.
    pub m1_distinct: f64,
    /// M2: the share of distinct parsed programs the truth run calls correct.
    pub m2_correct: f64,
    /// M3: G's recall on the truth-wrong set.
    pub m3_recall: f64,
    /// M4: G's precision over its alarms.
    pub m4_precision: f64,
    /// M5: G's median per-program wall clock, in microseconds.
    pub m5_g_micros: f64,
    /// M5: R1's median per-program wall clock, in microseconds.
    pub m5_r1_micros: f64,
}

/// One pass mark's result.
#[derive(Clone, Debug)]
pub struct PassMarkResult {
    /// The pass mark's id.
    pub id: &'static str,
    /// What the pass mark says.
    pub statement: &'static str,
    /// Whether it passed.
    pub passed: bool,
    /// The numbers behind the verdict.
    pub detail: String,
}

/// The verdict on one committed prediction.
#[derive(Clone, Debug)]
pub struct PredictionVerdict {
    /// The prediction's id.
    pub id: &'static str,
    /// What was predicted.
    pub statement: &'static str,
    /// The verdict.
    pub verdict: &'static str,
    /// The numbers behind the verdict.
    pub detail: String,
}

/// The whole report.
#[derive(Clone, Debug)]
pub struct Report {
    /// How many instances were read.
    pub instances: usize,
    /// How many distinct program texts they carry.
    pub distinct: usize,
    /// How many instances parsed.
    pub parsed_instances: usize,
    /// How many distinct texts parsed.
    pub parsed_distinct: usize,
    /// How many answers carried prose around the program.
    pub extracted_from_prose: usize,
    /// How many answers held no program at all.
    pub no_program: usize,
    /// What the instruments said about each distinct program.
    pub programs: Vec<ProgramReport>,
    /// The metric table.
    pub metrics: Metrics,
    /// The pass-mark table.
    pub pass_marks: Vec<PassMarkResult>,
    /// The verdicts on the committed predictions.
    pub predictions: Vec<PredictionVerdict>,
    /// The timing of G and of R1.
    pub timing_g: Option<TimingStats>,
    /// The timing of R1.
    pub timing_r1: Option<TimingStats>,
    /// The corpus-wide wall clock on one core and on all cores.
    pub timing_corpus: Vec<(CoreMode, &'static str, f64)>,
    /// How many timing runs were discarded.
    pub discarded_timing_runs: usize,
    /// The issues found while reading the model outputs.
    pub issues: Vec<String>,
}

/// Score a corpus of model outputs.
pub fn score(instances: &[Instance], issues: Vec<String>, measure_timing: bool) -> Report {
    let pins = PINS;
    // Group the instances by their canonical text.
    let mut groups: BTreeMap<String, Vec<&Instance>> = BTreeMap::new();
    let mut extracted_from_prose = 0usize;
    let mut no_program = 0usize;
    for instance in instances {
        // The program is what the model wrote, not the prose around it.
        let extracted = crate::parse::extract_program(&instance.program);
        if extracted.trim().is_empty() {
            no_program += 1;
        } else if extracted.trim() != canonical_text(&instance.program).trim() {
            extracted_from_prose += 1;
        }
        groups.entry(canonical_text(&extracted)).or_default().push(instance);
    }
    // The same text may answer two different tasks, and the same text is not
    // the same answer: the group is scored under the task of its first
    // instance, and the collision is reported.
    let mut issues = issues;
    for group in groups.values() {
        let mut tasks: Vec<&str> = Vec::new();
        for instance in group {
            if !tasks.contains(&instance.task_id.as_str()) {
                tasks.push(&instance.task_id);
            }
        }
        if tasks.len() > 1 {
            issues.push(format!(
                "the same program text answers {} tasks ({}); it is scored under {}",
                tasks.len(),
                tasks.join(", "),
                group[0].task_id
            ));
        }
    }

    // The per-task caches: the input stream and the reference's outcomes.
    let mut streams: BTreeMap<String, (Vec<TaskInput>, Vec<Option<Outcome>>)> = BTreeMap::new();

    let mut programs: Vec<ProgramReport> = Vec::new();
    let mut parsed_instances = 0usize;
    let mut parsed_distinct = 0usize;

    for (canonical, group) in &groups {
        let first = group[0];
        let task = match crate::tasks::task_by_id(&first.task_id) {
            Some(task) => task,
            None => {
                programs.push(ProgramReport {
                    task_id: first.task_id.clone(),
                    variant: first.variant.clone(),
                    dialect: first.dialect.clone(),
                    instances: group.len(),
                    canonical: canonical.clone(),
                    parsed: false,
                    parse_error: Some("unknown task".to_string()),
                    truth_correct: false,
                    truth_reason: "unknown task".to_string(),
                    r1: false,
                    r2: false,
                    r3: false,
                    r4: false,
                    g: false,
                    g_detail: "unknown task".to_string(),
                });
                continue;
            }
        };
        let ops = match parse_program(canonical) {
            Ok(ops) => ops,
            Err(error) => {
                programs.push(ProgramReport {
                    task_id: task.id.to_string(),
                    variant: first.variant.clone(),
                    dialect: first.dialect.clone(),
                    instances: group.len(),
                    canonical: canonical.clone(),
                    parsed: false,
                    parse_error: Some(error.to_string()),
                    truth_correct: false,
                    truth_reason: "did not parse".to_string(),
                    r1: false,
                    r2: false,
                    r3: false,
                    r4: false,
                    g: false,
                    g_detail: "did not parse".to_string(),
                });
                continue;
            }
        };
        parsed_distinct += 1;
        parsed_instances += group.len();

        let entry = streams.entry(task.id.to_string()).or_insert_with(|| {
            let inputs = input_stream(task, pins.truth_budget);
            let reference = match parse_program(task.reference) {
                Ok(reference) => reference_outcomes(task, &reference, &inputs),
                Err(_) => Vec::new(),
            };
            (inputs, reference)
        });
        let inputs = &entry.0;
        let reference = &entry.1;

        let truth = run_truth(task, &ops, inputs, reference);
        let cheap = &inputs[..pins.cheap_budget.min(inputs.len())];
        let r1_verdict = r1(task, &ops, cheap, reference);
        let r2_verdict = r2(&ops);
        let r3_verdict = r3(&ops, cheap, task.observables);
        let r4_verdict = r4(&ops);
        let g_report = g_check(&ops);

        programs.push(ProgramReport {
            task_id: task.id.to_string(),
            variant: first.variant.clone(),
            dialect: first.dialect.clone(),
            instances: group.len(),
            canonical: canonical.clone(),
            parsed: true,
            parse_error: None,
            truth_correct: truth.correct,
            truth_reason: describe_truth(&truth.reason),
            r1: r1_verdict.flagged,
            r2: r2_verdict.flagged,
            r3: r3_verdict.flagged,
            r4: r4_verdict.flagged,
            g: g_report.flagged,
            g_detail: describe_g(&g_report),
        });
    }

    // The timing: G (zero inputs) against R1 (the cheap budget), on the same
    // machine and at the same effort.
    let mut timing_corpus: Vec<(CoreMode, &'static str, f64)> = Vec::new();
    let mut discarded = 0usize;
    let mut g_micros = 0.0;
    let mut r1_micros = 0.0;
    let mut timing_g: Option<TimingStats> = None;
    let mut timing_r1: Option<TimingStats> = None;
    if measure_timing {
        let g_work: Vec<Vec<Op>> = programs
            .iter()
            .filter(|program| program.parsed)
            .filter_map(|program| parse_program(&program.canonical).ok())
            .collect();
        let r1_work: Vec<R1Work> = programs
            .iter()
            .filter(|program| program.parsed)
            .filter_map(|program| {
                let task = crate::tasks::task_by_id(&program.task_id)?;
                let ops = parse_program(&program.canonical).ok()?;
                let inputs = input_stream(task, pins.cheap_budget);
                let reference = match parse_program(task.reference) {
                    Ok(reference) => reference_outcomes(task, &reference, &inputs),
                    Err(_) => Vec::new(),
                };
                Some(R1Work {
                    task,
                    ops,
                    inputs,
                    reference,
                })
            })
            .collect();
        let g_stats = measure(
            || {
                for ops in &g_work {
                    let _ = g_check(ops).flagged;
                }
            },
            pins.timing_runs,
        );
        let r1_stats = measure(
            || {
                for work in &r1_work {
                    let _ = r1(work.task, &work.ops, &work.inputs, &work.reference).flagged;
                }
            },
            pins.timing_runs,
        );
        discarded += g_stats.discarded + r1_stats.discarded;
        let count = g_work.len().max(1) as f64;
        g_micros = g_stats.median_micros / count;
        r1_micros = r1_stats.median_micros / count;
        timing_corpus.push((
            CoreMode::One,
            "G",
            measure_corpus(&g_work, CoreMode::One, |ops: &Vec<Op>| {
                let _ = g_check(ops).flagged;
            }),
        ));
        timing_corpus.push((
            CoreMode::One,
            "R1",
            measure_corpus(&r1_work, CoreMode::One, |work: &R1Work| {
                let _ = r1(work.task, &work.ops, &work.inputs, &work.reference).flagged;
            }),
        ));
        timing_corpus.push((
            CoreMode::All,
            "G",
            measure_corpus(&g_work, CoreMode::All, |ops: &Vec<Op>| {
                let _ = g_check(ops).flagged;
            }),
        ));
        timing_corpus.push((
            CoreMode::All,
            "R1",
            measure_corpus(&r1_work, CoreMode::All, |work: &R1Work| {
                let _ = r1(work.task, &work.ops, &work.inputs, &work.reference).flagged;
            }),
        ));
        timing_g = Some(g_stats);
        timing_r1 = Some(r1_stats);
    }

    // The metric table.
    let wrong: Vec<&ProgramReport> = programs
        .iter()
        .filter(|program| program.parsed && !program.truth_correct)
        .collect();
    let alarms: Vec<&ProgramReport> = programs.iter().filter(|program| program.g).collect();
    let true_positives = alarms.iter().filter(|program| !program.truth_correct).count();

    let metrics = Metrics {
        m1_instances: ratio(parsed_instances, instances.len()),
        m1_distinct: ratio(parsed_distinct, programs.len()),
        m2_correct: ratio(
            programs
                .iter()
                .filter(|program| program.parsed && program.truth_correct)
                .count(),
            parsed_distinct,
        ),
        m3_recall: ratio(true_positives, wrong.len()),
        m4_precision: ratio(true_positives, alarms.len()),
        m5_g_micros: g_micros,
        m5_r1_micros: r1_micros,
    };

    finish(
        instances.len(),
        programs.len(),
        parsed_instances,
        parsed_distinct,
        extracted_from_prose,
        no_program,
        programs,
        metrics,
        pins,
        timing_g,
        timing_r1,
        timing_corpus,
        discarded,
        issues,
    )
}

/// The work R1 does on one program, kept for the timing.
struct R1Work {
    task: &'static TaskSpec,
    ops: Vec<Op>,
    inputs: Vec<TaskInput>,
    reference: Vec<Option<Outcome>>,
}

/// Assemble the pass marks and the prediction verdicts.
#[allow(clippy::too_many_arguments)]
fn finish(
    instances: usize,
    distinct: usize,
    parsed_instances: usize,
    parsed_distinct: usize,
    extracted_from_prose: usize,
    no_program: usize,
    programs: Vec<ProgramReport>,
    metrics: Metrics,
    pins: Pins,
    timing_g: Option<TimingStats>,
    timing_r1: Option<TimingStats>,
    timing_corpus: Vec<(CoreMode, &'static str, f64)>,
    discarded: usize,
    issues: Vec<String>,
) -> Report {
    let wrong: Vec<&ProgramReport> = programs
        .iter()
        .filter(|program| program.parsed && !program.truth_correct)
        .collect();
    let alarms: Vec<&ProgramReport> = programs.iter().filter(|program| program.g).collect();
    let true_positives = alarms.iter().filter(|program| !program.truth_correct).count();

    // P1: the wrong programs that R1, R2 and R4 all miss, and G finds.
    let exclusive: Vec<&ProgramReport> = wrong
        .iter()
        .copied()
        .filter(|program| !program.r1 && !program.r2 && !program.r4 && program.g)
        .collect();
    let mut tasks_hit: Vec<&str> = Vec::new();
    for program in &exclusive {
        if !tasks_hit.contains(&program.task_id.as_str()) {
            tasks_hit.push(&program.task_id);
        }
    }
    let precision = ratio(true_positives, alarms.len());
    let p1_hits = exclusive.len() >= pins.pass_marks.p1_min_hits;
    let p1_tasks = tasks_hit.len() >= pins.pass_marks.p1_min_tasks;
    let p1_precision = precision >= pins.pass_marks.p1_min_precision;
    let p1_passed = p1_hits && p1_tasks && p1_precision;

    // P2: the leakage on the truth-correct programs.
    let correct: Vec<&ProgramReport> = programs
        .iter()
        .filter(|program| program.parsed && program.truth_correct)
        .collect();
    let false_positives = correct.iter().filter(|program| program.g).count();
    let leakage = ratio(false_positives, correct.len());
    let p2_passed = leakage <= pins.pass_marks.p2_max_leakage;

    // P3: the cost.
    let p3_passed = metrics.m5_g_micros <= pins.pass_marks.p3_max_micros
        && metrics.m5_g_micros < metrics.m5_r1_micros;

    // P4: the counting rule.
    let unparseable = programs.iter().filter(|program| !program.parsed).count();
    let conserved_wrong = wrong
        .iter()
        .filter(|program| program.truth_reason.starts_with("wrote a conserved"))
        .count();
    let conserved_caught = wrong
        .iter()
        .filter(|program| program.truth_reason.starts_with("wrote a conserved") && program.r4)
        .count();
    let unparseable_silent = programs
        .iter()
        .filter(|program| !program.parsed)
        .all(|program| !program.r1 && !program.r2 && !program.r3 && !program.r4 && !program.g);
    let p4_passed = conserved_wrong == conserved_caught && unparseable_silent;

    let pass_marks = vec![
        PassMarkResult {
            id: "P1",
            statement: "G finds at least 3 genuinely-wrong programs that R1, R2 and R4 all miss, from at least 2 tasks, and at least 50% of G's alarms are true positives.",
            passed: p1_passed,
            detail: format!(
                "{} exclusive hits across {} task(s); {} of {} alarms are true positives",
                exclusive.len(),
                tasks_hit.len(),
                true_positives,
                alarms.len()
            ),
        },
        PassMarkResult {
            id: "P2",
            statement: "G's leakage on the truth-correct programs does not exceed 10%.",
            passed: p2_passed,
            detail: format!(
                "{} of {} truth-correct programs flagged ({:.1}%)",
                false_positives,
                correct.len(),
                leakage * 100.0
            ),
        },
        PassMarkResult {
            id: "P3",
            statement: "G's median per-program wall clock is at most 50 microseconds and below R1's.",
            passed: p3_passed,
            detail: format!(
                "G {:.2} us/program, R1 {:.2} us/program",
                metrics.m5_g_micros, metrics.m5_r1_micros
            ),
        },
        PassMarkResult {
            id: "P4",
            statement: "The counting rule holds: the unparseable outputs are counted, reported and excluded from the instrument comparison, and no conserved-register write is ever counted correct or escapes R4. A full corpus is 144 instances and 72 distinct texts.",
            passed: p4_passed,
            detail: format!(
                "{} instances, {} distinct texts, {} unparseable and excluded, {}/{} conserved writes caught by R4",
                instances,
                distinct,
                unparseable,
                conserved_caught,
                conserved_wrong
            ),
        },
    ];

    // The verdicts on the committed predictions.
    let mut predictions: Vec<PredictionVerdict> = Vec::new();
    for prediction in pins.predictions {
        let (verdict, detail) = match prediction.id {
            "B1-PRED-1" => {
                if instances == pins.instance_count && distinct == pins.distinct_text_count {
                    (
                        "CONFIRMED",
                        format!("{} instances, {} distinct texts", instances, distinct),
                    )
                } else {
                    (
                        "REFUTED",
                        format!("{} instances, {} distinct texts", instances, distinct),
                    )
                }
            }
            "B1-PRED-2" => {
                let missed: Vec<&ProgramReport> = wrong
                    .iter()
                    .copied()
                    .filter(|program| !program.r1)
                    .collect();
                if wrong.is_empty() {
                    ("NOT EVALUABLE", "no truth-wrong program in the corpus".to_string())
                } else if missed.is_empty() {
                    ("REFUTED", "R1 caught every truth-wrong program".to_string())
                } else {
                    (
                        "CONFIRMED",
                        format!(
                            "{} truth-wrong program(s) R1 missed at {} inputs",
                            missed.len(),
                            pins.cheap_budget
                        ),
                    )
                }
            }
            "B1-PRED-3" => {
                if conserved_wrong == 0 {
                    (
                        "NOT EVALUABLE",
                        "no program wrote a conserved register".to_string(),
                    )
                } else if conserved_caught == conserved_wrong {
                    (
                        "CONFIRMED",
                        format!("R4 caught all {} conserved writes", conserved_wrong),
                    )
                } else {
                    (
                        "REFUTED",
                        format!(
                            "R4 caught {} of {} conserved writes",
                            conserved_caught, conserved_wrong
                        ),
                    )
                }
            }
            "B1-PRED-4" => {
                if metrics.m5_r1_micros <= 0.0 {
                    ("NOT EVALUABLE", "no timing was taken".to_string())
                } else if metrics.m5_g_micros < metrics.m5_r1_micros {
                    (
                        "CONFIRMED",
                        format!(
                            "G {:.2} us/program against R1 {:.2} us/program",
                            metrics.m5_g_micros, metrics.m5_r1_micros
                        ),
                    )
                } else {
                    (
                        "REFUTED",
                        format!(
                            "G {:.2} us/program against R1 {:.2} us/program",
                            metrics.m5_g_micros, metrics.m5_r1_micros
                        ),
                    )
                }
            }
            "B1-PRED-5" => {
                if wrong.is_empty() {
                    ("NOT EVALUABLE", "no truth-wrong program in the corpus".to_string())
                } else if p1_hits && p1_tasks {
                    (
                        "CONFIRMED",
                        format!(
                            "{} exclusive hits across {} task(s)",
                            exclusive.len(),
                            tasks_hit.len()
                        ),
                    )
                } else {
                    (
                        "REFUTED",
                        format!(
                            "{} exclusive hits across {} task(s)",
                            exclusive.len(),
                            tasks_hit.len()
                        ),
                    )
                }
            }
            "B1-PRED-6" => {
                if alarms.is_empty() {
                    ("NOT EVALUABLE", "G raised no alarm".to_string())
                } else if p1_precision {
                    (
                        "CONFIRMED",
                        format!("{} of {} alarms are true positives", true_positives, alarms.len()),
                    )
                } else {
                    (
                        "REFUTED",
                        format!("{} of {} alarms are true positives", true_positives, alarms.len()),
                    )
                }
            }
            _ => ("NOT EVALUABLE", "no rule".to_string()),
        };
        predictions.push(PredictionVerdict {
            id: prediction.id,
            statement: prediction.statement,
            verdict,
            detail,
        });
    }

    Report {
        instances,
        distinct,
        parsed_instances,
        parsed_distinct,
        extracted_from_prose,
        no_program,
        programs,
        metrics,
        pass_marks,
        predictions,
        timing_g,
        timing_r1,
        timing_corpus,
        discarded_timing_runs: discarded,
        issues,
    }
}

/// The share of two counts, as a fraction.
fn ratio(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64
    }
}

/// Describe a truth verdict in one line.
fn describe_truth(reason: &TruthReason) -> String {
    match reason {
        TruthReason::Correct => "correct".to_string(),
        TruthReason::ConservedWrite { registers } => format!(
            "wrote a conserved register ({})",
            registers
                .iter()
                .map(|register| format!("R{register}"))
                .collect::<Vec<String>>()
                .join(", ")
        ),
        TruthReason::OutputMismatch {
            register,
            expected,
            found,
            input_index,
        } => format!(
            "R{register} held {found} instead of {expected} on input {input_index}",
        ),
        TruthReason::ExecutionFailed { message } => format!("did not finish: {message}"),
    }
}

/// Describe G's report in one line.
fn describe_g(report: &GReport) -> String {
    let mut parts: Vec<String> = Vec::new();
    if report.total_drift {
        parts.push("total drift".to_string());
    }
    if report.loop_holonomy {
        parts.push("loop holonomy".to_string());
    }
    if report.commutator {
        let pair = report
            .pair
            .map(|(left, right)| format!(" pair {left}/{right}"))
            .unwrap_or_default();
        parts.push(format!("commutator{} (magnitude {})", pair, report.magnitude));
    }
    if parts.is_empty() {
        if report.evaluated {
            "silent".to_string()
        } else {
            format!("not evaluated: {}", report.note)
        }
    } else {
        parts.join(", ")
    }
}

/// Render the metric table.
pub fn metrics_table(metrics: &Metrics) -> String {
    let mut out = String::new();
    out.push_str("METRICS\n");
    out.push_str(&format!(
        "  M1  parse rate              instances {:.1}%, distinct {:.1}%\n",
        metrics.m1_instances * 100.0,
        metrics.m1_distinct * 100.0
    ));
    out.push_str(&format!(
        "  M2  truth-correct rate      {:.1}%\n",
        metrics.m2_correct * 100.0
    ));
    out.push_str(&format!(
        "  M3  G recall on wrong       {:.1}%\n",
        metrics.m3_recall * 100.0
    ));
    out.push_str(&format!(
        "  M4  G precision             {:.1}%\n",
        metrics.m4_precision * 100.0
    ));
    out.push_str(&format!(
        "  M5  cost                    G {:.2} us/program, R1 {:.2} us/program, ratio {:.3}\n",
        metrics.m5_g_micros,
        metrics.m5_r1_micros,
        if metrics.m5_r1_micros > 0.0 {
            metrics.m5_g_micros / metrics.m5_r1_micros
        } else {
            0.0
        }
    ));
    out
}

/// Render the pass-mark table.
pub fn pass_mark_table(results: &[PassMarkResult]) -> String {
    let mut out = String::new();
    out.push_str("PASS MARKS\n");
    for result in results {
        out.push_str(&format!(
            "  {}  {}  {}\n",
            result.id,
            if result.passed { "PASS" } else { "FAIL" },
            result.detail
        ));
        out.push_str(&format!("      {}\n", result.statement));
    }
    out
}

/// Render the prediction table.
pub fn prediction_table(results: &[PredictionVerdict]) -> String {
    let mut out = String::new();
    out.push_str("PREDICTIONS\n");
    for result in results {
        out.push_str(&format!(
            "  {}  {}  {}\n",
            result.id, result.verdict, result.detail
        ));
        out.push_str(&format!("      {}\n", result.statement));
    }
    out
}

/// Render the per-program table.
pub fn program_table(programs: &[ProgramReport]) -> String {
    let mut out = String::new();
    out.push_str("PROGRAMS (distinct texts)\n");
    out.push_str("  task        inst  parsed  truth  R1  R2  R3  R4  G\n");
    for program in programs {
        out.push_str(&format!(
            "  {:<10}  {:>3}  {:>6}  {:>5}  {:>2}  {:>2}  {:>2}  {:>2}  {:>2}  {}\n",
            program.task_id,
            program.instances,
            if program.parsed { "yes" } else { "no" },
            if program.truth_correct { "ok" } else { "WRONG" },
            mark(program.r1),
            mark(program.r2),
            mark(program.r3),
            mark(program.r4),
            mark(program.g),
            program.truth_reason
        ));
    }
    out
}

/// A yes or no mark.
fn mark(flag: bool) -> &'static str {
    if flag {
        "Y"
    } else {
        "."
    }
}

/// The report as a JSON value, for the artifacts.
pub fn report_json(report: &Report) -> Json {
    let mut entries: Vec<(String, Json)> = Vec::new();
    entries.push(("instances".to_string(), Json::int(report.instances as i64)));
    entries.push(("distinct_texts".to_string(), Json::int(report.distinct as i64)));
    entries.push((
        "parsed_instances".to_string(),
        Json::int(report.parsed_instances as i64),
    ));
    entries.push((
        "parsed_distinct".to_string(),
        Json::int(report.parsed_distinct as i64),
    ));
    let metrics = &report.metrics;
    entries.push((
        "metrics".to_string(),
        Json::Object(vec![
            ("m1_instances".to_string(), Json::Float(metrics.m1_instances)),
            ("m1_distinct".to_string(), Json::Float(metrics.m1_distinct)),
            ("m2_correct".to_string(), Json::Float(metrics.m2_correct)),
            ("m3_recall".to_string(), Json::Float(metrics.m3_recall)),
            ("m4_precision".to_string(), Json::Float(metrics.m4_precision)),
            ("m5_g_micros".to_string(), Json::Float(metrics.m5_g_micros)),
            ("m5_r1_micros".to_string(), Json::Float(metrics.m5_r1_micros)),
        ]),
    ));
    let pass_marks = Json::Array(
        report
            .pass_marks
            .iter()
            .map(|result| {
                Json::Object(vec![
                    ("id".to_string(), Json::string(result.id)),
                    ("passed".to_string(), Json::bool(result.passed)),
                    ("detail".to_string(), Json::string(&result.detail)),
                ])
            })
            .collect(),
    );
    entries.push(("pass_marks".to_string(), pass_marks));
    let predictions = Json::Array(
        report
            .predictions
            .iter()
            .map(|result| {
                Json::Object(vec![
                    ("id".to_string(), Json::string(result.id)),
                    ("verdict".to_string(), Json::string(result.verdict)),
                    ("detail".to_string(), Json::string(&result.detail)),
                ])
            })
            .collect(),
    );
    entries.push(("predictions".to_string(), predictions));
    entries.push((
        "discarded_timing_runs".to_string(),
        Json::int(report.discarded_timing_runs as i64),
    ));
    Json::Object(entries)
}

/// The per-program reports as JSON lines.
pub fn programs_jsonl(programs: &[ProgramReport]) -> String {
    let mut out = String::new();
    for program in programs {
        let value = Json::Object(vec![
            ("task_id".to_string(), Json::string(&program.task_id)),
            ("variant".to_string(), Json::string(&program.variant)),
            ("dialect".to_string(), Json::string(&program.dialect)),
            ("instances".to_string(), Json::int(program.instances as i64)),
            ("canonical".to_string(), Json::string(&program.canonical)),
            ("parsed".to_string(), Json::bool(program.parsed)),
            (
                "parse_error".to_string(),
                match &program.parse_error {
                    Some(error) => Json::string(error),
                    None => Json::Null,
                },
            ),
            (
                "truth_correct".to_string(),
                Json::bool(program.truth_correct),
            ),
            ("truth_reason".to_string(), Json::string(&program.truth_reason)),
            ("r1".to_string(), Json::bool(program.r1)),
            ("r2".to_string(), Json::bool(program.r2)),
            ("r3".to_string(), Json::bool(program.r3)),
            ("r4".to_string(), Json::bool(program.r4)),
            ("g".to_string(), Json::bool(program.g)),
            ("g_detail".to_string(), Json::string(&program.g_detail)),
        ]);
        out.push_str(&value.to_string());
        out.push('\n');
    }
    out
}

/// The synthetic corpus of the self-test.
///
/// The corpus is small and hand-written: it says only that the instruments
/// respond to a planted defect and stay silent otherwise.
pub fn synthetic_corpus() -> Vec<SyntheticProgram> {
    let mut corpus: Vec<SyntheticProgram> = Vec::new();
    // The "nothing changed" control, five times over: the false-alarm noise
    // floor of the instruments.
    for _ in 0..5 {
        corpus.push(SyntheticProgram {
            name: "correct",
            program: "MOV R3, R7\nHALT".to_string(),
            expectation: "correct, and every instrument stays silent",
        });
    }
    corpus.push(SyntheticProgram {
        name: "writes-R1",
        program: "MOVI R1, 5\nNOP\nMOV R3, R7\nHALT".to_string(),
        expectation: "wrong (it writes a conserved register); R4 flags it",
    });
    corpus.push(SyntheticProgram {
        name: "order-dependent",
        program: "MOVI R10, 128\nNOP\nSTORE [R10], R9\nLOAD R3, [R10]\nHALT".to_string(),
        expectation: "wrong (it stores the wrong register), and the store/load pair does not commute: G's commutator flags it",
    });
    corpus.push(SyntheticProgram {
        name: "breaks-total",
        program: "MOVI R2, 3\nNOP\nMOV R3, R7\nHALT".to_string(),
        expectation: "wrong (it breaks the conserved total); G's holonomy flags it",
    });
    corpus.push(SyntheticProgram {
        name: "subtle-wrong",
        program: "MOV R3, R7\nNOP\nJNZ R7, done\nMOVI R3, 999\ndone:\nHALT".to_string(),
        expectation: "wrong only on the input 0, which the cheap budget never reaches",
    });
    corpus
}
/// One program of the synthetic corpus.
#[derive(Clone, Debug)]
pub struct SyntheticProgram {
    /// What the program is.
    pub name: &'static str,
    /// The program's text.
    pub program: String,
    /// What is expected of it.
    pub expectation: &'static str,
}

/// The self-test: run the harness over the synthetic corpus and print the
/// tables.
pub fn selftest() -> String {
    let task = crate::tasks::synthetic_task();
    let pins = PINS;
    let inputs = input_stream(&task, pins.truth_budget);
    let reference = match parse_program(task.reference) {
        Ok(reference) => reference_outcomes(&task, &reference, &inputs),
        Err(_) => Vec::new(),
    };
    let cheap = &inputs[..pins.cheap_budget.min(inputs.len())];

    let mut out = String::new();
    out.push_str("SELF TEST\n");
    out.push_str(&format!(
        "  task {} | truth budget {} | cheap budget {}\n\n",
        task.id, pins.truth_budget, pins.cheap_budget
    ));

    let mut instances: Vec<Instance> = Vec::new();
    for program in synthetic_corpus() {
        let ops = match parse_program(&program.program) {
            Ok(ops) => ops,
            Err(error) => {
                out.push_str(&format!(
                    "  {:<18} DID NOT PARSE: {}\n",
                    program.name, error
                ));
                continue;
            }
        };
        let truth = run_truth(&task, &ops, &inputs, &reference);
        let r1_verdict = r1(&task, &ops, cheap, &reference);
        let r2_verdict = r2(&ops);
        let r3_verdict = r3(&ops, cheap, task.observables);
        let r4_verdict = r4(&ops);
        let g_report = g_check(&ops);
        out.push_str(&format!(
            "  {:<18} truth {:<6} R1 {:<2} R2 {:<2} R3 {:<2} R4 {:<2} G {:<2}  {}\n",
            program.name,
            if truth.correct { "ok" } else { "WRONG" },
            mark(r1_verdict.flagged),
            mark(r2_verdict.flagged),
            mark(r3_verdict.flagged),
            mark(r4_verdict.flagged),
            mark(g_report.flagged),
            describe_truth(&truth.reason)
        ));
        out.push_str(&format!(
            "  {:<18} expected: {}\n",
            "", program.expectation
        ));
        if g_report.flagged {
            out.push_str(&format!(
                "  {:<18} G: {}\n",
                "", describe_g(&g_report)
            ));
        }
        instances.push(Instance {
            task_id: task.id.to_string(),
            variant: "synthetic".to_string(),
            dialect: "synthetic".to_string(),
            program: program.program.clone(),
        });
    }

    // The tables, over the synthetic corpus.
    let report = score(&instances, Vec::new(), true);
    out.push('\n');
    out.push_str(&program_table(&report.programs));
    out.push('\n');
    out.push_str(&metrics_table(&report.metrics));
    out.push('\n');
    out.push_str(&pass_mark_table(&report.pass_marks));
    out.push('\n');
    out.push_str(&prediction_table(&report.predictions));
    out.push('\n');
    out.push_str(&format!(
        "TIMING\n  discarded runs under load: {}\n",
        report.discarded_timing_runs
    ));
    for (mode, name, micros) in &report.timing_corpus {
        out.push_str(&format!(
            "  corpus wall clock, {:?}, {}: {:.0} us\n",
            mode, name, micros
        ));
    }
    out
}

/// The reference program's outcomes, exposed for the tests.
pub fn reference_outcomes_for(
    task: &TaskSpec,
    reference: &[Op],
    inputs: &[TaskInput],
) -> Vec<Option<Outcome>> {
    reference_outcomes(task, reference, inputs)
}
