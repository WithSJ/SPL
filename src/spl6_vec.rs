//! Metadata for the SPL v6 vector and text builtins.
//!
//! This module only names the operations; type checking and runtime semantics
//! live with the caller.

/// Maximum number of elements a vector may hold.
pub const MAX_VEC_LEN: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VecOp {
    Push,
    Concat,
    Repeat,
    Split,
    Join,
    Find,
    FindIndex,
    Slice,
    // SPL23: stable ascending sort, and by a key computed from `it`.
    Sort,
    SortBy,
}

impl VecOp {
    /// Number of arguments the builtin takes.
    pub fn arity(self) -> usize {
        match self {
            VecOp::Push
            | VecOp::Concat
            | VecOp::Repeat
            | VecOp::Split
            | VecOp::Join
            | VecOp::Find
            | VecOp::FindIndex
            | VecOp::SortBy => 2,
            VecOp::Sort => 1,
            VecOp::Slice => 3,
        }
    }

    /// Internal, dot-free symbol name.
    pub fn symbol(self) -> &'static str {
        match self {
            VecOp::Push => "vecop_vec_push",
            VecOp::Concat => "vecop_vec_concat",
            VecOp::Repeat => "vecop_vec_repeat",
            VecOp::Split => "vecop_text_split",
            VecOp::Join => "vecop_text_join",
            VecOp::Find => "vecop_vec_find",
            VecOp::FindIndex => "vecop_vec_find_index",
            VecOp::Slice => "vecop_vec_slice",
            VecOp::Sort => "vecop_vec_sort",
            VecOp::SortBy => "vecop_vec_sort_by",
        }
    }
}

/// Public builtin names paired with their operations, in stable order.
pub fn builtins() -> Vec<(&'static str, VecOp)> {
    vec![
        ("vec.push", VecOp::Push),
        ("vec.concat", VecOp::Concat),
        ("vec.repeat", VecOp::Repeat),
        ("text.split", VecOp::Split),
        ("text.join", VecOp::Join),
        ("vec.find", VecOp::Find),
        ("vec.find_index", VecOp::FindIndex),
    ]
}

/// The SPL v15 builtins: everything in [`builtins`], then `vec.slice`.
pub fn builtins_v15() -> Vec<(&'static str, VecOp)> {
    let mut all = builtins();
    all.push(("vec.slice", VecOp::Slice));
    all
}

/// The SPL23 builtins: everything in [`builtins_v15`], then the sorts.
pub fn builtins_v23() -> Vec<(&'static str, VecOp)> {
    let mut all = builtins_v15();
    all.extend([("vec.sort", VecOp::Sort), ("vec.sort_by", VecOp::SortBy)]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn public_and_internal_names_are_exact() {
        let pairs: Vec<(&str, &str)> = builtins()
            .into_iter()
            .map(|(name, op)| (name, op.symbol()))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("vec.push", "vecop_vec_push"),
                ("vec.concat", "vecop_vec_concat"),
                ("vec.repeat", "vecop_vec_repeat"),
                ("text.split", "vecop_text_split"),
                ("text.join", "vecop_text_join"),
                ("vec.find", "vecop_vec_find"),
                ("vec.find_index", "vecop_vec_find_index"),
            ]
        );
    }

    #[test]
    fn names_and_symbols_are_unique_and_symbols_have_no_dots() {
        let all = builtins();
        let names: HashSet<&str> = all.iter().map(|(name, _)| *name).collect();
        let symbols: HashSet<&str> = all.iter().map(|(_, op)| op.symbol()).collect();
        assert_eq!(names.len(), all.len());
        assert_eq!(symbols.len(), all.len());
        assert!(symbols.iter().all(|symbol| !symbol.contains('.')));
    }

    #[test]
    fn every_builtin_takes_two_arguments() {
        for (name, op) in builtins() {
            assert_eq!(op.arity(), 2, "{name}");
        }
    }

    #[test]
    fn v15_appends_only_slice() {
        let old = builtins();
        let all = builtins_v15();
        assert_eq!(all[..old.len()], old[..]);
        assert_eq!(all[old.len()..], [("vec.slice", VecOp::Slice)]);
        assert!(old.iter().all(|(_, op)| *op != VecOp::Slice));
    }

    #[test]
    fn v15_names_and_symbols_are_unique_and_symbols_have_no_dots() {
        let all = builtins_v15();
        let names: HashSet<&str> = all.iter().map(|(name, _)| *name).collect();
        let symbols: HashSet<&str> = all.iter().map(|(_, op)| op.symbol()).collect();
        assert_eq!(names.len(), all.len());
        assert_eq!(symbols.len(), all.len());
        assert!(symbols.iter().all(|symbol| !symbol.contains('.')));
    }

    #[test]
    fn slice_takes_three_arguments() {
        assert_eq!(VecOp::Slice.symbol(), "vecop_vec_slice");
        for (name, op) in builtins_v15() {
            let expected = if op == VecOp::Slice { 3 } else { 2 };
            assert_eq!(op.arity(), expected, "{name}");
        }
    }

    #[test]
    fn length_cap_is_explicit() {
        assert_eq!(MAX_VEC_LEN, 65_536);
    }
}
