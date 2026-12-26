//! Metadata for the SPL7 bounded control builtins.
//!
//! This module only names the operations and their arities; checking and
//! emission live elsewhere. The vector length cap is `spl6_vec::MAX_VEC_LEN`.

/// Largest explicit fuel value a bounded loop may be given.
pub const MAX_LOOP_FUEL: i64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlOp {
    FoldUntil,
    While,
    Range,
}

impl ControlOp {
    /// Number of source-level arguments.
    pub fn arity(self) -> usize {
        match self {
            ControlOp::FoldUntil | ControlOp::While => 4,
            ControlOp::Range => 2,
        }
    }

    /// Internal symbol name.
    pub fn symbol(self) -> &'static str {
        match self {
            ControlOp::FoldUntil => "controlop_vec_fold_until",
            ControlOp::While => "controlop_loop_while",
            ControlOp::Range => "controlop_vec_range",
        }
    }
}

/// Public builtin names, in stable order.
pub fn builtins() -> Vec<(&'static str, ControlOp)> {
    vec![
        ("vec.fold_until", ControlOp::FoldUntil),
        ("loop.while", ControlOp::While),
        ("vec.range", ControlOp::Range),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_symbols_and_arities_are_exact() {
        let actual: Vec<_> = builtins()
            .into_iter()
            .map(|(name, op)| (name, op.symbol(), op.arity()))
            .collect();
        assert_eq!(
            actual,
            vec![
                ("vec.fold_until", "controlop_vec_fold_until", 4),
                ("loop.while", "controlop_loop_while", 4),
                ("vec.range", "controlop_vec_range", 2),
            ]
        );
    }

    #[test]
    fn names_and_symbols_are_unique() {
        let table = builtins();
        let names: HashSet<_> = table.iter().map(|(name, _)| *name).collect();
        let symbols: HashSet<_> = table.iter().map(|(_, op)| op.symbol()).collect();
        assert_eq!(names.len(), table.len());
        assert_eq!(symbols.len(), table.len());
    }

    #[test]
    fn loop_fuel_cap_is_stable() {
        assert_eq!(MAX_LOOP_FUEL, 1_000_000_i64);
    }
}
