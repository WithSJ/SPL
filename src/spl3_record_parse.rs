//! SPL3 record metadata: `record NAME FIELD i64|bool ...`.
//! Records are flat, with 1 to 8 distinct named scalar fields. Dialects that
//! opt in through `parse_record_with_text` also accept `text` fields.
use crate::spl1d_check::{Op, Scalar};
use crate::spl1d_parse::{Diagnostic, Span};
use crate::spl3_record::FieldType;

const MAX_NAME_LEN: usize = 48;
/// The R2 lexer's token limit, which `NAME.with_FIELD` must also satisfy.
const MAX_TOKEN_LEN: usize = 64;
const MAX_FIELDS: usize = 8;
/// SPL23 records may have up to 16 fields, the most parameters of `NAME.new`.
const MAX_FIELDS_V23: usize = 16;

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    at: Span,
}

fn fail<T>(span: Span, message: impl Into<String>) -> Result<T, Diagnostic> {
    Err(Diagnostic { span, message: message.into() })
}

/// Splits `line` into identifier-shaped words. Also returns the position where
/// the content ends (the line's end or its comment), for missing-token errors.
fn lex(line: &str, base: Span) -> Result<(Vec<Token<'_>>, Span), Diagnostic> {
    let mut tokens = Vec::new();
    let mut rest = line;
    let mut at = base;
    while let Some(c) = rest.chars().next() {
        if c == '#' {
            break;
        }
        if c.is_whitespace() {
            rest = &rest[c.len_utf8()..];
            at.col += 1;
            continue;
        }
        if c != '_' && !c.is_ascii_alphabetic() {
            return fail(at, "invalid character in record declaration");
        }
        let len = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
        let (text, tail) = rest.split_at(len);
        tokens.push(Token { text, at });
        rest = tail;
        at.col += len;
    }
    Ok((tokens, at))
}

fn is_reserved(name: &str) -> bool {
    Op::parse(name).is_some()
        || matches!(
            name,
            "true" | "false" | "it" | "acc" | "module" | "import" | "export" | "record" | "i64" | "bool"
        )
}

fn check_name(token: Token<'_>, what: &str) -> Result<(), Diagnostic> {
    if token.text.len() > MAX_NAME_LEN {
        return fail(token.at, format!("{what} name is longer than {MAX_NAME_LEN} characters"));
    }
    if is_reserved(token.text) {
        return fail(token.at, format!("reserved {what} name `{}`", token.text));
    }
    Ok(())
}

/// Parse one complete record declaration. `span` is the source position of the
/// first character of `line`, including any leading whitespace.
pub fn parse_record(line: &str, span: Span) -> Result<(String, Vec<(String, Scalar)>), Diagnostic> {
    parse_fields(MAX_FIELDS, line, span, "i64 or bool", |ty| match ty {
        "i64" => Some(Scalar::I64),
        "bool" => Some(Scalar::Bool),
        _ => None,
    })
}

/// Like `parse_record`, but also accepts `text` fields. Only dialects with
/// owned text records may call this.
pub fn parse_record_with_text(
    line: &str,
    span: Span,
) -> Result<(String, Vec<(String, FieldType)>), Diagnostic> {
    parse_fields(MAX_FIELDS, line, span, "i64, bool or text", |ty| match ty {
        "i64" => Some(FieldType::I64),
        "bool" => Some(FieldType::Bool),
        "text" => Some(FieldType::Text),
        _ => None,
    })
}

/// SPL23: like [`parse_record_with_text`], plus finite `f64` fields and flat
/// list fields such as `[i64]`.
pub fn parse_record_with_float(
    line: &str,
    span: Span,
) -> Result<(String, Vec<(String, FieldType)>), Diagnostic> {
    use crate::spl3_record::ListElem;
    // List field types `[i64]` etc. become one identifier-shaped word for the lexer.
    let line = ["i64", "bool", "text", "f64"].iter().fold(line.to_owned(), |l, t| l.replace(&format!("[{t}]"), &format!("__list_{t}")));
    // A dictionary field `dict i64` becomes one word too.
    let line = ["i64", "bool", "text", "f64"].iter().fold(line, |l, t| l.replace(&format!("dict {t}"), &format!("__dict_{t}")));
    parse_fields(MAX_FIELDS_V23, &line, span, "i64, bool, text, f64, a list of them like [i64] or a dictionary like dict i64", |ty| match ty {
        "i64" => Some(FieldType::I64),
        "bool" => Some(FieldType::Bool),
        "text" => Some(FieldType::Text),
        "f64" => Some(FieldType::F64),
        "__list_i64" => Some(FieldType::List(ListElem::I64)),
        "__list_bool" => Some(FieldType::List(ListElem::Bool)),
        "__list_text" => Some(FieldType::List(ListElem::Text)),
        "__list_f64" => Some(FieldType::List(ListElem::F64)),
        "__dict_i64" => Some(FieldType::Dict(ListElem::I64)),
        "__dict_bool" => Some(FieldType::Dict(ListElem::Bool)),
        "__dict_text" => Some(FieldType::Dict(ListElem::Text)),
        "__dict_f64" => Some(FieldType::Dict(ListElem::F64)),
        _ => None,
    })
}

