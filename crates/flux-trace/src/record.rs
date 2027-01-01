//! The step record, the trace, and the `flux-trace/v1` text format.
//!
//! # The format
//!
//! `flux-trace/v1` is a line-oriented, key/value format. One header block and
//! one line per step:
//!
//! ```text
//! flux-trace/v1
//! dialect=flux-core-rust
//! map=1
//! manifest conserved=R0,R1 fuel=R5 wind=R6 outputs=R2 window=4
//! step=0 pc=4 pc_after=5 class=Arith op=0x08 operand="rd, rs1" writes=R1=i5 mem=4096=i7 flags=zs
//! ```
//!
//! * `dialect` — the dialect tag. **Mandatory** (CHARTER law 6).
//! * `map` — the version of the opcode-to-class map that produced the
//!   `class` fields.
//! * `manifest` — optional; the declared manifest.
//! * `step` — the step index.
//! * `pc` / `pc_after` — the program counter before and after the step.
//!   `pc_after` is absent when the source only recorded one counter.
//! * `class` — the semantic class. **The class, never a decoded opcode.**
//! * `op` — the raw opcode byte, kept as provenance. Its meaning is only
//!   ever obtained through [`crate::class::ClassMap`].
//! * `operand` — the disassembled operand text, verbatim and opaque.
//! * `writes` — the registers this step wrote, `name=value`.
//! * `mem` — the memory locations this step wrote, `address=value`.
//! * `flags` — the condition flags after the step, from `z`, `s`, `c`, `o`.
//!
//! Register values are written with a one-character kind prefix so nothing is
//! lost: `i` for an integer, `f` for the **bit pattern** of an f64 (CHARTER
//! law 4 keeps floats off the hot path), `x` for a vector register's bytes.
//!
//! The format is lossless: `record -> text -> record` is bit-identical for
//! every dialect (the `roundtrip` test).

use crate::class::{Class, ClassMap, ClassWarnings};
use crate::dialect::Dialect;
use crate::manifest::Manifest;
use std::fmt;

/// The format tag on the first line of a trace.
pub const FORMAT: &str = "flux-trace/v1";

/// The value a step wrote to a register.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RegisterValue {
    /// An integer value.
    Int(i64),
    /// The bit pattern of an f64.
    ///
    /// Stored as an integer so that no float arithmetic is reachable from
    /// the per-program path (CHARTER law 4).
    FloatBits(i64),
    /// A vector register's bytes.
    Bytes(Vec<u8>),
}

impl RegisterValue {
    fn encode(&self) -> String {
        match self {
            RegisterValue::Int(v) => format!("i{v}"),
            RegisterValue::FloatBits(bits) => format!("f{bits}"),
            RegisterValue::Bytes(bytes) => {
                let mut out = String::from("x");
                for b in bytes {
                    out.push_str(&format!("{b:02x}"));
                }
                out
            }
        }
    }

    fn decode(text: &str) -> Result<RegisterValue, String> {
        let mut chars = text.chars();
        let kind = chars.next().ok_or("empty register value")?;
        let rest: String = chars.collect();
        match kind {
            'i' => rest
                .parse::<i64>()
                .map(RegisterValue::Int)
                .map_err(|_| format!("{text:?} is not an integer")),
            'f' => rest
                .parse::<i64>()
                .map(RegisterValue::FloatBits)
                .map_err(|_| format!("{text:?} is not a float bit pattern")),
            'x' => {
                if rest.len() % 2 != 0 {
                    return Err(format!("{text:?} is not an even number of hex digits"));
                }
                let mut bytes = Vec::with_capacity(rest.len() / 2);
                let raw: Vec<char> = rest.chars().collect();
                for pair in raw.chunks(2) {
                    let s: String = pair.iter().collect();
                    bytes.push(
                        u8::from_str_radix(&s, 16).map_err(|_| format!("{text:?} is not hex"))?,
                    );
                }
                Ok(RegisterValue::Bytes(bytes))
            }
            other => Err(format!("unknown register value kind {other:?}")),
        }
    }
}

/// A register a step wrote.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegisterWrite {
    /// Which register was written.
    pub register: crate::dialect::RegisterId,
    /// The value it was written with.
    pub value: RegisterValue,
}

