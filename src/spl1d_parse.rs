//! SPL1D-r2 lexer, syntax parser and AST.
//!
//! Parsing takes two passes. The first splits the source into definitions and
//! registers every function's arity; the second uses those arities to parse the
//! bracket-free prefix expressions. Messages and positions follow
//! `reference/spl1d.py`.
//!
//! Left to the checker: types, recursion, the `main` signature, and whether
//! `it`/`acc` are in scope (both always parse to [`ExprKind::Var`]).

use std::collections::HashMap;

const MAX_SOURCE_BYTES: usize = 128 * 1024;
const MAX_FUNCS: usize = 128;
const MAX_PARAMS: usize = 16;
const MAX_DEPTH: usize = 48;
const MAX_TOKEN_LEN: usize = 64;
/// Decoded UTF-8 bytes in one text literal; `MAX_TOKEN_LEN` does not apply.
const MAX_TEXT_BYTES: usize = 4096;
const MAX_SEQ_LEN: usize = 4096;
const MIN_TUPLE_LEN: usize = 2;
const MAX_TUPLE_LEN: usize = 8;

/// One-based source position; columns count Unicode scalar values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    /// Definitions in source order.
    pub funcs: Vec<Func>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Func {
    pub name: String,
    pub params: Vec<String>,
    pub body: Expr,
    /// Position of the function's name.
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    /// Position of the expression's first token.
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    Int(i64),
    Bool(bool),
    /// A decoded text literal; only [`parse_with_text_imports`] and
    /// [`parse_with_scoped_imports`] produce it.
    Text(String),
    /// A parameter of the enclosing function, or `it`/`acc` (scope unchecked).
    Var(String),
    Seq(Vec<Expr>),
    /// Always 2 to 8 fields.
    Tuple(Vec<Expr>),
    /// A built-in or user function with exactly its declared number of
    /// arguments. The second argument of `get` is always `Int(0..=7)`.
    Apply { name: String, args: Vec<Expr> },
    /// SPL23 only: a function passed by name to a parameter declared `NAME/N`.
    /// Expanded into copies by the project loader before checking.
    FnRef(String),
    /// SPL23 only: `let NAME VALUE BODY` binds `NAME` to `VALUE` inside `BODY`.
    Let { name: String, value: Box<Expr>, body: Box<Expr> },
    /// SPL23 only: a finite float literal, stored as its IEEE-754 bits.
    Float(u64),
}

#[derive(Clone)]
pub(crate) struct Token<'a> {
    /// Source spelling. A text literal keeps its quotes here, so it can never
    /// be mistaken for a name or a delimiter.
    pub(crate) text: &'a str,
    /// Decoded value if this is a text literal.
    pub(crate) literal: Option<String>,
    span: Span,
}

struct Definition<'a> {
    name: &'a str,
    params: Vec<&'a str>,
    /// SPL23: `Some(n)` for a function parameter written `NAME/n`.
    fn_arity: Vec<Option<usize>>,
    body: Vec<Token<'a>>,
    span: Span,
}

fn fail<T>(span: Span, message: impl Into<String>) -> Result<T, Diagnostic> {
    Err(Diagnostic {
        span,
        message: message.into(),
    })
}

fn builtin_arity(name: &str) -> Option<usize> {
    match name {
        "not" | "len" | "sum" => Some(1),
        "+" | "-" | "*" | "/" | "%" | "<" | "<=" | ">" | ">=" | "==" | "!=" | "and" | "or"
        | "min" | "max" | "at" | "get" | "map" | "keep" | "any" | "all" => Some(2),
        "if" | "fold" | "put" => Some(3),
        _ => None,
    }
}

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Message for a name that cannot be declared, naming reserved words so an
/// author (often a model) knows to pick another name.
fn bad_name(text: &str) -> String {
    if builtin_arity(text).is_some() || matches!(text, "true" | "false" | "it" | "acc" | "let") {
        format!("invalid declaration name: `{text}` is reserved; choose another name")
    } else {
        "invalid declaration name".to_owned()
    }
}

/// Message for tokens left after a complete expression. The usual cause is
/// infix or extra arguments, so the message says how SPL expressions work.
fn trailing(text: &str) -> String {
    format!(
        "unexpected trailing token `{text}`: the expression before it is complete; \
         operators and calls are prefix with fixed arity (`- a b`, not `a - b`)"
    )
}

fn is_declarable(text: &str) -> bool {
    text.bytes().next().is_some_and(is_name_start)
        && !text.contains('.')
        && builtin_arity(text).is_none()
        && !matches!(text, "true" | "false" | "it" | "acc")
}

/// Whether `text` is `alias.name` with two ordinary, non-reserved identifiers.
fn is_qualified(text: &str) -> bool {
    text.split_once('.')
        .is_some_and(|(alias, name)| is_declarable(alias) && is_declarable(name))
}

/// SPL23 float literal: `-?DIGITS.DIGITS([eE][+-]?DIGITS)?`.
fn is_float(text: &str) -> bool {
    let body = text.strip_prefix('-').unwrap_or(text);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = mantissa.split_once('.').is_some_and(|(a, b)| digits(a) && digits(b));
    let exponent_ok = exponent.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)));
    mantissa_ok && exponent_ok
}

fn is_integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    digits.bytes().next().is_some_and(|b| b.is_ascii_digit())
}

/// Python's `\s`, which adds the ASCII separators to Unicode `White_Space`.
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python's `str.splitlines`, whose terminators go beyond `\n` and `\r\n`.
fn split_lines(source: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = source.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if !matches!(
            c,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        ) {
            continue;
        }
        lines.push(&source[start..at]);
        start = at + c.len_utf8();
        if c == '\r' && chars.next_if(|&(_, next)| next == '\n').is_some() {
            start += 1;
        }
    }
    if start < source.len() {
        lines.push(&source[start..]);
    }
    lines
}

/// Length of the token at the start of `bytes`, or `None` if there is none.
/// Tokens are pure ASCII, so this is both a byte and a character count.
/// Only with `qualified` set is `alias.name` one token; any other period is
/// left over and starts no token.
fn token_len(bytes: &[u8], qualified: bool, floats: bool) -> Option<usize> {
    let run = |from: usize, accept: fn(u8) -> bool| {
        let tail = &bytes[from..];
        from + tail.iter().take_while(|&&b| accept(b)).count()
    };
    let is_digit = |b: u8| b.is_ascii_digit();
    let first = *bytes.first()?;
    let second = bytes.get(1).copied();
    // SPL23 float literal: digits, '.', digits, optional exponent.
    let float_tail = |end: usize| -> usize {
        if !floats || bytes.get(end) != Some(&b'.') || !bytes.get(end + 1).copied().is_some_and(is_digit) {
            return end;
        }
        let mut end = run(end + 1, is_digit);
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
            if bytes.get(end + 1 + sign).copied().is_some_and(is_digit) {
                end = run(end + 1 + sign, is_digit);
            }
        }
        end
    };
    if is_digit(first) {
        let end = float_tail(run(0, is_digit));
        // Take `12ab` as one token so that it can be rejected as a whole.
        return Some(match bytes.get(end) {
            Some(&b) if is_name_start(b) => run(end, is_name_byte),
            _ => end,
        });
    }
    if first == b'-' && second.is_some_and(is_digit) {
        return Some(float_tail(run(1, is_digit)));
    }
    if is_name_start(first) {
        let end = run(0, is_name_byte);
        return Some(match bytes[end..] {
            [b'.', next, ..] if qualified && is_name_start(next) => run(end + 1, is_name_byte),
            _ => end,
        });
    }
    // SPL23 float operators append '.' to an arithmetic or comparison operator.
    let dotted = |len: usize| if floats && bytes.get(len) == Some(&b'.') { len + 1 } else { len };
    if matches!(first, b'<' | b'>' | b'=' | b'!') && second == Some(b'=') {
        return Some(dotted(2));
    }
    if floats && b"+-*/<>".contains(&first) {
        return Some(dotted(1));
    }
    b"=+-*/%<>[]{}".contains(&first).then_some(1)
}

