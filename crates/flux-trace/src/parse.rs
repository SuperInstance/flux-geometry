//! A reader for the documented subset of `FluxTracer.to_json()`.
//!
//! # What is read
//!
//! `flux-runtime`'s `FluxTracer` records one entry per step and exports the
//! trace as JSON. This module reads the **documented subset** of that JSON —
//! it is not a general JSON library, and it does not depend on one:
//!
//! ```text
//! {
//!   "summary": { ... },                  // read, then ignored
//!   "final_state": { ... },               // read, then ignored
//!   "entries": [
//!     {
//!       "step": 0,
//!       "pc": 4,
//!       "opcode": "0x08",
//!       "opcode_name": "INC",
//!       "operand": "rd",
//!       "registers_before": { "R0": 0, ... },
//!       "registers_after":  { "R0": 1, ... },
//!       "flags_before": { "zero": false, "sign": false, "carry": false, "overflow": false },
//!       "flags_after":  { ... },
//!       "timestamp_us": 12.5
//!     }
//!   ]
//! }
//! ```
//!
//! The register snapshots are **diffs**: a step records the registers whose
//! value changed, not the whole file. The tracer emits all integer and float
//! registers every step and only non-zero vector registers, so an absent
//! vector register means "zero bytes".
//!
//! # The dialect problem, handled at the source
//!
//! `FluxTracer` records the **raw byte** from the bytecode stream and does
//! not record which numbering the interpreter was running. Two of the three
//! FLUX numberings disagree about `0x00` (`NOP` in one, `HALT` in another),
//! so a trace read with the wrong map would be silently wrong.
//!
//! This reader therefore takes the dialect as an explicit argument and
//! **checks the disassembler's mnemonic against the map**: if the mnemonic the
//! tracer recorded is not the mnemonic the map says for that byte, the trace
//! is rejected ([`ParseError::MnemonicMismatch`]). That check is the earliest
//! place the dialect disagreement can be caught.

use crate::class::{ClassMap, ClassStatus};
use crate::dialect::Dialect;
use crate::record::{Flags, MemWrite, RegisterValue, RegisterWrite, StepRecord, Trace};
use std::fmt;

/// A JSON value, as much of one as this crate needs.
#[derive(Clone, PartialEq, Debug)]
pub enum Json {
    /// `null`
    Null,
    /// `true` / `false`
    Bool(bool),
    /// A number with no fraction or exponent.
    Int(i64),
    /// A number with a fraction or an exponent.
    Float(f64),
    /// A string.
    Str(String),
    /// An array.
    Arr(Vec<Json>),
    /// An object, in the order the text listed its members.
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Int(v) => Some(*v),
            Json::Float(v) => Some(*v as i64),
            _ => None,
        }
    }

    fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Int(v) => Some(*v as f64),
            Json::Float(v) => Some(*v),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(v) => Some(*v),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(items) => Some(items.as_slice()),
            _ => None,
        }
    }
}

/// Why a trace could not be read.
#[derive(Clone, PartialEq, Debug)]
pub enum ParseError {
    /// The JSON was malformed.
    Json {
        /// Why it was malformed.
        reason: String,
    },
    /// A field the reader requires was absent.
    MissingField {
        /// The field that was missing.
        field: String,
    },
    /// A field was present but unusable.
    BadValue {
        /// The field that was unusable.
        field: String,
        /// What was found.
        value: String,
    },
    /// The disassembler's mnemonic disagrees with the dialect's map.
    ///
    /// This is the dialect disagreement caught at the source: the trace was
    /// produced under a different numbering than the one it was tagged with.
    MnemonicMismatch {
        /// The step the mismatch was found in.
        step: u32,
        /// The opcode byte of the step.
        byte: u8,
        /// The mnemonic the dialect's map gives the byte.
        expected: String,
        /// The mnemonic the trace recorded.
        found: String,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Json { reason } => write!(f, "malformed JSON: {reason}"),
            ParseError::MissingField { field } => write!(f, "missing field {field:?}"),
            ParseError::BadValue { field, value } => {
                write!(f, "field {field:?} has unusable value {value:?}")
            }
            ParseError::MnemonicMismatch {
                step,
                byte,
                expected,
                found,
            } => write!(
                f,
                "step {step}: opcode 0x{byte:02X} is {expected:?} in this dialect but the trace says {found:?}"
            ),
        }
    }
}

/// How strictly to read a trace.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParseOptions {
    /// Whether to check the disassembler's mnemonic against the class map.
    ///
    /// On by default: it is the check that catches a trace tagged with the
    /// wrong dialect.
    pub check_mnemonic: bool,
}

impl Default for ParseOptions {
    fn default() -> ParseOptions {
        ParseOptions {
            check_mnemonic: true,
        }
    }
}

/// Read a `FluxTracer.to_json()` trace under an explicit dialect.
pub fn parse_fluxtracer(json: &str, dialect: Dialect) -> Result<Trace, ParseError> {
    parse_fluxtracer_with(json, dialect, ParseOptions::default())
}

