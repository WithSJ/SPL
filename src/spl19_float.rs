//! Metadata for the SPL19 finite scalar `f64` operations and the SPL20
//! vector sum.
//!
//! This module only names the operations and their arities; checking and
//! emission live elsewhere. Every `f64` value is finite: operations that could
//! produce anything else return `res f64`.

use std::collections::BTreeMap;

/// A built-in operation on finite `f64` scalars. `Sum` is SPL20-only and takes
/// one flat `[f64]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatOp {
    Parse,
    FromI64,
    ToI64,
    ToText,
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Lt,
    Le,
    Gt,
    Ge,
    Neg,
    Sum,
    // SPL23: operators and functions that trap instead of returning `res`.
    AddT,
    SubT,
    MulT,
    DivT,
    Ne,
    Sqrt,
    Floor,
    Ceil,
    Round,
    Abs,
    Min,
    Max,
    Pow,
    Int,
    // SPL23: bit operations on i64. They live here because they share the
    // scalar-intrinsic pipeline; they take and return i64, never f64.
    BitAnd,
    BitOr,
    BitXor,
    BitNot,
    Shl,
    Shr,
    Ushr,
    // SPL23: text <-> code points and bytes, and ordering.
    TextFromCode,
    TextFromCodes,
    TextCodes,
    TextToBytes,
    TextFromBytes,
    TextCmp,
    // SPL23: a program's own error code, 100 or more.
    ErrorCustom,
    // SPL23: fixed decimals and debug output.
    Fixed,
    Trace,
    // SPL23: text of a value, and a template filled from a list.
    TextOf,
    TextFmt,
    // SPL23: a GLSL function for every index, on the graphics card.
    GlMap,
    // SPL23: byte-level text scanning and ASCII classes of a code.
    TextByte,
    TextCut,
    IsDigit,
    IsAlpha,
    IsSpace,
}

/// Resolved source name to operation.
pub type FloatMap = BTreeMap<String, FloatOp>;

impl FloatOp {
    /// Number of source-level arguments.
    pub fn arity(self) -> usize {
        match self {
            FloatOp::Parse
            | FloatOp::FromI64
            | FloatOp::ToI64
            | FloatOp::ToText
            | FloatOp::Neg
            | FloatOp::Sum
            | FloatOp::Sqrt
            | FloatOp::Floor
            | FloatOp::Ceil
            | FloatOp::Round
            | FloatOp::Abs
            | FloatOp::Int
            | FloatOp::BitNot
            | FloatOp::TextFromCode
            | FloatOp::TextFromCodes
            | FloatOp::TextCodes
            | FloatOp::TextToBytes
            | FloatOp::TextFromBytes
            | FloatOp::ErrorCustom
            | FloatOp::TextOf
            | FloatOp::IsDigit
            | FloatOp::IsAlpha
            | FloatOp::IsSpace => 1,
            FloatOp::Add
            | FloatOp::Sub
            | FloatOp::Mul
            | FloatOp::Div
            | FloatOp::Eq
            | FloatOp::Lt
            | FloatOp::Le
            | FloatOp::Gt
            | FloatOp::Ge
            | FloatOp::AddT
            | FloatOp::SubT
            | FloatOp::MulT
            | FloatOp::DivT
            | FloatOp::Ne
            | FloatOp::Min
            | FloatOp::Max
            | FloatOp::Pow
            | FloatOp::BitAnd
            | FloatOp::BitOr
            | FloatOp::BitXor
            | FloatOp::Shl
            | FloatOp::Shr
            | FloatOp::Ushr
            | FloatOp::TextCmp
            | FloatOp::Fixed
            | FloatOp::Trace
            | FloatOp::TextFmt
            | FloatOp::TextByte => 2,
            FloatOp::GlMap | FloatOp::TextCut => 3,
        }
    }

