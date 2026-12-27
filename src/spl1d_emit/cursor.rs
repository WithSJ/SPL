//! Refinement D: positions in text are found from the last one used in a loop.
//!
//! SPL counts text in Unicode scalars, so finding position `i` means walking
//! the UTF-8 bytes. A loop that reads `text.at s it` for each position would
//! walk from the start every time. Texts never change, so the loop keeps a
//! cursor per text local: the last position with its byte offset, and the
//! length once asked for. The next read walks from the nearest known place.
use super::*;
use crate::spl8_opt::operands;

/// Appended to programs that use a cursor.
pub(super) const RUNTIME:&str=r#"struct SplCursor{at:std::cell::Cell<(usize,usize)>,len:std::cell::Cell<Option<i64>>}
impl SplCursor{
    fn new()->Self{Self{at:std::cell::Cell::new((0,0)),len:std::cell::Cell::new(None)}}
    fn seek(&self,s:&str,i:usize)->Option<usize>{
        let (mut n,mut b)=self.at.get();
        if i<n&&i<n-i{(n,b)=(0,0)}
        while n<i{let Some(c)=s.get(b..).and_then(|t|t.chars().next()) else{break};b+=c.len_utf8();n+=1}
        while n>i{let Some(c)=s.get(..b).and_then(|t|t.chars().next_back()) else{break};b-=c.len_utf8();n-=1}
        self.at.set((n,b));
        (n==i).then_some(b)
    }
    fn len(&self,s:&str)->i64{
        self.len.get().unwrap_or_else(||{let n=s.chars().count() as i64;self.len.set(Some(n));n})
    }
    fn at(&self,s:&str,i:i64)->Result<i64,SplError>{
        let b=usize::try_from(i).ok().and_then(|i|self.seek(s,i));
        b.and_then(|b|s.get(b..)?.chars().next()).map(|c|i64::from(u32::from(c))).ok_or(SplError::Index)
    }
    fn slice(&self,s:&str,start:i64,count:i64)->Result<String,SplError>{
        let start=usize::try_from(start).map_err(|_|SplError::Index)?;
        let count=usize::try_from(count).map_err(|_|SplError::Index)?;
        let lo=self.seek(s,start).ok_or(SplError::Index)?;
        let hi=start.checked_add(count).and_then(|end|self.seek(s,end)).ok_or(SplError::Index)?;
        s.get(lo..hi).map(str::to_owned).ok_or(SplError::Index)
    }
}
"#;

/// Operands a loop evaluates once per step.
fn repeated(n:&CheckedExpr)->&[CheckedExpr]{
    match &n.kind{
        CheckedKind::Iterate{args,..}|CheckedKind::VecFind{args,..}=>&args[args.len()-1..],
        CheckedKind::ControlLoop{args,..}=>&args[2..],
        _=>&[],
    }
}
/// Text locals that `n` indexes, and the locals bound within `n`.
fn scan(n:&CheckedExpr,indexed:&mut Vec<LocalId>,bound:&mut Vec<LocalId>){
    use CheckedKind::*;
    match &n.kind{
        TextApply{op:TextOp::At|TextOp::Slice|TextOp::Len,args}=>if let Local(id)=args[0].kind&&!indexed.contains(&id){indexed.push(id)},
        Iterate{item,acc,..}=>{bound.push(*item);bound.extend(acc)}
        VecFind{item,..}=>bound.push(*item),
        ControlLoop{item,acc,..}=>{bound.extend(item);bound.push(*acc)}
        AdtMatch{item,error,..}=>{bound.push(*item);bound.extend(error)}
        Let{local,..}=>bound.push(*local),
        _=>{}
    }
    for x in operands(n){scan(x,indexed,bound)}
}

impl Emit<'_>{
    /// The cursors to declare around `n`, and the context that uses them.
    /// `n` is a loop, or an operation such as `sum` fused with its loop.
    pub(super) fn cursor_scope(&self,n:&CheckedExpr)->Option<(String,Self)>{
        let moves=self.moves?;
        let one=match &n.kind{CheckedKind::Apply{args,..} if repeated(n).is_empty()=>args.first()?,_=>n};
        let (mut indexed,mut bound)=(Vec::new(),Vec::new());
        for x in repeated(one){scan(x,&mut indexed,&mut bound)}
        // The loop's own accumulator changes on every step, its item too.
        match &one.kind{
            CheckedKind::Iterate{item,acc,..}=>{bound.push(*item);bound.extend(acc)}
            CheckedKind::VecFind{item,..}=>bound.push(*item),
            CheckedKind::ControlLoop{item,acc,..}=>{bound.extend(item);bound.push(*acc)}
            _=>{}
        }
        indexed.retain(|id|!bound.contains(id)&&!self.cursors.contains(id));
        if indexed.is_empty(){return None}
        moves.cursors.set(true);
        let open=indexed.iter().map(|id|format!("let c_{id}=SplCursor::new();")).collect();
        let mut cx=self.clone();cx.cursors.extend(indexed);
        Some((open,cx))
    }
    /// The cursor of the text local `n`, where one is in scope.
    pub(super) fn cursor(&self,n:&CheckedExpr)->Option<String>{
        match n.kind{CheckedKind::Local(id) if self.cursors.contains(&id)=>Some(format!("c_{id}")),_=>None}
    }
}
