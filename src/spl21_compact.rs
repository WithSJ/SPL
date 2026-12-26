//! SPL21 compact declaration headers.
//!
//! Pure helpers that turn the optional compact spellings into the canonical
//! metadata and definitions which the existing parsers already check:
//!
//! ```text
//! pub f x int y [float] -> res int = EXPR
//! export f int -> float
//! pub record P x int name text
//! import geo lib/geo
//! ```
//!
//! `int` and `float` stand for `i64` and `f64` in type positions only. Except
//! for the synthesized `export` line, rewriting only blanks or pads whole
//! header tokens, so every remaining token keeps its original column. Types,
//! names and expressions are checked by the existing typed parsers.

use crate::spl1d_parse::{Diagnostic, Span};

const MAX_TOKEN_LEN: usize = 64;
/// Above the largest valid header: 16 parameters of 8-field tuples need 189.
const MAX_TOKENS: usize = 256;
const MAX_PARAMS: usize = 16;
const MIN_TUPLE_LEN: usize = 2;
const MAX_TUPLE_LEN: usize = 8;
const MAX_PATH_BYTES: usize = 512;
const EXTENSION: &str = ".s21";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineFn {
    /// `export f T T -> R`, without parameter names or type aliases.
    pub export_line: String,
    /// Original source column for each synthetic character, including EOF.
    pub export_columns: Vec<usize>,
    /// `f x y = EXPR`, with every token at its original column.
    pub body_line: String,
}

struct Token<'a> {
    text: &'a str,
    /// Byte offset in the lexed line.
    start: usize,
    at: Span,
}

struct Lexed<'a> {
    tokens: Vec<Token<'a>>,
    /// Where lexing stopped: the end of the text or its comment.
    end: Span,
    comment: bool,
}

fn fail<T>(span: Span, message: impl Into<String>) -> Result<T, Diagnostic> {
    Err(Diagnostic {
        span,
        message: message.into(),
    })
}

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Length of the ASCII token at the start of `bytes`, or 0 if there is none.
fn token_len(bytes: &[u8]) -> usize {
    let run = |from: usize| {
        let tail = &bytes[from..];
        from + tail.iter().take_while(|&&b| is_name_byte(b)).count()
    };
    match *bytes {
        [b'-', b'>', ..] => 2,
        [b'[' | b']' | b'{' | b'}', ..] => 1,
        [first, ..] if is_name_start(first) => {
            let end = run(0);
            match bytes[end..] {
                [b'.', next, ..] if is_name_start(next) => run(end + 1),
                _ => end,
            }
        }
        _ => 0,
    }
}

fn lex(text: &str, base: Span) -> Result<Lexed<'_>, Diagnostic> {
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut at = base;
    let mut comment = false;
    while let Some(c) = text[start..].chars().next() {
        if c == '#' {
            comment = true;
            break;
        }
        if c.is_whitespace() {
            start += c.len_utf8();
            at.col += 1;
            continue;
        }
        let len = token_len(&text.as_bytes()[start..]);
        if len == 0 {
            return fail(at, "invalid character in declaration");
        }
        if len > MAX_TOKEN_LEN {
            return fail(at, "declaration token too long");
        }
        if tokens.len() == MAX_TOKENS {
            return fail(at, "too many tokens in declaration");
        }
        tokens.push(Token {
            text: &text[start..start + len],
            start,
            at,
        });
        start += len;
        at.col += len;
    }
    Ok(Lexed {
        tokens,
        end: at,
        comment,
    })
}

