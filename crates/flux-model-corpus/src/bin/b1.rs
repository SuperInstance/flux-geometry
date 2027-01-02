//! The `b1` command-line tool of experiment B1.
//!
//! Three subcommands:
//!
//! * `prompts --out <dir>` — write every prompt file and the manifest;
//! * `selftest` — run the harness over the synthetic corpus and print the
//!   tables;
//! * `score --out <model_outputs.jsonl> --artifacts <dir>` — ingest real
//!   model outputs, produce the artifacts, and print the tables.
//!
//! The tool has no dependency beyond the crate itself: it parses its own
//! arguments and writes its own JSON.

use flux_model_corpus::json::Json;
use flux_model_corpus::prompts::{framing_for, render_prompt, PromptMode, FRAMINGS, TEMPLATES};
use flux_model_corpus::score::{
    metrics_table, parse_instances, pass_mark_table, prediction_table, program_table,
    programs_jsonl, report_json,
};
use flux_model_corpus::tasks::TASKS;
use flux_model_corpus::pins::PINS;
use std::fs;
use std::path::Path;

/// The tool's own usage.
fn usage() -> String {
    "b1 - the harness of experiment B1\n\nUSAGE:\n  b1 prompts --out <dir> [--mode write|fix]\n  b1 selftest\n  b1 score --out <model_outputs.jsonl> --artifacts <dir>\n  b1 tasks\n"
    .to_string()
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = match arguments.first() {
        Some(command) => command.clone(),
        None => {
            print!("{}", usage());
            std::process::exit(2);
        }
    };
    let rest = &arguments[1..];
    let code = match command.as_str() {
        "prompts" => prompts(rest),
        "selftest" => selftest(),
        "score" => score(rest),
        "tasks" => tasks(),
        "--help" | "-h" | "help" => {
            print!("{}", usage());
            0
        }
        other => {
            eprintln!("b1: unknown command '{}'\n", other);
            print!("{}", usage());
            2
        }
    };
    std::process::exit(code);
}

/// The value of a flag.
fn flag(arguments: &[String], name: &str) -> Option<String> {
    let mut index = 0usize;
    while index < arguments.len() {
        if arguments[index] == name {
            return arguments.get(index + 1).cloned();
        }
        index += 1;
    }
    None
}

/// Write every prompt file and the manifest.
fn prompts(arguments: &[String]) -> i32 {
    let out = match flag(arguments, "--out") {
        Some(out) => out,
        None => {
            eprintln!("b1 prompts: --out <dir> is required");
            return 2;
        }
    };
    let mode = match flag(arguments, "--mode").as_deref() {
        Some("fix") => PromptMode::Fix,
        Some("write") | None => PromptMode::Write,
        Some(other) => {
            eprintln!("b1 prompts: unknown mode '{}'", other);
            return 2;
        }
    };
    let directory = Path::new(&out);
    if let Err(error) = fs::create_dir_all(directory) {
        eprintln!("b1 prompts: cannot create {}: {}", directory.display(), error);
        return 1;
    }
    let mut entries: Vec<Json> = Vec::new();
    let mut written = 0usize;
    for task in TASKS.iter() {
        for template in TEMPLATES.iter() {
            for framing in FRAMINGS.iter() {
                let text = render_prompt(task, template, framing, mode);
                let name = format!(
                    "{}__{}__{}.txt",
                    task.id,
                    template.id,
                    framing.name
                );
                let path = directory.join(&name);
                if let Err(error) = fs::write(&path, text.as_bytes()) {
                    eprintln!("b1 prompts: cannot write {}: {}", path.display(), error);
                    return 1;
                }
                written += 1;
                entries.push(Json::Object(vec![
                    ("file".to_string(), Json::string(&name)),
                    ("task_id".to_string(), Json::string(task.id)),
                    ("variant".to_string(), Json::string(template.id)),
                    ("dialect".to_string(), Json::string(framing.name)),
                    (
                        "key".to_string(),
                        Json::string(&format!("{}::{}", task.id, template.id)),
                    ),
                    ("prompt".to_string(), Json::string(&text)),
                ]));
            }
        }
    }
    let manifest = Json::Object(vec![
        ("experiment".to_string(), Json::string("B1")),
        (
            "mode".to_string(),
            Json::string(match mode {
                PromptMode::Write => "write",
                PromptMode::Fix => "fix",
            }),
        ),
        ("task_count".to_string(), Json::int(TASKS.len() as i64)),
        (
            "template_count".to_string(),
            Json::int(TEMPLATES.len() as i64),
        ),
        (
            "dialect_count".to_string(),
            Json::int(FRAMINGS.len() as i64),
        ),
        (
            "instance_count".to_string(),
            Json::int(PINS.instance_count as i64),
        ),
        (
            "distinct_text_count".to_string(),
            Json::int(PINS.distinct_text_count as i64),
        ),
        ("prompt_count".to_string(), Json::int(written as i64)),
        ("entries".to_string(), Json::Array(entries)),
    ]);
    let manifest_path = directory.join("manifest.json");
    if let Err(error) = fs::write(&manifest_path, manifest.to_string().as_bytes()) {
        eprintln!(
            "b1 prompts: cannot write {}: {}",
            manifest_path.display(),
            error
        );
        return 1;
    }
    println!(
        "wrote {} prompt files and {} to {}",
        written,
        manifest_path.display(),
        directory.display()
    );
    0
}