/// Lexes the text literal at the start of `rest`, whose first character is the
/// opening quote at `open`. Returns its byte length, quotes included, and its
/// decoded value.
///
/// `rest` ends at the end of the line, so a literal containing any of the line
/// terminators of [`split_lines`] is unclosed.
fn lex_text(rest: &str, open: Span) -> Result<(usize, String), Diagnostic> {
    let mut value = String::new();
    let mut chars = rest.char_indices().enumerate().skip(1);
    while let Some((offset, (at, c))) = chars.next() {
        let here = Span {
            line: open.line,
            col: open.col + offset,
        };
        let decoded = match c {
            '"' => return Ok((at + 1, value)),
            '\\' => match chars.next() {
                Some((_, (_, '\\'))) => '\\',
                Some((_, (_, '"'))) => '"',
                Some((_, (_, 'n'))) => '\n',
                Some((_, (_, 't'))) => '\t',
                Some((_, (_, 'r'))) => '\r',
                Some(_) => return fail(here, "invalid escape in text literal"),
                None => break,
            },
            _ if c.is_control() => return fail(here, "control character in text literal"),
            _ => c,
        };
        if value.len() + decoded.len_utf8() > MAX_TEXT_BYTES {
            return fail(open, "text literal too long");
        }
        value.push(decoded);
    }
    fail(open, "unclosed text literal")
}

/// The length in bytes of the character literal at the start of `rest`.
fn char_len(rest: &str) -> Option<usize> {
    let mut chars = rest.char_indices().skip(1);
    let (_, c) = chars.next()?;
    if c == '\\' {
        let (_, e) = chars.next()?;
        if !matches!(e, 'n' | 't' | 'r' | '\\' | '\'' | '"') {
            return None;
        }
    } else if c == '\'' || c.is_control() {
        return None;
    }
    let (at, close) = chars.next()?;
    (close == '\'').then_some(at + 1)
}
/// The code point that a character literal spells.
fn char_value(text: &str) -> Option<i64> {
    let inner = text.strip_prefix('\'')?.strip_suffix('\'')?;
    let c = match inner {
        "\\n" => '\n',
        "\\t" => '\t',
        "\\r" => '\r',
        "\\\\" => '\\',
        "\\'" => '\'',
        "\\\"" => '"',
        _ => {
            let mut cs = inner.chars();
            let c = cs.next()?;
            if cs.next().is_some() {
                return None;
            }
            c
        }
    };
    Some(i64::from(u32::from(c)))
}

/// Quotes start a text literal only if `text_literals` is set; otherwise they
/// are invalid characters. The remaining slice is empty or starts at the comment.
pub(crate) fn lex(
    line: &str,
    row: usize,
    qualified: bool,
    text_literals: bool,
    floats: bool,
) -> Result<(Vec<Token<'_>>, &str), Diagnostic> {
    let mut tokens = Vec::new();
    let mut rest = line;
    let mut col = 1;
    while let Some(c) = rest.chars().next() {
        if c == '#' {
            break;
        }
        if is_space(c) {
            rest = &rest[c.len_utf8()..];
            col += 1;
            continue;
        }
        let span = Span { line: row, col };
        if text_literals && c == '"' {
            let (len, value) = lex_text(rest, span)?;
            let (text, tail) = rest.split_at(len);
            tokens.push(Token {
                text,
                literal: Some(value),
                span,
            });
            rest = tail;
            col += text.chars().count();
            continue;
        }
        // SPL20+: a character literal `'a'` is its code point as i64.
        if floats && c == '\'' {
            let Some(len) = char_len(rest) else {
                return fail(span, "invalid character literal; write one character in quotes like 'a', or '\\n' '\\t' '\\r' '\\\\' '\\''");
            };
            let (text, tail) = rest.split_at(len);
            tokens.push(Token { text, literal: None, span });
            rest = tail;
            col += text.chars().count();
            continue;
        }
        let Some(len) = token_len(rest.as_bytes(), qualified, floats) else {
            return fail(span, "invalid character");
        };
        let (text, tail) = rest.split_at(len);
        if len > MAX_TOKEN_LEN {
            return fail(span, "token too long");
        }
        if c.is_ascii_digit() && !text.bytes().all(|b| b.is_ascii_digit()) && !(floats && is_float(text)) {
            return fail(span, "invalid numeric literal");
        }
        tokens.push(Token {
            text,
            literal: None,
            span,
        });
        rest = tail;
        col += len;
    }
    Ok((tokens, rest))
}

/// First pass: split into definitions and validate their left-hand sides.
fn definitions(
    source: &str,
    qualified: bool,
    text_literals: bool,
    floats: bool,
) -> Result<Vec<Definition<'_>>, Diagnostic> {
    let mut defs: Vec<Definition<'_>> = Vec::new();
    for (index, line) in split_lines(source).into_iter().enumerate() {
        let (mut head, _) = lex(line, index + 1, qualified, text_literals, floats)?;
        let Some(first) = head.first() else {
            continue;
        };
        // SPL23: an indented line continues the definition above it. Its
        // tokens keep their own line and column for diagnostics.
        if floats && line.starts_with([' ', '\t']) {
            let Some(last) = defs.last_mut() else {
                return fail(first.span, "an indented line continues a definition, but none comes before it");
            };
            last.body.extend(head);
            continue;
        }
        let (name, span) = (first.text, first.span);
        let eq = match head.iter().position(|t| t.text == "=") {
            Some(eq) if eq > 0 => eq,
            _ => return fail(span, "expected name parameters = expression"),
        };
        let body = head.split_off(eq + 1);
        head.truncate(eq);
        // SPL23: a parameter `cmp/2` takes a function of two arguments.
        let mut fn_arity = Vec::new();
        if floats {
            let mut merged = Vec::with_capacity(head.len());
            let mut i = 0;
            while i < head.len() {
                if i > 0 && head.get(i + 1).is_some_and(|t| t.text == "/") {
                    let Some(n) = head.get(i + 2).and_then(|t| t.text.parse::<usize>().ok()).filter(|n| (1..=8).contains(n)) else {
                        return fail(head[i + 1].span, "a function parameter is written NAME/N with N from 1 to 8");
                    };
                    merged.push(head[i].clone());
                    fn_arity.push(Some(n));
                    i += 3;
                } else {
                    if i > 0 {
                        fn_arity.push(None);
                    }
                    merged.push(head[i].clone());
                    i += 1;
                }
            }
            head = merged;
        }
        if head.len() - 1 > MAX_PARAMS {
            return fail(span, "too many parameters");
        }
        if let Some(bad) = head.iter().find(|t| !is_declarable(t.text)) {
            return fail(bad.span, bad_name(bad.text));
        }
        if defs.iter().any(|d| d.name == name) {
            return fail(span, "duplicate function");
        }
        let params: Vec<&str> = head[1..].iter().map(|t| t.text).collect();
        if (1..params.len()).any(|i| params[..i].contains(&params[i])) {
            return fail(span, "duplicate parameter");
        }
        if defs.len() == MAX_FUNCS {
            return fail(span, "too many functions");
        }
        let fn_arity = if fn_arity.is_empty() { vec![None; params.len()] } else { fn_arity };
        defs.push(Definition {
            name,
            params,
            fn_arity,
            body,
            span,
        });
    }
    if defs.is_empty() {
        return fail(Span { line: 1, col: 1 }, "empty module");
    }
    Ok(defs)
}

