//! Source positions and diagnostics.

use std::fmt;

/// Line and column, both starting at 1. Columns count Unicode characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

impl Pos {
    pub const START: Pos = Pos { line: 1, col: 1 };
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

/// The diagnostic classes of SPEC.md section 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Lex,
    Syntax,
    Name,
    Type,
    Limit,
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Class::Lex => "lex",
            Class::Syntax => "syntax",
            Class::Name => "name",
            Class::Type => "type",
            Class::Limit => "limit",
        })
    }
}

/// Why a program was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub class: Class,
    pub pos: Pos,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: error[{}]: {}", self.pos, self.class, self.message)
    }
}

pub type Result<T> = std::result::Result<T, Diagnostic>;

/// Rejects the program.
pub fn error<T>(class: Class, pos: Pos, message: impl Into<String>) -> Result<T> {
    Err(Diagnostic {
        class,
        pos,
        message: message.into(),
    })
}
