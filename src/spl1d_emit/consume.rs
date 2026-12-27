//! Refinement D: build a loop's next state by consuming the old one.
//!
//! A loop accumulator is an owned local that nothing reads after the body has
//! produced the next state. Where the body derives that state from the
//! accumulator (append, concatenate, replace an element or field, insert into a
//! dictionary), the old value can therefore be moved and changed in place
//! instead of copied. `consumes` proves this over the checked AST and `consumed`
//! emits it, through `if`, `let`, matches and calls to helper functions.
//!
//! Two rules keep SPL semantics:
//! - operands and checks run in source order, so the first trap is the same;
//! - operands that read the accumulator finish, as owned values, before it moves.
use super::*;
use crate::spl8_opt::{operands,reads};
use std::cell::{Cell,RefCell};
use std::collections::BTreeSet;

/// Facts about helper functions, shared by all bodies of one module.
pub(super) struct Moves{
    /// Parameter each function can consume; None until asked for. While a
    /// function is asked about, its recursive calls count as consuming none.
    params:RefCell<Vec<Option<Option<usize>>>>,
    /// Functions whose consuming variant `c_f_NAME` is called.
    used:RefCell<BTreeSet<usize>>,
    /// Whether any loop declares a text cursor.
    pub(super) cursors:Cell<bool>,
    /// Functions with loops, and whether any list may be spread over threads.
    pub(super) slow:Vec<bool>,
    pub(super) parallel:Cell<bool>,
}
impl Moves{
    pub(super) fn new(module:&CheckedModule)->Self{
        Self{params:RefCell::new(vec![None;module.funcs.len()]),used:RefCell::new(BTreeSet::new()),cursors:Cell::new(false),
            slow:super::parallel::slow_functions(module),parallel:Cell::new(false)}
    }
    /// The next function whose variant is needed but not yet `done`.
    pub(super) fn pending(&self,done:&BTreeSet<usize>)->Option<usize>{
        self.used.borrow().difference(done).next().copied()
    }
}

/// The value an update starts from: `acc` in `vec.push acc x`.
fn receiver(n:&CheckedExpr)->Option<&CheckedExpr>{
    use CheckedKind::*;
    match &n.kind{
        Apply{op:Op::Put,args}|VecApply{op:VecOp::Push|VecOp::Concat,args}|TextApply{op:TextOp::Concat,args}
        |DictApply{op:DictOp::Set|DictOp::SetIfRoom,args}|RecordApply{op:RecordOp::With{..},args}=>Some(&args[0]),
        _=>None,
    }
}
/// `put vec.push acc a i b` is root `acc` and the updates [push a, put i b].
fn chain(n:&CheckedExpr)->(&CheckedExpr,Vec<&CheckedExpr>){
    let mut updates=Vec::new();let mut root=n;
    while let Some(inner)=receiver(root){updates.push(root);root=inner}
    updates.reverse();
    (root,updates)
}
/// Operands of an update other than its receiver.
fn rest(update:&CheckedExpr)->&[CheckedExpr]{&operands(update)[1..]}
/// The texts of nested `text.concat`, left to right.
fn pieces<'a>(n:&'a CheckedExpr,out:&mut Vec<&'a CheckedExpr>){
    if let CheckedKind::TextApply{op:TextOp::Concat,args}=&n.kind{pieces(&args[0],out);pieces(&args[1],out)}else{out.push(n)}
}
/// Is `n` the field `field` of the local `acc`, a record of type `record`?
fn is_field(n:&CheckedExpr,acc:LocalId,field:usize,record:&Type)->bool{
    matches!(&n.kind,CheckedKind::RecordApply{op:RecordOp::Get{field:f,..},args} if *f==field&&is_local(&args[0],acc)&&args[0].ty==*record)
}
/// The texts appended when `value` is `text.concat FIELD ...` of the accumulator's own field.
fn appended<'a>(value:&'a CheckedExpr,acc:LocalId,field:usize,record:&Type)->Option<Vec<&'a CheckedExpr>>{
    let mut all=Vec::new();pieces(value,&mut all);
    (all.len()>1&&is_field(all[0],acc,field,record)).then(||all.split_off(1))
}