/// Read a `FluxTracer.to_json()` trace under an explicit dialect, with options.
pub fn parse_fluxtracer_with(
    json: &str,
    dialect: Dialect,
    options: ParseOptions,
) -> Result<Trace, ParseError> {
    let root = parse_json(json)?;
    let entries = root
        .get("entries")
        .ok_or_else(|| ParseError::MissingField {
            field: "entries".to_string(),
        })?
        .as_array()
        .ok_or_else(|| ParseError::BadValue {
            field: "entries".to_string(),
            value: "not an array".to_string(),
        })?;
    let map = ClassMap::for_dialect(dialect);
    let mut steps = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        steps.push(parse_entry(entry, index, dialect, &map, options)?);
    }
    Ok(Trace {
        dialect,
        map_version: map.version(),
        manifest: None,
        steps,
    })
}

fn parse_entry(
    entry: &Json,
    index: usize,
    dialect: Dialect,
    map: &ClassMap,
    options: ParseOptions,
) -> Result<StepRecord, ParseError> {
    let step = match entry.get("step").and_then(Json::as_i64) {
        Some(v) => v as u32,
        None => index as u32,
    };
    let pc_before =
        entry
            .get("pc")
            .and_then(Json::as_i64)
            .ok_or_else(|| ParseError::MissingField {
                field: "pc".to_string(),
            })? as u32;
    let opcode_text =
        entry
            .get("opcode")
            .and_then(Json::as_str)
            .ok_or_else(|| ParseError::MissingField {
                field: "opcode".to_string(),
            })?;
    let opcode = u8::from_str_radix(opcode_text.trim_start_matches("0x"), 16).map_err(|_| {
        ParseError::BadValue {
            field: "opcode".to_string(),
            value: opcode_text.to_string(),
        }
    })?;
    let operand = entry
        .get("operand")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string();
    let class = map.class_of(opcode);

    if options.check_mnemonic {
        if let Some(found) = entry.get("opcode_name").and_then(Json::as_str) {
            let lookup = map.lookup(opcode);
            if lookup.status == ClassStatus::Explicit {
                if let Some(expected) = map.mnemonic(opcode) {
                    let unknown = found == "???" || found.starts_with("0x");
                    if !unknown && !found.eq_ignore_ascii_case(expected) {
                        return Err(ParseError::MnemonicMismatch {
                            step,
                            byte: opcode,
                            expected: expected.to_string(),
                            found: found.to_string(),
                        });
                    }
                }
            }
        }
    }

    let before = entry.get("registers_before");
    let after = entry.get("registers_after");
    let writes = diff_registers(before, after)?;

    let flags = entry.get("flags_after").map(|obj| Flags {
        zero: obj.get("zero").and_then(Json::as_bool).unwrap_or(false),
        sign: obj.get("sign").and_then(Json::as_bool).unwrap_or(false),
        carry: obj.get("carry").and_then(Json::as_bool).unwrap_or(false),
        overflow: obj.get("overflow").and_then(Json::as_bool).unwrap_or(false),
    });

    Ok(StepRecord {
        step,
        dialect,
        pc_before,
        pc_after: None,
        class,
        opcode,
        operand,
        writes,
        mem_writes: Vec::<MemWrite>::new(),
        flags,
    })
}

