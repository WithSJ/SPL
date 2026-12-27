//! Inlining: a call to a small function that is not recursive is replaced
//! by a copy of that function's body, with fresh variables. Traps keep their
//! own source positions, so a program fails exactly where it did before.
//! The verifier checks the result like any other SIR.

use super::*;
use std::collections::HashMap;

/// The most instructions (counting nested blocks) a function may have to be inlined.
const SMALL: usize = 24;
/// Rounds of inlining, so that calls inside inlined bodies are inlined too.
const ROUNDS: usize = 3;

fn size(b: &Block) -> usize {
    b.insts.iter().map(|i| 1 + i.blocks().iter().map(|b| size(b)).sum::<usize>()).sum()
}

pub fn inline_small(module: &mut Module) {
    for _ in 0..ROUNDS {
        let small: Vec<Option<Func>> = module.funcs.iter()
            .map(|f| (!f.recursive && size(&f.body) <= SMALL).then(|| f.clone()))
            .collect();
        for f in &mut module.funcs {
            let mut vars = std::mem::take(&mut f.vars);
            inline_block(&mut f.body, &small, &mut vars);
            f.vars = vars;
        }
    }
}

fn inline_block(b: &mut Block, small: &[Option<Func>], vars: &mut Vec<Ty>) {
    let mut out = Vec::with_capacity(b.insts.len());
    let mut rename: HashMap<Var, Var> = HashMap::new();
    for mut inst in std::mem::take(&mut b.insts) {
        substitute(&mut inst, &rename);
        match inst {
            Inst::Call { dst, func, args } if small[func].is_some() => {
                let callee = small[func].as_ref().unwrap();
                let mut map: HashMap<Var, Var> = callee.params.iter().copied().zip(args.iter().copied()).collect();
                let body = copy_block(&callee.body, callee, &mut map, vars);
                out.extend(body.insts);
                // Later reads of the call's result read the inlined result instead.
                rename.insert(dst, body.result);
            }
            Inst::If { dst, cond, mut then, mut other } => {
                inline_block(&mut then, small, vars);
                inline_block(&mut other, small, vars);
                out.push(Inst::If { dst, cond, then, other });
            }
            Inst::Each { dst, op, list, item, mut body } => {
                inline_block(&mut body, small, vars);
                out.push(Inst::Each { dst, op, list, item, body });
            }
            Inst::Fold { dst, list, seed, item, acc, mut body } => {
                inline_block(&mut body, small, vars);
                out.push(Inst::Fold { dst, list, seed, item, acc, body });
            }
            other => out.push(other),
        }
    }
    b.insts = out;
    if let Some(&r) = rename.get(&b.result) { b.result = r; }
    // Renames made here must reach blocks that were already processed: none,
    // because a variable is only read after its definition, in order.
}

/// Applies `rename` to every variable an instruction reads, in nested blocks too.
fn substitute(inst: &mut Inst, rename: &HashMap<Var, Var>) { rename_reads(inst, rename, true); }

/// Applies `rename` to what an instruction reads itself; with `deep`, inside its blocks too.
fn rename_reads(inst: &mut Inst, rename: &HashMap<Var, Var>, deep: bool) {
    if rename.is_empty() { return; }
    let sub_block = |b: &mut Block, rename: &HashMap<Var, Var>| if deep { sub_block(b, rename) };
    let r = |v: &mut Var| if let Some(&n) = rename.get(v) { *v = n };
    match inst {
        Inst::Int { .. } | Inst::Bool { .. } | Inst::Str { .. } => {}
        Inst::Text { args, .. } => args.iter_mut().for_each(r),
        Inst::Split { text: a, sep: b, .. } | Inst::Join { list: a, sep: b, .. } => { r(a); r(b); }
        Inst::Arith { a, b, .. } | Inst::Pure { a, b, .. } | Inst::Range { a, b, .. } => { r(a); r(b); }
        Inst::List { items, .. } | Inst::Call { args: items, .. } => items.iter_mut().for_each(r),
        Inst::Len { list, .. } | Inst::Sum { list, .. } => r(list),
        Inst::At { list, index, guard, .. } => { r(list); r(index); if let Guard::Proven(Proof::IndexInRange { range, list: l }) = guard { r(range); r(l); } }
        Inst::If { cond, then, other, .. } => { r(cond); sub_block(then, rename); sub_block(other, rename); }
        Inst::Each { list, body, .. } => { r(list); sub_block(body, rename); }
        Inst::Fold { list, seed, body, .. } => { r(list); r(seed); sub_block(body, rename); }
    }
}

fn sub_block(b: &mut Block, rename: &HashMap<Var, Var>) {
    for inst in &mut b.insts { substitute(inst, rename); }
    if let Some(&n) = rename.get(&b.result) { b.result = n; }
}

/// A copy of `b` (from `f`) with every variable it defines replaced by a fresh one.
fn copy_block(b: &Block, f: &Func, map: &mut HashMap<Var, Var>, vars: &mut Vec<Ty>) -> Block {
    let fresh = |v: Var, map: &mut HashMap<Var, Var>, vars: &mut Vec<Ty>| {
        vars.push(f.vars[v as usize]);
        let n = (vars.len() - 1) as Var;
        map.insert(v, n);
        n
    };
    let mut insts = Vec::new();
    for inst in &b.insts {
        let mut c = inst.clone();
        // Only the instruction's own operands: its blocks are copied below, once.
        rename_reads(&mut c, map, false);
        let c = match c {
            Inst::If { dst, cond, then, other } => {
                let then = copy_block(&then, f, map, vars);
                let other = copy_block(&other, f, map, vars);
                Inst::If { dst, cond, then, other }
            }
            Inst::Each { dst, op, list, item, body } => {
                let item = fresh(item, map, vars);
                let body = copy_block(&body, f, map, vars);
                Inst::Each { dst, op, list, item, body }
            }
            Inst::Fold { dst, list, seed, item, acc, body } => {
                let item = fresh(item, map, vars);
                let acc = fresh(acc, map, vars);
                let body = copy_block(&body, f, map, vars);
                Inst::Fold { dst, list, seed, item, acc, body }
            }
            other => other,
        };
        let mut c = c;
        let d = fresh(c.dst(), map, vars);
        set_dst(&mut c, d);
        insts.push(c);
    }
    let result = *map.get(&b.result).unwrap_or(&b.result);
    Block { insts, result }
}

fn set_dst(inst: &mut Inst, v: Var) {
    match inst {
        Inst::Int { dst, .. } | Inst::Bool { dst, .. } | Inst::Arith { dst, .. } | Inst::Pure { dst, .. }
        | Inst::List { dst, .. } | Inst::Len { dst, .. } | Inst::Sum { dst, .. } | Inst::At { dst, .. }
        | Inst::Range { dst, .. } | Inst::If { dst, .. } | Inst::Call { dst, .. } | Inst::Each { dst, .. }
        | Inst::Fold { dst, .. } | Inst::Str { dst, .. } | Inst::Text { dst, .. } | Inst::Split { dst, .. }
        | Inst::Join { dst, .. } => *dst = v,
    }
}
