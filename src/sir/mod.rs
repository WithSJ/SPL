//! SIR: SPL's own intermediate language, the shared middle of every backend.
//!
//! A checked SPL23 module is lowered to SIR, SIR is checked by a separate
//! verifier, and only verified SIR is run or compiled. SIR is the base of
//! memory safety without rustc in the loop (docs/NATIVE_COMPILER_RESEARCH.md,
//! section 9.4):
//!
//! - every operation that can fail (overflow, division, index, limit) is an
//!   explicit instruction with the source position of its trap;
//! - a check may be dropped only by replacing it with a [`Proof`], and the
//!   verifier re-checks every proof, independently of the pass that made it;
//! - variables are defined once and never change, so a proof about a list
//!   holds for as long as the list exists.
//!
//! It covers i64, bool, text and flat lists of them: arithmetic,
//! comparisons, `if`, `and`, `or`, `let`, calls (with the depth limit),
//! `vec.range`, `len`, `sum`, `at`, `map`, `keep`, `fold`, `all`, `any`, the
//! text operations that cannot fail, `text.split` and `text.join`, and a
//! `main` that takes the command line and the input.
//! [`lower::lower`] names the first feature it does not support yet.

pub mod eval;
pub mod inline;
pub mod lower;
pub mod prove;
pub mod verify;

use std::fmt;

/// The type of a SIR variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty { I64, Bool, ListI64, ListBool, Text, ListText }

impl Ty {
    /// The element type of a list type.
    pub fn item(self) -> Option<Ty> {
        match self { Ty::ListI64 => Some(Ty::I64), Ty::ListBool => Some(Ty::Bool), Ty::ListText => Some(Ty::Text), _ => None }
    }
    pub fn list_of(self) -> Option<Ty> {
        match self { Ty::I64 => Some(Ty::ListI64), Ty::Bool => Some(Ty::ListBool), Ty::Text => Some(Ty::ListText), _ => None }
    }
}

/// Text operations that cannot fail: the result type and the argument types.
pub fn text_op(op: crate::spl5_text::TextOp) -> Option<(Ty, &'static [Ty])> {
    use crate::spl5_text::TextOp as T;
    Some(match op {
        T::Concat => (Ty::Text, &[Ty::Text, Ty::Text]),
        T::Len | T::Bytes => (Ty::I64, &[Ty::Text]),
        T::Eq | T::Contains | T::Starts | T::Ends => (Ty::Bool, &[Ty::Text, Ty::Text]),
        T::FromI64 => (Ty::Text, &[Ty::I64]),
        T::FromBool => (Ty::Text, &[Ty::Bool]),
        T::IsBlankAscii => (Ty::Bool, &[Ty::Text]),
        T::TrimAscii => (Ty::Text, &[Ty::Text]),
        T::At | T::Slice | T::ParseI64 | T::ErrorInvalidText => return None,
    })
}

/// A variable of one function. Each is defined exactly once.
pub type Var = u32;

/// A source position: the place a trap is reported at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site { pub line: usize, pub col: usize }

/// The kinds of trap, with the names that SPL reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trap { Overflow, DivByZero, Index, Limit }

impl Trap {
    pub fn name(self) -> &'static str {
        match self { Trap::Overflow => "overflow", Trap::DivByZero => "div-by-zero", Trap::Index => "index", Trap::Limit => "limit" }
    }
}

/// How an operation that could fail is kept safe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    /// Checked at run time; a failure traps at this site.
    Check(Site),
    /// Shown not to fail. The verifier re-checks the proof.
    Proven(Proof),
}

