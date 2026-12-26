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
            | FloatOp::Sum => 1,
            FloatOp::Add
            | FloatOp::Sub
            | FloatOp::Mul
            | FloatOp::Div
            | FloatOp::Eq
            | FloatOp::Lt
            | FloatOp::Le
            | FloatOp::Gt
            | FloatOp::Ge => 2,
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