/// Second pass: parses the body of one definition.
struct BodyParser<'a> {
    def: &'a Definition<'a>,
    arities: &'a HashMap<&'a str, usize>,
    /// Arities of qualified imported functions; `None` in plain [`parse`].
    externs: Option<&'a HashMap<String, usize>>,
    /// Qualified names that may be imported despite a reserved component.
    reserved_imports: &'a [&'a str],
    /// Whether `self.name` calls the local function `name`.
    scoped: bool,
    /// SPL23: whether `let NAME VALUE BODY` is accepted.
    allow_let: bool,
    /// Names bound by enclosing `let` expressions, innermost last.
    lets: Vec<String>,
    /// SPL23: which parameters of each local function take functions.
    fn_params: &'a HashMap<&'a str, Vec<Option<usize>>>,
    next: usize,
}

impl BodyParser<'_> {
    /// Unqualified keys in `externs` are never consulted, so an import cannot
    /// introduce or shadow a local name.
    fn arity(&self, text: &str) -> Option<usize> {
        if let Some(n) = self.fn_param(text) {
            return Some(n);
        }
        if self.scoped {
            if let Some(name) = text.strip_prefix("self.") {
                return self.arities.get(name).copied();
            }
        }
        if is_qualified(text) || self.reserved_imports.contains(&text) {
            return self.externs?.get(text).copied();
        }
        builtin_arity(text).or_else(|| self.arities.get(text).copied())
    }

    /// Arity of the current definition's function parameter `text`, if any.
    fn fn_param(&self, text: &str) -> Option<usize> {
        let i = self.def.params.iter().position(|p| *p == text)?;
        self.def.fn_arity.get(i).copied().flatten()
    }

    /// Parses the name given for a function parameter: a local function, an
    /// imported `alias.name`, a built-in, or a function parameter passed on.
    fn fn_ref(&mut self) -> Result<Expr, Diagnostic> {
        let Some(token) = self.def.body.get(self.next) else {
            return fail(self.def.span, "missing function name");
        };
        let (text, span) = (token.text, token.span);
        if token.literal.is_some() || (self.arity(text).is_none() && self.fn_param(text).is_none()) {
            return fail(span, format!("expected a function name, found `{text}`"));
        }
        self.next += 1;
        Ok(Expr { kind: ExprKind::FnRef(text.to_owned()), span })
    }

    fn expr(&mut self, depth: usize) -> Result<Expr, Diagnostic> {
        if depth > MAX_DEPTH {
            return fail(self.def.span, "expression nesting exceeds limit");
        }
        let Some(token) = self.def.body.get(self.next) else {
            return fail(self.def.span, "missing expression");
        };
        let (text, span) = (token.text, token.span);
        self.next += 1;
        if let Some(value) = &token.literal {
            let kind = ExprKind::Text(value.clone());
            return Ok(Expr { kind, span });
        }
        let kind = match text {
            "[" => ExprKind::Seq(self.items(
                depth,
                span,
                "]",
                MAX_SEQ_LEN,
                "array literal too large",
                "unclosed array",
            )?),
            "{" => {
                let fields = self.items(
                    depth,
                    span,
                    "}",
                    MAX_TUPLE_LEN,
                    "tuple has more than 8 fields",
                    "unclosed tuple",
                )?;
                if fields.len() < MIN_TUPLE_LEN {
                    return fail(span, "tuple requires 2 to 8 fields");
                }
                ExprKind::Tuple(fields)
            }
            "true" => ExprKind::Bool(true),
            "false" => ExprKind::Bool(false),
            "it" | "acc" => ExprKind::Var(text.to_owned()),
            "let" if self.allow_let => {
                let Some(name) = self.def.body.get(self.next) else {
                    return fail(span, "let requires a name, a value and a body");
                };
                let (name_text, name_span) = (name.text, name.span);
                if name.literal.is_some() || !is_declarable(name_text) || name_text == "let" {
                    return fail(name_span, bad_name(name_text));
                }
                self.next += 1;
                let value = self.expr(depth + 1)?;
                self.lets.push(name_text.to_owned());
                let body = self.expr(depth + 1);
                self.lets.pop();
                ExprKind::Let { name: name_text.to_owned(), value: Box::new(value), body: Box::new(body?) }
            }
            _ if self.lets.iter().any(|l| l == text) => ExprKind::Var(text.to_owned()),
            _ if self.def.params.contains(&text) && self.fn_param(text).is_none() => ExprKind::Var(text.to_owned()),
            _ if self.allow_let && is_float(text) => match text.parse::<f64>() {
                Ok(value) if value.is_finite() => ExprKind::Float(value.to_bits()),
                _ => return fail(span, "float literal outside finite f64"),
            },
            _ if text.starts_with('\'') => match char_value(text) {
                Some(code) => ExprKind::Int(code),
                None => return fail(span, "invalid character literal"),
            },
            _ if is_integer(text) => match text.parse() {
                Ok(value) => ExprKind::Int(value),
                Err(_) => return fail(span, "integer outside i64"),
            },
            _ => {
                let Some(arity) = self.arity(text) else {
                    return fail(span, format!("unknown expression: {text}"));
                };
                // Local definitions are already bounded; extern arities are not.
                if arity > MAX_PARAMS {
                    return fail(span, "too many parameters");
                }
                let mut args = Vec::with_capacity(arity);
                let local = if self.fn_param(text).is_some() || is_qualified(text) { None } else { Some(text.strip_prefix("self.").unwrap_or(text)) };
                let kinds = local.and_then(|name| self.fn_params.get(name)).cloned();
                for i in 0..arity {
                    // SPL23: name the operator whose operands run out (benchmark 3, 5).
                    if self.allow_let && self.next >= self.def.body.len() {
                        return fail(span, short_of(text, arity, i));
                    }
                    if kinds.as_ref().is_some_and(|k| k.get(i).copied().flatten().is_some()) {
                        args.push(self.fn_ref()?);
                    } else {
                        args.push(self.expr(depth + 1)?);
                    }
                }
                if text == "get" {
                    check_projection(&args[1])?;
                }
                ExprKind::Apply {
                    name: text.to_owned(),
                    args,
                }
            }
        };
        Ok(Expr { kind, span })
    }

    /// Parses expressions up to and including the `close` token.
    fn items(
        &mut self,
        depth: usize,
        open: Span,
        close: &str,
        limit: usize,
        too_many: &str,
        unclosed: &str,
    ) -> Result<Vec<Expr>, Diagnostic> {
        let mut items = Vec::new();
        while let Some(token) = self.def.body.get(self.next) {
            if token.text == close {
                self.next += 1;
                return Ok(items);
            }
            if items.len() == limit {
                return fail(open, too_many);
            }
            items.push(self.expr(depth + 1)?);
        }
        fail(open, unclosed)
    }
}

/// The message for `name`, which takes `arity` operands but has only `given`.
fn short_of(name: &str, arity: usize, given: usize) -> String {
    let shape = match name {
        "fold" => " (LIST SEED BODY, as in `fold xs 0 + acc it`)",
        "vec.fold_until" => " (LIST SEED STOP BODY)",
        "loop.while" => " (FUEL SEED COND BODY)",
        "map" | "keep" | "all" | "any" | "vec.find" | "vec.find_index" | "vec.sort_by" => " (LIST BODY)",
        "if" => " (COND YES NO)",
        "let" => " (NAME VALUE BODY)",
        _ => "",
    };
    format!("`{name}` takes {arity} operands{shape}, but the definition ends after {given}")
}

