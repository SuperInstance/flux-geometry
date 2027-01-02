//! The extraction rule: the program is what the model wrote, not the prose
//! around it — and a malformed instruction stays in, so that a model is
//! judged on the program it actually wrote.

use flux_model_corpus::parse::{extract_program, parse_program};

fn fence() -> String {
    // A code fence, built rather than written, so that this file stays
    // readable.
    String::from('\u{60}').repeat(3)
}

#[test]
fn a_clean_answer_is_its_own_program() {
    let answer = "MOV R3, R7\nHALT\n";
    assert_eq!(extract_program(answer), "MOV R3, R7\nHALT");
}

#[test]
fn a_fenced_block_inside_prose_is_the_program() {
    let answer = format!(
        "The program must be correct for both runtimes.\n\n{}\nMOV R3, R7\nHALT\n{}\n\nThe program simply moves the value.\n",
        fence(),
        fence()
    );
    let program = extract_program(&answer);
    assert_eq!(program, "MOV R3, R7\nHALT");
}

#[test]
fn prose_that_starts_with_an_instruction_word_is_not_the_program() {
    let answer = "MOV R3, R7 is the copy that the contract asks for.\nMOV R3, R7\nHALT\n";
    let program = extract_program(answer);
    assert_eq!(program, "MOV R3, R7\nHALT");
}

#[test]
fn a_malformed_instruction_stays_in_and_fails_to_parse() {
    let answer = "MOV R3, R99\nHALT\n";
    let program = extract_program(answer);
    assert_eq!(program, "MOV R3, R99\nHALT");
    assert!(parse_program(&program).is_err());
}

#[test]
fn an_answer_with_no_program_has_none() {
    let answer = "I am sorry, I cannot help with that request.\n";
    assert_eq!(extract_program(answer), "");
}

#[test]
fn a_label_line_is_part_of_the_program() {
    let answer = "here:\nMOV R3, R7\nJNZ R15, here\nHALT\n";
    let program = extract_program(answer);
    assert_eq!(program, "here:\nMOV R3, R7\nJNZ R15, here\nHALT");
}

#[test]
fn the_end_of_text_marker_is_dropped_and_the_instruction_stays() {
    // The engine prints the marker when the model stops, and it sits on
    // the last instruction. The program is the program, and the marker is
    // not a mistake.
    let answer = "MOV R3, R7\nHALT [end of text]";
    let program = extract_program(answer);
    assert_eq!(program, "MOV R3, R7\nHALT");
    assert!(parse_program(&program).is_ok());
}

#[test]
fn a_marker_on_a_line_of_its_own_goes_with_the_prose() {
    let answer = "MOV R3, R7\nHALT\n[end of text]\n";
    assert_eq!(extract_program(answer), "MOV R3, R7\nHALT");
}

#[test]
fn the_marker_is_dropped_whatever_its_case() {
    let answer = "MOV R3, R7\nHALT [END OF TEXT]";
    assert_eq!(extract_program(answer), "MOV R3, R7\nHALT");
}