/// A memory location a step wrote.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MemWrite {
    /// The address that was written.
    pub address: u32,
    /// The value it was written with.
    pub value: i64,
}

/// The condition flags after a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Flags {
    /// The zero flag.
    pub zero: bool,
    /// The sign flag.
    pub sign: bool,
    /// The carry flag.
    pub carry: bool,
    /// The overflow flag.
    pub overflow: bool,
}

impl Flags {
    fn encode(&self) -> String {
        let mut out = String::new();
        if self.zero {
            out.push('z');
        }
        if self.sign {
            out.push('s');
        }
        if self.carry {
            out.push('c');
        }
        if self.overflow {
            out.push('o');
        }
        out
    }

    fn decode(text: &str) -> Result<Flags, String> {
        let mut flags = Flags::default();
        for ch in text.chars() {
            match ch {
                'z' => flags.zero = true,
                's' => flags.sign = true,
                'c' => flags.carry = true,
                'o' => flags.overflow = true,
                other => return Err(format!("unknown flag {other:?}")),
            }
        }
        Ok(flags)
    }
}

/// One step of an execution.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StepRecord {
    /// The index of this step in the trace.
    pub step: u32,
    /// The dialect this step was executed under.
    pub dialect: Dialect,
    /// The program counter before the step.
    pub pc_before: u32,
    /// The program counter after the step, if the source recorded it.
    pub pc_after: Option<u32>,
    /// The semantic class of the step.
    pub class: Class,
    /// The raw opcode byte, kept as provenance only.
    pub opcode: u8,
    /// The disassembled operand text, verbatim.
    pub operand: String,
    /// The registers this step wrote, in the order they were written.
    pub writes: Vec<RegisterWrite>,
    /// The memory locations this step wrote, in the order they were written.
    pub mem_writes: Vec<MemWrite>,
    /// The condition flags after the step.
    pub flags: Option<Flags>,
}

/// A whole execution trace.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Trace {
    /// The dialect every step of this trace was executed under.
    pub dialect: Dialect,
    /// The version of the opcode-to-class map that produced the classes.
    pub map_version: u16,
    /// The declared manifest, if the trace carries one.
    pub manifest: Option<Manifest>,
    /// The steps, in execution order.
    pub steps: Vec<StepRecord>,
}

impl Trace {
    /// Encode the trace as `flux-trace/v1` text.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str(FORMAT);
        out.push('\n');
        out.push_str(&format!("dialect={}\n", self.dialect.name()));
        out.push_str(&format!("map={}\n", self.map_version));
        if let Some(manifest) = &self.manifest {
            out.push_str(&format!("manifest {}\n", manifest.encode_fields()));
        }
        for step in &self.steps {
            out.push_str(&encode_step(step));
            out.push('\n');
        }
        out
    }

    /// Decode `flux-trace/v1` text, without consulting a class map.
    ///
    /// The classes are taken as declared. Use [`decode`] when the trace must
    /// be checked against a class map.
    pub fn from_text(text: &str) -> Result<Trace, TraceError> {
        let mut lines = text.lines();
        let first = lines.next().ok_or(TraceError::EmptyTrace)?.trim_end();
        if first != FORMAT {
            return Err(TraceError::UnsupportedVersion {
                found: first.to_string(),
            });
        }
        let mut dialect: Option<Dialect> = None;
        let mut map_version: Option<u16> = None;
        let mut manifest: Option<Manifest> = None;
        let mut step_lines: Vec<Vec<String>> = Vec::new();
        for line in lines {
            let line = line.trim_end();
            if line.is_empty() {
                continue;
            }
            let tokens = split_tokens(line);
            let first_token = tokens.first().cloned().unwrap_or_default();
            if first_token == "manifest" {
                if manifest.is_some() {
                    return Err(TraceError::DuplicateField {
                        field: "manifest".to_string(),
                    });
                }
                let fields = parse_fields(&tokens[1..])?;
                manifest = Some(
                    Manifest::decode_fields(&fields)
                        .map_err(|why| TraceError::BadManifest { reason: why })?,
                );
                continue;
            }
            let fields = parse_fields(&tokens)?;
            let key = fields
                .first()
                .map(|(k, _)| k.as_str())
                .unwrap_or_default()
                .to_string();
            match key.as_str() {
                "dialect" => {
                    if fields.len() != 1 {
                        return Err(TraceError::UnknownField {
                            field: fields[1].0.clone(),
                        });
                    }
                    let value = field_value(&fields, "dialect")?;
                    dialect = Some(Dialect::from_name(value).ok_or_else(|| {
                        TraceError::UnknownDialect {
                            name: value.to_string(),
                        }
                    })?);
                }
                "map" => {
                    if fields.len() != 1 {
                        return Err(TraceError::UnknownField {
                            field: fields[1].0.clone(),
                        });
                    }
                    let value = field_value(&fields, "map")?;
                    map_version = Some(value.parse::<u16>().map_err(|_| TraceError::BadValue {
                        field: "map".to_string(),
                        value: value.to_string(),
                    })?);
                }
                "step" => step_lines.push(tokens),
                other => {
                    return Err(TraceError::UnknownField {
                        field: other.to_string(),
                    })
                }
            }
        }
        let dialect = dialect.ok_or(TraceError::MissingField {
            field: "dialect".to_string(),
        })?;
        let map_version = map_version.ok_or(TraceError::MissingField {
            field: "map".to_string(),
        })?;
        let mut steps = Vec::with_capacity(step_lines.len());
        for tokens in step_lines {
            let fields = parse_fields(&tokens)?;
            steps.push(decode_step(&fields, dialect)?);
        }
        Ok(Trace {
            dialect,
            map_version,
            manifest,
            steps,
        })
    }
}

