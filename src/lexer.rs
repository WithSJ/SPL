//! Splits source text into tokens (SPEC.md section 1).

use crate::diag::{Class, Pos, Result, error};
use std::fmt;

pub const MAX_SOURCE_BYTES: usize = 1 << 20;
const MAX_IDENT_BYTES: usize = 64;

const KEYWORDS: &[&str] = &[
    "spl0", "fn", "let", "set", "if", "else", "while", "return", "print", "do", "true", "false",
    "and", "or", "not", "len", "i64", "bool",
];

/// Two-character symbols come first so that the longest match wins.
const SYMBOLS: &[&str] = &[
    "<=", ">=", "==", "!=", "<", ">", "+", "-", "*", "/", "%", "(", ")", "[", "]", "{", "}",
];

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    /// A keyword or symbol.
    Fixed(&'static str),
    Ident(String),
    Int(i64),
    Str(String),
    End,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Fixed(text) => write!(f, "`{text}`"),
            Tok::Ident(text) => write!(f, "`{text}`"),
            Tok::Int(value) => write!(f, "`{value}`"),
            Tok::Str(_) => f.write_str("a string"),
            Tok::End => f.write_str("the end of the file"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub pos: Pos,
}

/// Returns all tokens. The last one, and only the last one, is `Tok::End`.
pub fn lex(source: &[u8]) -> Result<Vec<Token>> {
    if source.len() > MAX_SOURCE_BYTES {
        let message = format!("source is larger than {MAX_SOURCE_BYTES} bytes");
        return error(Class::Limit, Pos::START, message);
    }
    let text = match std::str::from_utf8(source) {
        Ok(text) => text,
        Err(e) => {
            let valid = std::str::from_utf8(&source[..e.valid_up_to()]).unwrap_or_default();
            let mut prefix = Lexer::new(valid);
            while prefix.bump().is_some() {}
            return error(Class::Lex, prefix.pos, "source is not valid UTF-8");
        }
    };

    let mut lexer = Lexer::new(text);
    let mut tokens = Vec::new();
    loop {
        lexer.skip_blanks();
        let pos = lexer.pos;
        let tok = lexer.token()?;
        let done = tok == Tok::End;
        tokens.push(Token { tok, pos });
        if done {
            return Ok(tokens);
        }
    }
}

struct Lexer<'a> {
    rest: &'a str,
    pos: Pos,
}

impl<'a> Lexer<'a> {
    fn new(text: &'a str) -> Self {
        Lexer {
            rest: text.strip_prefix('\u{feff}').unwrap_or(text),
            pos: Pos::START,
        }
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let mut chars = self.rest.chars();
        let c = chars.next()?;
        self.rest = chars.as_str();
        if c == '\n' {
            self.pos.line += 1;
            self.pos.col = 1;
        } else {
            self.pos.col += 1;
        }
        Some(c)
    }

    fn take_while(&mut self, accept: impl Fn(char) -> bool) -> &'a str {
        let text = self.rest;
        while self.peek().is_some_and(&accept) {
            self.bump();
        }
        &text[..text.len() - self.rest.len()]
    }

    fn skip_blanks(&mut self) {
        loop {
            self.take_while(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
            if self.peek() != Some('#') {
                return;
            }
            self.take_while(|c| c != '\n');
        }
    }

    fn token(&mut self) -> Result<Tok> {
        let Some(first) = self.peek() else {
            return Ok(Tok::End);
        };
        let digits = self.rest.strip_prefix('-').unwrap_or(self.rest);
        if digits.starts_with(|c: char| c.is_ascii_digit()) {
            return self.number();
        }
        if is_word(first) {
            return self.word();
        }
        if first == '"' {
            return self.string();
        }
        for symbol in SYMBOLS {
            if self.rest.starts_with(symbol) {
                for _ in symbol.chars() {
                    self.bump();
                }
                return Ok(Tok::Fixed(symbol));
            }
        }
        let message = format!("unexpected character `{}`", first.escape_debug());
        error(Class::Lex, self.pos, message)
    }

    fn number(&mut self) -> Result<Tok> {
        let pos = self.pos;
        let text = self.rest;
        self.bump();
        self.take_while(|c| c.is_ascii_digit());
        let text = &text[..text.len() - self.rest.len()];
        if self.peek().is_some_and(is_word) {
            return error(Class::Lex, pos, "a number must not run into a name");
        }
        match text.parse() {
            Ok(value) => Ok(Tok::Int(value)),
            Err(_) => error(Class::Lex, pos, "number does not fit in i64"),
        }
    }

    fn word(&mut self) -> Result<Tok> {
        let pos = self.pos;
        let text = self.take_while(is_word);
        if let Some(keyword) = KEYWORDS.iter().find(|keyword| **keyword == text) {
            return Ok(Tok::Fixed(keyword));
        }
        if text.len() > MAX_IDENT_BYTES {
            let message = format!("name is longer than {MAX_IDENT_BYTES} characters");
            return error(Class::Limit, pos, message);
        }
        Ok(Tok::Ident(text.to_owned()))
    }

    fn string(&mut self) -> Result<Tok> {
        let start = self.pos;
        self.bump();
        let mut text = String::new();
        loop {
            let pos = self.pos;
            match self.bump() {
                Some('"') => return Ok(Tok::Str(text)),
                Some('\\') => text.push(match self.bump() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('\\') => '\\',
                    Some('"') => '"',
                    _ => return error(Class::Lex, pos, r#"escapes are \n \t \\ and \""#),
                }),
                None | Some('\n' | '\r') => {
                    return error(Class::Lex, start, "string is not closed on its line");
                }
                Some(c) if c.is_control() => {
                    return error(Class::Lex, pos, "control character in a string");
                }
                Some(c) => text.push(c),
            }
        }
    }
}

