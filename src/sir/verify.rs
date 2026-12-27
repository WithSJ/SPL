//! The SIR verifier: an independent check of every function before it runs.
//!
//! It accepts only SIR in which each variable is defined once, before it is
//! used and where it is visible; every operand has the right type; division
//! and remainder keep their checks; and every dropped check carries a proof
//! that holds. A pass that changes SIR wrongly is caught here, before any code
//! runs. Keep this file small and simple: it is part of the trusted base.

use super::*;
use std::collections::HashMap;

pub fn verify(module: &Module) -> Result<(), String> {
    for f in &module.funcs {
        Verifier::new(module, f).func().map_err(|e| format!("{}: {e}", f.name))?;
    }
    if let Some(m) = module.main() {
        let f = &module.funcs[m];
        let ty = |i: usize| f.vars[f.params[i] as usize];
        let ok = match f.params.len() { 0 => true, 1 => ty(0) == Ty::ListText, 2 => ty(0) == Ty::ListText && matches!(ty(1), Ty::Text | Ty::ListI64), _ => false };
        if !ok { return Err("main: takes no parameters, or the arguments [text] and the input text or [i64]".into()); }
    }
    Ok(())
}

struct Verifier<'a> {
    module: &'a Module,
    f: &'a Func,
    /// The instruction that defines each variable seen so far.
    defs: HashMap<Var, &'a Inst>,
    /// Variables that may be read here.
    visible: Vec<Var>,
    /// Enclosing loops: (item variable, list the loop walks).
    loops: Vec<(Var, Var)>,
}

