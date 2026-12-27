//! The SIR interpreter: the reference meaning of SIR, against which every
//! backend is tested. It runs only verified SIR (see [`super::build`]).
//!
//! A proven access indexes without a check of its own, so a false proof that
//! slipped past the verifier would stop this interpreter with a panic, never
//! read the wrong memory.

use super::*;
use std::rc::Rc;

/// A run-time value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value { I64(i64), Bool(bool), ListI64(Rc<Vec<i64>>), ListBool(Rc<Vec<bool>>), Text(Rc<str>), ListText(Rc<Vec<Rc<str>>>) }

impl Value {
    fn int(&self) -> i64 { match self { Value::I64(x) => *x, _ => unreachable!("verified i64") } }
    fn bool(&self) -> bool { match self { Value::Bool(x) => *x, _ => unreachable!("verified bool") } }
    fn text(&self) -> &Rc<str> { match self { Value::Text(x) => x, _ => unreachable!("verified text") } }
    fn len(&self) -> usize {
        match self { Value::ListI64(x) => x.len(), Value::ListBool(x) => x.len(), Value::ListText(x) => x.len(), _ => unreachable!("verified list") }
    }
    fn get(&self, i: usize) -> Value {
        match self {
            Value::ListI64(x) => Value::I64(x[i]), Value::ListBool(x) => Value::Bool(x[i]), Value::ListText(x) => Value::Text(x[i].clone()),
            _ => unreachable!("verified list"),
        }
    }
    /// The text SPL prints for a result, the same as the other backends.
    pub fn render(&self) -> String {
        match self {
            Value::I64(x) => x.to_string(),
            Value::Bool(x) => x.to_string(),
            Value::ListI64(x) => format!("{x:?}"),
            Value::ListBool(x) => format!("{x:?}"),
            Value::Text(x) => x.to_string(),
            Value::ListText(x) => format!("{:?}", x.iter().map(|s| &**s).collect::<Vec<&str>>()),
        }
    }
}

/// A list being built, of a known element type.
fn collect(t: Ty, items: impl Iterator<Item = Value>) -> Value {
    match t {
        Ty::ListI64 => Value::ListI64(Rc::new(items.map(|v| v.int()).collect())),
        Ty::ListBool => Value::ListBool(Rc::new(items.map(|v| v.bool()).collect())),
        Ty::ListText => Value::ListText(Rc::new(items.map(|v| v.text().clone()).collect())),
        _ => unreachable!("verified list type"),
    }
}

/// A trap and where it happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trapped { pub trap: Trap, pub site: Site }

/// The limits that SIR enforces: the most items of a list and the deepest recursion.
#[derive(Clone, Copy, Debug)]
pub struct Limits { pub list: usize, pub depth: u64 }

pub struct Machine<'a> { module: &'a Module, limits: Limits, depth: u64 }

type R<T> = Result<T, Trapped>;

