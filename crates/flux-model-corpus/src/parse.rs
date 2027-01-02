//! The textual-assembly parser: model text (untrusted) to instructions.
//!
//! The model is handed a small textual assembly and answers with the same
//! textual assembly. That answer is **untrusted input**, so every failure
//! path in this module returns a `Result` with an error enum, and **no
//! input can make the parser panic** — not truncated text, not empty text,
//! not a hundred megabytes of text, not a label that does not exist, not a
//! register that does not exist.
//!
//! ## The grammar
//!
//! ```text
//! program   := line*
//! line      := comment | label | instruction
//! comment   := anything up to '#' or '//'
//! label     := identifier ':'
//! instruction := "NOP"
//!             | "HALT"
//!             | "MOV"   reg ',' reg
//!             | "MOVI"  reg ',' integer
//!             | "DEC"   reg
//!             | "LOAD"  reg ',' '[' reg ']'
//!             | "STORE" '[' reg ']' ',' reg
//!             | "JNZ"   reg ',' label
//! ```
//!
//! * Blank lines are ignored; `#` and `//` start a comment that runs to
//!   the end of the line.
//! * Mnemonics and register names are case-insensitive; the canonical form is
//!   upper case and `R<n>`.
//! * A label resolves to the **instruction index** of the instruction it
//!   precedes, so `JNZ R15, loop` branches to that index.
//! * A branch target may also be written as a plain instruction index. That
//!   is an extension, documented here: it is accepted because a model that
//!   writes `JNZ R15, 7` has written a program, not a non-program.
//!
//! The parser is deliberately small: it recognises the instruction set the
//! model is given and nothing else. It never guesses.

use flux_mutate::ops::Op;
use std::collections::BTreeMap;
use std::fmt;

/// The maximum number of bytes the parser will read.
pub const MAX_INPUT_BYTES: usize = 1 << 20;

/// The maximum number of lines the parser will read.
pub const MAX_LINES: usize = 100_000;

/// The maximum length of one line, in bytes.
pub const MAX_LINE_LEN: usize = 4096;

/// The maximum number of instructions in one program.
pub const MAX_INSTRUCTIONS: usize = 50_000;

/// The number of registers the parser accepts.
pub const REGISTER_COUNT: usize = 64;