fn check_projection(index: &Expr) -> Result<(), Diagnostic> {
    match index.kind {
        ExprKind::Int(0..=7) => Ok(()),
        ExprKind::Int(_) => fail(index.span, "tuple field must be 0..7"),
        _ => fail(index.span, "tuple projection requires integer literal"),
    }
}

/// Parses a whole SPL1D-r2 module, stopping at the first error.
///
/// A leading byte-order mark is rejected as an invalid character, so callers
/// reading files should strip it first.
pub fn parse(source: &str) -> Result<Module, Diagnostic> {
    parse_module(source, None, &[], false)
}

/// Like [`parse`], but expression bodies may also call imported functions by
/// qualified name, such as `alias.name`.
///
/// `externs` maps each qualified name to its arity. The calls become ordinary
/// [`ExprKind::Apply`] nodes holding the qualified name, which the caller must
/// resolve. A qualified name is one token and obeys the token length limit as
/// a whole; its two components must be identifiers that could be declared.
pub fn parse_with_imports(
    source: &str,
    externs: &HashMap<String, usize>,
) -> Result<Module, Diagnostic> {
    parse_module(source, Some(externs), &[], false)
}

/// SPL4 only: the explicitly registered recoverable `try.at` operation is
/// allowed despite `at` being a reserved legacy declaration name.
pub fn parse_with_adt_imports(source:&str,externs:&HashMap<String,usize>)->Result<Module,Diagnostic>{
    parse_module(source, Some(externs), &["try.at"], false)
}

/// SPL5 only: like [`parse_with_adt_imports`], but expression bodies may also
/// contain double-quoted text literals, which become [`ExprKind::Text`], and
/// `externs` may also register `text.len` and `text.at`.
///
/// A literal stays on one line and holds any Unicode scalar values except
/// control characters. Its only escapes are `\\`, `\"`, `\n`, `\t` and `\r`,
/// and its decoded value is at most 4096 bytes of UTF-8.
pub fn parse_with_text_imports(
    source: &str,
    externs: &HashMap<String, usize>,
) -> Result<Module, Diagnostic> {
    let reserved = ["try.at", "text.len", "text.at"];
    parse_module(source, Some(externs), &reserved, true)
}

/// SPL9 only: like [`parse_with_text_imports`], but parameters may share a name
/// with any function of the module, including their own.
///
/// Such a parameter shadows the function: its bare name is always an
/// [`ExprKind::Var`] and takes no arguments. `self.name` calls the local
/// function `name` regardless of shadowing, with its declared arity. It becomes
/// an [`ExprKind::Apply`] holding the literal `self.name`, which the caller must
/// resolve. `externs` is never consulted for names starting with `self.`.
pub fn parse_with_scoped_imports(
    source: &str,
    externs: &HashMap<String, usize>,
) -> Result<Module, Diagnostic> {
    let reserved = ["try.at", "text.len", "text.at"];
    parse_module_scoped(source, Some(externs), &reserved, true, true)
}
/// SPL20 only: permit the exact registered float.sum operation despite sum
/// being a reserved legacy declaration name. Other qualified words stay gated.
pub fn parse_with_float_vec_imports(source:&str,externs:&HashMap<String,usize>)->Result<Module,Diagnostic>{
    let reserved=["try.at","text.len","text.at","float.sum"];
    parse_module_scoped(source,Some(externs),&reserved,true,true)
}

/// SPL23: like [`parse_with_dict_imports`], plus `let NAME VALUE BODY`.
///
/// `let` becomes a reserved word. The bound name follows the same rules as a
/// parameter: it shadows functions and outer names inside `BODY` only, and is
/// always a bare [`ExprKind::Var`] that takes no arguments.
pub fn parse_with_spl23_imports(
    source: &str,
    externs: &HashMap<String, usize>,
) -> Result<Module, Diagnostic> {
    let mut reserved = vec!["try.at", "text.len", "text.at", "float.sum", "dict.get", "dict.len"];
    reserved.extend(crate::spl19_float::V23_OPERATORS);
    reserved.extend(["float.min", "float.max", "bit.and", "bit.or", "bit.not", "gl.map"]);
    parse_module_full(source, Some(externs), &reserved, true, true, true)
}

/// SPL22 only: like [`parse_with_float_vec_imports`], but `externs` may also
/// register `dict.get` and `dict.len` despite `get` and `len` being reserved.
///
/// The other `dict.*` operations have ordinary names and need no exception.
/// The projection rule of the bare `get` does not apply to `dict.get`.
pub fn parse_with_dict_imports(
    source: &str,
    externs: &HashMap<String, usize>,
) -> Result<Module, Diagnostic> {
    let reserved = ["try.at", "text.len", "text.at", "float.sum", "dict.get", "dict.len"];
    parse_module_scoped(source, Some(externs), &reserved, true, true)
}

fn parse_module(
    source: &str,
    externs: Option<&HashMap<String, usize>>,
    reserved_imports: &[&str],
    text_literals: bool,
) -> Result<Module, Diagnostic> {
    parse_module_scoped(source, externs, reserved_imports, text_literals, false)
}

/// `scoped` enables parameter shadowing and `self.name` calls.
fn parse_module_scoped(
    source: &str,
    externs: Option<&HashMap<String, usize>>,
    reserved_imports: &[&str],
    text_literals: bool,
    scoped: bool,
) -> Result<Module, Diagnostic> {
    parse_module_full(source, externs, reserved_imports, text_literals, scoped, false)
}