/// A reason why a check cannot fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    /// `at list idx` where `idx` is the item of a loop over `range`, and
    /// `range` is `vec.range 0 (len list)`: every index is below the length.
    IndexInRange { range: Var, list: Var },
    /// `/ a b` or `% a b` where `b` is the constant `value`, neither 0 nor -1:
    /// it can neither divide by zero nor overflow.
    ConstantDivisor { value: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arith { Add, Sub, Mul, Div, Rem }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pure { Min, Max, Lt, Le, Gt, Ge, Eq, Ne, Not }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each { Map, Keep, All, Any }

#[derive(Clone, Debug, PartialEq)]
pub enum Inst {
    Int { dst: Var, value: i64 },
    Bool { dst: Var, value: bool },
    /// Checked i64 arithmetic. Division and remainder always keep their check.
    Arith { dst: Var, op: Arith, a: Var, b: Var, guard: Guard },
    /// Operations that cannot fail. `Not` reads only `a`.
    Pure { dst: Var, op: Pure, a: Var, b: Var },
    List { dst: Var, ty: Ty, items: Vec<Var> },
    Len { dst: Var, list: Var },
    Sum { dst: Var, list: Var, site: Site },
    At { dst: Var, list: Var, index: Var, guard: Guard },
    /// `vec.range a b`; traps `limit` when it would hold more than the list limit.
    Range { dst: Var, a: Var, b: Var, site: Site },
    /// Only the chosen branch runs.
    If { dst: Var, cond: Var, then: Block, other: Block },
    /// A call; `site` is where a recursive callee reports the depth limit.
    Call { dst: Var, func: usize, args: Vec<Var> },
    /// `map`, `keep`, `all` and `any` over `list`, binding `item` in `body`.
    Each { dst: Var, op: Each, list: Var, item: Var, body: Block },
    /// `fold list seed body`, binding `item` and `acc` in `body`.
    Fold { dst: Var, list: Var, seed: Var, item: Var, acc: Var, body: Block },
    /// A text literal.
    Str { dst: Var, value: String },
    /// A text operation that cannot fail (see [`text_op`]).
    Text { dst: Var, op: crate::spl5_text::TextOp, args: Vec<Var> },
    /// `text.split text sep`; traps `limit` with more parts than the list limit.
    Split { dst: Var, text: Var, sep: Var, site: Site },
    /// `text.join list sep`.
    Join { dst: Var, list: Var, sep: Var },
}

impl Inst {
    pub fn dst(&self) -> Var {
        match self {
            Inst::Int { dst, .. } | Inst::Bool { dst, .. } | Inst::Arith { dst, .. } | Inst::Pure { dst, .. }
            | Inst::List { dst, .. } | Inst::Len { dst, .. } | Inst::Sum { dst, .. } | Inst::At { dst, .. }
            | Inst::Range { dst, .. } | Inst::If { dst, .. } | Inst::Call { dst, .. } | Inst::Each { dst, .. }
            | Inst::Fold { dst, .. } | Inst::Str { dst, .. } | Inst::Text { dst, .. } | Inst::Split { dst, .. }
            | Inst::Join { dst, .. } => *dst,
        }
    }
}

impl Inst {
    /// The variables this instruction reads directly (not those inside its blocks).
    pub fn reads(&self) -> Vec<Var> {
        match self {
            Inst::Int { .. } | Inst::Bool { .. } | Inst::Str { .. } => vec![],
            Inst::Text { args, .. } => args.clone(),
            Inst::Split { text, sep, .. } => vec![*text, *sep],
            Inst::Join { list, sep, .. } => vec![*list, *sep],
            Inst::Arith { a, b, .. } | Inst::Range { a, b, .. } => vec![*a, *b],
            Inst::Pure { op: Pure::Not, a, .. } => vec![*a],
            Inst::Pure { a, b, .. } => vec![*a, *b],
            Inst::List { items, .. } => items.clone(),
            Inst::Len { list, .. } | Inst::Sum { list, .. } => vec![*list],
            Inst::At { list, index, .. } => vec![*list, *index],
            Inst::If { cond, .. } => vec![*cond],
            Inst::Call { args, .. } => args.clone(),
            Inst::Each { list, .. } => vec![*list],
            Inst::Fold { list, seed, .. } => vec![*list, *seed],
        }
    }
    /// The blocks inside this instruction.
    pub fn blocks(&self) -> Vec<&Block> {
        match self {
            Inst::If { then, other, .. } => vec![then, other],
            Inst::Each { body, .. } | Inst::Fold { body, .. } => vec![body],
            _ => vec![],
        }
    }
}

/// How often each variable is read in `b`, including block results.
pub fn read_counts(b: &Block, counts: &mut std::collections::HashMap<Var, usize>) {
    for inst in &b.insts {
        for v in inst.reads() { *counts.entry(v).or_default() += 1; }
        for inner in inst.blocks() { read_counts(inner, counts); }
    }
    *counts.entry(b.result).or_default() += 1;
}

/// Instructions run in order; the block's value is `result`.
#[derive(Clone, Debug, PartialEq)]
pub struct Block { pub insts: Vec<Inst>, pub result: Var }

#[derive(Clone, Debug, PartialEq)]
pub struct Func {
    pub name: String,
    pub params: Vec<Var>,
    pub ret: Ty,
    /// The type of every variable, indexed by [`Var`].
    pub vars: Vec<Ty>,
    pub body: Block,
    /// A recursive function takes one level of the depth limit per call,
    /// and reports the limit at `entry`.
    pub recursive: bool,
    pub entry: Site,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Module { pub funcs: Vec<Func> }

impl Module {
    pub fn main(&self) -> Option<usize> { self.funcs.iter().position(|f| f.name == "main") }
}

/// A feature that SIR cannot express yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsupported(pub String);

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "SIR does not support {} yet", self.0) }
}

