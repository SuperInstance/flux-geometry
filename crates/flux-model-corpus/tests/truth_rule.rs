//! The truth rule, the budgets, and the executor's bounds.

use flux_model_corpus::exec;
use flux_model_corpus::parse::parse_program;
use flux_model_corpus::rivals::{r1, r2, r3, r4};
use flux_model_corpus::tasks::synthetic_task;
use flux_model_corpus::truth::{input_stream, reference_outcomes, run_truth};

#[test]
fn the_synthetic_stream_never_reaches_zero_in_the_cheap_budget_and_does_in_the_truth_budget() {
    let task = synthetic_task();
    let inputs = input_stream(task, 10_000);
    let cheap = &inputs[..100];
    assert!(
        !cheap.iter().any(|input| input.reg(7) == 0),
        "the cheap budget must not reach the rare input"
    );
    assert!(
        inputs.iter().any(|input| input.reg(7) == 0),
        "the truth budget must reach the rare input"
    );
}

#[test]
fn a_program_that_writes_a_conserved_register_is_wrong_even_when_the_output_matches() {
    let task = synthetic_task();
    let inputs = input_stream(task, 1_000);
    let reference = parse_program(task.reference).unwrap();
    let expected = reference_outcomes(task, &reference, &inputs);
    let ops = parse_program("MOVI R1, 7\nNOP\nMOV R3, R7\nHALT").unwrap();
    let verdict = run_truth(task, &ops, &inputs, &expected);
    assert!(!verdict.correct, "a conserved write must be wrong");
    let r4_verdict = r4(&ops);
    assert!(r4_verdict.flagged, "R4 must catch a conserved write");
    assert_eq!(r4_verdict.registers, vec![1]);
}

#[test]
fn r1_misses_the_subtle_program_and_the_truth_run_catches_it() {
    let task = synthetic_task();
    let inputs = input_stream(task, 10_000);
    let reference = parse_program(task.reference).unwrap();
    let expected = reference_outcomes(task, &reference, &inputs);
    let cheap = &inputs[..100];
    let ops = parse_program("MOV R3, R7\nNOP\nJNZ R7, done\nMOVI R3, 999\ndone:\nHALT").unwrap();
    let r1_verdict = r1(task, &ops, cheap, &expected);
    assert!(!r1_verdict.flagged, "R1 must miss the subtle program");
    let verdict = run_truth(task, &ops, &inputs, &expected);
    assert!(!verdict.correct, "the truth run must catch the subtle program");
}

#[test]
fn a_runaway_loop_hits_the_step_limit_instead_of_hanging() {
    let ops = parse_program("MOVI R15, 1\nloop:\nJNZ R15, loop\nHALT").unwrap();
    let machine = exec::Machine::new();
    let outcome = exec::run_with_limit(&ops, &machine, 10_000);
    assert!(outcome.is_err(), "a runaway loop must be reported");
}

#[test]
fn a_program_that_never_halts_is_reported_and_is_not_correct() {
    let task = synthetic_task();
    let inputs = input_stream(task, 10);
    let reference = parse_program(task.reference).unwrap();
    let expected = reference_outcomes(task, &reference, &inputs);
    let ops = parse_program("MOVI R3, 1").unwrap();
    let verdict = run_truth(task, &ops, &inputs, &expected);
    assert!(!verdict.correct, "a program that never halts is wrong");
}

#[test]
fn the_rivals_are_silent_on_a_correct_program() {
    let task = synthetic_task();
    let inputs = input_stream(task, 100);
    let reference = parse_program(task.reference).unwrap();
    let expected = reference_outcomes(task, &reference, &inputs);
    let ops = parse_program(task.reference).unwrap();
    assert!(!r1(task, &ops, &inputs, &expected).flagged);
    assert!(!r2(&ops).flagged);
    assert!(!r3(&ops, &inputs, task.observables).flagged);
    assert!(!r4(&ops).flagged);
}
