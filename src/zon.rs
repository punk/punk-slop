//! Parser for the subset of ZON that punk uses.
//!
//! Supported: structs, tuples, strings, integers, booleans, `null`, enum
//! literals and `//` comments. Floats, character literals and multiline
//! strings are rejected.

use std::fmt;

/// Nesting limit, so that hostile input cannot overflow the stack.
const MAX_DEPTH: usize = 64;

/// Zig's keywords, which are only names when written as `@"..."`.
const KEYWORDS: &str = "addrspace align allowzero and anyframe anytype asm break callconv \
    catch comptime const continue defer else enum errdefer error export extern fn for if inline \
    linksection noalias noinline nosuspend opaque or orelse packed pub resume return struct \
    suspend switch test threadlocal try union unreachable var volatile while";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i128),
    String(String),
    Enum(String),
    Tuple(Vec<Value>),
    /// Fields in source order. `.{}` parses as an empty struct.
    Struct(Vec<(String, Value)>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Error {}

pub fn parse(source: &str) -> Result<Value, Error> {
    let mut parser = Parser { source, pos: 0 };
    let value = parser.value(0)?;
    parser.skip_trivia();
    if parser.pos < source.len() {
        return Err(parser.error("unexpected input after value"));
    }
    Ok(value)
}

struct Parser<'a> {
    source: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.source[self.pos..]
    }

    fn error(&self, message: impl Into<String>) -> Error {
        let line = 1 + self.source[..self.pos].matches('\n').count();
        Error {
            line,
            message: message.into(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        if found {
            self.pos += c.len_utf8();
        }
        found
    }

    /// Skips whitespace and `//` comments. Stops in front of a doc comment or
    /// a comment with a control character, which the caller then rejects.
    fn skip_trivia(&mut self) {
        loop {
            let trimmed = self.rest().trim_start_matches([' ', '\t', '\r', '\n']);
            self.pos = self.source.len() - trimmed.len();
            if !trimmed.starts_with("//") {
                return;
            }
            let end = trimmed.find('\n').unwrap_or(trimmed.len());
            let line = &trimmed[..end];
            // The `\r` of a CRLF line ending is not part of the comment.
            let line = match trimmed[end..].is_empty() {
                true => line,
                false => line.strip_suffix('\r').unwrap_or(line),
            };
            let doc =
                line.starts_with("//!") || (line.starts_with("///") && !line.starts_with("////"));
            if doc || line.contains(|c: char| c.is_ascii_control()) {
                return;
            }
            self.pos += end;
        }
    }

    fn word(&mut self) -> &'a str {
        let rest = self.rest();
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        self.pos += end;
        &rest[..end]
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        self.skip_trivia();
        match self.peek() {
            Some('.') => {
                self.pos += 1;
                if self.eat('{') {
                    self.container(depth + 1)
                } else {
                    Ok(Value::Enum(self.name()?))
                }
            }
            Some('"') => Ok(Value::String(self.string()?)),
            Some('-') => {
                self.pos += 1;
                let n = self.int()?;
                if n == 0 {
                    return Err(self.error("unsupported number"));
                }
                Ok(Value::Int(-n))
            }
            Some(c) if c.is_ascii_digit() => Ok(Value::Int(self.int()?)),
            _ => match self.word() {
                "null" => Ok(Value::Null),
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                _ => Err(self.error("expected a value")),
            },
        }
    }

    /// The name after a `.`, either bare or written as `@"..."`.
    fn name(&mut self) -> Result<String, Error> {
        if self.eat('@') {
            let name = self.string()?;
            if name.is_empty() || name.contains('\0') {
                return Err(self.error("expected a name"));
            }
            return Ok(name);
        }
        let word = self.word();
        if word.is_empty() || word.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(self.error("expected a name"));
        }
        if KEYWORDS.split_ascii_whitespace().any(|k| k == word) {
            return Err(self.error("keyword used as a name"));
        }
        Ok(word.to_owned())
    }

    /// `name =` if a struct field starts here, otherwise nothing is consumed.
    fn field_name(&mut self) -> Option<String> {
        let start = self.pos;
        if self.eat('.')
            && let Ok(name) = self.name()
        {
            self.skip_trivia();
            if self.eat('=') {
                return Some(name);
            }
        }
        self.pos = start;
        None
    }

    fn container(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > MAX_DEPTH {
            return Err(self.error("nesting too deep"));
        }
        let mut fields: Vec<(String, Value)> = Vec::new();
        let mut items = Vec::new();
        loop {
            self.skip_trivia();
            if self.eat('}') {
                break;
            }
            if let Some(name) = self.field_name() {
                if !items.is_empty() {
                    return Err(self.error("field in a tuple"));
                }
                if fields.iter().any(|(n, _)| *n == name) {
                    return Err(self.error(format!("duplicate field `{name}`")));
                }
                let value = self.value(depth)?;
                fields.push((name, value));
            } else {
                if !fields.is_empty() {
                    return Err(self.error("expected a field"));
                }
                items.push(self.value(depth)?);
            }
            self.skip_trivia();
            if !self.eat(',') {
                if self.eat('}') {
                    break;
                }
                return Err(self.error("expected `,` or `}`"));
            }
        }
        Ok(if items.is_empty() {
            Value::Struct(fields)
        } else {
            Value::Tuple(items)
        })
    }

    fn int(&mut self) -> Result<i128, Error> {
        let word = self.word();
        let (digits, radix) = match word.get(..2) {
            Some("0x") => (&word[2..], 16),
            Some("0o") => (&word[2..], 8),
            Some("0b") => (&word[2..], 2),
            _ => (word, 10),
        };
        let misplaced = digits.starts_with('_') || digits.ends_with('_') || digits.contains("__");
        let leading_zero = radix == 10 && digits.len() > 1 && digits.starts_with('0');
        if misplaced || leading_zero || self.peek() == Some('.') {
            return Err(self.error("unsupported number"));
        }
        i128::from_str_radix(&digits.replace('_', ""), radix)
            .map_err(|_| self.error("unsupported number"))
    }

    fn string(&mut self) -> Result<String, Error> {
        if !self.eat('"') {
            return Err(self.error("expected a string"));
        }
        let mut out = String::new();
        loop {
            match self.bump() {
                Some('"') => return Ok(out),
                Some('\\') => out.push(self.escape()?),
                Some(c) if !c.is_control() => out.push(c),
                _ => return Err(self.error("unterminated string")),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Error> {
        Ok(match self.bump() {
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some(c @ ('\\' | '"' | '\'')) => c,
            Some('u') if self.eat('{') => {
                let hex = self.word();
                let c = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32);
                match c {
                    Some(c) if self.eat('}') => c,
                    _ => return Err(self.error("bad unicode escape")),
                }
            }
            _ => return Err(self.error("unsupported escape")),
        })
    }
}
