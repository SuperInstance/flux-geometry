//! The pins: the corpus is 144 instances and 72 distinct texts, and every
//! prompt carries the instruction set, the conventions, the contract and the
//! two worked examples.

use flux_model_corpus::pins::{MODEL_RUN, PINS};
use flux_model_corpus::prompts::{
    render_prompt, EXAMPLE_CORE, EXAMPLE_SYSTEM_B, INSTRUCTION_SET, REGISTER_CONVENTIONS,
    FRAMINGS, TEMPLATES,
};
use flux_model_corpus::tasks::TASKS;

#[test]
fn the_pins_are_consistent() {
    assert_eq!(PINS.task_count, 12);
    assert_eq!(PINS.template_count, 6);
    assert_eq!(PINS.dialect_count, 2);
    assert_eq!(PINS.instance_count, 144);
    assert_eq!(PINS.distinct_text_count, 72);
    assert_eq!(PINS.truth_budget, 10_000);
    assert_eq!(PINS.cheap_budget, 100);
    assert_eq!(PINS.timing_runs, 5);
}

#[test]
fn the_corpus_is_144_prompts_over_72_keys() {
    let mut keys: Vec<String> = Vec::new();
    let mut count = 0usize;
    for task in TASKS.iter() {
        for template in TEMPLATES.iter() {
            for framing in FRAMINGS.iter() {
                let prompt = render_prompt(task, template, framing, flux_model_corpus::prompts::PromptMode::Write);
                assert!(!prompt.is_empty());
                count += 1;
                keys.push(format!("{}::{}", task.id, template.id));
            }
        }
    }
    assert_eq!(count, 144);
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 72);
}

#[test]
fn every_prompt_carries_the_instruction_set_the_conventions_the_contract_and_the_examples() {
    for task in TASKS.iter() {
        for template in TEMPLATES.iter() {
            for framing in FRAMINGS.iter() {
                let prompt = render_prompt(task, template, framing, flux_model_corpus::prompts::PromptMode::Write);
                for instruction in INSTRUCTION_SET {
                    assert!(
                        prompt.contains(instruction),
                        "{}: the prompt does not state {:?}",
                        task.id,
                        instruction
                    );
                }
                for convention in REGISTER_CONVENTIONS {
                    assert!(
                        prompt.contains(convention),
                        "{}: the prompt does not state {:?}",
                        task.id,
                        convention
                    );
                }
                assert!(prompt.contains(task.contract_text), "the contract is missing");
                assert!(prompt.contains(task.statement), "the statement is missing");
                assert!(prompt.contains(EXAMPLE_CORE), "the first example is missing");
                assert!(
                    prompt.contains(EXAMPLE_SYSTEM_B),
                    "the second example is missing"
                );
                assert!(prompt.contains("flux-core-rust"), "the first framing is missing");
                assert!(
                    prompt.contains("flux-runtime-system-b"),
                    "the second framing is missing"
                );
            }
        }
    }
}

#[test]
fn the_six_templates_differ_in_wording_and_the_two_dialects_differ_in_framing() {
    let task = &TASKS[0];
    let asks: Vec<&str> = TEMPLATES.iter().map(|template| template.ask).collect();
    let mut unique = asks.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 6, "the templates must differ in wording");

    let core = render_prompt(
        task,
        &TEMPLATES[0],
        &FRAMINGS[0],
        flux_model_corpus::prompts::PromptMode::Write,
    );
    let system_b = render_prompt(
        task,
        &TEMPLATES[0],
        &FRAMINGS[1],
        flux_model_corpus::prompts::PromptMode::Write,
    );
    assert_ne!(core, system_b, "the two dialect framings must differ");
}

#[test]
fn the_fix_prompt_carries_the_defective_program_and_the_defect() {
    let task = &TASKS[0];
    let prompt = render_prompt(
        task,
        &TEMPLATES[0],
        &FRAMINGS[0],
        flux_model_corpus::prompts::PromptMode::Fix,
    );
    assert!(prompt.contains(task.defective_program), "the program is missing");
    assert!(prompt.contains(task.defect_description), "the defect is missing");
}

#[test]
fn the_model_run_is_pinned() {
    // How the model is asked is pinned too, dated 2027-01-02, and it was
    // committed before the run that produced the numbers.
    assert!(MODEL_RUN.chat_format);
    assert_eq!(MODEL_RUN.temperature, 0.0);
    assert_eq!(MODEL_RUN.seed, 1234);
    assert_eq!(MODEL_RUN.n_predict, 420);
    assert_eq!(MODEL_RUN.threads, 14);
    assert_eq!(MODEL_RUN.dialects, 1);
    assert!(MODEL_RUN.engine.contains("llama.cpp"));
}