/// A decoded trace and the warnings the decode raised.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Decoded {
    /// The decoded trace.
    pub trace: Trace,
    /// Bytes the dialect's ISA did not account for, and bytes it reserved.
    pub warnings: ClassWarnings,
}

/// Decode a trace against a class map.
///
/// This is the path that refuses to reinterpret a trace: a trace tagged with
/// one dialect decoded with another dialect's map is an **error**, never a
/// silent re-reading of the bytes.
pub fn decode(text: &str, map: &ClassMap) -> Result<Decoded, TraceError> {
    let trace = Trace::from_text(text)?;
    if map.dialect() != trace.dialect {
        return Err(TraceError::DialectMismatch {
            declared: trace.dialect,
            map: map.dialect(),
        });
    }
    if map.version() != trace.map_version {
        return Err(TraceError::MapVersionMismatch {
            declared: trace.map_version,
            map: map.version(),
        });
    }
    let mut warnings = ClassWarnings::default();
    for step in &trace.steps {
        let lookup = map.lookup_counted(step.opcode, &mut warnings);
        if lookup.class != step.class {
            return Err(TraceError::ClassMismatch {
                step: step.step,
                byte: step.opcode,
                declared: step.class,
                computed: lookup.class,
            });
        }
    }
    Ok(Decoded { trace, warnings })
}

/// Why a trace could not be read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TraceError {
    /// The text was empty.
    EmptyTrace,
    /// The first line was not the expected format tag.
    UnsupportedVersion {
        /// What was found instead.
        found: String,
    },
    /// The dialect tag named a dialect this crate does not implement.
    UnknownDialect {
        /// The dialect name that was found.
        name: String,
    },
    /// The text carried a field the format does not define.
    UnknownField {
        /// The field name that was found.
        field: String,
    },
    /// A field the format requires was absent.
    MissingField {
        /// The field that was missing.
        field: String,
    },
    /// A field appeared twice.
    DuplicateField {
        /// The field that appeared twice.
        field: String,
    },
    /// A field could not be read.
    BadValue {
        /// The field that could not be read.
        field: String,
        /// What was found.
        value: String,
    },
    /// The manifest could not be read.
    BadManifest {
        /// Why it could not be read.
        reason: String,
    },
    /// A step declared a different dialect from the trace.
    StepDialectMismatch {
        /// The step that disagreed.
        step: u32,
        /// The dialect the step declared.
        declared: Dialect,
        /// The dialect the trace declared.
        trace: Dialect,
    },
    /// The trace was decoded with a map for a different dialect.
    DialectMismatch {
        /// The dialect the trace declares.
        declared: Dialect,
        /// The dialect the map is for.
        map: Dialect,
    },
    /// The trace was decoded with a map of a different version.
    MapVersionMismatch {
        /// The map version the trace declares.
        declared: u16,
        /// The version of the map that was used.
        map: u16,
    },
    /// A step's declared class disagreed with the map.
    ClassMismatch {
        /// The step that disagreed.
        step: u32,
        /// The opcode byte of the step.
        byte: u8,
        /// The class the trace declared.
        declared: Class,
        /// The class the map computes.
        computed: Class,
    },
}