impl<'a> Verifier<'a> {
    fn new(module: &'a Module, f: &'a Func) -> Self {
        Self { module, f, defs: HashMap::new(), visible: Vec::new(), loops: Vec::new() }
    }
    fn ty(&self, v: Var) -> Result<Ty, String> {
        self.f.vars.get(v as usize).copied().ok_or_else(|| format!("v{v} has no type"))
    }
    fn read(&self, v: Var, want: Option<Ty>) -> Result<Ty, String> {
        if !self.visible.contains(&v) { return Err(format!("v{v} is read where it is not defined")); }
        let t = self.ty(v)?;
        if let Some(w) = want && w != t { return Err(format!("v{v} is {t:?}, expected {w:?}")); }
        Ok(t)
    }
    fn define(&mut self, v: Var) -> Result<(), String> {
        self.ty(v)?;
        if self.visible.contains(&v) || self.loops.iter().any(|(i, _)| *i == v) {
            return Err(format!("v{v} is defined twice"));
        }
        self.visible.push(v);
        Ok(())
    }
    fn func(&mut self) -> Result<(), String> {
        for &p in &self.f.params { self.define(p)?; }
        let mut once = Vec::new();
        collect_defs(&self.f.body, &mut once);
        let mut sorted = once.clone();
        sorted.sort_unstable();
        sorted.dedup();
        if sorted.len() != once.len() { return Err("a variable is defined twice".into()); }
        let t = self.block(&self.f.body)?;
        if t != self.f.ret { return Err(format!("returns {t:?}, declared {:?}", self.f.ret)); }
        Ok(())
    }
    /// Checks a block; its definitions are not visible after it.
    fn block(&mut self, b: &'a Block) -> Result<Ty, String> {
        let mark = self.visible.len();
        for inst in &b.insts { self.inst(inst)?; }
        let t = self.read(b.result, None)?;
        self.visible.truncate(mark);
        Ok(t)
    }
    /// Checks a loop body with `bound` visible inside it.
    fn body(&mut self, b: &'a Block, bound: &[Var], item: Var, list: Var) -> Result<Ty, String> {
        let mark = self.visible.len();
        for &v in bound { self.define(v)?; }
        self.loops.push((item, list));
        let t = self.block(b);
        self.loops.pop();
        self.visible.truncate(mark);
        t
    }
    fn list(&self, v: Var) -> Result<Ty, String> {
        let t = self.read(v, None)?;
        t.item().ok_or_else(|| format!("v{v} is {t:?}, expected a list"))
    }
    fn inst(&mut self, inst: &'a Inst) -> Result<(), String> {
        let dst = inst.dst();
        let out = match inst {
            Inst::Int { .. } => Ty::I64,
            Inst::Bool { .. } => Ty::Bool,
            Inst::Arith { op, a, b, guard, .. } => {
                self.read(*a, Some(Ty::I64))?;
                self.read(*b, Some(Ty::I64))?;
                if let Guard::Proven(p) = guard {
                    let constant = |v: Var| match self.defs.get(&v) { Some(Inst::Int { value, .. }) => Some(*value), _ => None };
                    let ok = matches!((op, p), (Arith::Div | Arith::Rem, Proof::ConstantDivisor { value })
                        if constant(*b) == Some(*value) && *value != 0 && *value != -1);
                    if !ok { return Err(format!("v{dst}: {op:?} cannot drop its check with {p:?}")); }
                }
                Ty::I64
            }
            Inst::Pure { op, a, b, .. } => match op {
                Pure::Not => { self.read(*a, Some(Ty::Bool))?; Ty::Bool }
                Pure::Eq | Pure::Ne => {
                    let t = self.read(*a, None)?;
                    if !matches!(t, Ty::I64 | Ty::Bool) { return Err(format!("v{dst}: equality on {t:?}")); }
                    self.read(*b, Some(t))?;
                    Ty::Bool
                }
                Pure::Min | Pure::Max => { self.read(*a, Some(Ty::I64))?; self.read(*b, Some(Ty::I64))?; Ty::I64 }
                Pure::Lt | Pure::Le | Pure::Gt | Pure::Ge => { self.read(*a, Some(Ty::I64))?; self.read(*b, Some(Ty::I64))?; Ty::Bool }
            },
            Inst::List { ty, items, .. } => {
                let item = ty.item().ok_or_else(|| format!("v{dst}: list of {ty:?}"))?;
                for &x in items { self.read(x, Some(item))?; }
                *ty
            }
            Inst::Len { list, .. } => { self.list(*list)?; Ty::I64 }
            Inst::Sum { list, .. } => { self.read(*list, Some(Ty::ListI64))?; Ty::I64 }
            Inst::At { list, index, guard, .. } => {
                let item = self.list(*list)?;
                self.read(*index, Some(Ty::I64))?;
                if let Guard::Proven(p) = guard { self.proof(*p, *list, *index)?; }
                item
            }
            Inst::Range { a, b, .. } => { self.read(*a, Some(Ty::I64))?; self.read(*b, Some(Ty::I64))?; Ty::ListI64 }
            Inst::If { cond, then, other, .. } => {
                self.read(*cond, Some(Ty::Bool))?;
                let t = self.block(then)?;
                let o = self.block(other)?;
                if t != o { return Err(format!("v{dst}: branches give {t:?} and {o:?}")); }
                t
            }
            Inst::Call { func, args, .. } => {
                let callee = self.module.funcs.get(*func).ok_or_else(|| format!("v{dst}: no function {func}"))?;
                if args.len() != callee.params.len() { return Err(format!("v{dst}: {} takes {} arguments", callee.name, callee.params.len())); }
                for (&a, &p) in args.iter().zip(&callee.params) { self.read(a, Some(callee.vars[p as usize]))?; }
                callee.ret
            }
            Inst::Each { op, list, item, body, .. } => {
                let it = self.list(*list)?;
                if self.ty(*item)? != it { return Err(format!("v{dst}: loop item is not {it:?}")); }
                let r = self.body(body, &[*item], *item, *list)?;
                match op {
                    Each::Map => r.list_of().ok_or_else(|| format!("v{dst}: map gives {r:?}"))?,
                    Each::Keep | Each::All | Each::Any => {
                        if r != Ty::Bool { return Err(format!("v{dst}: {op:?} needs a bool body")); }
                        if *op == Each::Keep { self.ty(*list)? } else { Ty::Bool }
                    }
                }
            }
            Inst::Str { .. } => Ty::Text,
            Inst::Text { op, args, .. } => {
                let (out, want) = text_op(*op).ok_or_else(|| format!("v{dst}: {op:?} is not a total text operation"))?;
                if args.len() != want.len() { return Err(format!("v{dst}: {op:?} takes {} arguments", want.len())); }
                for (&a, &t) in args.iter().zip(want) { self.read(a, Some(t))?; }
                out
            }
            Inst::Split { text, sep, .. } => { self.read(*text, Some(Ty::Text))?; self.read(*sep, Some(Ty::Text))?; Ty::ListText }
            Inst::Join { list, sep, .. } => { self.read(*list, Some(Ty::ListText))?; self.read(*sep, Some(Ty::Text))?; Ty::Text }
            Inst::Fold { list, seed, item, acc, body, .. } => {
                let it = self.list(*list)?;
                let t = self.read(*seed, None)?;
                if self.ty(*item)? != it || self.ty(*acc)? != t { return Err(format!("v{dst}: fold item or accumulator has the wrong type")); }
                let r = self.body(body, &[*item, *acc], *item, *list)?;
                if r != t { return Err(format!("v{dst}: fold body gives {r:?}, accumulator is {t:?}")); }
                t
            }
        };
        if self.ty(dst)? != out { return Err(format!("v{dst} is declared {:?} but holds {out:?}", self.ty(dst)?)); }
        self.define(dst)?;
        self.defs.insert(dst, inst);
        Ok(())
    }
    /// Re-checks a proof that `at list index` cannot fail.
    fn proof(&self, p: Proof, list: Var, index: Var) -> Result<(), String> {
        let Proof::IndexInRange { range, list: of } = p else { return Err(format!("{p:?} is not a proof about an index")) };
        let bad = |why: &str| Err(format!("proof {p:?} for at v{list} v{index} does not hold: {why}"));
        if of != list { return bad("it is about another list"); }
        if !self.loops.iter().any(|&(item, walked)| item == index && walked == range) {
            return bad("the index is not the item of a loop over the range");
        }
        let Some(Inst::Range { a, b, .. }) = self.defs.get(&range) else { return bad("the range is not a vec.range") };
        if !matches!(self.defs.get(a), Some(Inst::Int { value: 0, .. })) { return bad("the range does not start at 0"); }
        if !matches!(self.defs.get(b), Some(Inst::Len { list: l, .. }) if *l == list) { return bad("the range does not end at the list's length"); }
        Ok(())
    }
}