/// The registers whose value changed between the two snapshots.
fn diff_registers(
    before: Option<&Json>,
    after: Option<&Json>,
) -> Result<Vec<RegisterWrite>, ParseError> {
    let mut names: Vec<String> = Vec::new();
    for snapshot in [before, after] {
        if let Some(Json::Obj(members)) = snapshot {
            for (name, _) in members {
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
        }
    }
    names.sort();
    let mut writes = Vec::new();
    for name in names {
        let before_value = before.and_then(|o| o.get(&name));
        let after_value = after.and_then(|o| o.get(&name));
        if before_value == after_value {
            continue;
        }
        let register =
            crate::dialect::RegisterId::parse(&name).ok_or_else(|| ParseError::BadValue {
                field: "registers".to_string(),
                value: name.clone(),
            })?;
        // An absent vector register means zero bytes: the tracer only emits
        // non-zero vector registers.
        let value = match after_value {
            Some(value) => register_value(register.kind, value)?,
            None => RegisterValue::Bytes(Vec::new()),
        };
        writes.push(RegisterWrite { register, value });
    }
    Ok(writes)
}

fn register_value(
    kind: crate::dialect::RegisterKind,
    value: &Json,
) -> Result<RegisterValue, ParseError> {
    match kind {
        crate::dialect::RegisterKind::Gp => {
            value
                .as_i64()
                .map(RegisterValue::Int)
                .ok_or_else(|| ParseError::BadValue {
                    field: "register".to_string(),
                    value: "not an integer".to_string(),
                })
        }
        crate::dialect::RegisterKind::Fp => value
            .as_f64()
            .map(|v| RegisterValue::FloatBits(v.to_bits() as i64))
            .ok_or_else(|| ParseError::BadValue {
                field: "register".to_string(),
                value: "not a number".to_string(),
            }),
        crate::dialect::RegisterKind::Vec => {
            let text = value.as_str().ok_or_else(|| ParseError::BadValue {
                field: "register".to_string(),
                value: "not a hex string".to_string(),
            })?;
            let bytes = decode_hex(text)?;
            Ok(RegisterValue::Bytes(bytes))
        }
    }
}

fn decode_hex(text: &str) -> Result<Vec<u8>, ParseError> {
    if text.len() % 2 != 0 {
        return Err(ParseError::BadValue {
            field: "register".to_string(),
            value: text.to_string(),
        });
    }
    let chars: Vec<char> = text.chars().collect();
    let mut bytes = Vec::with_capacity(chars.len() / 2);
    for pair in chars.chunks(2) {
        let s: String = pair.iter().collect();
        bytes.push(
            u8::from_str_radix(&s, 16).map_err(|_| ParseError::BadValue {
                field: "register".to_string(),
                value: text.to_string(),
            })?,
        );
    }
    Ok(bytes)
}

/// Parse a JSON document.
///
/// This is a small, strict reader for the subset of JSON the tracer emits.
pub fn parse_json(text: &str) -> Result<Json, ParseError> {
    let mut parser = JsonParser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    parser.skip_whitespace();
    let value = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.pos != parser.bytes.len() {
        return Err(ParseError::Json {
            reason: "trailing characters after the value".to_string(),
        });
    }
    Ok(value)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl JsonParser<'_> {
    fn skip_whitespace(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Json, ParseError> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Json::Str(self.parse_string()?)),
            Some(b't') => self.expect_literal("true", Json::Bool(true)),
            Some(b'f') => self.expect_literal("false", Json::Bool(false)),
            Some(b'n') => self.expect_literal("null", Json::Null),
            Some(_) => self.parse_number(),
            None => Err(ParseError::Json {
                reason: "unexpected end of input".to_string(),
            }),
        }
    }

    fn expect_literal(&mut self, literal: &str, value: Json) -> Result<Json, ParseError> {
        if self.bytes[self.pos..].starts_with(literal.as_bytes()) {
            self.pos += literal.len();
            Ok(value)
        } else {
            Err(ParseError::Json {
                reason: format!("expected {literal:?}"),
            })
        }
    }

    fn parse_object(&mut self) -> Result<Json, ParseError> {
        self.pos += 1;
        let mut members = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(members));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(ParseError::Json {
                    reason: "expected an object key".to_string(),
                });
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(ParseError::Json {
                    reason: "expected ':' after an object key".to_string(),
                });
            }
            self.pos += 1;
            let value = self.parse_value()?;
            members.push((key, value));
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(members));
                }
                _ => {
                    return Err(ParseError::Json {
                        reason: "expected ',' or '}' in an object".to_string(),
                    })
                }
            }
        }
    }

    fn parse_array(&mut self) -> Result<Json, ParseError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                _ => {
                    return Err(ParseError::Json {
                        reason: "expected ',' or ']' in an array".to_string(),
                    })
                }
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, ParseError> {
        self.pos += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let byte = self.peek().ok_or_else(|| ParseError::Json {
                reason: "unterminated string".to_string(),
            })?;
            self.pos += 1;
            match byte {
                b'"' => {
                    return String::from_utf8(out).map_err(|_| ParseError::Json {
                        reason: "string is not valid UTF-8".to_string(),
                    })
                }
                b'\\' => {
                    let escape = self.peek().ok_or_else(|| ParseError::Json {
                        reason: "unterminated escape".to_string(),
                    })?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0c),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = if (0xd800..0xdc00).contains(&code) {
                                if self.peek() == Some(b'\\') {
                                    self.pos += 1;
                                    if self.peek() == Some(b'u') {
                                        self.pos += 1;
                                        let low = self.parse_hex4()?;
                                        let combined =
                                            0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                                        char::from_u32(combined).unwrap_or('\u{fffd}')
                                    } else {
                                        '\u{fffd}'
                                    }
                                } else {
                                    '\u{fffd}'
                                }
                            } else {
                                char::from_u32(code).unwrap_or('\u{fffd}')
                            };
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        other => {
                            return Err(ParseError::Json {
                                reason: format!("unknown escape \\{}", other as char),
                            })
                        }
                    }
                }
                other => out.push(other),
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, ParseError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(ParseError::Json {
                reason: "truncated \\u escape".to_string(),
            });
        }
        let text = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).map_err(|_| {
            ParseError::Json {
                reason: "\\u escape is not valid UTF-8".to_string(),
            }
        })?;
        let value = u32::from_str_radix(text, 16).map_err(|_| ParseError::Json {
            reason: "\\u escape is not hex".to_string(),
        })?;
        self.pos += 4;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Json, ParseError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text =
            std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| ParseError::Json {
                reason: "number is not valid UTF-8".to_string(),
            })?;
        if is_float {
            text.parse::<f64>()
                .map(Json::Float)
                .map_err(|_| ParseError::Json {
                    reason: format!("{text:?} is not a number"),
                })
        } else {
            match text.parse::<i64>() {
                Ok(value) => Ok(Json::Int(value)),
                Err(_) => text
                    .parse::<f64>()
                    .map(Json::Float)
                    .map_err(|_| ParseError::Json {
                        reason: format!("{text:?} is not a number"),
                    }),
            }
        }
    }
}
