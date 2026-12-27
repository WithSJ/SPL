//! Proof passes: drop checks that cannot fail, each with a [`Proof`] that the
//! verifier re-checks. A pass here may be wrong; the verifier may not.

use super::*;
use std::collections::HashMap;

/// `at xs it` inside a loop over `vec.range 0 (len xs)` cannot be out of bounds.
pub fn prove_indexes(module: &mut Module) {
    for f in &mut module.funcs {
        let mut defs = HashMap::new();
        defs_of(&f.body, &mut defs);
        walk(&mut f.body, &defs, &mut Vec::new());
    }
}

/// What each variable is defined as, where that matters to a proof.
#[derive(Clone, Copy)]
enum Def { Zero, Len(Var), Range(Var, Var) }

fn defs_of(b: &Block, out: &mut HashMap<Var, Def>) {
    for inst in &b.insts {
        match inst {
            Inst::Int { dst, value: 0 } => { out.insert(*dst, Def::Zero); }
            Inst::Len { dst, list } => { out.insert(*dst, Def::Len(*list)); }
            Inst::Range { dst, a, b, .. } => { out.insert(*dst, Def::Range(*a, *b)); }
            Inst::If { then, other, .. } => { defs_of(then, out); defs_of(other, out); }
            Inst::Each { body, .. } | Inst::Fold { body, .. } => defs_of(body, out),
            _ => {}
        }
    }
}

fn walk(b: &mut Block, defs: &HashMap<Var, Def>, loops: &mut Vec<(Var, Var)>) {
    for inst in &mut b.insts {
        match inst {
            Inst::At { list, index, guard, .. } if matches!(guard, Guard::Check(_)) => {
                let range = loops.iter().rev().find(|(item, _)| item == index).map(|&(_, r)| r);
                if let Some(range) = range
                    && let Some(Def::Range(a, b)) = defs.get(&range)
                    && matches!(defs.get(a), Some(Def::Zero))
                    && matches!(defs.get(b), Some(Def::Len(l)) if l == list)
                {
                    *guard = Guard::Proven(Proof::IndexInRange { range, list: *list });
                }
            }
            Inst::If { then, other, .. } => { walk(then, defs, loops); walk(other, defs, loops); }
            Inst::Each { list, item, body, .. } | Inst::Fold { list, item, body, .. } => {
                loops.push((*item, *list));
                walk(body, defs, loops);
                loops.pop();
            }
            _ => {}
        }
    }
}

/// `/ a c` and `% a c` with a constant `c` other than 0 and -1 cannot trap.
pub fn prove_divisors(module: &mut Module) {
    fn constants(b: &Block, out: &mut HashMap<Var, i64>) {
        for inst in &b.insts {
            if let Inst::Int { dst, value } = inst { out.insert(*dst, *value); }
            for inner in inst.blocks() { constants(inner, out); }
        }
    }
    fn walk(b: &mut Block, k: &HashMap<Var, i64>) {
        for inst in &mut b.insts {
            match inst {
                Inst::Arith { op: Arith::Div | Arith::Rem, b, guard, .. } => {
                    if let Some(&value) = k.get(b) && value != 0 && value != -1 {
                        *guard = Guard::Proven(Proof::ConstantDivisor { value });
                    }
                }
                Inst::If { then, other, .. } => { walk(then, k); walk(other, k); }
                Inst::Each { body, .. } | Inst::Fold { body, .. } => walk(body, k),
                _ => {}
            }
        }
    }
    for f in &mut module.funcs {
        let mut k = HashMap::new();
        constants(&f.body, &mut k);
        walk(&mut f.body, &k);
    }
}
