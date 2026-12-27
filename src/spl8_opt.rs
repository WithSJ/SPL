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

/// How often `body` reads the local `x`, and whether any read is inside a loop
/// body (evaluated more than once).
pub fn uses(n: &CheckedExpr, x: LocalId) -> (usize, bool) {
    use CheckedKind::*;
    if matches!(n.kind, Local(id) if id == x) {
        return (1, false);
    }
    // Operands from this index on are loop bodies.
    let repeated = match &n.kind {
        Iterate { op: crate::spl1d_check::Op::Fold, .. } => 2,
        Iterate { .. } | VecFind { .. } => 1,
        ControlLoop { .. } => 2,
        _ => usize::MAX,
    };
    let mut total = (0, false);
    for (i, child) in operands(n).iter().enumerate() {
        let (count, inner) = uses(child, x);
        total.0 += count;
        total.1 |= inner || (count > 0 && i >= repeated);
    }
    total
}

/// SPL23: in `let x LIST BODY`, when BODY reads `x` once as a list and every
/// other read is `len x`, take the length right after the binding:
/// `let x LIST let n len x BODY'`. Reading a length cannot trap, so the
/// program means the same, and the one remaining read can then consume `x`.
pub fn hoist_lens(n: &mut CheckedExpr, next: &mut LocalId) {
    for child in operands_mut(n) {
        hoist_lens(child, next);
    }
    let CheckedKind::Let { local, args } = &mut n.kind else { return };
    let x = *local;
    if !matches!(args[0].ty, Type::Seq(_) | Type::OwnedSeq(_)) {
        return;
    }
    let lens = count_lens(&args[1], x);
    if lens == 0 || uses(&args[1], x).0 != lens + 1 {
        return;
    }
    let id = *next;
    *next += 1;
    let span = args[0].span;
    let len = CheckedExpr { kind: CheckedKind::Apply { op: crate::spl1d_check::Op::Len, args: vec![CheckedExpr { kind: CheckedKind::Local(x), ty: args[0].ty.clone(), span }] }, ty: Type::I64, span };
    let mut body = args.pop().expect("let body");
    replace_lens(&mut body, x, id);
    args.push(CheckedExpr { ty: body.ty.clone(), span: body.span, kind: CheckedKind::Let { local: id, args: vec![len, body] } });
}
fn is_len_of(n: &CheckedExpr, x: LocalId) -> bool {
    matches!(&n.kind, CheckedKind::Apply { op: crate::spl1d_check::Op::Len, args } if matches!(args[0].kind, CheckedKind::Local(id) if id == x))
}
fn count_lens(n: &CheckedExpr, x: LocalId) -> usize {
    if is_len_of(n, x) { 1 } else { operands(n).iter().map(|c| count_lens(c, x)).sum() }
}
fn replace_lens(n: &mut CheckedExpr, x: LocalId, id: LocalId) {
    if is_len_of(n, x) {
        n.kind = CheckedKind::Local(id);
        return;
    }
    for child in operands_mut(n) {
        replace_lens(child, x, id);
    }
}
/// The largest local id in `n`, so new locals can follow it.
pub fn max_local(n: &CheckedExpr) -> LocalId {
    use CheckedKind::*;
    let own = match &n.kind {
        Local(id) | Let { local: id, .. } => *id,
        Iterate { item, acc, .. } => (*item).max(acc.unwrap_or(0)),
        VecFind { item, .. } => *item,
        ControlLoop { item, acc, .. } => item.unwrap_or(0).max(*acc),
        AdtMatch { item, error, .. } => (*item).max(error.unwrap_or(0)),
        _ => 0,
    };
    operands(n).iter().map(max_local).fold(own, LocalId::max)
}
/// Lists bound by `let` whose only read is the source of a `keep` outside any
/// loop body: that `keep` may consume them.
pub fn last_use_keeps(n: &CheckedExpr, out: &mut Vec<LocalId>) {
    if let CheckedKind::Let { local, args } = &n.kind
        && matches!(args[0].ty, Type::Seq(_) | Type::OwnedSeq(_))
    {
        // Skip the length taken right after the binding (see hoist_lens).
        let body = match &args[1].kind {
            CheckedKind::Let { args: inner, .. } if is_len_of(&inner[0], *local) => &inner[1],
            _ => &args[1],
        };
        if uses(body, *local) == (1, false) && keeps_from(body, *local) {
            out.push(*local);
        }
    }
    for child in operands(n) {
        last_use_keeps(child, out);
    }
}
fn keeps_from(n: &CheckedExpr, x: LocalId) -> bool {
    matches!(&n.kind, CheckedKind::Iterate { op: crate::spl1d_check::Op::Keep, args, .. } if matches!(args[0].kind, CheckedKind::Local(id) if id == x))
        || operands(n).iter().any(|c| keeps_from(c, x))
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