impl fmt::Display for TraceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TraceError::EmptyTrace => write!(f, "trace text is empty"),
            TraceError::UnsupportedVersion { found } => {
                write!(f, "unsupported trace format {found:?}")
            }
            TraceError::UnknownDialect { name } => {
                write!(f, "unknown dialect tag {name:?}")
            }
            TraceError::UnknownField { field } => write!(f, "unknown field {field:?}"),
            TraceError::MissingField { field } => write!(f, "missing field {field:?}"),
            TraceError::DuplicateField { field } => write!(f, "duplicate field {field:?}"),
            TraceError::BadValue { field, value } => {
                write!(f, "field {field:?} has unusable value {value:?}")
            }
            TraceError::BadManifest { reason } => write!(f, "manifest: {reason}"),
            TraceError::StepDialectMismatch {
                step,
                declared,
                trace,
            } => write!(
                f,
                "step {step} declares dialect {declared} but the trace declares {trace}"
            ),
            TraceError::DialectMismatch { declared, map } => write!(
                f,
                "trace declares dialect {declared} but was decoded with the {map} class map"
            ),
            TraceError::MapVersionMismatch { declared, map } => write!(
                f,
                "trace declares class-map version {declared} but was decoded with version {map}"
            ),
            TraceError::ClassMismatch {
                step,
                byte,
                declared,
                computed,
            } => write!(
                f,
                "step {step} declares class {declared} but opcode 0x{byte:02X} maps to {computed}"
            ),
        }
    }
}

fn encode_step(step: &StepRecord) -> String {
    let mut out = String::new();
    out.push_str(&format!("step={}", step.step));
    out.push_str(&format!(" pc={}", step.pc_before));
    if let Some(pc_after) = step.pc_after {
        out.push_str(&format!(" pc_after={pc_after}"));
    }
    out.push_str(&format!(" class={}", step.class.name()));
    out.push_str(&format!(" op=0x{:02X}", step.opcode));
    out.push_str(&format!(" operand=\"{}\"", escape(&step.operand)));
    let writes: Vec<String> = step
        .writes
        .iter()
        .map(|w| format!("{}={}", w.register.name(), w.value.encode()))
        .collect();
    out.push_str(&format!(" writes={}", writes.join(",")));
    let mem: Vec<String> = step
        .mem_writes
        .iter()
        .map(|m| format!("{}={}", m.address, m.value))
        .collect();
    out.push_str(&format!(" mem={}", mem.join(",")));
    if let Some(flags) = &step.flags {
        out.push_str(&format!(" flags={}", flags.encode()));
    }
    out
}

/// The fields a step line may carry.
const STEP_FIELDS: [&str; 10] = [
    "step", "dialect", "pc", "pc_after", "class", "op", "operand", "writes", "mem", "flags",
];