/// Why a program did not parse.
///
/// Every variant carries the **line number** where the failure was found, so
/// a parse failure is reportable rather than a shrug.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// The input was longer than `MAX_INPUT_BYTES`.
    InputTooLarge {
        /// The length of the input, in bytes.
        bytes: usize,
        /// The limit that was exceeded.
        limit: usize,
    },
    /// The input had more lines than `MAX_LINES`.
    TooManyLines {
        /// The number of lines read.
        lines: usize,
        /// The limit that was exceeded.
        limit: usize,
    },
    /// One line was longer than `MAX_LINE_LEN`.
    LineTooLong {
        /// The line number.
        line: usize,
        /// The length of the line, in bytes.
        length: usize,
        /// The limit that was exceeded.
        limit: usize,
    },
    /// The program had more instructions than `MAX_INSTRUCTIONS`.
    TooManyInstructions {
        /// The limit that was exceeded.
        limit: usize,
    },
    /// The text held no instruction at all.
    EmptyProgram,
    /// The mnemonic is not in the instruction set.
    UnknownMnemonic {
        /// The line number.
        line: usize,
        /// The mnemonic that was not recognised.
        mnemonic: String,
    },
    /// A branch named a label that does not exist.
    UnknownLabel {
        /// The line number.
        line: usize,
        /// The label that was not found.
        label: String,
    },
    /// Two labels share a name.
    DuplicateLabel {
        /// The line number.
        line: usize,
        /// The duplicated label.
        label: String,
    },
    /// A label stands in front of no instruction.
    LabelWithoutInstruction {
        /// The line number.
        line: usize,
        /// The label.
        label: String,
    },
    /// An operand is not a register.
    BadRegister {
        /// The line number.
        line: usize,
        /// The offending token.
        token: String,
    },
    /// An operand is not an integer.
    BadImmediate {
        /// The line number.
        line: usize,
        /// The offending token.
        token: String,
    },
    /// An instruction is missing an operand.
    MissingOperand {
        /// The line number.
        line: usize,
        /// The instruction that was short.
        instruction: String,
    },
    /// An instruction has an operand it does not take.
    UnexpectedToken {
        /// The line number.
        line: usize,
        /// The offending token.
        token: String,
    },
    /// A branch target is outside the program.
    BranchTargetOutOfRange {
        /// The line number.
        line: usize,
        /// The target index.
        target: usize,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::InputTooLarge { bytes, limit } => {
                write!(f, "input is {bytes} bytes, the limit is {limit}")
            }
            ParseError::TooManyLines { lines, limit } => {
                write!(f, "input has {lines} lines, the limit is {limit}")
            }
            ParseError::LineTooLong { line, length, limit } => {
                write!(f, "line {line} is {length} bytes, the limit is {limit}")
            }
            ParseError::TooManyInstructions { limit } => {
                write!(f, "program has more than {limit} instructions")
            }
            ParseError::EmptyProgram => write!(f, "the program holds no instruction"),
            ParseError::UnknownMnemonic { line, mnemonic } => {
                write!(f, "line {line}: unknown instruction '{mnemonic}'")
            }
            ParseError::UnknownLabel { line, label } => {
                write!(f, "line {line}: unknown label '{label}'")
            }
            ParseError::DuplicateLabel { line, label } => {
                write!(f, "line {line}: label '{label}' is defined twice")
            }
            ParseError::LabelWithoutInstruction { line, label } => {
                write!(f, "line {line}: label '{label}' stands in front of no instruction")
            }
            ParseError::BadRegister { line, token } => {
                write!(f, "line {line}: '{token}' is not a register")
            }
            ParseError::BadImmediate { line, token } => {
                write!(f, "line {line}: '{token}' is not an integer")
            }
            ParseError::MissingOperand { line, instruction } => {
                write!(f, "line {line}: '{instruction}' is missing an operand")
            }
            ParseError::UnexpectedToken { line, token } => {
                write!(f, "line {line}: unexpected token '{token}'")
            }
            ParseError::BranchTargetOutOfRange { line, target } => {
                write!(f, "line {line}: branch target {target} is outside the program")
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// One parsed instruction, before its branch target is resolved.
struct Parsed {
    op: Op,
    /// The target a branch names, if this instruction is a branch.
    target: Option<Target>,
}

/// Where a branch points.
enum Target {
    /// A label, resolved to an instruction index after the whole program is read.
    Label(String),
    /// An instruction index, written directly.
    Index(usize),
}

/// Parse a program from the model's textual assembly.
///
/// The text is untrusted: every failure is a `ParseError`, and this function
/// never panics.
pub fn parse_program(text: &str) -> Result<Vec<Op>, ParseError> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(ParseError::InputTooLarge {
            bytes: text.len(),
            limit: MAX_INPUT_BYTES,
        });
    }
    let mut ops: Vec<Op> = Vec::new();
    let mut labels: BTreeMap<String, usize> = BTreeMap::new();
    let mut pending: Vec<(usize, usize, Target)> = Vec::new();
    let mut lines = 0usize;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        lines += 1;
        if lines > MAX_LINES {
            return Err(ParseError::TooManyLines {
                lines,
                limit: MAX_LINES,
            });
        }
        if raw.len() > MAX_LINE_LEN {
            return Err(ParseError::LineTooLong {
                line,
                length: raw.len(),
                limit: MAX_LINE_LEN,
            });
        }
        let trimmed = strip_comment(raw).trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(label) = parse_label(trimmed) {
            if labels.contains_key(&label) {
                return Err(ParseError::DuplicateLabel { line, label });
            }
            if ops.len() >= MAX_INSTRUCTIONS {
                return Err(ParseError::TooManyInstructions {
                    limit: MAX_INSTRUCTIONS,
                });
            }
            labels.insert(label, ops.len());
            continue;
        }
        if ops.len() >= MAX_INSTRUCTIONS {
            return Err(ParseError::TooManyInstructions {
                limit: MAX_INSTRUCTIONS,
            });
        }
        let parsed = parse_instruction(trimmed, line)?;
        if let Some(target) = parsed.target {
            pending.push((ops.len(), line, target));
        }
        ops.push(parsed.op);
    }
    if ops.is_empty() {
        return Err(ParseError::EmptyProgram);
    }
    for (index, line, target) in pending {
        let resolved = match target {
            Target::Index(index) => index,
            Target::Label(label) => match labels.get(&label) {
                Some(resolved) => *resolved,
                None => return Err(ParseError::UnknownLabel { line, label }),
            },
        };
        if resolved >= ops.len() {
            return Err(ParseError::BranchTargetOutOfRange {
                line,
                target: resolved,
            });
        }
        ops[index] = match ops[index] {
            Op::Jnz { cond, .. } => Op::Jnz {
                cond,
                target: resolved,
            },
            other => other,
        };
    }
    Ok(ops)
}

/// The canonical form of a program text, used to deduplicate instances.
///
/// The canonical form drops comments and blank lines and trims each line,
/// so two answers that differ only in whitespace are one program. It does
/// **not** try to normalise the instructions themselves: two programs that
/// differ in an operand are two programs.
pub fn canonical_text(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for raw in text.lines() {
        let trimmed = strip_comment(raw).trim();
        if !trimmed.is_empty() {
            lines.push(trimmed);
        }
    }
    lines.join("\n")
}

/// Strip a trailing comment from a line.
fn strip_comment(line: &str) -> &str {
    let hash = line.find('#');
    let slashes = line.find("//");
    match (hash, slashes) {
        (None, None) => line,
        (Some(h), None) => &line[..h],
        (None, Some(s)) => &line[..s],
        (Some(h), Some(s)) => &line[..h.min(s)],
    }
}

