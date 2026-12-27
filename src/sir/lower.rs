//! Checked SPL23 to SIR. Operands are lowered left to right, the order in
//! which the interpreter and the Rust backend evaluate them, so the same trap
//! fires first on every backend.

use super::*;
use crate::spl1d_check::{CheckedExpr, CheckedFunc, CheckedKind, CheckedModule, LocalId, Op, Scalar, Type};
use crate::spl7_control::ControlOp;
use std::collections::HashMap;

pub fn lower(module: &CheckedModule) -> Result<Module, Unsupported> {
    let funcs = module.funcs.iter().map(|f| lower_func(module, f)).collect::<Result<_, _>>()?;
    Ok(Module { funcs })
}

fn ty(t: &Type) -> Result<Ty, Unsupported> {
    Ok(match t {
        Type::I64 => Ty::I64,
        Type::Bool => Ty::Bool,
        Type::Seq(Scalar::I64) => Ty::ListI64,
        Type::Seq(Scalar::Bool) => Ty::ListBool,
        Type::Text => Ty::Text,
        Type::OwnedSeq(t) if **t == Type::Text => Ty::ListText,
        other => return Err(Unsupported(format!("values of type {}", other.spelling()))),
    })
}

fn site(e: &CheckedExpr) -> Site { Site { line: e.span.line, col: e.span.col } }

struct Lower {
    vars: Vec<Ty>,
    locals: HashMap<LocalId, Var>,
}