impl<'a> Machine<'a> {
    pub fn new(module: &'a Module, limits: Limits) -> Self { Self { module, limits, depth: 0 } }

    /// Calls function `func` with `args`.
    pub fn call(&mut self, func: usize, args: Vec<Value>) -> R<Value> {
        let f = &self.module.funcs[func];
        if f.recursive {
            if self.depth == self.limits.depth { return Err(Trapped { trap: Trap::Limit, site: f.entry }); }
            self.depth += 1;
        }
        let mut slots = vec![None; f.vars.len()];
        for (&p, a) in f.params.iter().zip(args) { slots[p as usize] = Some(a); }
        let result = Frame { m: self, f, slots }.block(&f.body);
        if f.recursive { self.depth -= 1; }
        result
    }
}

struct Frame<'m, 'a> { m: &'m mut Machine<'a>, f: &'a Func, slots: Vec<Option<Value>> }

impl Frame<'_, '_> {
    fn v(&self, x: Var) -> &Value { self.slots[x as usize].as_ref().expect("verified definition before use") }
    fn set(&mut self, x: Var, v: Value) { self.slots[x as usize] = Some(v); }
    fn block(&mut self, b: &Block) -> R<Value> {
        for inst in &b.insts { self.inst(inst)?; }
        Ok(self.v(b.result).clone())
    }
    fn inst(&mut self, inst: &Inst) -> R<()> {
        let trap = |trap, site| Err(Trapped { trap, site });
        let value = match inst {
            Inst::Int { value, .. } => Value::I64(*value),
            Inst::Bool { value, .. } => Value::Bool(*value),
            Inst::Arith { op, a, b, guard, .. } => {
                let (x, y) = (self.v(*a).int(), self.v(*b).int());
                let site = match *guard {
                    Guard::Check(site) => site,
                    // Verified: a constant divisor other than 0 and -1.
                    Guard::Proven(_) => {
                        let r = if *op == Arith::Div { x.checked_div(y) } else { x.checked_rem(y) };
                        self.set(inst.dst(), Value::I64(r.expect("proof: the divisor cannot trap")));
                        return Ok(());
                    }
                };
                let r = match op {
                    Arith::Add => x.checked_add(y), Arith::Sub => x.checked_sub(y), Arith::Mul => x.checked_mul(y),
                    Arith::Div | Arith::Rem => {
                        if y == 0 { return trap(Trap::DivByZero, site); }
                        if *op == Arith::Div { x.checked_div(y) } else { x.checked_rem(y) }
                    }
                };
                match r { Some(r) => Value::I64(r), None => return trap(Trap::Overflow, site) }
            }
            Inst::Pure { op, a, b, .. } => {
                if *op == Pure::Not { Value::Bool(!self.v(*a).bool()) } else {
                    let (x, y) = (self.v(*a), self.v(*b));
                    match op {
                        Pure::Eq => Value::Bool(x == y), Pure::Ne => Value::Bool(x != y),
                        Pure::Min => Value::I64(x.int().min(y.int())), Pure::Max => Value::I64(x.int().max(y.int())),
                        Pure::Lt => Value::Bool(x.int() < y.int()), Pure::Le => Value::Bool(x.int() <= y.int()),
                        Pure::Gt => Value::Bool(x.int() > y.int()), Pure::Ge => Value::Bool(x.int() >= y.int()),
                        Pure::Not => unreachable!(),
                    }
                }
            }
            Inst::List { ty, items, .. } => collect(*ty, items.iter().map(|&x| self.v(x).clone())),
            Inst::Len { list, .. } => Value::I64(self.v(*list).len() as i64),
            Inst::Sum { list, site, .. } => {
                let Value::ListI64(xs) = self.v(*list) else { unreachable!("verified list of i64") };
                match xs.iter().try_fold(0i64, |s, &x| s.checked_add(x)) { Some(s) => Value::I64(s), None => return trap(Trap::Overflow, *site) }
            }
            Inst::At { list, index, guard, .. } => {
                let (xs, i) = (self.v(*list), self.v(*index).int());
                match guard {
                    Guard::Proven(_) => xs.get(usize::try_from(i).expect("proof: index is not negative")),
                    Guard::Check(site) => match usize::try_from(i).ok().filter(|&i| i < xs.len()) {
                        Some(i) => xs.get(i),
                        None => return trap(Trap::Index, *site),
                    },
                }
            }
            Inst::Range { a, b, site, .. } => {
                let (a, b) = (self.v(*a).int(), self.v(*b).int());
                if i128::from(b) - i128::from(a) > self.m.limits.list as i128 { return trap(Trap::Limit, *site); }
                Value::ListI64(Rc::new((a..b).collect()))
            }
            Inst::If { cond, then, other, .. } => {
                let branch = if self.v(*cond).bool() { then } else { other };
                self.block(branch)?
            }
            Inst::Call { func, args, .. } => {
                let args = args.iter().map(|&a| self.v(a).clone()).collect();
                self.m.call(*func, args)?
            }
            Inst::Each { dst, op, list, item, body } => {
                let xs = self.v(*list).clone();
                let mut out = Vec::new();
                let mut found = *op == Each::All;
                for i in 0..xs.len() {
                    let x = xs.get(i);
                    self.set(*item, x.clone());
                    let r = self.block(body)?;
                    match op {
                        Each::Map => out.push(r),
                        Each::Keep => if r.bool() { out.push(x) },
                        Each::All => if !r.bool() { found = false; break },
                        Each::Any => if r.bool() { found = true; break },
                    }
                }
                match op {
                    Each::Map | Each::Keep => collect(self.f.vars[*dst as usize], out.into_iter()),
                    Each::All | Each::Any => Value::Bool(found),
                }
            }
            Inst::Str { value, .. } => Value::Text(Rc::from(value.as_str())),
            Inst::Text { op, args, .. } => {
                use crate::spl5_text::TextOp as T;
                let blank = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r');
                let a = |i: usize| self.v(args[i]);
                match op {
                    T::Concat => Value::Text(Rc::from(format!("{}{}", a(0).text(), a(1).text()))),
                    T::Len => Value::I64(a(0).text().chars().count() as i64),
                    T::Bytes => Value::I64(a(0).text().len() as i64),
                    T::Eq => Value::Bool(a(0).text() == a(1).text()),
                    T::Contains => Value::Bool(a(0).text().contains(&**a(1).text())),
                    T::Starts => Value::Bool(a(0).text().starts_with(&**a(1).text())),
                    T::Ends => Value::Bool(a(0).text().ends_with(&**a(1).text())),
                    T::FromI64 => Value::Text(Rc::from(a(0).int().to_string())),
                    T::FromBool => Value::Text(Rc::from(a(0).bool().to_string())),
                    T::IsBlankAscii => Value::Bool(a(0).text().chars().all(blank)),
                    T::TrimAscii => Value::Text(Rc::from(a(0).text().trim_matches(blank))),
                    T::At | T::Slice | T::ParseI64 | T::ErrorInvalidText => unreachable!("verified total text operation"),
                }
            }
            Inst::Split { text, sep, site, .. } => {
                let (s, d) = (self.v(*text).text().clone(), self.v(*sep).text().clone());
                let parts: Vec<Rc<str>> = if d.is_empty() { s.chars().map(|c| Rc::from(c.to_string())).collect() } else { s.split(&*d).map(Rc::from).collect() };
                if parts.len() > self.m.limits.list { return trap(Trap::Limit, *site); }
                Value::ListText(Rc::new(parts))
            }
            Inst::Join { list, sep, .. } => {
                let Value::ListText(xs) = self.v(*list) else { unreachable!("verified list of text") };
                let parts: Vec<&str> = xs.iter().map(|s| &**s).collect();
                Value::Text(Rc::from(parts.join(&**self.v(*sep).text())))
            }
            Inst::Fold { list, seed, item, acc, body, .. } => {
                let xs = self.v(*list).clone();
                let mut state = self.v(*seed).clone();
                for i in 0..xs.len() {
                    self.set(*item, xs.get(i));
                    self.set(*acc, state);
                    state = self.block(body)?;
                }
                state
            }
        };
        self.set(inst.dst(), value);
        Ok(())
    }
}