    /// Unique internal identifier; never shown to users.
    pub fn symbol(self) -> &'static str {
        match self {
            FloatOp::Parse => "floatop_parse",
            FloatOp::FromI64 => "floatop_from_i64",
            FloatOp::ToI64 => "floatop_to_i64",
            FloatOp::ToText => "floatop_to_text",
            FloatOp::Add => "floatop_add",
            FloatOp::Sub => "floatop_sub",
            FloatOp::Mul => "floatop_mul",
            FloatOp::Div => "floatop_div",
            FloatOp::Eq => "floatop_eq",
            FloatOp::Lt => "floatop_lt",
            FloatOp::Le => "floatop_le",
            FloatOp::Gt => "floatop_gt",
            FloatOp::Ge => "floatop_ge",
            FloatOp::Neg => "floatop_neg",
            FloatOp::Sum => "floatop_sum",
            FloatOp::AddT => "floatop_add_trap",
            FloatOp::SubT => "floatop_sub_trap",
            FloatOp::MulT => "floatop_mul_trap",
            FloatOp::DivT => "floatop_div_trap",
            FloatOp::Ne => "floatop_ne",
            FloatOp::Sqrt => "floatop_sqrt",
            FloatOp::Floor => "floatop_floor",
            FloatOp::Ceil => "floatop_ceil",
            FloatOp::Round => "floatop_round",
            FloatOp::Abs => "floatop_abs",
            FloatOp::Min => "floatop_min",
            FloatOp::Max => "floatop_max",
            FloatOp::Pow => "floatop_pow",
            FloatOp::Int => "floatop_int",
            FloatOp::BitAnd => "bitop_and",
            FloatOp::BitOr => "bitop_or",
            FloatOp::BitXor => "bitop_xor",
            FloatOp::BitNot => "bitop_not",
            FloatOp::Shl => "bitop_shl",
            FloatOp::Shr => "bitop_shr",
            FloatOp::Ushr => "bitop_ushr",
            FloatOp::TextFromCode => "textop23_from_code",
            FloatOp::TextFromCodes => "textop23_from_codes",
            FloatOp::TextCodes => "textop23_codes",
            FloatOp::TextToBytes => "textop23_to_bytes",
            FloatOp::TextFromBytes => "textop23_from_bytes",
            FloatOp::TextCmp => "textop23_cmp",
            FloatOp::ErrorCustom => "errorop23_custom",
            FloatOp::Fixed => "floatop23_fixed",
            FloatOp::Trace => "debugop23_trace",
            FloatOp::TextOf => "textop23_of",
            FloatOp::TextFmt => "textop23_fmt",
            FloatOp::GlMap => "glop23_map",
            FloatOp::TextByte => "textop23_byte",
            FloatOp::TextCut => "textop23_cut",
            FloatOp::IsDigit => "textop23_is_digit",
            FloatOp::IsAlpha => "textop23_is_alpha",
            FloatOp::IsSpace => "textop23_is_space",
        }
    }
}

/// Public builtin names, in stable order.
pub fn builtins() -> Vec<(&'static str, FloatOp)> {
    vec![
        ("float.parse", FloatOp::Parse),
        ("float.from_i64", FloatOp::FromI64),
        ("float.to_i64", FloatOp::ToI64),
        ("float.to_text", FloatOp::ToText),
        ("float.add", FloatOp::Add),
        ("float.sub", FloatOp::Sub),
        ("float.mul", FloatOp::Mul),
        ("float.div", FloatOp::Div),
        ("float.eq", FloatOp::Eq),
        ("float.lt", FloatOp::Lt),
        ("float.le", FloatOp::Le),
        ("float.gt", FloatOp::Gt),
        ("float.ge", FloatOp::Ge),
        ("float.neg", FloatOp::Neg),
    ]
}