/// Rejects every line break the body parser knows, except one final LF or CRLF.
fn check_single_line(line: &str, span: Span) -> Result<(), Diagnostic> {
    let content = line.strip_suffix('\n').unwrap_or(line);
    let content = content.strip_suffix('\r').unwrap_or(content);
    let is_break = |c: char| {
        matches!(
            c,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    };
    match content.chars().position(is_break) {
        Some(offset) => fail(
            Span {
                line: span.line,
                col: span.col + offset,
            },
            "unexpected line break in declaration",
        ),
        None => Ok(()),
    }
}

/// Resolves a type alias. Callers pass only tokens in a type position.
fn alias(text: &str) -> &str {
    match text {
        "int" => "i64",
        "float" => "f64",
        _ => text,
    }
}

/// Copies `line`, replacing each token by a spelling that is not longer and
/// padding it to the original width. Everything between tokens is verbatim.
fn rewrite<'a>(
    line: &'a str,
    tokens: &[Token<'a>],
    replace: impl Fn(usize, &'a str) -> &'a str,
) -> String {
    let mut out = String::with_capacity(line.len());
    let mut copied = 0;
    for (index, token) in tokens.iter().enumerate() {
        let new = replace(index, token.text);
        out.push_str(&line[copied..token.start]);
        out.push_str(new);
        out.push_str(&" ".repeat(token.text.len().saturating_sub(new.len())));
        copied = token.start + token.text.len();
    }
    out.push_str(&line[copied..]);
    out
}

struct Reader<'t, 'a> {
    tokens: &'t [Token<'a>],
    next: usize,
    end: Span,
}

impl<'a> Reader<'_, 'a> {
    fn peek(&self) -> Option<&'a str> {
        self.tokens.get(self.next).map(|t| t.text)
    }

    fn at(&self) -> Span {
        self.tokens.get(self.next).map_or(self.end, |t| t.at)
    }

    fn require(&mut self, want: &str) -> Result<(), Diagnostic> {
        if self.peek() != Some(want) {
            return fail(self.at(), format!("expected `{want}`"));
        }
        self.next += 1;
        Ok(())
    }

    /// Consumes an unqualified identifier and returns it.
    fn name(&mut self, what: &str) -> Result<&'a str, Diagnostic> {
        match self.peek() {
            Some(text) if text.bytes().all(is_name_byte) => {
                self.next += 1;
                Ok(text)
            }
            _ => fail(self.at(), format!("expected {what} name")),
        }
    }

    /// Appends one canonical type to `out`. Types never nest beyond a vector
    /// inside `opt` or `res`, so this needs no recursion.
    fn type_into(&mut self, out: &mut String) -> Result<(), Diagnostic> {
        match self.peek() {
            Some(prefix @ ("opt" | "res")) => {
                self.next += 1;
                out.push_str(prefix);
                out.push(' ');
                if self.peek() == Some("[") {
                    self.vector_into(out)
                } else {
                    self.atom_into(out)
                }
            }
            Some("[") => self.vector_into(out),
            Some("{") => self.tuple_into(out),
            _ => self.atom_into(out),
        }
    }

    fn atom_into(&mut self, out: &mut String) -> Result<(), Diagnostic> {
        match self.peek() {
            Some("opt" | "res") => fail(self.at(), "nested types are not supported"),
            Some(text) if text.bytes().next().is_some_and(is_name_start) => {
                self.next += 1;
                out.push_str(alias(text));
                Ok(())
            }
            _ => fail(self.at(), "expected type name"),
        }
    }

    fn vector_into(&mut self, out: &mut String) -> Result<(), Diagnostic> {
        self.require("[")?;
        out.push('[');
        self.atom_into(out)?;
        self.require("]")?;
        out.push(']');
        Ok(())
    }

    fn tuple_into(&mut self, out: &mut String) -> Result<(), Diagnostic> {
        let open = self.at();
        self.require("{")?;
        out.push('{');
        let mut fields = 0;
        while self.peek() != Some("}") {
            if fields == MAX_TUPLE_LEN {
                return fail(self.at(), "tuple has more than 8 fields");
            }
            if fields > 0 {
                out.push(' ');
            }
            self.atom_into(out)?;
            fields += 1;
        }
        self.require("}")?;
        if fields < MIN_TUPLE_LEN {
            return fail(open, "tuple requires 2 to 8 fields");
        }
        out.push('}');
        Ok(())
    }
}