/// `allow_let` enables SPL23 `let` expressions and reserves `let`.
fn parse_module_full(
    source: &str,
    externs: Option<&HashMap<String, usize>>,
    reserved_imports: &[&str],
    text_literals: bool,
    scoped: bool,
    allow_let: bool,
) -> Result<Module, Diagnostic> {
    if source.len() > MAX_SOURCE_BYTES {
        return fail(Span { line: 1, col: 1 }, "source too large");
    }
    let defs = definitions(source, externs.is_some(), text_literals, allow_let)?;
    if allow_let {
        for def in &defs {
            if def.name == "let" || def.params.contains(&"let") {
                return fail(def.span, bad_name("let"));
            }
        }
    }
    let arities: HashMap<&str, usize> = defs.iter().map(|d| (d.name, d.params.len())).collect();
    let fn_params: HashMap<&str, Vec<Option<usize>>> = defs
        .iter()
        .filter(|d| d.fn_arity.iter().any(Option::is_some))
        .map(|d| (d.name, d.fn_arity.clone()))
        .collect();
    let mut funcs = Vec::with_capacity(defs.len());
    for def in &defs {
        if !scoped && def.params.iter().any(|p| arities.contains_key(p)) {
            return fail(def.span, "parameter collides with a function");
        }
        let mut parser = BodyParser {
            def,
            arities: &arities,
            externs,
            reserved_imports,
            scoped,
            allow_let,
            lets: Vec::new(),
            fn_params: &fn_params,
            next: 0,
        };
        let body = parser.expr(0)?;
        if let Some(extra) = def.body.get(parser.next) {
            return fail(extra.span, trailing(extra.text));
        }
        funcs.push(Func {
            name: def.name.to_owned(),
            params: def.params.iter().map(|p| (*p).to_owned()).collect(),
            body,
            span: def.span,
        });
    }
    Ok(Module { funcs })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders a tree compactly, with explicit grouping.
    fn show(expr: &Expr) -> String {
        let join = |items: &[Expr]| items.iter().map(show).collect::<Vec<_>>().join(" ");
        match &expr.kind {
            ExprKind::Int(v) => v.to_string(),
            ExprKind::Bool(v) => v.to_string(),
            ExprKind::Text(v) => format!("{v:?}"),
            ExprKind::Var(name) => format!("${name}"),
            ExprKind::Seq(items) => format!("[{}]", join(items)),
            ExprKind::Tuple(items) => format!("{{{}}}", join(items)),
            ExprKind::Apply { name, args } => format!("({name} {})", join(args)),
            ExprKind::Let { name, value, body } => format!("(let {name} {} {})", show(value), show(body)),
            ExprKind::FnRef(name) => format!("&{name}"),
            ExprKind::Float(bits) => format!("{:?}", f64::from_bits(*bits)),
        }
    }

    fn bodies(source: &str) -> Vec<String> {
        let module = parse(source).unwrap_or_else(|e| panic!("{source:?}: {e:?}"));
        module.funcs.iter().map(|f| show(&f.body)).collect()
    }

    #[track_caller]
    fn assert_err(source: &str, line: usize, col: usize, message: &str) {
        let expected = Diagnostic {
            span: Span { line, col },
            message: message.to_owned(),
        };
        assert_eq!(parse(source), Err(expected));
    }

    #[test]
    fn builds_the_exact_tree_with_spans() {
        let at = |col| Span { line: 2, col };
        let expected = Func {
            name: "f".into(),
            params: vec!["x".into()],
            body: Expr {
                kind: ExprKind::Apply {
                    name: "+".into(),
                    args: vec![
                        Expr {
                            kind: ExprKind::Var("x".into()),
                            span: at(9),
                        },
                        Expr {
                            kind: ExprKind::Int(-2),
                            span: at(11),
                        },
                    ],
                },
                span: at(7),
            },
            span: at(1),
        };
        let module = parse("# comment\nf x = + x -2 # tail\n").unwrap();
        assert_eq!(module.funcs, vec![expected]);
    }

    #[test]
    fn uses_every_fixed_arity() {
        for op in ["not", "len", "sum"] {
            assert_eq!(bodies(&format!("f a = {op} a")), [format!("({op} $a)")]);
        }
        let binary = "+ - * / % < <= > >= == != and or min max at map keep any all";
        for op in binary.split(' ') {
            assert_eq!(bodies(&format!("f a = {op} a 1")), [format!("({op} $a 1)")]);
        }
        for op in ["if", "fold", "put"] {
            assert_eq!(
                bodies(&format!("f a = {op} a 1 2")),
                [format!("({op} $a 1 2)")]
            );
        }
    }

    #[test]
    fn calls_use_arities_from_later_definitions() {
        assert_eq!(
            bodies("main = add one add 2 one\nadd a b = + a b\none = 1"),
            ["(add (one ) (add 2 (one )))", "(+ $a $b)", "1"]
        );
    }

    #[test]
    fn parses_literals_and_projection() {
        assert_eq!(
            bodies("f = [ ]\ng = [[1 2]{true false}]\nh p = get p 7"),
            ["[]", "[[1 2] {true false}]", "(get $p 7)"]
        );
        assert_eq!(
            bodies("f = [-9223372036854775808 9223372036854775807 -0 007]"),
            ["[-9223372036854775808 9223372036854775807 0 7]"]
        );
    }

    #[test]
    fn leaves_scope_types_and_recursion_to_the_checker() {
        assert_eq!(
            bodies("f = + it acc\ng = g\nmain x = not 1"),
            ["(+ $it $acc)", "(g )", "(not 1)"]
        );
    }

    #[test]
    fn lexes_like_the_reference() {
        // A minus sign binds to the digits that directly follow it.
        assert_eq!(bodies("f a=-a-1"), ["(- $a -1)"]);
        assert_eq!(bodies("f a=- 1 a"), ["(- 1 $a)"]);
        assert_eq!(bodies("f a=<=a>a 1"), ["(<= $a (> $a 1))"]);
        assert_err("f = 12ab", 1, 5, "invalid numeric literal");
        assert_err("f = ! 1", 1, 5, "invalid character");
        assert_err("f = \u{e9}", 1, 5, "invalid character");
        assert_err("\u{feff}f = 1", 1, 1, "invalid character");
        // Columns count characters, not bytes.
        assert_err("f\u{3000}=\u{a0}$", 1, 5, "invalid character");
        assert_eq!(bodies("f\u{1f}= 1"), ["1"]);
    }

    #[test]
    fn splits_lines_like_the_reference() {
        for sep in ["\n", "\r\n", "\r", "\u{b}", "\u{c}", "\u{1c}", "\u{85}", "\u{2028}"] {
            assert_err(&format!("f = 1 # c{sep}{sep}g = $"), 3, 5, "invalid character");
        }
    }

    #[test]
    fn rejects_bad_declarations() {
        let shape = "expected name parameters = expression";
        for source in ["", " \n# only a comment\n"] {
            assert_err(source, 1, 1, "empty module");
        }
        assert_err("\n  f 1", 2, 3, shape);
        assert_err("= 1", 1, 1, shape);
        assert_err("f == 1", 1, 1, shape);
        for name in ["it", "acc", "true", "false", "map", "+", "3", "["] {
            assert_err(&format!("{name} = 1"), 1, 1, &bad_name(name));
            assert_err(&format!("f {name} = 1"), 1, 3, &bad_name(name));
        }
        assert_err("len = 1", 1, 1, "invalid declaration name: `len` is reserved; choose another name");
        assert_err("3 = 1", 1, 1, "invalid declaration name");
        assert_err("f = 1\n f = 2", 2, 2, "duplicate function");
        assert_err("f a b a = 1", 1, 1, "duplicate parameter");
        assert_err("f g = 1\ng = 1", 1, 1, "parameter collides with a function");
        assert_err("f f = 1", 1, 1, "parameter collides with a function");
    }

    #[test]
    fn let_is_spl23_only_and_scoped() {
        let externs = HashMap::new();
        let m = parse_with_spl23_imports("f x = let y + x 1 let x * y 2 + x y", &externs).unwrap();
        assert_eq!(show(&m.funcs[0].body), "(let y (+ $x 1) (let x (* $y 2) (+ $x $y)))");
        let err = parse_with_spl23_imports("f = + let y 1 y y", &externs).unwrap_err();
        assert_eq!(err.message, "unknown expression: y");
        let err = parse_with_dict_imports("f = let y 1 y", &externs).unwrap_err();
        assert_eq!(err.message, "unknown expression: let");
    }

    #[test]
    fn rejects_bad_expressions() {
        assert_err("f =", 1, 1, "missing expression");
        assert_err(" f = + 1", 1, 2, "missing expression");
        assert_err("f = 1 2", 1, 7, &trailing("2"));
        assert_err("f = 0 - 1", 1, 7, "unexpected trailing token `-`: the expression before it is complete; operators and calls are prefix with fixed arity (`- a b`, not `a - b`)");
        assert_err("f = nope 1", 1, 5, "unknown expression: nope");
        assert_err("f = = 1", 1, 5, "unknown expression: =");
        assert_err("f = ]", 1, 5, "unknown expression: ]");
        assert_err("f = [1 }", 1, 8, "unknown expression: }");
        assert_err("f = [1", 1, 5, "unclosed array");
        assert_err("f = {1", 1, 5, "unclosed tuple");
        assert_err("f = {}", 1, 5, "tuple requires 2 to 8 fields");
        assert_err("f = {1}", 1, 5, "tuple requires 2 to 8 fields");
        for value in ["9223372036854775808", "-9223372036854775809"] {
            assert_err(&format!("f = {value}"), 1, 5, "integer outside i64");
        }
        let literal = "tuple projection requires integer literal";
        assert_err("f p i = get p i", 1, 15, literal);
        assert_err("f p = get p + 0 1", 1, 13, literal);
        for index in ["8", "-1"] {
            assert_err(&format!("f p = get p {index}"), 1, 13, "tuple field must be 0..7");
        }
    }

    #[test]
    fn enforces_limits_at_their_boundaries() {
        let source = |bytes: usize| format!("f = 1#{}", "x".repeat(bytes - 6));
        assert!(parse(&source(131_072)).is_ok());
        assert_err(&source(131_073), 1, 1, "source too large");

        let funcs = |n: usize| (0..n).map(|i| format!("f{i} = 1\n")).collect::<String>();
        assert!(parse(&funcs(128)).is_ok());
        assert_err(&funcs(129), 129, 1, "too many functions");

        let params = |n: usize| {
            let names: String = (0..n).map(|i| format!("p{i} ")).collect();
            format!("f {names}= 1")
        };
        assert!(parse(&params(16)).is_ok());
        assert_err(&params(17), 1, 1, "too many parameters");

        let token = |n: usize| format!("{} = 1", "x".repeat(n));
        assert!(parse(&token(64)).is_ok());
        assert_err(&token(65), 1, 1, "token too long");

        let nested = |n: usize| format!("f = {}true", "not ".repeat(n));
        assert!(parse(&nested(48)).is_ok());
        assert_err(&nested(49), 1, 1, "expression nesting exceeds limit");

        let seq = |n: usize| format!("f = [{}]", "1 ".repeat(n));
        assert!(parse(&seq(4096)).is_ok());
        assert_err(&seq(4097), 1, 5, "array literal too large");

        let tuple = |n: usize| format!("f = {{{}}}", "1 ".repeat(n));
        assert!(parse(&tuple(2)).is_ok());
        assert!(parse(&tuple(8)).is_ok());
        assert_err(&tuple(9), 1, 5, "tuple has more than 8 fields");
    }

    fn import(source: &str, externs: &[(&str, usize)]) -> Result<Module, Diagnostic> {
        let externs = externs.iter().map(|&(k, v)| (k.to_owned(), v)).collect();
        parse_with_imports(source, &externs)
    }

    #[track_caller]
    fn assert_import_err(source: &str, line: usize, col: usize, message: &str) {
        let externs = [("m.one", 0), ("m.add", 2), ("m.wide", usize::MAX), ("bare", 1)];
        let expected = Diagnostic {
            span: Span { line, col },
            message: message.to_owned(),
        };
        assert_eq!(import(source, &externs), Err(expected), "{source:?}");
    }

    #[test]
    fn imports_use_extern_arities_and_keep_spans() {
        let source = "\nf m = m.add m.one add m 2\nadd a b = m.add a b";
        let module = import(source, &[("m.one", 0), ("m.add", 2), ("add", 1)]).unwrap();
        let shown: Vec<_> = module.funcs.iter().map(|f| show(&f.body)).collect();
        // The parameter `m` and the local `add` are unaffected by the imports.
        assert_eq!(shown, ["(m.add (m.one ) (add $m 2))", "(m.add $a $b)"]);
        let ExprKind::Apply { args, .. } = &module.funcs[0].body.kind else {
            panic!("expected a call");
        };
        assert_eq!(module.funcs[0].body.span, Span { line: 2, col: 7 });
        assert_eq!(args[0].span, Span { line: 2, col: 13 });
        assert_eq!(args[1].span, Span { line: 2, col: 19 });
    }

    #[test]
    fn imports_reject_unknown_names_and_bad_arities() {
        assert_import_err("f = m.nope 1", 1, 5, "unknown expression: m.nope");
        assert_import_err("f = + 1 x.add 1 2", 1, 9, "unknown expression: x.add");
        assert_import_err("f = bare 1", 1, 5, "unknown expression: bare");
        assert_import_err("f = m.add 1", 1, 1, "missing expression");
        assert_import_err("f = m.one 1", 1, 11, &trailing("1"));
        assert_import_err("f = m.wide 1", 1, 5, "too many parameters");
        for name in ["it.f", "m.map"] {
            let error = import(&format!("f = {name} 1"), &[(name, 1)]).unwrap_err();
            assert_eq!(error.message, format!("unknown expression: {name}"));
        }
    }

    #[test]
    fn legacy_parse_still_rejects_every_period() {
        for (source, col) in [("f = m.one", 6), ("m.f = 1", 2), ("f a.b = 1", 4), ("f = .", 5)] {
            assert_err(source, 1, col, "invalid character");
        }
    }

    #[test]
    fn imports_reject_malformed_periods() {
        for (body, col) in [
            ("m.add.x 1 2", 10),
            ("m..add 1 2", 6),
            ("m.one.", 10),
            (".one", 5),
            ("m.", 6),
            ("m. one", 6),
            ("m .one", 7),
            ("m.1", 6),
            ("1.5", 6),
            ("m/one.\u{e9}", 10),
        ] {
            assert_import_err(&format!("f = {body}"), 1, col, "invalid character");
        }
    }

    #[test]
    fn imports_reject_qualified_declarations() {
        assert_import_err("m.one = 1", 1, 1, "invalid declaration name");
        assert_import_err("f a m.one = 1", 1, 5, "invalid declaration name");
    }

    #[test]
    fn imports_limit_the_whole_qualified_token() {
        let call = |n: usize| format!("m.{}", "x".repeat(n - 2));
        let run = |name: String| import(&format!("f = {name}"), &[(name.as_str(), 0)]);
        assert!(run(call(64)).is_ok());
        assert_eq!(run(call(65)).unwrap_err().message, "token too long");
    }
}

