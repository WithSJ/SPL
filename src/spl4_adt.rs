//! Metadata for the built-in sum types (`opt`, `res`, `error`) and the checked
//! `try.*` operations: public names, arities and internal symbols.

/// A built-in sum-type operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdtOp {
    Some,
    None,
    OptMatch,
    Ok,
    Err,
    ResMatch,
    ErrorZero,
    ErrorOverflow,
    ErrorIndex,
    ErrorCode,
    TryAdd,
    TrySub,
    TryMul,
    TryDiv,
    TryRem,
    TryAt,
}

impl AdtOp {
    /// Number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            AdtOp::None | AdtOp::ErrorZero | AdtOp::ErrorOverflow | AdtOp::ErrorIndex => 0,
            AdtOp::Some | AdtOp::Ok | AdtOp::Err | AdtOp::ErrorCode => 1,
            AdtOp::TryAdd
            | AdtOp::TrySub
            | AdtOp::TryMul
            | AdtOp::TryDiv
            | AdtOp::TryRem
            | AdtOp::TryAt => 2,
            AdtOp::OptMatch | AdtOp::ResMatch => 3,
        }
    }

    /// Unique internal identifier; never shown to users.
    pub fn symbol(self) -> &'static str {
        match self {
            AdtOp::Some => "sumop_opt_some",
            AdtOp::None => "sumop_opt_none",
            AdtOp::OptMatch => "sumop_opt_match",
            AdtOp::Ok => "sumop_res_ok",
            AdtOp::Err => "sumop_res_err",
            AdtOp::ResMatch => "sumop_res_match",
            AdtOp::ErrorZero => "sumop_error_zero",
            AdtOp::ErrorOverflow => "sumop_error_overflow",
            AdtOp::ErrorIndex => "sumop_error_index",
            AdtOp::ErrorCode => "sumop_error_code",
            AdtOp::TryAdd => "sumop_try_add",
            AdtOp::TrySub => "sumop_try_sub",
            AdtOp::TryMul => "sumop_try_mul",
            AdtOp::TryDiv => "sumop_try_div",
            AdtOp::TryRem => "sumop_try_rem",
            AdtOp::TryAt => "sumop_try_at",
        }
    }
}

/// Every public built-in name with its operation, in a stable order.
pub fn builtins() -> Vec<(&'static str, AdtOp)> {
    vec![
        ("opt.some", AdtOp::Some),
        ("opt.none", AdtOp::None),
        ("opt.match", AdtOp::OptMatch),
        ("res.ok", AdtOp::Ok),
        ("res.err", AdtOp::Err),
        ("res.match", AdtOp::ResMatch),
        ("error.zero", AdtOp::ErrorZero),
        ("error.overflow", AdtOp::ErrorOverflow),
        ("error.index", AdtOp::ErrorIndex),
        ("error.code", AdtOp::ErrorCode),
        ("try.add", AdtOp::TryAdd),
        ("try.sub", AdtOp::TrySub),
        ("try.mul", AdtOp::TryMul),
        ("try.div", AdtOp::TryDiv),
        ("try.rem", AdtOp::TryRem),
        ("try.at", AdtOp::TryAt),
    ]
}

/// The kinds of built-in `error` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Zero,
    Overflow,
    Index,
}

impl ErrorKind {
    /// Stable numeric code, as returned by `error.code`.
    pub fn code(self) -> i64 {
        match self {
            ErrorKind::Zero => 1,
            ErrorKind::Overflow => 2,
            ErrorKind::Index => 3,
        }
    }

    /// Stable textual spelling.
    pub fn spelling(self) -> &'static str {
        match self {
            ErrorKind::Zero => "zero",
            ErrorKind::Overflow => "overflow",
            ErrorKind::Index => "index",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn public_names_are_unique() {
        let all = builtins();
        let names: HashSet<_> = all.iter().map(|(name, _)| *name).collect();
        assert_eq!(all.len(), 16);
        assert_eq!(names.len(), all.len());
    }

    #[test]
    fn symbols_are_unique_and_match_public_names() {
        let all = builtins();
        let symbols: HashSet<_> = all.iter().map(|(_, op)| op.symbol()).collect();
        assert_eq!(symbols.len(), all.len());
        for (name, op) in all {
            assert_eq!(op.symbol(), format!("sumop_{}", name.replace('.', "_")));
        }
    }

    #[test]
    fn arities_are_stable() {
        let actual: Vec<_> = builtins()
            .into_iter()
            .map(|(name, op)| (name, op.arity()))
            .collect();
        let expected = vec![
            ("opt.some", 1),
            ("opt.none", 0),
            ("opt.match", 3),
            ("res.ok", 1),
            ("res.err", 1),
            ("res.match", 3),
            ("error.zero", 0),
            ("error.overflow", 0),
            ("error.index", 0),
            ("error.code", 1),
            ("try.add", 2),
            ("try.sub", 2),
            ("try.mul", 2),
            ("try.div", 2),
            ("try.rem", 2),
            ("try.at", 2),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn error_codes_and_spellings_are_stable() {
        let actual: Vec<_> = [ErrorKind::Zero, ErrorKind::Overflow, ErrorKind::Index]
            .into_iter()
            .map(|kind| (kind.code(), kind.spelling()))
            .collect();
        assert_eq!(actual, vec![(1, "zero"), (2, "overflow"), (3, "index")]);
    }
}