/// Lowers, proves and verifies a checked module: the only way to get SIR
/// that may be run.
pub fn build(module: &crate::spl1d_check::CheckedModule) -> Result<Module, String> {
    let mut sir = lower::lower(module).map_err(|e| e.to_string())?;
    verify::verify(&sir).map_err(|e| format!("SIR verifier rejected the lowered program: {e}"))?;
    inline::inline_small(&mut sir);
    verify::verify(&sir).map_err(|e| format!("SIR verifier rejected inlined code: {e}"))?;
    prove::prove_indexes(&mut sir);
    prove::prove_divisors(&mut sir);
    verify::verify(&sir).map_err(|e| format!("SIR verifier rejected a proof: {e}"))?;
    Ok(sir)
}

/// `spl run --sir`: runs a main without parameters through SIR, with the same
/// output, `--output` handling, trap messages and exit status as `spl run`.
pub(crate) fn run_main(sir: &Module, files: &[(usize, String)], limits: eval::Limits, args: impl Iterator<Item = std::ffi::OsString>) {
    use crate::interp::host;
    use std::rc::Rc;
    let main = sir.main().expect("verified main");
    let f = &sir.funcs[main];
    let raw = f.ret == Ty::ListI64;
    let bytes = f.params.get(1).is_some_and(|&p| f.vars[p as usize] == Ty::ListI64);
    let input = host::spl_host_input_args(f.params.len(), f.ret == Ty::Text || raw, bytes, args);
    let mut slots = Vec::new();
    if !f.params.is_empty() { slots.push(eval::Value::ListText(Rc::new(input.args.into_iter().map(Rc::from).collect()))); }
    if let Some(s) = input.input { slots.push(eval::Value::Text(Rc::from(s))); }
    if let Some(b) = input.bytes { slots.push(eval::Value::ListI64(Rc::new(b))); }
    match eval::Machine::new(sir, limits).call(main, slots) {
        Ok(eval::Value::ListI64(xs)) if raw && input.output.is_some() => host::spl_host_finish_bytes(&xs, input.output.unwrap()),
        Ok(v) => host::spl_host_finish(v.render(), input.output),
        Err(eval::Trapped { trap, site }) => {
            let (start, file) = files.iter().rev().find(|(line, _)| *line <= site.line).expect("source file");
            eprintln!("trap[{}] at {file}:{}:{}", trap.name(), site.line - start + 1, site.col);
            std::process::exit(101)
        }
    }
}
