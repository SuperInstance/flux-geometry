//! A minimal JSON reader and writer.
//!
//! The crate has **no runtime dependency** beyond the two local path crates,
//! so the model outputs and the artifacts are read and written by this
//! module. It is small on purpose: it parses the flat objects this harness
//! exchanges, it never panics, and it bounds the depth and the length of
//! what it reads.

use std::fmt;

/// The maximum nesting depth the reader accepts.
pub const MAX_DEPTH: usize = 64;

/// A JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A floating-point number.
    Float(f64),
    /// A string.
    Str(String),
    /// An array.
    Array(Vec<Json>),
    /// An object, in insertion order.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// The value of a key, when this is an object that holds it.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// The value as a string, when it is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(value) => Some(value.as_str()),
            _ => None,
        }
    }

    /// The value as an integer, when it is one.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Int(value) => Some(*value),
            Json::Float(value) => Some(*value as i64),
            _ => None,
        }
    }

    /// The value as an array, when it is one.
    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(values) => Some(values.as_slice()),
            _ => None,
        }
    }

    /// The value as a boolean, when it is one.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// A JSON string.
    pub fn string(value: &str) -> Json {
        Json::Str(value.to_string())
    }

    /// A JSON integer.
    pub fn int(value: i64) -> Json {
        Json::Int(value)
    }

    /// A JSON boolean.
    pub fn bool(value: bool) -> Json {
        Json::Bool(value)
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Json::Null => write!(f, "null"),
            Json::Bool(value) => write!(f, "{}", value),
            Json::Int(value) => write!(f, "{}", value),
            Json::Float(value) => write!(f, "{}", value),
            Json::Str(value) => write!(f, "\"{}\"", escape(value)),
            Json::Array(values) => {
                write!(f, "[")?;
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "{}", value)?;
                }
                write!(f, "]")
            }
            Json::Object(entries) => {
                write!(f, "{{")?;
                for (index, (name, value)) in entries.iter().enumerate() {
                    if index > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "\"{}\":{}", escape(name), value)?;
                }
                write!(f, "}}")
            }
        }
    }
}

/// Escape a string for JSON output.
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Why a JSON text did not parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonError {
    /// The text ended in the middle of a value.
    UnexpectedEnd,
    /// A character was not expected here.
    UnexpectedChar {
        /// The byte offset of the character.
        offset: usize,
        /// The character itself.
        character: char,
    },
    /// A number was malformed.
    BadNumber {
        /// The byte offset of the number.
        offset: usize,
    },
    /// A string was malformed.
    BadString {
        /// The byte offset of the string.
        offset: usize,
    },
    /// The text nested deeper than the reader allows.
    DepthExceeded {
        /// The limit that was exceeded.
        limit: usize,
    },
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JsonError::UnexpectedEnd => write!(f, "the text ended in the middle of a value"),
            JsonError::UnexpectedChar { offset, character } => {
                write!(f, "unexpected character '{}' at byte {}", character, offset)
            }
            JsonError::BadNumber { offset } => write!(f, "malformed number at byte {}", offset),
            JsonError::BadString { offset } => write!(f, "malformed string at byte {}", offset),
            JsonError::DepthExceeded { limit } => {
                write!(f, "the text nests deeper than {}", limit)
            }
        }
    }
}

impl std::error::Error for JsonError {}

/// Parse one JSON value.
pub fn parse(text: &str) -> Result<Json, JsonError> {
    let chars: Vec<char> = text.chars().collect();
    let mut reader = Reader {
        chars: &chars,
        position: 0,
    };
    reader.skip_whitespace();
    let value = reader.value(0)?;
    reader.skip_whitespace();
    if reader.position != reader.chars.len() {
        return Err(JsonError::UnexpectedChar {
            offset: reader.position,
            character: reader.chars[reader.position],
        });
    }
    Ok(value)
}

/// The reader over a JSON text.
struct Reader<'a> {
    chars: &'a [char],
    position: usize,
}

impl<'a> Reader<'a> {
    /// Skip whitespace.
    fn skip_whitespace(&mut self) {
        while let Some(c) = self.chars.get(self.position) {
            if c.is_whitespace() {
                self.position += 1;
            } else {
                break;
            }
        }
    }

    /// The character at the cursor, if any.
    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    /// Read one value.
    fn value(&mut self, depth: usize) -> Result<Json, JsonError> {
        if depth > MAX_DEPTH {
            return Err(JsonError::DepthExceeded { limit: MAX_DEPTH });
        }
        match self.peek() {
            None => Err(JsonError::UnexpectedEnd),
            Some('{') => self.object(depth),
            Some('[') => self.array(depth),
            Some('"') => Ok(Json::Str(self.string()?)),
            Some('t') => self.literal("true", Json::Bool(true)),
            Some('f') => self.literal("false", Json::Bool(false)),
            Some('n') => self.literal("null", Json::Null),
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            Some(c) => Err(JsonError::UnexpectedChar {
                offset: self.position,
                character: c,
            }),
        }
    }