/// The updates (push, concat, put) applied to the accumulator's own list
/// field when `value` is such a chain: `vec.push R.f acc x`.
fn list_updates<'a>(value:&'a CheckedExpr,acc:LocalId,field:usize,record:&Type)->Option<Vec<&'a CheckedExpr>>{
    if !is_seq(&value.ty){return None}
    let (root,updates)=chain(value);
    (!updates.is_empty()&&is_field(root,acc,field,record)&&updates.iter().all(|u|!matches!(u.kind,CheckedKind::TextApply{..}|CheckedKind::DictApply{..}|CheckedKind::RecordApply{..}))).then_some(updates)
}

/// The one `dict.set` (or `set_if_room`) of the accumulator's own dictionary
/// field when `value` is `dict.set R.f acc k v`.
fn dict_update<'a>(value:&'a CheckedExpr,acc:LocalId,field:usize,record:&Type)->Option<&'a CheckedExpr>{
    matches!(&value.kind,CheckedKind::DictApply{op:DictOp::Set|DictOp::SetIfRoom,args} if is_field(&args[0],acc,field,record)).then_some(value)
}

/// Does `n` read field `field` of the record `acc`, or `acc` as a whole?
fn reads_field(n:&CheckedExpr,acc:LocalId,field:usize,record:&Type)->bool{
    if let CheckedKind::RecordApply{op:RecordOp::Get{field:f,..},args}=&n.kind{
        if is_local(&args[0],acc)&&args[0].ty==*record{return *f==field}
    }
    matches!(n.kind,CheckedKind::Local(x) if x==acc)||operands(n).iter().any(|x|reads_field(x,acc,field,record))
}
/// Is `value` an `if` (perhaps nested) whose every branch is the
/// accumulator's own list or text field, or that list grown by push, concat
/// or put, with nothing else reading that field? `vec.push R.f acc x` under
/// a condition, else `R.f acc`.
fn branched(value:&CheckedExpr,acc:LocalId,field:usize,record:&Type)->bool{
    fn leaves(v:&CheckedExpr,acc:LocalId,field:usize,record:&Type)->bool{
        match &v.kind{
            CheckedKind::Apply{op:Op::If,args}=>!reads_field(&args[0],acc,field,record)&&leaves(&args[1],acc,field,record)&&leaves(&args[2],acc,field,record),
            _=>is_field(v,acc,field,record)||list_updates(v,acc,field,record).is_some_and(|u|u.iter().all(|u|rest(u).iter().all(|x|!reads_field(x,acc,field,record)))),
        }
    }
    (is_seq(&value.ty)||value.ty==Type::Text)&&matches!(&value.kind,CheckedKind::Apply{op:Op::If,..})&&leaves(value,acc,field,record)
}
/// `branched` for field `i` of `args`, with no other field value reading it.
fn branched_field(args:&[CheckedExpr],i:usize,acc:LocalId,record:&Type)->bool{
    branched(&args[i],acc,i,record)&&args.iter().enumerate().all(|(j,x)|j==i||!reads_field(x,acc,i,record))
}