fn decode_step(fields: &[(String, String)], dialect: Dialect) -> Result<StepRecord, TraceError> {
    for (key, _) in fields {
        if !STEP_FIELDS.contains(&key.as_str()) {
            return Err(TraceError::UnknownField { field: key.clone() });
        }
    }
    let step = {
        let raw = field_value(fields, "step")?;
        raw.parse::<u32>().map_err(|_| TraceError::BadValue {
            field: "step".to_string(),
            value: raw.to_string(),
        })?
    };
    let pc_before = {
        let raw = field_value(fields, "pc")?;
        raw.parse::<u32>().map_err(|_| TraceError::BadValue {
            field: "pc".to_string(),
            value: raw.to_string(),
        })?
    };
    if let Some(raw) = optional_field(fields, "dialect") {
        let step_dialect = Dialect::from_name(raw).ok_or_else(|| TraceError::UnknownDialect {
            name: raw.to_string(),
        })?;
        if step_dialect != dialect {
            return Err(TraceError::StepDialectMismatch {
                step,
                declared: step_dialect,
                trace: dialect,
            });
        }
    }
    let pc_after = match optional_field(fields, "pc_after") {
        Some(value) => Some(value.parse::<u32>().map_err(|_| TraceError::BadValue {
            field: "pc_after".to_string(),
            value: value.to_string(),
        })?),
        None => None,
    };
    let class_name = field_value(fields, "class")?;
    let class = Class::from_name(class_name).ok_or_else(|| TraceError::BadValue {
        field: "class".to_string(),
        value: class_name.to_string(),
    })?;
    let op_text = field_value(fields, "op")?;
    let opcode = u8::from_str_radix(op_text.trim_start_matches("0x"), 16).map_err(|_| {
        TraceError::BadValue {
            field: "op".to_string(),
            value: op_text.to_string(),
        }
    })?;
    let operand = unescape(unquote(field_value(fields, "operand")?));
    let writes = match optional_field(fields, "writes") {
        Some(value) => decode_writes(value)?,
        None => Vec::new(),
    };
    let mem_writes = match optional_field(fields, "mem") {
        Some(value) => decode_mem(value)?,
        None => Vec::new(),
    };
    let flags = match optional_field(fields, "flags") {
        Some(value) => Some(Flags::decode(value).map_err(|why| TraceError::BadValue {
            field: "flags".to_string(),
            value: why,
        })?),
        None => None,
    };
    Ok(StepRecord {
        step,
        dialect,
        pc_before,
        pc_after,
        class,
        opcode,
        operand,
        writes,
        mem_writes,
        flags,
    })
}

fn decode_writes(value: &str) -> Result<Vec<RegisterWrite>, TraceError> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let mut writes = Vec::new();
    for item in value.split(',') {
        let (name, val) = item.split_once('=').ok_or_else(|| TraceError::BadValue {
            field: "writes".to_string(),
            value: item.to_string(),
        })?;
        let register =
            crate::dialect::RegisterId::parse(name).ok_or_else(|| TraceError::BadValue {
                field: "writes".to_string(),
                value: name.to_string(),
            })?;
        let value = RegisterValue::decode(val).map_err(|why| TraceError::BadValue {
            field: "writes".to_string(),
            value: why,
        })?;
        writes.push(RegisterWrite { register, value });
    }
    Ok(writes)
}

fn decode_mem(value: &str) -> Result<Vec<MemWrite>, TraceError> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let mut mem = Vec::new();
    for item in value.split(',') {
        let (address, val) = item.split_once('=').ok_or_else(|| TraceError::BadValue {
            field: "mem".to_string(),
            value: item.to_string(),
        })?;
        let address = address.parse::<u32>().map_err(|_| TraceError::BadValue {
            field: "mem".to_string(),
            value: address.to_string(),
        })?;
        let value = val.parse::<i64>().map_err(|_| TraceError::BadValue {
            field: "mem".to_string(),
            value: val.to_string(),
        })?;
        mem.push(MemWrite { address, value });
    }
    Ok(mem)
}

fn parse_fields(tokens: &[String]) -> Result<Vec<(String, String)>, TraceError> {
    let mut fields = Vec::new();
    for token in tokens {
        let (key, value) = token.split_once('=').ok_or_else(|| TraceError::BadValue {
            field: "token".to_string(),
            value: token.clone(),
        })?;
        fields.push((key.to_string(), value.to_string()));
    }
    Ok(fields)
}

fn field_value<'a>(fields: &'a [(String, String)], key: &str) -> Result<&'a str, TraceError> {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .ok_or_else(|| TraceError::MissingField {
            field: key.to_string(),
        })
}

fn optional_field<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// Split a line into whitespace-separated tokens, keeping quoted text whole.
///
/// A quoted value keeps its escape sequences, so the caller can unescape it.
fn split_tokens(line: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_quote = false;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quote {
            current.push(ch);
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quote = !in_quote;
            current.push(ch);
            continue;
        }
        if ch.is_whitespace() && !in_quote {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            continue;
        }
        current.push(ch);
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Strip the surrounding quotes of a quoted field value.
fn unquote(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    }
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}
