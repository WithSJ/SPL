//! Metadata for the built-in text operations: public names, arities and
//! internal symbols.

/// A built-in operation on immutable UTF-8 text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextOp {
    Concat,
    Len,
    Bytes,
    Eq,
    Contains,
    Starts,
    FromI64,
    FromBool,
    At,
    Slice,
    ParseI64,
    ErrorInvalidText,
    IsBlankAscii,
    TrimAscii,
    Ends,
}

impl TextOp {
    /// Number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            TextOp::ErrorInvalidText => 0,
            TextOp::Len
            | TextOp::Bytes
            | TextOp::FromI64
            | TextOp::FromBool
            | TextOp::ParseI64
            | TextOp::IsBlankAscii
            | TextOp::TrimAscii => 1,
            TextOp::Concat
            | TextOp::Eq
            | TextOp::Contains
            | TextOp::Starts
            | TextOp::At
            | TextOp::Ends => 2,
            TextOp::Slice => 3,
        }
    }

    /// Unique internal identifier; never shown to users.
    pub fn symbol(self) -> &'static str {
        match self {
            TextOp::Concat => "textop_concat",
            TextOp::Len => "textop_len",
            TextOp::Bytes => "textop_bytes",
            TextOp::Eq => "textop_eq",
            TextOp::Contains => "textop_contains",
            TextOp::Starts => "textop_starts",
            TextOp::FromI64 => "textop_from_i64",
            TextOp::FromBool => "textop_from_bool",
            TextOp::At => "textop_at",
            TextOp::Slice => "textop_slice",
            TextOp::ParseI64 => "textop_parse_i64",
            TextOp::ErrorInvalidText => "textop_error_invalid_text",
            TextOp::IsBlankAscii => "textop_is_blank_ascii",
            TextOp::TrimAscii => "textop_trim_ascii",
            TextOp::Ends => "textop_ends",
        }
    }
}

/// Every public built-in name available before V14, in a stable order.
pub fn builtins() -> Vec<(&'static str, TextOp)> {
    vec![
        ("text.concat", TextOp::Concat),
        ("text.len", TextOp::Len),
        ("text.bytes", TextOp::Bytes),
        ("text.eq", TextOp::Eq),
        ("text.contains", TextOp::Contains),
        ("text.starts", TextOp::Starts),
        ("text.from_i64", TextOp::FromI64),
        ("text.from_bool", TextOp::FromBool),
        ("text.at", TextOp::At),
        ("text.slice", TextOp::Slice),
        ("text.parse_i64", TextOp::ParseI64),
        ("error.invalid_text", TextOp::ErrorInvalidText),
    ]
}

/// The V14 built-ins: everything in [`builtins`], then the V14 additions.
pub fn builtins_v14() -> Vec<(&'static str, TextOp)> {
    let mut all = builtins();
    all.extend([
        ("text.is_blank_ascii", TextOp::IsBlankAscii),
        ("text.trim_ascii", TextOp::TrimAscii),
        ("text.ends", TextOp::Ends),
    ]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_and_symbols_are_unique() {
        for (all, count) in [(builtins(), 12), (builtins_v14(), 15)] {
            let names: HashSet<_> = all.iter().map(|(name, _)| *name).collect();
            let symbols: HashSet<_> = all.iter().map(|(_, op)| op.symbol()).collect();
            assert_eq!(all.len(), count);
            assert_eq!(names.len(), count);
            assert_eq!(symbols.len(), count);
        }
    }

    #[test]
    fn v14_appends_to_the_old_builtins() {
        let old = builtins();
        let all = builtins_v14();
        assert_eq!(all[..old.len()], old[..]);
        let added: Vec<_> = all[old.len()..]
            .iter()
            .map(|&(name, op)| (name, op, op.arity(), op.symbol()))
            .collect();
        assert_eq!(
            added,
            vec![
                (
                    "text.is_blank_ascii",
                    TextOp::IsBlankAscii,
                    1,
                    "textop_is_blank_ascii"
                ),
                ("text.trim_ascii", TextOp::TrimAscii, 1, "textop_trim_ascii"),
                ("text.ends", TextOp::Ends, 2, "textop_ends"),
            ]
        );
    }

    #[test]
    fn symbols_match_public_names() {
        for (name, op) in builtins_v14() {
            let suffix = name.strip_prefix("text.").unwrap_or(name);
            assert_eq!(op.symbol(), format!("textop_{}", suffix.replace('.', "_")));
        }
    }

    #[test]
    fn mappings_and_arities_are_stable() {
        let actual: Vec<_> = builtins()
            .into_iter()
            .map(|(name, op)| (name, op, op.arity()))
            .collect();
        let expected = vec![
            ("text.concat", TextOp::Concat, 2),
            ("text.len", TextOp::Len, 1),
            ("text.bytes", TextOp::Bytes, 1),
            ("text.eq", TextOp::Eq, 2),
            ("text.contains", TextOp::Contains, 2),
            ("text.starts", TextOp::Starts, 2),
            ("text.from_i64", TextOp::FromI64, 1),
            ("text.from_bool", TextOp::FromBool, 1),
            ("text.at", TextOp::At, 2),
            ("text.slice", TextOp::Slice, 3),
            ("text.parse_i64", TextOp::ParseI64, 1),
            ("error.invalid_text", TextOp::ErrorInvalidText, 0),
        ];
        assert_eq!(actual, expected);
    }
}