impl Emit<'_>{
    pub(super) fn movable(&self,t:&Type)->bool{is_seq(t)||self.needs_owned_clone(t)}

    /// Can `consumed` reuse the owned local `acc` somewhere in `n`?
    pub(super) fn consumes(&self,n:&CheckedExpr,acc:LocalId)->bool{
        use CheckedKind::*;
        match &n.kind{
            Local(id)=>*id==acc,
            Apply{op:Op::If,args}|AdtMatch{args,..}=>self.consumes(&args[1],acc)||self.consumes(&args[2],acc),
            // The value of a `let` may consume `acc` when the body never reads it.
            Let{local:id,args}=>self.consumes(&args[1],acc)||self.moves_into_let(*id,args,acc),
            Call{func,args}=>self.consumed_argument(*func,args,acc).is_some(),
            // A nested loop may start from `acc` (or a value made from it)
            // when nothing else in the loop reads `acc` (benchmark 3, 1).
            Iterate{op:Op::Fold,args,..}=>self.seeded(args,1,acc),
            ControlLoop{args,..}=>self.seeded(args,1,acc),
            RecordApply{op:RecordOp::New{..},args}=>args.iter().enumerate().any(|(i,x)|
                x.ty==Type::Text&&(is_field(x,acc,i,&n.ty)||appended(x,acc,i,&n.ty).is_some())
                ||list_updates(x,acc,i,&n.ty).is_some()||dict_update(x,acc,i,&n.ty).is_some()
                ||branched_field(args,i,acc,&n.ty)),
            _ if receiver(n).is_some()=>{
                let (root,updates)=chain(n);
                let later=|from:usize|updates[from..].iter().any(|u|rest(u).iter().any(|x|reads(x,acc)));
                // A dictionary update can trap only while storing, so operands
                // of later updates cannot be evaluated ahead of earlier ones.
                if is_local(root,acc){!(is_dict(&n.ty)&&later(1))}else{self.consumes(root,acc)&&!later(0)}
            }
            _=>false,
        }
    }
    /// Does the seed `args[seed]` consume `acc`, with no other operand reading it?
    fn seeded(&self,args:&[CheckedExpr],seed:usize,acc:LocalId)->bool{
        self.movable(&args[seed].ty)&&self.consumes(&args[seed],acc)&&args.iter().enumerate().all(|(i,x)|i==seed||!reads(x,acc))
    }
    fn moves_into_let(&self,_id:LocalId,args:&[CheckedExpr],acc:LocalId)->bool{
        self.movable(&args[0].ty)&&self.consumes(&args[0],acc)&&!reads(&args[1],acc)
    }
    /// `{let id=VALUE;BODY}` where VALUE is owned; BODY reuses `id` when it can.
    pub(super) fn owned_let(&self,id:LocalId,value:String,body:&CheckedExpr)->String{
        let body=if self.movable(&body.ty)&&self.consumes(body,id){self.consumed(body,id)}else{self.expr(body,false)};
        format!("{{let {}={value};{body}}}",local(id))
    }
    /// Note each place where a loop step builds its next state from a copy of
    /// the whole accumulator `acc` (benchmark 3, problem 1).
    pub(super) fn note_copies(&self,n:&CheckedExpr,acc:LocalId){
        use CheckedKind::*;
        match &n.kind{
            Apply{op:Op::If,args}|AdtMatch{args,..}=>{self.note_copies(&args[1],acc);self.note_copies(&args[2],acc)}
            Let{local:id,args} if !self.moves_into_let(*id,args,acc)=>self.note_copies(&args[1],acc),
            // The binding takes over the state; the body must reuse it in turn.
            Let{local:id,args}=>self.note_copies(&args[1],*id),
            _=>{
                let updates=match &n.kind{
                    // A helper that could change its argument in place, but here gets a copy.
                    Call{func,..}=>self.consumed_param(*func).is_some(),
                    Iterate{op:Op::Fold,..}|ControlLoop{..}|Let{..}=>true,
                    _=>receiver(n).is_some(),
                };
                if !updates||!self.movable(&n.ty)||!reads(n,acc)||self.consumes(n,acc){return}
                let what=match &n.ty{Type::Dict(_)=>"dictionary",Type::Record{..}=>"record",Type::Text=>"text",_=>"list"};
                let (file,line,col)=self.place(n);
                let file=match (file,self.source_map){(Some(i),Some(map)) if i<map.len()=>map[i].1.clone(),_=>"<input>".to_owned()};
                super::copy_note(format!("{file}:{line}:{col}: this loop step copies the whole {what} it updates, every time; update the accumulator itself, and read it nowhere after the update"));
            }
        }
    }
    /// The parameter that `func` can consume, if any.
    fn consumed_param(&self,func:usize)->Option<usize>{
        let moves=self.moves?;
        let known=moves.params.borrow()[func];
        known.unwrap_or_else(||{
            let f=&self.module.funcs[func];
            moves.params.borrow_mut()[func]=Some(None);
            let found=f.params.iter().position(|p|self.movable(&p.ty)&&self.consumes(&f.body,p.id));
            moves.params.borrow_mut()[func]=Some(found);
            found
        })
    }
    fn consumed_argument(&self,func:usize,args:&[CheckedExpr],acc:LocalId)->Option<usize>{
        let slot=self.consumed_param(func)?;
        let others=args.iter().enumerate().any(|(i,x)|i!=slot&&reads(x,acc));
        (is_local(&args[slot],acc)||self.consumes(&args[slot],acc)&&!others).then_some(slot)
    }

    /// `n` as an owned value, moving `acc` where `consumes` allows it.
    pub(super) fn consumed(&self,n:&CheckedExpr,acc:LocalId)->String{
        use CheckedKind::*;
        if !self.movable(&n.ty)||!self.consumes(n,acc){return self.expr(n,false)}
        match &n.kind{
            Local(_)=>local(acc),
            Apply{op:Op::If,args}=>format!("(if {} {{{}}} else {{{}}})",self.expr(&args[0],false),self.consumed(&args[1],acc),self.consumed(&args[2],acc)),
            Let{local:id,args} if !self.consumes(&args[1],acc)=>self.owned_let(*id,self.consumed(&args[0],acc),&args[1]),
            Let{local:id,args}=>format!("{{let {}={};{}}}",local(*id),self.expr(&args[0],false),self.consumed(&args[1],acc)),
            Iterate{op,item,acc:inner,args}=>self.iterator(n,*op,*item,*inner,args,Some(self.consumed(&args[1],acc))),
            ControlLoop{op,item,acc:inner,args}=>self.control_loop(n,*op,*item,*inner,args,Some(self.consumed(&args[1],acc))),
            AdtMatch{op,item,error,args}=>self.matched(*op,*item,*error,args,Some(acc)),
            Call{func,args}=>self.consuming_call(*func,args,acc),
            RecordApply{op:RecordOp::New{..},args}=>self.record_state(&n.ty,&local(acc),args.iter().enumerate().filter(|(i,x)|!is_field(x,acc,*i,&n.ty)).collect(),Some(acc)),
            _=>{
                let (root,updates)=chain(n);
                let direct=is_local(root,acc);
                let start=if direct{local(acc)}else{self.consumed(root,acc)};
                match &n.ty{
                    Type::Text=>self.text_state(&start,&updates,direct.then_some(acc)),
                    Type::Dict(_)=>self.dict_state(&start,&updates,direct),
                    Type::Record{..}=>self.record_state(&n.ty,&start,updates.iter().map(|u|{
                        let RecordApply{op:RecordOp::With{field,..},args}=&u.kind else{unreachable!("record update")};
                        (*field,&args[1])
                    }).collect(),direct.then_some(acc)),
                    _=>self.vec_updates(&start,&updates,direct),
                }
            }
        }
    }

    /// A `branched` value, with the field read as the owned `taken`.
    fn branch_value(&self,v:&CheckedExpr,acc:LocalId,field:usize,record:&Type,taken:&str)->String{
        match &v.kind{
            CheckedKind::Apply{op:Op::If,args}=>format!("(if {} {{{}}} else {{{}}})",self.expr(&args[0],false),self.branch_value(&args[1],acc,field,record,taken),self.branch_value(&args[2],acc,field,record,taken)),
            _ if is_field(v,acc,field,record)=>taken.to_owned(),
            _=>self.vec_updates(taken,&list_updates(v,acc,field,record).expect("branched leaf"),false),
        }
    }
    fn append(&self,target:&str,piece:&CheckedExpr)->String{
        if let CheckedKind::Text(s)=&piece.kind{format!("{target}.push_str({s:?});")}else{format!("{target}.push_str({});",self.text_ref(piece))}
    }
    /// Append to `start`. With `acc`, `start` is that local and pieces may read it.
    fn text_state(&self,start:&str,updates:&[&CheckedExpr],acc:Option<LocalId>)->String{
        let mut all=Vec::new();
        for u in updates{pieces(&rest(u)[0],&mut all)}
        // Everything up to the last read of the old text is evaluated first.
        let early=acc.and_then(|acc|all.iter().rposition(|p|reads(p,acc))).map_or(0,|i|i+1);
        let mut s="{".to_owned();
        for (i,p) in all[..early].iter().enumerate(){write!(s,"let s{i}={};",self.expr(p,false)).expect("string formatting")}
        write!(s,"let mut out={start};").expect("string formatting");
        for i in 0..early{write!(s,"out.push_str(&s{i});").expect("string formatting")}
        for p in &all[early..]{s.push_str(&self.append("out",p))}
        s+"out}"
    }
    fn dict_state(&self,start:&str,updates:&[&CheckedExpr],direct:bool)->String{
        let mut s="{".to_owned();
        for (i,u) in updates.iter().enumerate(){
            let CheckedKind::DictApply{op,args}=&u.kind else{unreachable!("dictionary update")};
            let entry=format!("let key:&str={};let val={};",self.text_ref(&args[1]),self.expr(&args[2],false));
            // Only the first entry may read the old dictionary: see `consumes`.
            let map=if i==0{format!("let mut out={start};")}else{String::new()};
            if direct{write!(s,"{entry}{map}")}else{write!(s,"{map}{entry}")}.expect("string formatting");
            if *op==DictOp::Set{write!(s,"if !out.set(key,val){{{};}}",self.trap(u,"limit")).expect("string formatting")}else{s.push_str("out.set(key,val);")}
        }
        s+"out}"
    }
    /// Replace fields of `start`. With `acc`, `start` is that local, the values
    /// may read it, and text appended to its own field reuses that text.
    fn record_state(&self,record:&Type,start:&str,fields:Vec<(usize,&CheckedExpr)>,acc:Option<LocalId>)->String{
        let mut before="{".to_owned();let mut after=String::new();
        let source=format!("let mut out={start};");
        if acc.is_none(){before.push_str(&source)}
        for (k,(field,value)) in fields.iter().enumerate(){
            let once=fields.iter().filter(|(f,_)|f==field).count()==1;
            if let Some(updates)=acc.filter(|_|once).and_then(|acc|list_updates(value,acc,*field,record)){
                // A list field grown from its own old value: operands and
                // checks run first against the old list, then it moves.
                let (b,a)=self.vec_update_parts(&updates,&format!("k{k}_"),&format!("out.f{field}"),false);
                write!(before,"let mut k{k}_n=({start}).f{field}.len();{b}").expect("string formatting");
                after.push_str(&a);
            }else if let Some((u,acc))=acc.filter(|_|once).and_then(|acc|dict_update(value,acc,*field,record).map(|u|(u,acc))){
                // A dictionary field set from its own old value: the key, the
                // value and the room check run first, then the dictionary moves.
                let CheckedKind::DictApply{op,args}=&u.kind else{unreachable!("dictionary update")};
                let key=if reads(&args[1],acc){format!("({}).to_owned()",self.text_ref(&args[1]))}else{self.text_ref(&args[1]).to_string()};
                write!(before,"let dk{k}={key};let dv{k}={};",self.expr(&args[2],false)).expect("string formatting");
                if *op==DictOp::Set{write!(before,"if !({start}).f{field}.room(&dk{k}){{{};}}",self.trap(u,"limit")).expect("string formatting")}
                write!(after,"out.f{field}.set(&dk{k},dv{k});").expect("string formatting");
            }else if let Some(acc)=acc.filter(|&acc|once&&branched(value,acc,*field,record)&&fields.iter().all(|(f,x)|f==field||!reads_field(x,acc,*field,record))){
                // A field kept or grown under a condition: take it out of the
                // old state first, so each branch moves it.
                let a=local(acc);
                write!(before,"let mut {a}={a};let mut t{k}=std::mem::take(&mut {a}.f{field});let r{k}={};",self.branch_value(value,acc,*field,record,&format!("t{k}"))).expect("string formatting");
                write!(after,"out.f{field}=r{k};").expect("string formatting");
            }else if let Some(texts)=acc.filter(|_|once).and_then(|acc|appended(value,acc,*field,record)){
                for (j,p) in texts.iter().enumerate(){
                    write!(before,"let s{k}_{j}={};",self.expr(p,false)).expect("string formatting");
                    write!(after,"out.f{field}.push_str(&s{k}_{j});").expect("string formatting");
                }
            }else{
                write!(before,"let r{k}={};",self.expr(value,false)).expect("string formatting");
                write!(after,"out.f{field}=r{k};").expect("string formatting");
            }
        }
        if acc.is_some(){before.push_str(&source)}
        before+&after+"out}"
    }
    /// Apply push, concat and put to the owned vector `start`. `direct` means
    /// it is the accumulator itself: every operand and check runs against the
    /// old vector and a running length `n`, and only then is it moved.
    pub(super) fn vec_updates(&self,start:&str,updates:&[&CheckedExpr],direct:bool)->String{
        let (before,after)=self.vec_update_parts(updates,"","out",direct);
        if direct{format!("{{let mut n={start}.len();{before}let mut out={start};{after}out}}")}
        else{format!("{{let mut out={start};let mut n=out.len();{before}{after}out}}")}
    }
    /// The operand code (`before`, against a running length `{p}n`) and the
    /// changes to `target` (`after`) for a chain of vector updates. Names are
    /// prefixed with `p` so several chains can share one block.
    fn vec_update_parts(&self,updates:&[&CheckedExpr],p:&str,target:&str,direct:bool)->(String,String){
        let n=format!("{p}n");
        let mut before=String::new();let mut after=String::new();
        for (k,u) in updates.iter().enumerate(){
            match &u.kind{
                CheckedKind::VecApply{op:VecOp::Push,args}=>{
                    write!(before,"let {p}x{k}={};if {n}>=SPL_VEC_LIMIT{{{};}}{n}+=1;",self.expr(&args[1],false),self.trap(u,"limit")).expect("string formatting");
                    write!(after,"{target}.push({p}x{k});").expect("string formatting");
                }
                CheckedKind::VecApply{op:VecOp::Concat,args}=>{
                    let (value,add)=match &args[1].kind{
                        // Unlike a vector literal, an array needs no allocation.
                        // Long literals stay off the stack.
                        CheckedKind::Seq(xs) if (1..=16).contains(&xs.len())=>(format!("[{}]",xs.iter().map(|x|self.expr(x,false)).collect::<Vec<_>>().join(",")),"extend"),
                        CheckedKind::Local(id) if !direct||!is_local(chain(u).0,*id)=>(self.expr(&args[1],true),"extend_from_slice"),
                        _=>(self.expr(&args[1],false),"extend"),
                    };
                    write!(before,"let {p}x{k}={value};{n}+={p}x{k}.len();if {n}>SPL_VEC_LIMIT{{{};}}",self.trap(u,"limit")).expect("string formatting");
                    write!(after,"{target}.{add}({p}x{k});").expect("string formatting");
                }
                CheckedKind::Apply{op:Op::Put,args}=>{
                    write!(before,"let {p}i{k}={};let {p}x{k}={};let {p}i{k}=usize::try_from({p}i{k}).ok().filter(|i|*i<{n}).unwrap_or_else(||{});",self.expr(&args[1],false),self.expr(&args[2],false),self.trap(u,"index")).expect("string formatting");
                    write!(after,"{target}[{p}i{k}]={p}x{k};").expect("string formatting");
                }
                _=>unreachable!("vector update"),
            }
        }
        (before,after)
    }
    /// Updates of a temporary change it in place, and several updates of a
    /// local copy it once. One update of a local keeps the ordinary code, which
    /// allocates the exact result size.
    pub(super) fn fresh_vec(&self,n:&CheckedExpr)->Option<String>{
        self.moves?;
        let (root,updates)=chain(n);
        if updates.len()<2&&matches!(root.kind,CheckedKind::Local(_)){return None}
        Some(self.vec_updates(&self.expr(root,false),&updates,false))
    }

    /// Call the consuming variant of `func`. The other arguments are evaluated
    /// in order into locals first; those that read `acc` as owned values.
    fn consuming_call(&self,func:usize,args:&[CheckedExpr],acc:LocalId)->String{
        let slot=self.consumed_argument(func,args,acc).expect("checked consuming call");
        let f=&self.module.funcs[func];
        self.moves.expect("refinement D").used.borrow_mut().insert(func);
        let mut s="{".to_owned();let mut values=Vec::new();
        for (i,(a,p)) in args.iter().zip(&f.params).enumerate(){
            if i==slot{
                if is_local(a,acc){values.push(local(acc))}else{
                    write!(s,"let a{i}={};",self.consumed(a,acc)).expect("string formatting");
                    values.push(format!("a{i}"));
                }
                continue
            }
            let own=reads(a,acc);
            let (value,pass)=if own&&self.movable(&p.ty)&&!matches!(p.ty,Type::Option(_)|Type::Result(_)){
                (self.expr(a,false),if p.ty==Type::Text{format!("a{i}.as_str()")}else if is_seq(&p.ty){format!("&a{i}[..]")}else{format!("&a{i}")})
            }else if p.ty==Type::Text{(self.text_ref(a),format!("a{i}"))}
            else if noncopy_record(self.module,&p.ty){(self.record_ref(a),format!("a{i}"))}
            else if is_dict(&p.ty){(self.dict_ref(a),format!("a{i}"))}
            else{(self.expr(a,is_seq(&p.ty)),format!("a{i}"))};
            write!(s,"let a{i}={value};").expect("string formatting");
            values.push(pass);
        }
        format!("{s}c_f_{}({})}}",f.name,values.join(","))
    }
    /// The variant of `func` that takes its consumed parameter by value.
    pub(super) fn consuming_function(&self,func:usize)->String{
        let f=&self.module.funcs[func];
        let slot=self.consumed_param(func).expect("checked consuming function");
        let own=f.params[slot].id;
        let ids=|keep:&dyn Fn(&Type)->bool|f.params.iter().filter(|p|p.id!=own&&keep(&p.ty)).map(|p|p.id).collect::<Vec<_>>();
        let mut last_uses=Vec::new();crate::spl8_opt::last_use_keeps(&f.body,&mut last_uses);
        let cx=Self{borrowed_items:Vec::new(),cursors:Vec::new(),last_uses,borrowed_params:ids(&|t|*t==Type::Text),
            borrowed_record_params:ids(&|t|noncopy_record(self.module,t)),dict_params:ids(&is_dict),..*self};
        let params=f.params.iter().map(|p|format!("{}:{}",local(p.id),
            if p.id==own{rtype(&p.ty,false)}
            else if p.ty==Type::Text{"&str".into()}
            else if noncopy_record(self.module,&p.ty){format!("&{}",rtype(&p.ty,false))}
            else{rtype(&p.ty,true)})).collect::<Vec<_>>().join(",");
        format!("fn c_f_{}({params})->{}{{{}{}}}\n",f.name,rtype(&f.ret,false),cx.depth_guard(f),cx.consumed(&f.body,own))
    }

    /// A match whose arms may consume `acc`. A local with an owned payload is
    /// matched by reference, so only an escaping payload is copied.
    pub(super) fn matched(&self,op:AdtOp,item:LocalId,error:Option<LocalId>,args:&[CheckedExpr],acc:Option<LocalId>)->String{
        let lent=match args[0].kind{
            CheckedKind::Local(id) if Some(id)!=acc&&self.needs_owned_clone(&args[0].ty)=>Some(id),
            _=>None,
        };
        let payload=match &args[0].ty{Type::Option(t)|Type::Result(t)=>t.as_ref(),_=>unreachable!("checked match")};
        // Vector locals are used through slices, so &Vec<T> needs no marking.
        let scoped=self.item_scope(item,lent.is_some()&&!is_seq(payload));
        let yes=scoped.as_ref().unwrap_or(self);
        let arm=|cx:&Self,n:&CheckedExpr|match acc{Some(acc)=>cx.consumed(n,acc),None=>cx.expr(n,false)};
        let (yes,no)=(arm(yes,&args[1]),arm(self,&args[2]));
        let value=lent.map_or_else(||self.expr(&args[0],false),|id|format!("&{}",local(id)));
        let bind=local(item);
        // The statement ends every borrow the matched expression took.
        match op{
            AdtOp::OptMatch=>format!("{{let value={value};match value{{Some({bind})=>{{{yes}}},None=>{{{no}}}}}}}"),
            AdtOp::ResMatch=>{
                let error=local(error.expect("checked error branch binding"));
                let copy=if lent.is_some(){format!("let {error}=*{error};")}else{String::new()};
                format!("{{let value={value};match value{{Ok({bind})=>{{{yes}}},Err({error})=>{{{copy}{no}}}}}}}")
            }
            _=>unreachable!("checked match"),
        }
    }

    /// `at XS I` over texts, records or lists, as a borrowed element of the
    /// local XS, or of an element of it: `at at grid y x`.
    pub(super) fn element_ref(&self,n:&CheckedExpr)->Option<String>{
        self.moves?;
        let CheckedKind::Apply{op:Op::At,args}=&n.kind else{return None};
        if !owned_seq(&args[0].ty){return None}
        let (open,xs,close)=match args[0].kind{
            CheckedKind::Local(xs)=>(String::new(),local(xs),""),
            _=>(format!("{{let row={};",self.element_ref(&args[0])?),"row".to_owned(),"}"),
        };
        Some(format!("{open}usize::try_from({}).ok().and_then(|i|{xs}.get(i)).unwrap_or_else(||{}){close}",self.expr(&args[1],false),self.trap(n,"index")))
    }
    /// A field of such an element: the element and the field's index.
    pub(super) fn element_field(&self,n:&CheckedExpr)->Option<(String,usize)>{
        let CheckedKind::RecordApply{op:RecordOp::Get{field,..},args}=&n.kind else{return None};
        Some((self.element_ref(&args[0])?,*field))
    }
}
