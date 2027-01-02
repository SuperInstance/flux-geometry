//! The task set: the references are correct, the defects are real, and
//! the geometric check is silent on a correct program.

use flux_model_corpus::exec;
use flux_model_corpus::geo::g_check;
use flux_model_corpus::parse::parse_program;
use flux_model_corpus::tasks::TASKS;
use flux_model_corpus::truth::{conserved_writes, input_stream, reference_outcomes};

#[test]
fn there_are_twelve_tasks_with_distinct_ids() {
    assert_eq!(TASKS.len(), 12);
    let mut ids: Vec<&str> = TASKS.iter().map(|task| task.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 12);
}

#[test]
fn every_reference_parses_and_satisfies_its_contract() {
    for task in TASKS.iter() {
        let ops = parse_program(task.reference).expect("the reference must parse");
        let inputs = input_stream(task, 1_000);
        for input in &inputs {
            let machine = flux_model_corpus::truth::machine_of(input);
            let outcome = exec::run(&ops, &machine).expect("the reference must finish");
            for (register, expected) in (task.contract)(input) {
                assert_eq!(
                    outcome.reg(register),
                    expected,
                    "{} on input {:?}",
                    task.id,
                    input
                );
            }
        }
    }
}

#[test]
fn every_reference_leaves_the_conserved_registers_alone() {
    for task in TASKS.iter() {
        let ops = parse_program(task.reference).expect("the reference must parse");
        assert!(
            conserved_writes(&ops).is_empty(),
            "{} writes a conserved register",
            task.id
        );
    }
}

#[test]
fn every_stated_defect_is_a_real_defect() {
    for task in TASKS.iter() {
        let ops = parse_program(task.defective_program).expect("the defect must parse");
        let writes = conserved_writes(&ops);
        if !writes.is_empty() {
            // The defect breaks the conserved total: the truth rule calls it
            // wrong even when the observables happen to match.
            continue;
        }
        let reference = parse_program(task.reference).unwrap();
        let inputs = input_stream(task, 1_000);
        let expected = reference_outcomes(task, &reference, &inputs);
        let mut mismatch = false;
        for (index, input) in inputs.iter().enumerate() {
            let machine = flux_model_corpus::truth::machine_of(input);
            let found = exec::run(&ops, &machine).expect("the defective program must finish");
            let want = expected[index].as_ref().expect("the reference must finish");
            for &register in task.observables {
                if found.reg(register) != want.reg(register) {
                    mismatch = true;
                }
            }
            if mismatch {
                break;
            }
        }
        assert!(
            mismatch,
            "{}: the stated defect is not a defect",
            task.id
        );
    }
}

#[test]
fn the_geometric_check_is_silent_on_every_reference() {
    for task in TASKS.iter() {
        let ops = parse_program(task.reference).expect("the reference must parse");
        let report = g_check(&ops);
        assert!(
            !report.flagged,
            "{}: G flagged a correct program ({})",
            task.id,
            report.note
        );
    }
}
