//! Read-only proof helper over the checked AST. It recognizes one shape and
//! leaves every code generation decision to the emitter.
use crate::spl1d_check::{CheckedExpr, CheckedKind, LocalId, Type};
use crate::spl5_text::TextOp;

/// Returns `s` when `body` is exactly `text.concat acc s`, both operands text.
///
/// Only the root node and its two direct operands are inspected. The suffix is
/// arbitrary: it may trap, and it may itself read `acc`. A caller that reuses
/// the accumulator's buffer must therefore finish evaluating the suffix, and
/// hold no borrow of `acc` from it, before moving or mutating `acc`.
pub fn owned_text_suffix(body: &CheckedExpr, acc: LocalId) -> Option<&CheckedExpr> {
    if body.ty != Type::Text {
        return None;
    }
    let CheckedKind::TextApply { op: TextOp::Concat, args } = &body.kind else {
        return None;
    };
    let [prefix, suffix] = args.as_slice() else {
        return None;
    };
    if prefix.ty != Type::Text || suffix.ty != Type::Text {
        return None;
    }
    match prefix.kind {
        CheckedKind::Local(id) if id == acc => Some(suffix),
        _ => None,
    }
}

/// SPL23: replace `let x R.f r BODY`, where the field is a list and `r` is a
/// local, by BODY with every `x` read as `R.f r`. A field read of a local is
/// pure and cannot trap, and locals never change, so the program means the
/// same; the emitter can then lend the field and grow it in place instead of
/// copying it into `x` (benchmark 4.1).
pub fn inline_field_lets(n: &mut CheckedExpr) {
    if let CheckedKind::Let { local, args } = &mut n.kind {
        let is_list = matches!(args[0].ty, Type::Seq(_) | Type::OwnedSeq(_));
        let field_of_local = matches!(&args[0].kind,
            CheckedKind::RecordApply { op: crate::spl3_record::RecordOp::Get { .. }, args: r } if matches!(r[0].kind, CheckedKind::Local(_)));
        if is_list && field_of_local {
            let (x, value) = (*local, args[0].clone());
            let mut body = args.pop().expect("let body");
            substitute(&mut body, x, &value);
            *n = body;
            inline_field_lets(n);
            return;
        }
    }
    for child in operands_mut(n) {
        inline_field_lets(child);
    }
}
fn substitute(n: &mut CheckedExpr, x: LocalId, value: &CheckedExpr) {
    if matches!(n.kind, CheckedKind::Local(id) if id == x) {
        *n = value.clone();
        return;
    }
    for child in operands_mut(n) {
        substitute(child, x, value);
    }
}
fn operands_mut(n: &mut CheckedExpr) -> &mut [CheckedExpr] {
    use CheckedKind::*;
    match &mut n.kind {
        Int(_) | Bool(_) | Text(_) | Float(_) | Local(_) => &mut [],
        Seq(args) | Tuple(args) => args,
        Apply { args, .. }
        | RecordApply { args, .. }
        | AdtApply { args, .. }
        | TextApply { args, .. }
        | VecApply { args, .. }
        | VecFind { args, .. }
        | ControlApply { args, .. }
        | FloatApply { args, .. }
        | DictApply { args, .. }
        | ControlLoop { args, .. }
        | AdtMatch { args, .. }
        | Call { args, .. }
        | Iterate { args, .. }
        | Let { args, .. } => args,
    }
}

/// Direct operands of a node, in evaluation order.
pub fn operands(n: &CheckedExpr) -> &[CheckedExpr] {
    use CheckedKind::*;
    match &n.kind {
        Int(_) | Bool(_) | Text(_) | Float(_) | Local(_) => &[],
        Seq(args) | Tuple(args) => args,
        Apply { args, .. }
        | RecordApply { args, .. }
        | AdtApply { args, .. }
        | TextApply { args, .. }
        | VecApply { args, .. }
        | VecFind { args, .. }
        | ControlApply { args, .. }
        | FloatApply { args, .. }
        | DictApply { args, .. }
        | ControlLoop { args, .. }
        | AdtMatch { args, .. }
        | Call { args, .. }
        | Iterate { args, .. }
        | Let { args, .. } => args,
    }
}

