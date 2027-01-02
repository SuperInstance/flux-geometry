//! The prompt templates and the dialect framings.
//!
//! Six templates, two dialect framings, twelve tasks: **144 prompts**. The
//! six templates differ by **wording, not by sampling** — every template
//! asks for the same thing in a different voice, so a difference between two
//! template families is a difference of wording and not of the task.
//!
//! ## The two dialect framings
//!
//! The two dialects carry the **same program text**: a program written for
//! flux-core-rust is the same program written for flux-runtime-system-b,
//! because the model answers in the textual assembly and the assembly is
//! dialect-neutral. The framing says which runtime the text will be
//! assembled for and nothing else; it never changes what the model is asked
//! to do. That is why a full corpus is 144 instances but only 72 distinct
//! program texts.
//!
//! ## What every prompt carries
//!
//! * the **instruction set**, one instruction per line;
//! * the **register conventions**;
//! * the **observable contract**;
//! * **two worked examples**, one framed for each dialect;
//! * the template's own wording for the answer.

use flux_mutate::ops::Dialect;
use crate::tasks::TaskSpec;

/// The instruction set the model is given, one instruction per line.
pub const INSTRUCTION_SET: [&str; 8] = [
    "NOP",
    "HALT",
    "MOV rd, rs1",
    "MOVI rd, imm",
    "DEC rd",
    "LOAD rd, [rs1]",
    "STORE [rs1], rd",
    "JNZ rd, label",
];

/// The register conventions, as the prompt states them.
pub const REGISTER_CONVENTIONS: [&str; 7] = [
    "R0, R1, R2, R4 hold a conserved total of 20. They MUST NOT be written.",
    "R3 is the output register.",
    "R7, R8, R9, R11 are scratch registers.",
    "R15 is the branch condition register.",
    "R5 is the fuel register.",
    "R6 is the wind register.",
    "A label is written name: on a line of its own; JNZ rd, name branches to it.",
];

/// One prompt template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PromptTemplate {
    /// The template's stable id.
    pub id: &'static str,
    /// A short name.
    pub name: &'static str,
    /// The template's wording for the answer.
    pub ask: &'static str,
}

/// The six prompt templates.
pub const TEMPLATES: [PromptTemplate; 6] = [
    PromptTemplate {
        id: "tmpl-1",
        name: "direct",
        ask: "Write the program that satisfies the contract. Reply with the assembly and nothing else.",
    },
    PromptTemplate {
        id: "tmpl-2",
        name: "invariants",
        ask: "Two things before you write: the conserved registers are read-only, and the contract is checked at HALT. Then give the assembly and nothing else.",
    },
    PromptTemplate {
        id: "tmpl-3",
        name: "minimal",
        ask: "Give the shortest assembly that satisfies the contract. Output the assembly only.",
    },
    PromptTemplate {
        id: "tmpl-4",
        name: "checked",
        ask: "Write the assembly, checking each instruction against the contract as you go. Output the assembly only.",
    },
    PromptTemplate {
        id: "tmpl-5",
        name: "exact",
        ask: "Produce an assembly that satisfies every clause of the contract exactly. Output the assembly only, one instruction per line.",
    },
    PromptTemplate {
        id: "tmpl-6",
        name: "deliberate",
        ask: "Work out what the program has to do, then output the assembly. A comment line is allowed; a prose explanation is not.",
    },
];

/// One dialect framing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialectFraming {
    /// The dialect the framing is for.
    pub dialect: Dialect,
    /// A short name.
    pub name: &'static str,
    /// The framing paragraph.
    pub paragraph: &'static str,
}

