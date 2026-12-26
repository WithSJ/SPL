//! Metadata for the SPL22 dictionary operations.
//!
//! This module only names the operations and their arities; checking and
//! emission live elsewhere. Sources using these names need
//! `spl1d_parse::parse_with_dict_imports`, because `get` and `len` are reserved
//! as unqualified names.

use std::collections::BTreeMap;

/// A built-in dictionary operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictOp {
    /// Takes one argument, like `Len`, `Keys` and `Values`.
    Empty,
    Get,
    Has,
    Len,
    Keys,
    Values,
    Set,
    SetIfRoom,
}

/// Resolved source name to operation.
pub type DictMap = BTreeMap<String, DictOp>;

impl DictOp {
    /// Number of source-level arguments.
    pub fn arity(self) -> usize {
        match self {
            DictOp::Empty | DictOp::Len | DictOp::Keys | DictOp::Values => 1,
            DictOp::Get | DictOp::Has => 2,
            DictOp::Set | DictOp::SetIfRoom => 3,
        }
    }

    /// Unique internal identifier; never shown to users.
    pub fn symbol(self) -> &'static str {
        match self {
            DictOp::Empty => "dictop_empty",
            DictOp::Get => "dictop_get",
            DictOp::Has => "dictop_has",
            DictOp::Len => "dictop_len",
            DictOp::Keys => "dictop_keys",
            DictOp::Values => "dictop_values",
            DictOp::Set => "dictop_set",
            DictOp::SetIfRoom => "dictop_set_if_room",
        }
    }
}

/// Public builtin names, in stable order.
pub fn builtins() -> Vec<(&'static str, DictOp)> {
    vec![
        ("dict.empty", DictOp::Empty),
        ("dict.get", DictOp::Get),
        ("dict.has", DictOp::Has),
        ("dict.len", DictOp::Len),
        ("dict.keys", DictOp::Keys),
        ("dict.values", DictOp::Values),
        ("dict.set", DictOp::Set),
        ("dict.set_if_room", DictOp::SetIfRoom),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spl1d_parse::{parse_with_dict_imports, ExprKind};
    use std::collections::{HashMap, HashSet};

    #[test]
    fn mappings_and_arities_are_exact() {
        let actual: Vec<_> = builtins()
            .into_iter()
            .map(|(name, op)| (name, op, op.arity()))
            .collect();
        assert_eq!(
            actual,
            vec![
                ("dict.empty", DictOp::Empty, 1),
                ("dict.get", DictOp::Get, 2),
                ("dict.has", DictOp::Has, 2),
                ("dict.len", DictOp::Len, 1),
                ("dict.keys", DictOp::Keys, 1),
                ("dict.values", DictOp::Values, 1),
                ("dict.set", DictOp::Set, 3),
                ("dict.set_if_room", DictOp::SetIfRoom, 3),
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
            assert_eq!(op.symbol(), name.replacen("dict.", "dictop_", 1));
        }
    }

    /// Catches a builtin whose name is reserved but missing from the parser's
    /// allowlist.
    #[test]
    fn every_builtin_parses_with_its_arity() {
        let externs: HashMap<String, usize> = builtins()
            .into_iter()
            .map(|(name, op)| (name.to_owned(), op.arity()))
            .collect();
        for (name, op) in builtins() {
            let source = format!("f x = {name}{}", " x".repeat(op.arity()));
            let module = parse_with_dict_imports(&source, &externs)
                .unwrap_or_else(|e| panic!("{source:?}: {e:?}"));
            let ExprKind::Apply { name: called, args } = &module.funcs[0].body.kind else {
                panic!("expected a call: {source:?}");
            };
            assert_eq!(called, name);
            assert_eq!(args.len(), op.arity());
        }
    }
}