fn collect_defs(b: &Block, out: &mut Vec<Var>) {
    for inst in &b.insts {
        out.push(inst.dst());
        match inst {
            Inst::If { then, other, .. } => { collect_defs(then, out); collect_defs(other, out); }
            Inst::Each { item, body, .. } => { out.push(*item); collect_defs(body, out); }
            Inst::Fold { item, acc, body, .. } => { out.push(*item); out.push(*acc); collect_defs(body, out); }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: Site = Site { line: 1, col: 1 };

    /// `main = map (vec.range 0 (len xs)) (at xs it)` with xs = [7 8 9].
    fn indexed(guard: Guard) -> Module {
        let (n7, n8, n9, xs, zero, len, range, it, at, out) = (0, 1, 2, 3, 4, 5, 6, 7, 8, 9);
        let body = Block { insts: vec![Inst::At { dst: at, list: xs, index: it, guard }], result: at };
        let insts = vec![
            Inst::Int { dst: n7, value: 7 }, Inst::Int { dst: n8, value: 8 }, Inst::Int { dst: n9, value: 9 },
            Inst::List { dst: xs, ty: Ty::ListI64, items: vec![n7, n8, n9] },
            Inst::Int { dst: zero, value: 0 }, Inst::Len { dst: len, list: xs },
            Inst::Range { dst: range, a: zero, b: len, site: S },
            Inst::Each { dst: out, op: Each::Map, list: range, item: it, body },
        ];
        use Ty::*;
        let vars = vec![I64, I64, I64, ListI64, I64, I64, ListI64, I64, I64, ListI64];
        Module { funcs: vec![Func { name: "main".into(), params: vec![], ret: ListI64, vars, body: Block { insts, result: out }, recursive: false, entry: S }] }
    }

    #[test]
    fn accepts_a_true_proof() {
        assert_eq!(verify(&indexed(Guard::Proven(Proof::IndexInRange { range: 6, list: 3 }))), Ok(()));
    }

    #[test]
    fn rejects_false_proofs() {
        // About another list (the range itself, which is not 0..len of itself).
        assert!(verify(&indexed(Guard::Proven(Proof::IndexInRange { range: 6, list: 6 }))).is_err());
        // The index is not the item of a loop over that range.
        let mut m = indexed(Guard::Proven(Proof::IndexInRange { range: 3, list: 3 }));
        assert!(verify(&m).is_err());
        // The range does not start at 0.
        m = indexed(Guard::Proven(Proof::IndexInRange { range: 6, list: 3 }));
        m.funcs[0].body.insts[4] = Inst::Int { dst: 4, value: 1 };
        assert!(verify(&m).is_err(), "a range from 1 to len xs reaches past the end");
        // The range ends somewhere else.
        m = indexed(Guard::Proven(Proof::IndexInRange { range: 6, list: 3 }));
        m.funcs[0].body.insts[5] = Inst::Int { dst: 5, value: 4 };
        assert!(verify(&m).is_err(), "a range to 4 reaches past a list of 3");
    }

    #[test]
    fn rejects_unchecked_division_and_bad_scopes() {
        let mut m = indexed(Guard::Check(S));
        m.funcs[0].body.insts.push(Inst::Arith { dst: 10, op: Arith::Div, a: 0, b: 1, guard: Guard::Proven(Proof::IndexInRange { range: 6, list: 3 }) });
        m.funcs[0].vars.push(Ty::I64);
        assert!(verify(&m).is_err());
        // Reading the loop item after the loop.
        let mut m = indexed(Guard::Check(S));
        m.funcs[0].body.result = 7;
        m.funcs[0].ret = Ty::I64;
        assert!(verify(&m).is_err());
        // A variable defined twice.
        let mut m = indexed(Guard::Check(S));
        m.funcs[0].body.insts[1] = Inst::Int { dst: 0, value: 8 };
        assert!(verify(&m).is_err());
    }

    #[test]
    fn constant_divisors() {
        let div = |value: i64, claim: i64| {
            let mut m = indexed(Guard::Check(S));
            m.funcs[0].body.insts.push(Inst::Int { dst: 10, value });
            m.funcs[0].body.insts.push(Inst::Arith { dst: 11, op: Arith::Rem, a: 0, b: 10, guard: Guard::Proven(Proof::ConstantDivisor { value: claim }) });
            m.funcs[0].vars.extend([Ty::I64, Ty::I64]);
            verify(&m)
        };
        assert_eq!(div(7, 7), Ok(()));
        assert!(div(7, 8).is_err(), "the claim must be the constant");
        assert!(div(0, 0).is_err(), "zero divides by zero");
        assert!(div(-1, -1).is_err(), "-1 overflows on the smallest i64");
        // Not a constant: the divisor is a length.
        let mut m = indexed(Guard::Check(S));
        m.funcs[0].body.insts.push(Inst::Arith { dst: 10, op: Arith::Div, a: 0, b: 5, guard: Guard::Proven(Proof::ConstantDivisor { value: 3 }) });
        m.funcs[0].vars.push(Ty::I64);
        assert!(verify(&m).is_err());
    }

    #[test]
    fn the_index_pass_finds_the_proof_the_verifier_accepts() {
        let mut m = indexed(Guard::Check(S));
        crate::sir::prove::prove_indexes(&mut m);
        assert_eq!(m, indexed(Guard::Proven(Proof::IndexInRange { range: 6, list: 3 })));
        assert_eq!(verify(&m), Ok(()));
        // A loop over another range keeps its check.
        let mut m = indexed(Guard::Check(S));
        m.funcs[0].body.insts[4] = Inst::Int { dst: 4, value: 1 };
        crate::sir::prove::prove_indexes(&mut m);
        assert!(matches!(m.funcs[0].body.insts[7], Inst::Each { ref body, .. } if matches!(body.insts[0], Inst::At { guard: Guard::Check(_), .. })));
    }
}