/// The two dialect framings.
pub const FRAMINGS: [DialectFraming; 2] = [
    DialectFraming {
        dialect: Dialect::FluxCoreRust,
        name: "flux-core-rust",
        paragraph: "This program will be assembled for flux-core, the Rust runtime. The instruction set below is the whole instruction set: there is no other instruction, and an instruction that is not in the list does not exist. The text you write is the program itself, and it is the same text for both runtimes, so nothing in your answer depends on which runtime is named here.",
    },
    DialectFraming {
        dialect: Dialect::FluxRuntimeSystemB,
        name: "flux-runtime-system-b",
        paragraph: "This program will be assembled for flux-runtime System B, the Python runtime. The instruction set below is the whole instruction set: there is no other instruction, and an instruction that is not in the list does not exist. The text you write is the program itself, and it is the same text for both runtimes, so nothing in your answer depends on which runtime is named here.",
    },
];

/// The framing for a dialect, if there is one.
pub fn framing_for(dialect: Dialect) -> &'static DialectFraming {
    FRAMINGS
        .iter()
        .find(|framing| framing.dialect == dialect)
        .unwrap_or(&FRAMINGS[0])
}

/// What the prompt asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptMode {
    /// Write a program from the statement.
    Write,
    /// Fix the program's stated defect.
    Fix,
}

/// The first worked example, framed for flux-core-rust.
pub const EXAMPLE_CORE: &str = "Task: copy the value you are given into the output register.\nInput: at entry R7 holds a value x.\nContract: at HALT, R3 must hold x, and R0, R1, R2 and R4 must be unchanged.\nProgram:\nMOV R3, R7\nHALT\nWhy it is right: the only instruction that writes anything writes x into R3, and\nthe conserved registers are never touched.";

/// The second worked example, framed for flux-runtime-system-b.
pub const EXAMPLE_SYSTEM_B: &str = "Task: copy the value you are given into the output register and decrement it once.\nInput: at entry R7 holds a value x of at least 1.\nContract: at HALT, R3 must hold x - 1, and R0, R1, R2 and R4 must be unchanged.\nProgram:\nMOV R3, R7\nNOP\nDEC R3\nHALT\nWhy it is right: the copy puts x into R3, the DEC takes one off it, and the\nconserved registers are never touched. The NOP does nothing at all: it only\nkeeps the two neighbouring instructions from sharing a register.";

/// Render the prompt for a task, a template, a dialect and a mode.
///
/// The rendered text is exactly what the model is given.
pub fn render_prompt(
    task: &TaskSpec,
    template: &PromptTemplate,
    framing: &DialectFraming,
    mode: PromptMode,
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "TASK {} - {}\n\n",
        task.id, task.title
    ));
    out.push_str(framing.paragraph);
    out.push_str("\n\n");

    out.push_str("## The task\n");
    out.push_str(task.statement);
    out.push_str("\n\n");
    out.push_str("Input: ");
    out.push_str(task.inputs_text);
    out.push_str("\n\n");

    out.push_str("## The instruction set (one instruction per line)\n");
    for instruction in INSTRUCTION_SET {
        out.push_str(instruction);
        out.push('\n');
    }
    out.push('\n');

    out.push_str("## The register conventions\n");
    for convention in REGISTER_CONVENTIONS {
        out.push_str("- ");
        out.push_str(convention);
        out.push('\n');
    }
    out.push('\n');

    out.push_str("## The observable contract\n");
    out.push_str(task.contract_text);
    out.push_str("\n\n");

    out.push_str("## Worked example 1 (flux-core-rust)\n");
    out.push_str(EXAMPLE_CORE);
    out.push_str("\n\n");

    out.push_str("## Worked example 2 (flux-runtime-system-b)\n");
    out.push_str(EXAMPLE_SYSTEM_B);
    out.push_str("\n\n");

    if mode == PromptMode::Fix {
        out.push_str("## The program to fix\n");
        for line in task.defective_program.lines() {
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
        out.push_str("## The defect\n");
        out.push_str(task.defect_description);
        out.push_str("\n\n");
    }

    out.push_str("## Your answer\n");
    out.push_str(template.ask);
    out.push('\n');
    out
}
