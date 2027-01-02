//! The parser must never panic, whatever the model writes.
//!
//! The model's text is untrusted input. A parser that panics on it takes
//! the whole run down, so every failure has to be an error value.

use flux_model_corpus::parse::{parse_program, ParseError};
use flux_mutate::rng::Rng;

#[test]
fn empty_text_is_an_error_and_not_a_panic() {
    assert_eq!(parse_program(""), Err(ParseError::EmptyProgram));
    assert_eq!(parse_program("   \n\n"), Err(ParseError::EmptyProgram));
    assert_eq!(
        parse_program("# only a comment\n// and another\n"),
        Err(ParseError::EmptyProgram)
    );
}

#[test]
fn truncated_instructions_are_errors() {
    for text in [
        "MOV",
        "MOV R3",
        "MOVI R3,",
        "LOAD R3, [",
        "STORE [R10],",
        "JNZ R15,",
        "DEC",
        "MOV R3, R7 extra",
    ] {
        assert!(parse_program(text).is_err(), "{:?} must not parse", text);
    }
}

#[test]
fn unknown_registers_and_immediates_are_errors() {
    assert!(matches!(
        parse_program("MOV R999, R1"),
        Err(ParseError::BadRegister { .. })
    ));
    assert!(matches!(
        parse_program("MOV R3, R64"),
        Err(ParseError::BadRegister { .. })
    ));
    assert!(matches!(
        parse_program("MOVI R3, 99999999999999999999"),
        Err(ParseError::BadImmediate { .. })
    ));
    assert!(matches!(
        parse_program("MOVI R3, twelve"),
        Err(ParseError::BadImmediate { .. })
    ));
}

#[test]
fn labels_are_resolved_and_mistakes_are_errors() {
    let program = parse_program("loop:\nDEC R7\nJNZ R7, loop\nHALT").unwrap();
    assert_eq!(program.len(), 3);
    assert!(matches!(
        parse_program("JNZ R15, nowhere"),
        Err(ParseError::UnknownLabel { .. })
    ));
    assert!(matches!(
        parse_program("a:\nNOP\na:\nNOP"),
        Err(ParseError::DuplicateLabel { .. })
    ));
}

#[test]
fn huge_input_is_rejected_rather_than_read() {
    let huge = "NOP\n".repeat(400_000);
    assert!(matches!(
        parse_program(&huge),
        Err(ParseError::InputTooLarge { .. })
    ));
}

#[test]
fn adversarial_text_never_panics() {
    let mut rng = Rng::new(0xB1_0BAD_0000_0001);
    let alphabet: Vec<char> = "MOVI JNZXR0123456789,[]#\n\t;: -+".chars().collect();
    for _ in 0..20_000 {
        let length = rng.below(64) as usize;
        let mut text = String::new();
        for _ in 0..length {
            let index = rng.below(alphabet.len() as u64) as usize;
            text.push(alphabet[index]);
        }
        // The only requirement is that this returns.
        let _ = parse_program(&text);
    }
}

#[test]
fn a_program_of_nonsense_parses_to_an_error_and_never_panics() {
    let mut rng = Rng::new(0xB1_0BAD_0000_0002);
    for _ in 0..2_000 {
        let mut text = String::new();
        let lines = rng.below(12) as usize + 1;
        for _ in 0..lines {
            text.push_str("MOV ");
            text.push_str(&rng.next_u64().to_string());
            text.push('\n');
        }
        assert!(parse_program(&text).is_err());
    }
}