impl Lower {
    fn fresh(&mut self, t: Ty) -> Var {
        self.vars.push(t);
        (self.vars.len() - 1) as Var
    }
    fn bind(&mut self, id: LocalId, t: Ty) -> Var {
        let v = self.fresh(t);
        self.locals.insert(id, v);
        v
    }
    /// Lowers `e` into a new block.
    fn block(&mut self, e: &CheckedExpr) -> Result<Block, Unsupported> {
        let mut insts = Vec::new();
        let result = self.expr(e, &mut insts)?;
        Ok(Block { insts, result })
    }
    fn expr(&mut self, e: &CheckedExpr, out: &mut Vec<Inst>) -> Result<Var, Unsupported> {
        use CheckedKind as K;
        let t = ty(&e.ty)?;
        Ok(match &e.kind {
            K::Int(v) => { let dst = self.fresh(Ty::I64); out.push(Inst::Int { dst, value: *v }); dst }
            K::Bool(v) => { let dst = self.fresh(Ty::Bool); out.push(Inst::Bool { dst, value: *v }); dst }
            K::Local(id) => *self.locals.get(id).ok_or_else(|| Unsupported("this local".into()))?,
            K::Seq(xs) => {
                let items = xs.iter().map(|x| self.expr(x, out)).collect::<Result<Vec<_>, _>>()?;
                let dst = self.fresh(t);
                out.push(Inst::List { dst, ty: t, items });
                dst
            }
            K::Let { local, args } => {
                let v = self.expr(&args[0], out)?;
                self.locals.insert(*local, v);
                self.expr(&args[1], out)?
            }
            K::Call { func, args } => {
                let args = args.iter().map(|x| self.expr(x, out)).collect::<Result<Vec<_>, _>>()?;
                let dst = self.fresh(t);
                out.push(Inst::Call { dst, func: *func, args });
                dst
            }
            K::Apply { op: Op::If, args } => {
                let cond = self.expr(&args[0], out)?;
                let then = self.block(&args[1])?;
                let other = self.block(&args[2])?;
                let dst = self.fresh(t);
                out.push(Inst::If { dst, cond, then, other });
                dst
            }
            K::Apply { op: op @ (Op::And | Op::Or), args } => {
                // `and a b` is `if a b false`; `or a b` is `if a true b`.
                let cond = self.expr(&args[0], out)?;
                let rest = self.block(&args[1])?;
                let fixed = {
                    let dst = self.fresh(Ty::Bool);
                    Block { insts: vec![Inst::Bool { dst, value: *op == Op::Or }], result: dst }
                };
                let (then, other) = if *op == Op::And { (rest, fixed) } else { (fixed, rest) };
                let dst = self.fresh(Ty::Bool);
                out.push(Inst::If { dst, cond, then, other });
                dst
            }
            K::Apply { op, args } => {
                let vs = args.iter().map(|x| self.expr(x, out)).collect::<Result<Vec<_>, _>>()?;
                let dst = self.fresh(t);
                let s = site(e);
                let arith = |op| Inst::Arith { dst, op, a: vs[0], b: vs[1], guard: Guard::Check(s) };
                let pure = |op, b| Inst::Pure { dst, op, a: vs[0], b };
                out.push(match op {
                    Op::Add => arith(Arith::Add), Op::Sub => arith(Arith::Sub), Op::Mul => arith(Arith::Mul),
                    Op::Div => arith(Arith::Div), Op::Rem => arith(Arith::Rem),
                    Op::Min => pure(Pure::Min, vs[1]), Op::Max => pure(Pure::Max, vs[1]),
                    Op::Lt => pure(Pure::Lt, vs[1]), Op::Le => pure(Pure::Le, vs[1]),
                    Op::Gt => pure(Pure::Gt, vs[1]), Op::Ge => pure(Pure::Ge, vs[1]),
                    Op::Eq => pure(Pure::Eq, vs[1]), Op::Ne => pure(Pure::Ne, vs[1]),
                    Op::Not => pure(Pure::Not, vs[0]),
                    Op::Len => Inst::Len { dst, list: vs[0] },
                    Op::Sum => Inst::Sum { dst, list: vs[0], site: s },
                    Op::At => Inst::At { dst, list: vs[0], index: vs[1], guard: Guard::Check(s) },
                    other => return Err(Unsupported(format!("`{}`", other.spelling()))),
                });
                dst
            }
            K::ControlApply { op: ControlOp::Range, args } => {
                let a = self.expr(&args[0], out)?;
                let b = self.expr(&args[1], out)?;
                let dst = self.fresh(Ty::ListI64);
                out.push(Inst::Range { dst, a, b, site: site(e) });
                dst
            }
            K::Iterate { op, item, acc, args } => {
                let list = self.expr(&args[0], out)?;
                let item_ty = self.vars[list as usize].item().ok_or_else(|| Unsupported("a loop over this value".into()))?;
                match op {
                    Op::Fold => {
                        let seed = self.expr(&args[1], out)?;
                        let item = self.bind(*item, item_ty);
                        let acc = self.bind(acc.ok_or_else(|| Unsupported("fold without an accumulator".into()))?, t);
                        let body = self.block(&args[2])?;
                        let dst = self.fresh(t);
                        out.push(Inst::Fold { dst, list, seed, item, acc, body });
                        dst
                    }
                    Op::Map | Op::Keep | Op::All | Op::Any => {
                        let item = self.bind(*item, item_ty);
                        let body = self.block(&args[1])?;
                        let each = match op { Op::Map => Each::Map, Op::Keep => Each::Keep, Op::All => Each::All, _ => Each::Any };
                        let dst = self.fresh(t);
                        out.push(Inst::Each { dst, op: each, list, item, body });
                        dst
                    }
                    other => return Err(Unsupported(format!("`{}` as a loop", other.spelling()))),
                }
            }
            K::Text(value) => { let dst = self.fresh(Ty::Text); out.push(Inst::Str { dst, value: value.clone() }); dst }
            K::TextApply { op, args } => {
                if text_op(*op).is_none() {
                    let name = crate::spl5_text::builtins_v14().into_iter().find(|(_, o)| o == op).map_or("this text operation", |(n, _)| n);
                    return Err(Unsupported(format!("`{name}`")));
                }
                let args = args.iter().map(|x| self.expr(x, out)).collect::<Result<Vec<_>, _>>()?;
                let dst = self.fresh(t);
                out.push(Inst::Text { dst, op: *op, args });
                dst
            }
            K::VecApply { op: crate::spl6_vec::VecOp::Split, args } => {
                let text = self.expr(&args[0], out)?;
                let sep = self.expr(&args[1], out)?;
                let dst = self.fresh(Ty::ListText);
                out.push(Inst::Split { dst, text, sep, site: site(e) });
                dst
            }
            K::VecApply { op: crate::spl6_vec::VecOp::Join, args } => {
                let list = self.expr(&args[0], out)?;
                let sep = self.expr(&args[1], out)?;
                let dst = self.fresh(Ty::Text);
                out.push(Inst::Join { dst, list, sep });
                dst
            }
            K::Float(_) | K::FloatApply { .. } => return Err(Unsupported("f64".into())),
            K::Tuple(_) => return Err(Unsupported("tuples".into())),
            K::RecordApply { .. } => return Err(Unsupported("records".into())),
            K::AdtApply { .. } | K::AdtMatch { .. } => return Err(Unsupported("opt and res".into())),
            K::DictApply { .. } => return Err(Unsupported("dictionaries".into())),
            K::VecApply { .. } | K::VecFind { .. } => return Err(Unsupported("this vec operation".into())),
            K::ControlApply { .. } | K::ControlLoop { .. } => return Err(Unsupported("loop.while and fold.until".into())),
        })
    }
}

fn lower_func(module: &CheckedModule, f: &CheckedFunc) -> Result<Func, Unsupported> {
    let mut l = Lower { vars: Vec::new(), locals: HashMap::new() };
    let params = f.params.iter().map(|p| Ok(l.bind(p.id, ty(&p.ty)?))).collect::<Result<Vec<_>, Unsupported>>()?;
    let ret = ty(&f.ret)?;
    let body = l.block(&f.body)?;
    Ok(Func {
        name: f.name.clone(), params, ret, vars: l.vars, body,
        recursive: module.recursive.contains(&f.name), entry: site(&f.body),
    })
}