/// Splits `pub f x TYPE y TYPE -> RET = EXPR` into its export declaration and
/// its definition. `span` is the position of the first character of `line`,
/// including any leading whitespace.
///
/// Everything from the first `=` on is copied verbatim. Reserved and duplicate
/// names, visible types and the expression itself are left to the export and
/// body parsers.
pub fn inline_function(line: &str, span: Span) -> Result<InlineFn, Diagnostic> {
    check_single_line(line, span)?;
    let (header, expression) = match line.split_once('=') {
        Some((header, expression)) => (header, Some(expression)),
        None => (line, None),
    };
    let lexed = lex(header, span)?;
    if lexed.comment {
        return fail(lexed.end, "comments are not allowed before `=`");
    }

    let mut reader = Reader {
        tokens: &lexed.tokens,
        next: 0,
        end: lexed.end,
    };
    reader.require("pub")?;
    let name_at = reader.at();
    // Token indices of the function and parameter names.
    let mut names = vec![reader.next];
    let name = reader.name("function")?;
    // These words start declarations, so no other spelling can define them.
    if matches!(name, "module" | "import" | "export" | "record" | "pub") {
        return fail(name_at, format!("reserved function name `{name}`"));
    }

    let mut export_line = format!("export {name}");
    while reader.peek() != Some("->") {
        if reader.peek().is_none() {
            return fail(reader.at(), "expected `->`");
        }
        if names.len() > MAX_PARAMS {
            return fail(
                reader.at(),
                format!("function has more than {MAX_PARAMS} parameters"),
            );
        }
        names.push(reader.next);
        reader.name("parameter")?;
        export_line.push(' ');
        reader.type_into(&mut export_line)?;
    }
    reader.require("->")?;
    export_line.push_str(" -> ");
    reader.type_into(&mut export_line)?;
    if reader.peek().is_some() {
        return fail(reader.at(), "unexpected token after return type");
    }

    let Some(expression) = expression else {
        return fail(lexed.end, "expected `=`");
    };
    let after = Span {
        line: lexed.end.line,
        col: lexed.end.col + 1,
    };
    if expression.starts_with('=') {
        return fail(after, "expected a single `=`");
    }
    let content = expression.trim_start();
    if content.is_empty() || content.starts_with('#') {
        return fail(after, "missing expression");
    }

    // Align canonical header tokens with original tokens, omitting parameter
    // names. The export keyword originates at pub; each following token is a
    // name, arrow, type prefix, delimiter or alias of the original token.
    let synthetic = lex(&export_line, span)?;
    let original = lexed.tokens.iter().enumerate()
        .filter(|(i, _)| !names[1..].contains(i)).map(|(_, t)| t)
        .collect::<Vec<_>>();
    debug_assert_eq!(synthetic.tokens.len(), original.len());
    let mut export_columns = vec![lexed.end.col; export_line.chars().count() + 1];
    for (new, old) in synthetic.tokens.iter().zip(original) {
        let start = new.at.col - span.col;
        for offset in 0..new.text.len() {
            export_columns[start + offset] = old.at.col + offset.min(old.text.len() - 1);
        }
        // Only a gap maps forward: `]` and `}` directly follow another token,
        // whose last character must keep its own column.
        if start > 0 && export_line.as_bytes()[start - 1] == b' ' {
            export_columns[start - 1] = old.at.col;
        }
    }
    let body_line = rewrite(line, &lexed.tokens, |index, text| {
        if names.contains(&index) { text } else { "" }
    });
    Ok(InlineFn {
        export_line,
        export_columns,
        body_line,
    })
}

/// Resolves type aliases in `export f TYPE ... -> TYPE`, keeping all columns.
/// `export record P` is returned unchanged. The grammar is left to the typed
/// export parser.
pub fn canonical_export(line: &str, span: Span) -> Result<String, Diagnostic> {
    check_single_line(line, span)?;
    let lexed = lex(line, span)?;
    let mut words = lexed.tokens.iter();
    match words.next() {
        Some(t) if t.text == "export" => {}
        t => return fail(t.map_or(lexed.end, |t| t.at), "expected `export`"),
    }
    if words.next().is_some_and(|t| t.text == "record") {
        return Ok(line.to_owned());
    }
    Ok(rewrite(line, &lexed.tokens, |index, text| {
        if index >= 2 { alias(text) } else { text }
    }))
}