/// Run the self-test.
fn selftest() -> i32 {
    print!("{}", flux_model_corpus::score::selftest());
    0
}

/// Ingest model outputs and score them.
fn score(arguments: &[String]) -> i32 {
    let out = match flag(arguments, "--out") {
        Some(out) => out,
        None => {
            eprintln!("b1 score: --out <model_outputs.jsonl> is required");
            return 2;
        }
    };
    let artifacts = match flag(arguments, "--artifacts") {
        Some(artifacts) => artifacts,
        None => {
            eprintln!("b1 score: --artifacts <dir> is required");
            return 2;
        }
    };
    let text = match fs::read_to_string(&out) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("b1 score: cannot read {}: {}", out, error);
            return 1;
        }
    };
    let (instances, issues) = parse_instances(&text);
    let report = flux_model_corpus::score::score(&instances, issues.clone(), true);

    let directory = Path::new(&artifacts);
    if let Err(error) = fs::create_dir_all(directory) {
        eprintln!("b1 score: cannot create {}: {}", directory.display(), error);
        return 1;
    }
    let programs_path = directory.join("programs.jsonl");
    if let Err(error) = fs::write(&programs_path, programs_jsonl(&report.programs).as_bytes()) {
        eprintln!("b1 score: cannot write {}: {}", programs_path.display(), error);
        return 1;
    }
    let report_path = directory.join("report.json");
    if let Err(error) = fs::write(&report_path, report_json(&report).to_string().as_bytes()) {
        eprintln!("b1 score: cannot write {}: {}", report_path.display(), error);
        return 1;
    }
    let timing_path = directory.join("timing.json");
    let timing = Json::Object(vec![
        (
            "g_median_us".to_string(),
            Json::Float(report.metrics.m5_g_micros),
        ),
        (
            "r1_median_us".to_string(),
            Json::Float(report.metrics.m5_r1_micros),
        ),
        (
            "discarded_runs".to_string(),
            Json::int(report.discarded_timing_runs as i64),
        ),
        (
            "corpus_wall_clock_us".to_string(),
            Json::Array(
                report
                    .timing_corpus
                    .iter()
                    .map(|(mode, name, micros)| {
                        Json::Object(vec![
                            ("mode".to_string(), Json::string(match mode {
                                flux_model_corpus::timing::CoreMode::One => "one-core",
                                flux_model_corpus::timing::CoreMode::All => "all-cores",
                            })),
                            ("workload".to_string(), Json::string(name)),
                            ("micros".to_string(), Json::Float(*micros)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ]);
    if let Err(error) = fs::write(&timing_path, timing.to_string().as_bytes()) {
        eprintln!("b1 score: cannot write {}: {}", timing_path.display(), error);
        return 1;
    }

    print!("{}", program_table(&report.programs));
    println!();
    print!("{}", metrics_table(&report.metrics));
    println!();
    print!("{}", pass_mark_table(&report.pass_marks));
    println!();
    print!("{}", prediction_table(&report.predictions));
    println!();
    println!(
        "instances: {} | distinct texts: {} | parsed instances: {} | parsed distinct: {}",
        report.instances, report.distinct, report.parsed_instances, report.parsed_distinct
    );
    println!(
        "answers with prose around the program: {} | answers with no program: {}",
        report.extracted_from_prose, report.no_program
    );
    println!(
        "timing: discarded runs under load: {}",
        report.discarded_timing_runs
    );
    for (mode, name, micros) in &report.timing_corpus {
        println!(
            "  corpus wall clock, {:?}, {}: {:.0} us",
            mode, name, micros
        );
    }
    if !issues.is_empty() {
        println!("issues:");
        for issue in &issues {
            println!("  {}", issue);
        }
    }
    println!("artifacts: {}", directory.display());
    0
}

/// List the task set.
fn tasks() -> i32 {
    println!("{} tasks", TASKS.len());
    for task in TASKS.iter() {
        println!(
            "  {}  difficulty {}  features [{}]  {}",
            task.id,
            task.difficulty,
            task.features.join(", "),
            task.title
        );
    }
    let _ = framing_for(flux_mutate::ops::Dialect::FluxCoreRust);
    0
}