#[cfg(test)]
mod spl4_import_tests{
    use super::*;
    #[test]
    fn recoverable_at_only_in_opt_in_mode_and_explicit_map(){
        let map=HashMap::from([("try.at".to_owned(),2),("m.map".to_owned(),2)]);
        assert!(parse_with_adt_imports("main = try.at [1] 0",&map).is_ok());
        assert!(parse_with_imports("main = try.at [1] 0",&map).is_err());
        assert!(parse_with_adt_imports("main = try.at [1] 0",&HashMap::new()).is_err());
        assert!(parse_with_adt_imports("main = m.map [1] 0",&map).is_err());
        assert!(parse("main = try.at [1] 0").is_err());
    }
}

#[cfg(test)]
mod spl5_text_tests {
    use super::*;

    fn externs() -> HashMap<String, usize> {
        [("text.len", 1), ("text.at", 2), ("text.concat", 2), ("try.at", 2), ("m.map", 2)]
            .map(|(name, arity)| (name.to_owned(), arity))
            .into()
    }

    fn body(source: &str) -> Expr {
        let mut module = parse_with_text_imports(source, &externs())
            .unwrap_or_else(|e| panic!("{source:?}: {e:?}"));
        module.funcs.remove(0).body
    }

    #[track_caller]
    fn assert_text(source: &str, value: &str) {
        assert_eq!(body(source).kind, ExprKind::Text(value.to_owned()), "{source:?}");
    }

    #[track_caller]
    fn assert_err(source: &str, line: usize, col: usize, message: &str) {
        let expected = Diagnostic {
            span: Span { line, col },
            message: message.to_owned(),
        };
        assert_eq!(parse_with_text_imports(source, &externs()), Err(expected), "{source:?}");
    }