/// SPL23 builtin names: the SPL20 table, the trapping operators, the
/// math functions and the i64 bit operations. Comparison operators reuse the SPL19 comparisons.
pub fn builtins_v23() -> Vec<(&'static str, FloatOp)> {
    let mut table = builtins_v20();
    table.extend([
        ("+.", FloatOp::AddT),
        ("-.", FloatOp::SubT),
        ("*.", FloatOp::MulT),
        ("/.", FloatOp::DivT),
        ("==.", FloatOp::Eq),
        ("!=.", FloatOp::Ne),
        ("<.", FloatOp::Lt),
        ("<=.", FloatOp::Le),
        (">.", FloatOp::Gt),
        (">=.", FloatOp::Ge),
        ("float.sqrt", FloatOp::Sqrt),
        ("float.floor", FloatOp::Floor),
        ("float.ceil", FloatOp::Ceil),
        ("float.round", FloatOp::Round),
        ("float.abs", FloatOp::Abs),
        ("float.min", FloatOp::Min),
        ("float.max", FloatOp::Max),
        ("float.pow", FloatOp::Pow),
        ("float.int", FloatOp::Int),
        ("bit.and", FloatOp::BitAnd),
        ("bit.or", FloatOp::BitOr),
        ("bit.xor", FloatOp::BitXor),
        ("bit.not", FloatOp::BitNot),
        ("bit.shl", FloatOp::Shl),
        ("bit.shr", FloatOp::Shr),
        ("bit.ushr", FloatOp::Ushr),
        ("text.from_code", FloatOp::TextFromCode),
        ("text.from_codes", FloatOp::TextFromCodes),
        ("text.codes", FloatOp::TextCodes),
        ("text.to_bytes", FloatOp::TextToBytes),
        ("text.from_bytes", FloatOp::TextFromBytes),
        ("text.cmp", FloatOp::TextCmp),
        ("error.custom", FloatOp::ErrorCustom),
        ("float.fixed", FloatOp::Fixed),
        ("debug.trace", FloatOp::Trace),
        ("text.of", FloatOp::TextOf),
        ("text.fmt", FloatOp::TextFmt),
        ("text.byte", FloatOp::TextByte),
        ("text.cut", FloatOp::TextCut),
        ("text.is_digit", FloatOp::IsDigit),
        ("text.is_alpha", FloatOp::IsAlpha),
        ("text.is_space", FloatOp::IsSpace),
        ("gl.map", FloatOp::GlMap),
    ]);
    table
}

/// Names in [`builtins_v23`] that are not `alias.name` and must be allowed by
/// the parser explicitly.
pub const V23_OPERATORS: [&str; 10] = ["+.", "-.", "*.", "/.", "==.", "!=.", "<.", "<=.", ">.", ">=."];

/// SPL20 builtin names: the SPL19 table followed by the vector sum.
pub fn builtins_v20() -> Vec<(&'static str, FloatOp)> {
    let mut table = builtins();
    table.push(("float.sum", FloatOp::Sum));
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn mappings_and_arities_are_exact() {
        let actual: Vec<_> = builtins()
            .into_iter()
            .map(|(name, op)| (name, op, op.arity()))
            .collect();
        assert_eq!(
            actual,
            vec![
                ("float.parse", FloatOp::Parse, 1),
                ("float.from_i64", FloatOp::FromI64, 1),
                ("float.to_i64", FloatOp::ToI64, 1),
                ("float.to_text", FloatOp::ToText, 1),
                ("float.add", FloatOp::Add, 2),
                ("float.sub", FloatOp::Sub, 2),
                ("float.mul", FloatOp::Mul, 2),
                ("float.div", FloatOp::Div, 2),
                ("float.eq", FloatOp::Eq, 2),
                ("float.lt", FloatOp::Lt, 2),
                ("float.le", FloatOp::Le, 2),
                ("float.gt", FloatOp::Gt, 2),
                ("float.ge", FloatOp::Ge, 2),
                ("float.neg", FloatOp::Neg, 1),
            ]
        );
    }

    #[test]
    fn symbols_are_unique_and_match_public_names() {
        let table = builtins();
        let names: HashSet<_> = table.iter().map(|(name, _)| *name).collect();
        let symbols: HashSet<_> = table.iter().map(|(_, op)| op.symbol()).collect();
        assert_eq!(names.len(), table.len());
        assert_eq!(symbols.len(), table.len());
        for (name, op) in table {
            assert_eq!(op.symbol(), name.replacen("float.", "floatop_", 1));
        }
    }

    #[test]
    fn v20_only_appends_sum() {
        let old = builtins();
        let new = builtins_v20();
        assert_eq!(new[..old.len()], old[..]);
        assert_eq!(new[old.len()..], [("float.sum", FloatOp::Sum)]);
        assert_eq!(FloatOp::Sum.arity(), 1);
        assert_eq!(FloatOp::Sum.symbol(), "floatop_sum");
        assert!(old.iter().all(|(_, op)| op.symbol() != "floatop_sum"));
    }
}
