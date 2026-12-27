//! `map` and `keep` on several threads.
//!
//! SPL has no side effects, so the items of a list can be worked on in any order.
//! Only bodies with a loop, their own or in a function they call, are candidates;
//! the runtime measures the first items and starts threads when the rest takes
//! long enough. Traps keep their order: see src/spl_parallel_runtime.rs.
use super::*;
use crate::spl8_opt::operands;

/// Appended to programs with a candidate.
pub(super) const RUNTIME:&str=include_str!("../spl_parallel_runtime.rs");
/// With recursion, a worker starts at the depth its list was made at, and has the
/// stack of the main thread.
pub(super) const DEEP:&str="const SPL_WORKER_STACK:usize=1<<30;\nfn spl_depth()->u32{SPL_DEPTH.with(|d|d.get())}\nfn spl_start_at(depth:u32){SPL_DEPTH.with(|d|d.set(depth))}\n";
pub(super) const FLAT:&str="const SPL_WORKER_STACK:usize=8<<20;\nfn spl_depth()->u32{0}\nfn spl_start_at(_:u32){}\n";

/// For each function, whether running it can take long: a loop or recursion.
pub(super) fn slow_functions(module:&CheckedModule)->Vec<bool>{
    let mut slow:Vec<bool>=module.funcs.iter().map(|f|module.recursive.contains(&f.name)).collect();
    // Until nothing changes: a caller of a slow function is slow.
    while let Some(i)=(0..slow.len()).find(|i|!slow[*i]&&is_slow(&module.funcs[*i].body,&slow)){slow[i]=true}
    slow
}
fn is_slow(n:&CheckedExpr,slow:&[bool])->bool{
    use CheckedKind::*;
    match &n.kind{
        Iterate{..}|VecFind{..}|ControlLoop{..}=>true,
        Call{func,..} if slow[*func]=>true,
        _=>operands(n).iter().any(|x|is_slow(x,slow)),
    }
}

impl Emit<'_>{
    /// `map` or `keep` with a slow body, alone or directly in `sum` or `len`.
    pub(super) fn parallel(&self,n:&CheckedExpr)->Option<String>{
        use CheckedKind::*;
        let moves=self.moves?;
        let (consumer,list)=match &n.kind{Apply{op:op@(Op::Sum|Op::Len),args}=>(Some(*op),&args[0]),_=>(None,n)};
        let Iterate{op:op@(Op::Map|Op::Keep),item,args,..}=&list.kind else{return None};
        if !is_slow(&args[1],&moves.slow){return None}
        moves.parallel.set(true);
        let counted=consumer==Some(Op::Len);
        // Cursors are not shared between threads: every part of the list has its own.
        let mut own=self.clone();own.cursors.clear();
        let (cursors,own)=own.cursor_scope(list).unwrap_or((String::new(),own));
        let borrowed=self.borrow_item(&args[0]);
        let cx=own.item_scope(*item,borrowed).unwrap_or(own);
        let each=if borrowed{""}else if owned_seq(&args[0].ty){".cloned()"}else{".copied()"};
        let (x,body)=(local(*item),cx.expr(&args[1],false));
        let (made,step)=match op{
            _ if counted&&*op==Op::Keep=>("()".to_owned(),format!("if {body}{{out.push(())}}")),
            Op::Keep=>(element(&list.ty),format!("if {body}{{out.push({})}}",if owned_seq(&args[0].ty){format!("{x}.clone()")}else{x.clone()})),
            _=>(element(&list.ty),format!("out.push({body})")),
        };
        let results=format!("{{static PLACE:SplPlace=SplPlace::new();spl_parallel(&PLACE,{},|items:&[{}],out:&mut Vec<{made}>|{{{cursors}for {x} in items.iter(){each}{{{step}}}}})}}",
            self.expr(&args[0],true),element(&args[0].ty));
        Some(match consumer{
            Some(Op::Sum)=>format!("({results}).iter().copied().fold(0i64,|s,x|s.checked_add(x).unwrap_or_else(||{}))",self.trap(n,"overflow")),
            Some(_)=>format!("(({results}).len() as i64)"),
            None=>results,
        })
    }
}
/// The Rust type of the items of list type `t`.
fn element(t:&Type)->String{
    let list=rtype(t,false);
    list.strip_prefix("Vec<").and_then(|t|t.strip_suffix('>')).expect("a list type").to_owned()
}