fn is_word(c: char) -> bool {
    c == '_' || c.is_ascii_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(source: &str) -> Vec<Tok> {
        let tokens = lex(source.as_bytes()).unwrap();
        tokens.into_iter().map(|token| token.tok).collect()
    }

    fn fails(source: &[u8]) -> (Class, String) {
        let e = lex(source).unwrap_err();
        (e.class, e.pos.to_string())
    }

    #[test]
    fn minus_joins_only_an_adjacent_digit() {
        use Tok::{End, Fixed, Ident, Int};
        assert_eq!(toks("- 5 3"), [Fixed("-"), Int(5), Int(3), End]);
        assert_eq!(toks("-5 3"), [Int(-5), Int(3), End]);
        assert_eq!(toks("--5"), [Fixed("-"), Int(-5), End]);
        assert_eq!(toks("-x"), [Fixed("-"), Ident("x".into()), End]);
    }

    #[test]
    fn numbers_cover_exactly_i64() {
        assert_eq!(toks("-9223372036854775808")[0], Tok::Int(i64::MIN));
        assert_eq!(toks("9223372036854775807")[0], Tok::Int(i64::MAX));
        assert_eq!(toks("007")[0], Tok::Int(7));
        for bad in [
            "9223372036854775808",
            "-9223372036854775809",
            "1x",
            "1_000",
            "0x1F",
        ] {
            assert_eq!(fails(bad.as_bytes()), (Class::Lex, "1:1".into()), "{bad}");
        }
    }

    #[test]
    fn symbols_take_the_longest_match() {
        use Tok::{End, Fixed};
        assert_eq!(
            toks("<=<!==="),
            [Fixed("<="), Fixed("<"), Fixed("!="), Fixed("=="), End]
        );
    }

    #[test]
    fn positions_count_characters_and_skip_the_bom() {
        let tokens = lex("\u{feff}\"é\" x # é\r\n\ty".as_bytes()).unwrap();
        let positions: Vec<_> = tokens.iter().map(|t| t.pos.to_string()).collect();
        assert_eq!(positions, ["1:1", "1:5", "2:2", "2:3"]);
    }

    #[test]
    fn strings_decode_escapes() {
        assert_eq!(
            toks(r#""a\n\t\\\"é#""#)[0],
            Tok::Str("a\n\t\\\"é#".to_owned())
        );
    }

    #[test]
    fn bad_input_is_rejected_where_it_starts() {
        assert_eq!(fails(b"a ;"), (Class::Lex, "1:3".into()));
        assert_eq!(fails(b"a = b"), (Class::Lex, "1:3".into()));
        assert_eq!(fails(b"!x"), (Class::Lex, "1:1".into()));
        assert_eq!(fails("é".as_bytes()), (Class::Lex, "1:1".into()));
        assert_eq!(fails(br#" "ab\q""#), (Class::Lex, "1:5".into()));
        assert_eq!(fails(b" \"ab"), (Class::Lex, "1:2".into()));
        assert_eq!(fails(b" \"ab\n\""), (Class::Lex, "1:2".into()));
        assert_eq!(fails(b"\"\x1b[0m\""), (Class::Lex, "1:2".into()));
        assert_eq!(fails(b"ab\n c\xff"), (Class::Lex, "2:3".into()));
    }

    #[test]
    fn limits_are_inclusive() {
        assert!(lex("a".repeat(64).as_bytes()).is_ok());
        assert_eq!(fails(&[b'a'; 65]), (Class::Limit, "1:1".into()));
        assert!(lex(&vec![b' '; MAX_SOURCE_BYTES]).is_ok());
        let long = vec![b' '; MAX_SOURCE_BYTES + 1];
        assert_eq!(fails(&long), (Class::Limit, "1:1".into()));
    }
}