/// Read a label, if the line is one.
fn parse_label(text: &str) -> Option<String> {
    let body = text.strip_suffix(':')?;
    if body.is_empty() {
        return None;
    }
    let mut chars = body.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    for c in body.chars() {
        if !(c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
    }
    Some(body.to_string())
}

/// Read a register, if the token is one.
fn parse_register(token: &str) -> Option<u8> {
    let rest = match token.strip_prefix('R') {
        Some(rest) => rest,
        None => token.strip_prefix('r')?,
    };
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: usize = rest.parse().ok()?;
    if value >= REGISTER_COUNT {
        return None;
    }
    Some(value as u8)
}

/// Read an integer immediate, if the token is one.
fn parse_immediate(token: &str) -> Option<i32> {
    let (negative, digits) = match token.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, token.strip_prefix('+').unwrap_or(token)),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let magnitude: i64 = digits.parse().ok()?;
    let value = if negative { -magnitude } else { magnitude };
    if value > i32::MAX as i64 || value < i32::MIN as i64 {
        return None;
    }
    Some(value as i32)
}

/// Split an instruction into its mnemonic and operands.
fn tokenize(text: &str) -> Vec<String> {
    text.replace(',', " ")
        .split_whitespace()
        .map(|token| token.to_string())
        .collect()
}

/// Parse one instruction.
fn parse_instruction(text: &str, line: usize) -> Result<Parsed, ParseError> {
    let tokens = tokenize(text);
    let mnemonic = match tokens.first() {
        Some(first) => first.to_ascii_uppercase(),
        None => {
            return Err(ParseError::UnknownMnemonic {
                line,
                mnemonic: String::new(),
            })
        }
    };
    let operands = &tokens[1..];
    let need = |n: usize| -> Result<(), ParseError> {
        if operands.len() < n {
            Err(ParseError::MissingOperand {
                line,
                instruction: mnemonic.clone(),
            })
        } else {
            Ok(())
        }
    };
    let no_more = |n: usize| -> Result<(), ParseError> {
        if operands.len() > n {
            Err(ParseError::UnexpectedToken {
                line,
                token: operands[n].clone(),
            })
        } else {
            Ok(())
        }
    };
    let register = |token: &str| -> Result<u8, ParseError> {
        parse_register(token).ok_or_else(|| ParseError::BadRegister {
            line,
            token: token.to_string(),
        })
    };
    match mnemonic.as_str() {
        "NOP" | "HALT" => {
            need(0)?;
            no_more(0)?;
            let op = if mnemonic == "NOP" { Op::Nop } else { Op::Halt };
            Ok(Parsed { op, target: None })
        }
        "MOV" => {
            need(2)?;
            no_more(2)?;
            let dst = register(&operands[0])?;
            let src = register(&operands[1])?;
            Ok(Parsed {
                op: Op::Mov { dst, src },
                target: None,
            })
        }
        "MOVI" => {
            need(2)?;
            no_more(2)?;
            let dst = register(&operands[0])?;
            let imm = parse_immediate(&operands[1]).ok_or_else(|| ParseError::BadImmediate {
                line,
                token: operands[1].clone(),
            })?;
            Ok(Parsed {
                op: Op::Movi { dst, imm },
                target: None,
            })
        }
        "DEC" => {
            need(1)?;
            no_more(1)?;
            let dst = register(&operands[0])?;
            Ok(Parsed {
                op: Op::Dec { dst },
                target: None,
            })
        }
        "LOAD" => {
            need(2)?;
            no_more(2)?;
            let dst = register(&operands[0])?;
            let base = register(&operands[1].trim_matches(|c| c == '[' || c == ']'))?;
            Ok(Parsed {
                op: Op::Load { dst, base },
                target: None,
            })
        }
        "STORE" => {
            need(2)?;
            no_more(2)?;
            let base = register(&operands[0].trim_matches(|c| c == '[' || c == ']'))?;
            let value = register(&operands[1])?;
            Ok(Parsed {
                op: Op::Store { base, value },
                target: None,
            })
        }
        "JNZ" => {
            need(2)?;
            no_more(2)?;
            let cond = register(&operands[0])?;
            let target = &operands[1];
            if target.bytes().all(|b| b.is_ascii_digit()) && !target.is_empty() {
                // A branch target may also be written as an instruction
                // index; the label form is the one the model is given.
                let index: usize = target.parse().map_err(|_| ParseError::UnknownLabel {
                    line,
                    label: target.clone(),
                })?;
                return Ok(Parsed {
                    op: Op::Jnz { cond, target: index },
                    target: Some(Target::Index(index)),
                });
            }
            Ok(Parsed {
                op: Op::Jnz { cond, target: 0 },
                target: Some(Target::Label(target.clone())),
            })
        }
        _ => Err(ParseError::UnknownMnemonic { line, mnemonic }),
    }
}