/// Resolves type aliases in `record P FIELD TYPE ...` and blanks an optional
/// leading `pub`, keeping all columns. Names, the number of fields and the
/// allowed field types are left to the record parser.
pub fn canonical_record(line: &str, span: Span) -> Result<String, Diagnostic> {
    check_single_line(line, span)?;
    let lexed = lex(line, span)?;
    let public = lexed.tokens.first().is_some_and(|t| t.text == "pub");
    let keyword = usize::from(public);
    match lexed.tokens.get(keyword) {
        Some(t) if t.text == "record" => {}
        t => return fail(t.map_or(lexed.end, |t| t.at), "expected `record`"),
    }
    // The keyword and record name are followed by FIELD TYPE pairs.
    let first_type = keyword + 3;
    Ok(rewrite(line, &lexed.tokens, |index, text| {
        if index < keyword {
            ""
        } else if index >= first_type && (index - first_type) % 2 == 0 {
            alias(text)
        } else {
            text
        }
    }))
}

/// Completes an import path: a file name without a dot gets `.s21`, and any
/// other extension is an error. The check is purely lexical; the caller must
/// still resolve the result through `Root`.
pub fn compact_import(path: &str) -> Result<String, String> {
    if !path.split('/').all(is_plain_name) {
        return Err(format!(
            "`{}` is not a plain relative import path",
            path.escape_debug()
        ));
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    let full = if file.contains('.') {
        if !file.ends_with(EXTENSION) {
            return Err(format!("import path `{path}` must end in `{EXTENSION}`"));
        }
        path.to_owned()
    } else {
        format!("{path}{EXTENSION}")
    };
    if full.len() > MAX_PATH_BYTES {
        return Err(format!("import path exceeds {MAX_PATH_BYTES} bytes"));
    }
    Ok(full)
}

/// The same component rules as `Root`: no empty, dot or hidden names, drives,
/// streams, backslashes or Windows device names.
fn is_plain_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let device = match stem.as_bytes() {
        b"CON" | b"PRN" | b"AUX" | b"NUL" => true,
        [b'C', b'O', b'M', port] | [b'L', b'P', b'T', port] => port.is_ascii_digit(),
        _ => false,
    };
    name.bytes().next().is_some_and(is_name_byte)
        && !name.ends_with('.')
        && name
            .bytes()
            .all(|b| is_name_byte(b) || matches!(b, b'-' | b'.'))
        && !device
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spl1d_check::{Scalar, Type};
    use crate::spl1d_parse::parse_with_float_vec_imports;
    use crate::spl2_iface::parse_export_with_float_vec;
    use crate::spl3_record_parse::parse_record_with_text;
    use std::collections::{BTreeMap, HashMap};

    const AT: Span = Span { line: 7, col: 1 };

    /// Checks the export line, the names left in the definition, and that the
    /// expression is verbatim at its original column.
    #[track_caller]
    fn inlines(line: &str, export: &str, names: &str) {
        let f = inline_function(line, AT).unwrap_or_else(|e| panic!("{line}: {e:?}"));
        assert_eq!(f.export_line, export);
        let (header, expression) = line.split_once('=').unwrap();
        let (left, right) = f.body_line.split_once('=').unwrap();
        assert_eq!(right, expression);
        assert_eq!(left.chars().count(), header.chars().count(), "{line}");
        assert_eq!(left.split_whitespace().collect::<Vec<_>>().join(" "), names);
    }

    #[track_caller]
    fn rejects(line: &str, col: usize, message: &str) {
        let e = inline_function(line, AT).expect_err(line);
        assert_eq!(e.span, Span { line: 7, col }, "{line}: {}", e.message);
        assert!(e.message.contains(message), "{line}: {}", e.message);
    }

    #[test]
    fn inlines_every_type_form() {
        inlines(
            "pub add x int y float -> float = + x y",
            "export add i64 f64 -> f64",
            "add x y",
        );
        inlines("pub idle -> bool = true", "export idle -> bool", "idle");
        inlines(
            "pub f a opt int b res [float] c [text] d {int bool} e m.Point -> opt [m.Point] = c",
            "export f opt i64 res [f64] [text] {i64 bool} m.Point -> opt [m.Point]",
            "f a b c d e",
        );
        inlines(
            "  pub f x[ int ]y{ bool  int }->res error=x",
            "export f [i64] {bool i64} -> res error",
            "f x y",
        );
    }

    #[test]
    fn aliases_apply_only_to_unqualified_types() {
        inlines(
            "pub int float int int float -> m.int = float",
            "export int i64 f64 -> m.int",
            "int float int",
        );
        inlines(
            "pub f opt int x Int y m.float -> integer = opt",
            "export f i64 Int m.float -> integer",
            "f opt x y",
        );
    }

    #[test]
    fn expressions_are_verbatim() {
        inlines(
            "pub f x int -> bool =  == x len \"# = -> int\"  # float = int",
            "export f i64 -> bool",
            "f x",
        );
        inlines("pub f x int -> bool =<= x 1", "export f i64 -> bool", "f x");
    }

    #[test]
    fn output_satisfies_the_existing_parsers_at_original_columns() {
        for line in [
            "pub add x int y int -> int = + x y",
            "\u{a0}pub\u{3000}add x int\ty int ->\u{2003}int =\u{3000}+ x y # é\r\n",
        ] {
            let f = inline_function(line, AT).unwrap();
            let (name, sig) =
                parse_export_with_float_vec(&f.export_line, AT, &BTreeMap::new()).unwrap();
            assert_eq!(name, "add");
            assert_eq!(sig.params, [Type::I64, Type::I64]);
            assert_eq!(sig.ret, Type::I64);

            let module = parse_with_float_vec_imports(&f.body_line, &HashMap::new()).unwrap();
            let col = |c: char| line.chars().position(|found| found == c).unwrap() + 1;
            let func = &module.funcs[0];
            assert_eq!(func.params, ["x", "y"]);
            assert_eq!(func.span.col, col('a'));
            assert_eq!(func.body.span.col, col('+'));
        }
    }

    #[test]
    fn rejects_malformed_headers() {
        for (line, col, message) in [
            ("", 1, "expected `pub`"),
            ("f -> int = 1", 1, "expected `pub`"),
            ("pub = 1", 5, "function name"),
            ("pub m.f -> int = 1", 5, "function name"),
            ("pub \"f\" -> int = 1", 5, "invalid character"),
            ("pub record -> int = 1", 5, "reserved function name"),
            ("pub f x -> int = x", 9, "expected type name"),
            ("pub f int -> int = 1", 11, "expected type name"),
            ("pub f x.y int -> int = 1", 7, "parameter name"),
            ("pub f x int = x", 13, "expected `->`"),
            ("pub f -> = 1", 10, "expected type name"),
            ("pub f -> int int = 1", 14, "unexpected token"),
            ("pub f x \u{e9} -> int = 1", 9, "invalid character"),
            ("pub f x [int -> int = 1", 14, "expected `]`"),
            ("pub f x [] -> int = 1", 10, "expected type name"),
            ("pub f x ]int -> int = 1", 9, "expected type name"),
            ("pub f x [[int]] -> int = 1", 10, "expected type name"),
            ("pub f x [opt int] -> int = 1", 10, "nested"),
            ("pub f x opt opt int -> int = 1", 13, "nested"),
            ("pub f x opt {int int} -> int = 1", 13, "expected type name"),
            ("pub f x {int} -> int = 1", 9, "2 to 8"),
            ("pub f x {int bool -> int = 1", 19, "expected type name"),
            ("pub f # = 1", 7, "comments"),
            ("pub f -> int", 13, "expected `=`"),
            ("pub f -> int == 1", 15, "single `=`"),
            ("pub f -> int =", 15, "missing expression"),
            ("pub f -> int = # x", 15, "missing expression"),
            ("pub f -> int = 1\ng = 2", 17, "line break"),
        ] {
            rejects(line, col, message);
        }
        let e = inline_function(" f = 1", Span { line: 3, col: 5 }).unwrap_err();
        assert_eq!(e.span, Span { line: 3, col: 6 });
    }

    #[test]
    fn enforces_header_limits() {
        let params = |n: usize| {
            let list: String = (0..n).map(|i| format!("p{i} int ")).collect();
            inline_function(&format!("pub f {list}-> int = 1"), AT)
        };
        assert!(params(16).is_ok());
        assert!(params(17).unwrap_err().message.contains("16 parameters"));

        let tuple = |n: usize| {
            inline_function(&format!("pub f x {{{}}} -> int = 1", "int ".repeat(n)), AT)
        };
        assert!(tuple(8).is_ok());
        assert!(tuple(9).unwrap_err().message.contains("more than 8"));

        let named = |n: usize| inline_function(&format!("pub {} -> int = 1", "f".repeat(n)), AT);
        assert!(named(64).is_ok());
        assert!(named(65).unwrap_err().message.contains("too long"));

        let long = format!("pub f {}-> int = 1", "x ".repeat(300));
        rejects(&long, 515, "too many tokens");
    }

    #[test]
    fn exports_resolve_aliases_in_place() {
        for (line, expected) in [
            (
                " export float int [float] opt float m.int -> {int bool} # int float",
                " export float i64 [f64  ] opt f64   m.int -> {i64 bool} # int float",
            ),
            ("export int -> float", "export int -> f64  "),
            ("export f i64 -> [f64]", "export f i64 -> [f64]"),
            ("export record int # float", "export record int # float"),
        ] {
            assert_eq!(canonical_export(line, AT).unwrap(), expected);
        }
        let line = canonical_export("export f [float] -> res float", AT).unwrap();
        let (_, sig) = parse_export_with_float_vec(&line, AT, &BTreeMap::new()).unwrap();
        assert_eq!(sig.params, [Type::OwnedSeq(Box::new(Type::F64))]);
        assert_eq!(sig.ret, Type::Result(Box::new(Type::F64)));

        assert_eq!(canonical_export("pub f -> int", AT).unwrap_err().span, AT);
        let e = canonical_export("export f int! -> int", AT).unwrap_err();
        assert_eq!(e.span, Span { line: 7, col: 13 });
    }

    #[test]
    fn records_resolve_field_types_in_place() {
        for (line, expected) in [
            (
                "record P int int float bool # int",
                "record P int i64 float bool # int",
            ),
            (
                " pub record P x int name text",
                "     record P x i64 name text",
            ),
            ("pub record int float float", "    record int float f64  "),
        ] {
            assert_eq!(canonical_record(line, AT).unwrap(), expected);
        }
        let line = canonical_record("pub record P x int s text", AT).unwrap();
        let (name, fields) = parse_record_with_text(&line, AT).unwrap();
        assert_eq!(name, "P");
        assert_eq!(fields[0], ("x".to_owned(), Scalar::I64.into()));
        assert_eq!(fields[1].0, "s");

        // Unsupported field types are still rejected at their original column.
        for (line, col) in [
            ("pub record P x float", 16),
            ("pub record P x [int]", 16),
            ("pub record P", 13),
        ] {
            let line = canonical_record(line, AT).unwrap();
            let e = parse_record_with_text(&line, AT).unwrap_err();
            assert_eq!(e.span, Span { line: 7, col }, "{line}");
        }
        for (line, col) in [("pub f x int", 5), ("pub", 4), ("export record P", 1)] {
            let e = canonical_record(line, AT).unwrap_err();
            assert_eq!(e.span, Span { line: 7, col }, "{line}");
        }
    }

    #[test]
    fn imports_complete_plain_paths_only() {
        for (path, expected) in [
            ("geo", "geo.s21"),
            ("lib/geo-2d", "lib/geo-2d.s21"),
            ("lib.v2/geo", "lib.v2/geo.s21"),
            ("lib/geo.s21", "lib/geo.s21"),
            ("geo.v2.s21", "geo.v2.s21"),
        ] {
            assert_eq!(compact_import(path).as_deref(), Ok(expected));
        }
        for path in [
            "", ".", "..", "/geo", "geo/", "a//b", "./geo", "../geo", "a/../geo", "C:/geo", "C:geo",
            "geo:s", "geo.s21:s", "a\\geo", ".s21", ".geo", "geo.", "geo.s20", "geo.S21",
            "geo.s21.txt", "geo.v2", "nul", "lib/CON.s21", "com1", "-geo", "a b", "g\u{e9}o",
            "\"geo\"", "geo\0",
        ] {
            assert!(compact_import(path).is_err(), "{path:?}");
        }
        assert!(compact_import(&"a".repeat(508)).is_ok());
        assert!(compact_import(&"a".repeat(509)).is_err());
    }
}