    #[test]
    fn literals_are_single_tokens() {
        assert_text(r#"f = """#, "");
        assert_text(r##"f = "a # b  = [ ] { } c" # tail "x"##, "a # b  = [ ] { } c");
        assert_text("f = \"h\u{e9} \u{1f980}\u{3000}\"", "h\u{e9} \u{1f980}\u{3000}");
        // Delimiters inside a literal do not close the array around it.
        let ExprKind::Seq(items) = body(r#"f = ["]""["]"#).kind else {
            panic!("expected an array");
        };
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn decodes_exactly_the_five_escapes() {
        assert_text(r#"f = "\\ \" \n \t \r""#, "\\ \" \n \t \r");
        assert_text(r#"f = "\\n""#, "\\n");
        for escape in ["0", "x41", "u{41}", "'", "N", " ", "\u{e9}"] {
            let source = format!("f = \"\u{e9}\\{escape}\"");
            assert_err(&source, 1, 7, "invalid escape in text literal");
        }
    }

    #[test]
    fn rejects_controls_and_unclosed_literals() {
        for control in ['\0', '\t', '\u{1b}', '\u{7f}', '\u{9f}'] {
            let source = format!("\nf = \"\u{1f980}{control}\"");
            assert_err(&source, 2, 7, "control character in text literal");
        }
        for source in ["f = \"", "f = \"a # b", "f = \"a\\", "f = \"a\\\""] {
            assert_err(source, 1, 5, "unclosed text literal");
        }
        for newline in ["\n", "\r\n", "\r", "\u{b}", "\u{85}", "\u{2028}"] {
            let source = format!("f = \"a{newline}b\"");
            assert_err(&source, 1, 5, "unclosed text literal");
        }
    }

    #[test]
    fn columns_count_scalars_and_not_bytes_or_decoded_text() {
        let expr = body("f = text.concat \"\u{e9}\\n\u{1f980}\" \"b\"");
        let ExprKind::Apply { args, .. } = &expr.kind else {
            panic!("expected a call");
        };
        assert_eq!(args[0].span, Span { line: 1, col: 17 });
        assert_eq!(args[1].span, Span { line: 1, col: 24 });
        assert_err("f = \"\u{e9}\u{1f980}\" $", 1, 10, "invalid character");
    }

    #[test]
    fn limits_decoded_bytes_separately_from_tokens() {
        assert_text(&format!("f = \"{}\"", "x".repeat(4096)), &"x".repeat(4096));
        // The limit applies to the decoded value and not to the source.
        assert_text(&format!("f = \"{}\"", "\\n".repeat(4096)), &"\n".repeat(4096));
        assert_text(&format!("f = \"{}\"", "\u{e9}".repeat(2048)), &"\u{e9}".repeat(2048));
        for value in ["x".repeat(4097), format!("{}x", "\u{e9}".repeat(2048))] {
            assert_err(&format!("f = \"{value}\""), 1, 5, "text literal too long");
        }
        assert_err(&format!("f = {}", "x".repeat(65)), 1, 5, "token too long");
        let source = format!("f = \"\"#{}", "x".repeat(MAX_SOURCE_BYTES));
        assert_err(&source, 1, 1, "source too large");
    }

    #[test]
    fn literals_are_not_names() {
        assert_err(r#""f" = 1"#, 1, 1, "invalid declaration name");
        assert_err(r#"f "a" = 1"#, 1, 3, "invalid declaration name");
        assert_err(r#""=" 1"#, 1, 1, "expected name parameters = expression");
        assert_err(r#"f = "a" "b""#, 1, 9, &trailing(r#""b""#));
        let message = "tuple projection requires integer literal";
        assert_err(r#"f p = get p "0""#, 1, 13, message);
    }

    #[test]
    fn reserved_imports_need_the_text_parser_and_the_extern_map() {
        for source in ["f = text.len 1", "f = text.at 1 2", "f = try.at [1] 0"] {
            assert!(matches!(body(source).kind, ExprKind::Apply { .. }));
            assert!(parse_with_text_imports(source, &HashMap::new()).is_err());
            assert!(parse_with_imports(source, &externs()).is_err());
        }
        assert!(parse_with_adt_imports("f = text.len 1", &externs()).is_err());
        assert!(parse_with_adt_imports("f = text.at 1 2", &externs()).is_err());
        assert_err("f = m.map 1 2", 1, 5, "unknown expression: m.map");
    }

    #[test]
    fn other_parsers_still_reject_quotes() {
        let source = r#"f = "a""#;
        let expected = Err(Diagnostic {
            span: Span { line: 1, col: 5 },
            message: "invalid character".to_owned(),
        });
        assert_eq!(parse(source), expected);
        assert_eq!(parse_with_imports(source, &externs()), expected);
        assert_eq!(parse_with_adt_imports(source, &externs()), expected);
    }
}

#[cfg(test)]
mod spl9_scope_tests {
    use super::*;

    /// Includes `self.*` entries that must never be consulted.
    fn externs() -> HashMap<String, usize> {
        [("text.len", 1), ("try.at", 2), ("m.add", 2), ("self.ghost", 0), ("self.g", 3)]
            .map(|(name, arity)| (name.to_owned(), arity))
            .into()
    }

    fn show(expr: &Expr) -> String {
        let join = |items: &[Expr]| items.iter().map(show).collect::<Vec<_>>().join(" ");
        match &expr.kind {
            ExprKind::Int(v) => v.to_string(),
            ExprKind::Bool(v) => v.to_string(),
            ExprKind::Text(v) => format!("{v:?}"),
            ExprKind::Var(name) => format!("${name}"),
            ExprKind::Seq(items) => format!("[{}]", join(items)),
            ExprKind::Tuple(items) => format!("{{{}}}", join(items)),
            ExprKind::Apply { name, args } => format!("({name} {})", join(args)),
            ExprKind::Let { name, value, body } => format!("(let {name} {} {})", show(value), show(body)),
            ExprKind::Float(bits) => format!("{:?}", f64::from_bits(*bits)),
            ExprKind::FnRef(name) => format!("&{name}"),
        }
    }

    #[track_caller]
    fn assert_bodies(source: &str, expected: &[&str]) {
        let module = parse_with_scoped_imports(source, &externs())
            .unwrap_or_else(|e| panic!("{source:?}: {e:?}"));
        let shown: Vec<_> = module.funcs.iter().map(|f| show(&f.body)).collect();
        assert_eq!(shown, expected, "{source:?}");
    }

    fn error(line: usize, col: usize, message: &str) -> Result<Module, Diagnostic> {
        Err(Diagnostic {
            span: Span { line, col },
            message: message.to_owned(),
        })
    }

    #[track_caller]
    fn assert_err(source: &str, line: usize, col: usize, message: &str) {
        let actual = parse_with_scoped_imports(source, &externs());
        assert_eq!(actual, error(line, col, message), "{source:?}");
    }

    #[test]
    fn only_the_scoped_parser_accepts_parameter_collisions() {
        for source in ["f g = g\ng = 1", "g = 1\nf g = g", "f f = f"] {
            assert!(parse_with_scoped_imports(source, &externs()).is_ok(), "{source:?}");
            let line = if source.starts_with('g') { 2 } else { 1 };
            let expected = error(line, 1, "parameter collides with a function");
            assert_eq!(parse(source), expected);
            assert_eq!(parse_with_imports(source, &externs()), expected);
            assert_eq!(parse_with_adt_imports(source, &externs()), expected);
            assert_eq!(parse_with_text_imports(source, &externs()), expected);
        }
    }

    #[test]
    fn shadowed_bare_names_take_no_arguments() {
        assert_bodies("f g = + g 1\ng x = x\nh = g 1", &["(+ $g 1)", "$x", "(g 1)"]);
        assert_err("f g = g 1\ng x = x", 1, 9, &trailing("1"));
    }

    #[test]
    fn self_calls_use_local_arities_despite_shadowing() {
        assert_bodies(
            "f g one = self.g g self.one\ng a b = + a b\none = 1\nh = self.h",
            &["(self.g $g (self.one ))", "(+ $a $b)", "1", "(self.h )"],
        );
        // A function or parameter named `self` does not affect `self.name`.
        assert_bodies("self self = self.self self", &["(self.self $self)"]);
        assert_err("f = self.g 1\ng a b = 1", 1, 1, "missing expression");
        assert_err("f = self.one 1\none = 1", 1, 14, &trailing("1"));
    }

    #[test]
    fn unknown_self_names_are_rejected() {
        for name in ["self.nope", "self.x", "self.map", "self.it", "self.true"] {
            let message = format!("unknown expression: {name}");
            assert_err(&format!("f x = {name} 1"), 1, 7, &message);
        }
    }

    #[test]
    fn externs_cannot_provide_or_change_self_names() {
        assert_err("f = self.ghost", 1, 5, "unknown expression: self.ghost");
        assert_bodies("f = self.g 1\ng x = x", &["(self.g 1)", "$x"]);
        // The older parsers still treat `self` as an ordinary import alias.
        assert!(parse_with_text_imports("f = self.ghost", &externs()).is_ok());
        assert!(parse_with_text_imports("f = self.f", &externs()).is_err());
    }

    #[test]
    fn keeps_text_and_adt_imports() {
        assert_bodies(
            "f m = m.add text.len \"a\" try.at [m] 0",
            &["(m.add (text.len \"a\") (try.at [$m] 0))"],
        );
    }

    #[test]
    fn malformed_and_duplicate_definitions_are_still_errors() {
        assert_err("f = 1\nf = 2", 2, 1, "duplicate function");
        assert_err("f g g = 1\ng = 1", 1, 1, "duplicate parameter");
        for name in ["it", "acc", "map", "self.g"] {
            assert_err(&format!("{name} = 1"), 1, 1, &bad_name(name));
            assert_err(&format!("f {name} = 1"), 1, 3, &bad_name(name));
        }
        for (body, col) in [("self.", 9), ("self.1", 9), ("self..f", 9), ("self.f.f", 11)] {
            assert_err(&format!("f = {body}"), 1, col, "invalid character");
        }
    }
}
#[cfg(test)]
mod float_vec_qualified_tests {
 use super::*;
 #[test] fn float_sum_exact_registration_and_mode(){
 let map=HashMap::from([("float.sum".to_owned(),1),("m.sum".to_owned(),1)]);
 assert!(parse_with_float_vec_imports("main = float.sum []",&map).is_ok());
 assert!(parse_with_scoped_imports("main = float.sum []",&map).is_err());
 assert!(parse_with_float_vec_imports("main = float.sum []",&HashMap::new()).is_err());
 assert!(parse_with_float_vec_imports("main = m.sum []",&map).is_err());
 }
}

#[cfg(test)]
mod spl22_dict_import_tests {
    use super::*;

    type Parser = fn(&str, &HashMap<String, usize>) -> Result<Module, Diagnostic>;

    const OLD_PARSERS: [Parser; 5] = [
        parse_with_imports,
        parse_with_adt_imports,
        parse_with_text_imports,
        parse_with_scoped_imports,
        parse_with_float_vec_imports,
    ];

    fn externs() -> HashMap<String, usize> {
        [
            ("dict.empty", 1),
            ("dict.get", 2),
            ("dict.has", 2),
            ("dict.len", 1),
            ("dict.keys", 1),
            ("dict.values", 1),
            ("dict.set", 3),
            ("dict.set_if_room", 3),
            ("dict.map", 2),
            ("try.at", 2),
            ("text.len", 1),
            ("text.at", 2),
            ("float.sum", 1),
            ("m.get", 2),
            ("m.len", 1),
            ("m.at", 2),
            ("m.sum", 1),
        ]
        .map(|(name, arity)| (name.to_owned(), arity))
        .into()
    }

    fn unknown(name: &str) -> Result<Module, Diagnostic> {
        Err(Diagnostic {
            span: Span { line: 1, col: 7 },
            message: format!("unknown expression: {name}"),
        })
    }

    #[test]
    fn reserved_dict_names_need_the_new_parser_and_registration() {
        for (name, args) in [("dict.get", " x x"), ("dict.len", " x")] {
            let source = format!("f x = {name}{args}");
            let module = parse_with_dict_imports(&source, &externs()).unwrap();
            let ExprKind::Apply { name: called, args } = &module.funcs[0].body.kind else {
                panic!("expected a call");
            };
            assert_eq!(called, name);
            assert_eq!(args.len(), externs()[name]);
            assert_eq!(parse_with_dict_imports(&source, &HashMap::new()), unknown(name));
            for old in OLD_PARSERS {
                assert_eq!(old(&source, &externs()), unknown(name));
            }
            assert!(parse(&source).is_err());
        }
    }

    #[test]
    fn ordinary_dict_names_only_need_registration() {
        for (name, args) in [
            ("dict.empty", " x"),
            ("dict.has", " x x"),
            ("dict.keys", " x"),
            ("dict.values", " x"),
            ("dict.set", " x x x"),
            ("dict.set_if_room", " x x x"),
        ] {
            let source = format!("f x = {name}{args}");
            let expected = parse_with_dict_imports(&source, &externs());
            assert!(expected.is_ok(), "{source:?}: {expected:?}");
            for old in OLD_PARSERS {
                assert_eq!(old(&source, &externs()), expected);
            }
            assert_eq!(parse_with_dict_imports(&source, &HashMap::new()), unknown(name));
        }
    }

    #[test]
    fn other_reserved_qualified_names_stay_invalid() {
        for (name, args) in [
            ("m.get", " x x"),
            ("m.len", " x"),
            ("m.at", " x x"),
            ("m.sum", " x"),
            ("dict.map", " x x"),
        ] {
            let source = format!("f x = {name}{args}");
            assert_eq!(parse_with_dict_imports(&source, &externs()), unknown(name));
        }
    }

    #[test]
    fn keeps_the_spl20_language() {
        for source in [
            "f x = try.at x 0",
            "f x = text.len \"a # b\"",
            "f x = text.at x 0",
            "f x = float.sum x",
            "f g = + g self.g 1\ng x = x",
            "f x = get x 1",
            "f x = get x x",
            "f x = len x",
            "f x = self.nope",
            "f x = \"open",
            "dict.get = 1",
        ] {
            assert_eq!(
                parse_with_dict_imports(source, &externs()),
                parse_with_float_vec_imports(source, &externs()),
                "{source:?}"
            );
        }
        for source in ["f x = try.at x 0", "f x = text.len x", "f x = float.sum x"] {
            assert!(parse_with_dict_imports(source, &externs()).is_ok(), "{source:?}");
            assert!(parse_with_dict_imports(source, &HashMap::new()).is_err(), "{source:?}");
        }
    }

    #[test]
    fn dict_get_is_not_a_tuple_projection() {
        for key in ["\"k\"", "9", "x"] {
            let source = format!("f x = dict.get x {key}");
            assert!(parse_with_dict_imports(&source, &externs()).is_ok(), "{source:?}");
        }
    }

    #[test]
    fn a_name_called_dict_does_not_affect_qualified_calls() {
        let source = "f dict = dict.len dict\ndict x = dict.get x \"k\"";
        assert!(parse_with_dict_imports(source, &externs()).is_ok());
    }
}