/// `field_type` decides which type words the dialect has; `expected` lists
/// them for diagnostics.
fn parse_fields<T>(
    max_fields: usize,
    line: &str,
    span: Span,
    expected: &str,
    field_type: impl Fn(&str) -> Option<T>,
) -> Result<(String, Vec<(String, T)>), Diagnostic> {
    let (tokens, end) = lex(line, span)?;
    let mut tokens = tokens.into_iter();
    match tokens.next() {
        Some(t) if t.text == "record" => {}
        t => return fail(t.map_or(end, |t| t.at), "expected `record`"),
    }
    let Some(name) = tokens.next() else {
        return fail(end, "expected record name");
    };
    check_name(name, "record")?;

    let mut fields: Vec<(String, T)> = Vec::new();
    while let Some(field) = tokens.next() {
        if fields.len() == max_fields {
            return fail(field.at, format!("record has more than {max_fields} fields"));
        }
        check_name(field, "field")?;
        // `NAME.new` and `NAME.with_FIELD` are generated operations.
        if field.text == "new" || field.text.starts_with("with_") {
            return fail(
                field.at,
                format!("field name `{}` collides with generated record operations", field.text),
            );
        }
        if name.text.len() + ".with_".len() + field.text.len() > MAX_TOKEN_LEN {
            return fail(
                field.at,
                format!(
                    "generated name `{}.with_{}` is longer than {MAX_TOKEN_LEN} characters",
                    name.text, field.text
                ),
            );
        }
        if fields.iter().any(|(seen, _)| seen == field.text) {
            return fail(field.at, format!("duplicate field `{}`", field.text));
        }
        let ty = tokens.next();
        let Some(parsed) = ty.and_then(|t| field_type(t.text)) else {
            return fail(
                ty.map_or(end, |t| t.at),
                format!("expected type {expected} for field `{}`", field.text),
            );
        };
        fields.push((field.text.to_owned(), parsed));
    }
    if fields.is_empty() {
        return fail(end, "record requires at least one field");
    }
    Ok((name.text.to_owned(), fields))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<(String, Vec<(String, Scalar)>), Diagnostic> {
        parse_record(line, Span { line: 7, col: 1 })
    }

    /// Asserts that `line` fails at `col` with a message containing `message`.
    fn rejects(line: &str, col: usize, message: &str) {
        let e = parse(line).expect_err(line);
        assert_eq!(e.span, Span { line: 7, col }, "{line}: {}", e.message);
        assert!(e.message.contains(message), "{line}: {}", e.message);
    }

    #[test]
    fn valid_mixed_records() {
        let (name, fields) = parse("  record Point x i64\ty i64  on bool# note é").unwrap();
        assert_eq!(name, "Point");
        assert_eq!(
            fields,
            [
                ("x".to_owned(), Scalar::I64),
                ("y".to_owned(), Scalar::I64),
                ("on".to_owned(), Scalar::Bool),
            ]
        );
        // Only the exact collisions are excluded, not similar names.
        for line in ["record _p _1 bool", "record new x i64", "record P newer i64 with bool"] {
            assert!(parse(line).is_ok(), "{line}");
        }
    }

    #[test]
    fn duplicate_fields() {
        rejects("record P x i64 y bool x bool", 23, "duplicate field `x`");
        assert_eq!(parse("record P x i64 X i64").unwrap().1.len(), 2);
    }

    #[test]
    fn reserved_names() {
        for name in [
            "true", "false", "it", "acc", "not", "len", "sum", "and", "or", "min", "max", "at",
            "get", "map", "keep", "any", "all", "if", "fold", "put", "module", "import", "export",
            "record", "i64", "bool",
        ] {
            rejects(&format!("record {name} x i64"), 8, "reserved record name");
            rejects(&format!("record P {name} i64"), 10, "reserved field name");
        }
    }

    #[test]
    fn generated_operation_collisions() {
        for field in ["new", "with_", "with_x"] {
            rejects(&format!("record P {field} i64"), 10, "collides");
        }
    }

    #[test]
    fn field_types() {
        for ty in ["float", "I64", "i64x", "Point"] {
            rejects(&format!("record P x {ty}"), 12, "expected type");
        }
        rejects("record P x", 11, "expected type");
        rejects("record P x i64 y # bool", 18, "expected type");
        for ty in ["[i64]", "{i64 bool}", "64"] {
            rejects(&format!("record P x {ty}"), 12, "invalid character");
        }
    }

    #[test]
    fn text_fields_are_opt_in() {
        let span = Span { line: 7, col: 1 };
        let (name, fields) =
            parse_record_with_text("record User name text age i64 on bool", span).unwrap();
        assert_eq!(name, "User");
        assert_eq!(
            fields,
            [
                ("name".to_owned(), FieldType::Text),
                ("age".to_owned(), FieldType::I64),
                ("on".to_owned(), FieldType::Bool),
            ]
        );

        // The legacy dialect keeps its exact diagnostic.
        let e = parse("record User name text").unwrap_err();
        assert_eq!(e.span, Span { line: 7, col: 18 });
        assert_eq!(e.message, "expected type i64 or bool for field `name`");
    }

    #[test]
    fn text_dialect_keeps_other_rules() {
        let span = Span { line: 7, col: 1 };
        for ty in ["Text", "texts", "User"] {
            let e = parse_record_with_text(&format!("record P x {ty}"), span).unwrap_err();
            assert_eq!(e.span, Span { line: 7, col: 12 });
            assert_eq!(e.message, "expected type i64, bool or text for field `x`");
        }
        // Everything but the type list is diagnosed as in the legacy dialect.
        for line in [
            "record P",
            "record true x i64",
            "record P new i64",
            "record P with_x i64",
            "record P x i64 x bool",
            "record P x [i64]",
            "record P a i64 b i64 c i64 d i64 e i64 f i64 g i64 h i64 i i64",
        ] {
            let legacy = parse(line).unwrap_err();
            let text = parse_record_with_text(line, span).unwrap_err();
            assert_eq!((text.span, text.message), (legacy.span, legacy.message), "{line}");
        }
        let eight = (0..8).map(|i| format!(" f{i} text")).collect::<String>();
        let (_, fields) = parse_record_with_text(&format!("record P{eight}"), span).unwrap();
        assert_eq!(fields.len(), 8);
    }

    #[test]
    fn arity() {
        let fields = |n: usize| (0..n).map(|i| format!(" f{i} i64")).collect::<String>();
        assert_eq!(parse(&format!("record P{}", fields(1))).unwrap().1.len(), 1);
        assert_eq!(parse(&format!("record P{}", fields(8))).unwrap().1.len(), 8);
        rejects(&format!("record P{}", fields(9)), 66, "more than 8 fields");
        rejects("record P", 9, "at least one field");
        rejects("record", 7, "expected record name");
        rejects("", 1, "expected `record`");
        rejects(" records P x i64", 2, "expected `record`");
    }

    #[test]
    fn name_lengths() {
        let line = |name: usize, field: usize| {
            format!("record {} {} i64", "n".repeat(name), "f".repeat(field))
        };
        for (name, field) in [(48, 10), (10, 48)] {
            assert!(parse(&line(name, field)).is_ok());
        }
        rejects(&line(48, 11), 57, "generated name");
        rejects(&line(49, 1), 8, "record name is longer");
        rejects(&line(1, 49), 10, "field name is longer");
    }

    #[test]
    fn positions_follow_the_given_span() {
        let at = |line: &str| parse_record(line, Span { line: 9, col: 3 }).unwrap_err().span;
        assert_eq!(at(" record P x float"), Span { line: 9, col: 15 });
        // Columns count characters: U+00A0 is two bytes but one column.
        assert_eq!(at("\u{a0}record P é i64"), Span { line: 9, col: 13 });
        assert_eq!(at("record P.x i64"), Span { line: 9, col: 11 });
        assert_eq!(at("record P x i64 !"), Span { line: 9, col: 18 });
    }
}