    /// Read a literal word.
    fn literal(&mut self, word: &str, value: Json) -> Result<Json, JsonError> {
        for expected in word.chars() {
            match self.peek() {
                Some(c) if c == expected => self.position += 1,
                Some(c) => {
                    return Err(JsonError::UnexpectedChar {
                        offset: self.position,
                        character: c,
                    })
                }
                None => return Err(JsonError::UnexpectedEnd),
            }
        }
        Ok(value)
    }

    /// Read an object.
    fn object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.position += 1;
        let mut entries: Vec<(String, Json)> = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some('}') {
            self.position += 1;
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some('"') {
                return match self.peek() {
                    Some(c) => Err(JsonError::UnexpectedChar {
                        offset: self.position,
                        character: c,
                    }),
                    None => Err(JsonError::UnexpectedEnd),
                };
            }
            let key = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(':') {
                return match self.peek() {
                    Some(c) => Err(JsonError::UnexpectedChar {
                        offset: self.position,
                        character: c,
                    }),
                    None => Err(JsonError::UnexpectedEnd),
                };
            }
            self.position += 1;
            self.skip_whitespace();
            let value = self.value(depth + 1)?;
            entries.push((key, value));
            self.skip_whitespace();
            match self.peek() {
                Some(',') => {
                    self.position += 1;
                }
                Some('}') => {
                    self.position += 1;
                    return Ok(Json::Object(entries));
                }
                Some(c) => {
                    return Err(JsonError::UnexpectedChar {
                        offset: self.position,
                        character: c,
                    })
                }
                None => return Err(JsonError::UnexpectedEnd),
            }
        }
    }

    /// Read an array.
    fn array(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.position += 1;
        let mut values: Vec<Json> = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(']') {
            self.position += 1;
            return Ok(Json::Array(values));
        }
        loop {
            self.skip_whitespace();
            let value = self.value(depth + 1)?;
            values.push(value);
            self.skip_whitespace();
            match self.peek() {
                Some(',') => {
                    self.position += 1;
                }
                Some(']') => {
                    self.position += 1;
                    return Ok(Json::Array(values));
                }
                Some(c) => {
                    return Err(JsonError::UnexpectedChar {
                        offset: self.position,
                        character: c,
                    })
                }
                None => return Err(JsonError::UnexpectedEnd),
            }
        }
    }

    /// Read a string.
    fn string(&mut self) -> Result<String, JsonError> {
        let start = self.position;
        self.position += 1;
        let mut out = String::new();
        loop {
            let c = match self.peek() {
                Some(c) => c,
                None => return Err(JsonError::BadString { offset: start }),
            };
            self.position += 1;
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let escape_char = match self.peek() {
                        Some(c) => c,
                        None => return Err(JsonError::BadString { offset: start }),
                    };
                    self.position += 1;
                    match escape_char {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let digit = match self.peek() {
                                    Some(c) => c,
                                    None => return Err(JsonError::BadString { offset: start }),
                                };
                                self.position += 1;
                                let value = match digit.to_digit(16) {
                                    Some(value) => value,
                                    None => return Err(JsonError::BadString { offset: start }),
                                };
                                code = code * 16 + value;
                            }
                            out.push(char::from_u32(code).unwrap_or('?'));
                        }
                        _ => return Err(JsonError::BadString { offset: start }),
                    }
                }
                c => out.push(c),
            }
        }
    }

    /// Read a number.
    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.position;
        if self.peek() == Some('-') {
            self.position += 1;
        }
        let mut digits = 0usize;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.position += 1;
                digits += 1;
            } else {
                break;
            }
        }
        if digits == 0 {
            return Err(JsonError::BadNumber { offset: start });
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.position += 1;
            let mut fraction = 0usize;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.position += 1;
                    fraction += 1;
                } else {
                    break;
                }
            }
            if fraction == 0 {
                return Err(JsonError::BadNumber { offset: start });
            }
        }
        let text: String = self.chars[start..self.position].iter().collect();
        if is_float {
            match text.parse::<f64>() {
                Ok(value) => Ok(Json::Float(value)),
                Err(_) => Err(JsonError::BadNumber { offset: start }),
            }
        } else {
            match text.parse::<i64>() {
                Ok(value) => Ok(Json::Int(value)),
                Err(_) => Err(JsonError::BadNumber { offset: start }),
            }
        }
    }
}