/// Does evaluating `n` read the local `id`?
pub fn reads(n: &CheckedExpr, id: LocalId) -> bool {
    matches!(n.kind, CheckedKind::Local(x) if x == id) || operands(n).iter().any(|x| reads(x, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spl1d_parse::Span;

    const ACC: LocalId = 3;
    const OTHER: LocalId = 4;

    fn node(kind: CheckedKind, ty: Type) -> CheckedExpr {
        CheckedExpr { kind, ty, span: Span { line: 1, col: 1 } }
    }
    fn local(id: LocalId) -> CheckedExpr {
        node(CheckedKind::Local(id), Type::Text)
    }
    fn lit(s: &str) -> CheckedExpr {
        node(CheckedKind::Text(s.to_owned()), Type::Text)
    }
    fn apply(op: TextOp, args: Vec<CheckedExpr>) -> CheckedExpr {
        node(CheckedKind::TextApply { op, args }, Type::Text)
    }
    fn concat(l: CheckedExpr, r: CheckedExpr) -> CheckedExpr {
        apply(TextOp::Concat, vec![l, r])
    }

    /// The result must be the second operand itself, not merely an equal node.
    fn assert_suffix(body: &CheckedExpr) {
        let CheckedKind::TextApply { args, .. } = &body.kind else {
            panic!("test body must be a text operation");
        };
        let found = owned_text_suffix(body, ACC).expect("suffix");
        assert!(std::ptr::eq(found, &args[1]));
    }
    fn assert_none(body: &CheckedExpr) {
        assert!(owned_text_suffix(body, ACC).is_none());
    }

    #[test]
    fn accepts_accumulator_followed_by_text() {
        assert_suffix(&concat(local(ACC), lit("x")));
        assert_suffix(&concat(local(ACC), local(OTHER)));
    }

    #[test]
    fn accepts_computed_suffix() {
        let number = node(CheckedKind::Int(7), Type::I64);
        assert_suffix(&concat(local(ACC), apply(TextOp::FromI64, vec![number])));
    }

    #[test]
    fn accepts_suffix_that_reads_the_accumulator() {
        assert_suffix(&concat(local(ACC), local(ACC)));
        assert_suffix(&concat(local(ACC), concat(local(ACC), lit("x"))));
    }

    #[test]
    fn rejects_accumulator_nested_in_the_prefix() {
        assert_none(&concat(concat(local(ACC), lit("x")), lit("y")));
    }

    #[test]
    fn rejects_reversed_operands() {
        assert_none(&concat(lit("x"), local(ACC)));
    }

    #[test]
    fn rejects_a_different_local() {
        assert_none(&concat(local(OTHER), lit("x")));
        assert_none(&concat(local(OTHER), local(ACC)));
    }

    #[test]
    fn rejects_non_concat_bodies() {
        assert_none(&local(ACC));
        assert_none(&lit("x"));
        for op in [TextOp::Eq, TextOp::Contains, TextOp::Starts, TextOp::At] {
            assert_none(&apply(op, vec![local(ACC), lit("x")]));
        }
    }

    #[test]
    fn rejects_wrong_arity() {
        assert_none(&apply(TextOp::Concat, vec![]));
        assert_none(&apply(TextOp::Concat, vec![local(ACC)]));
        assert_none(&apply(TextOp::Concat, vec![local(ACC), lit("x"), lit("y")]));
    }

    #[test]
    fn rejects_wrong_types() {
        let mut body = concat(local(ACC), lit("x"));
        body.ty = Type::Bool;
        assert_none(&body);

        let prefix = node(CheckedKind::Local(ACC), Type::I64);
        assert_none(&concat(prefix, lit("x")));

        let suffix = node(CheckedKind::Int(1), Type::I64);
        assert_none(&concat(local(ACC), suffix));
    }
}
