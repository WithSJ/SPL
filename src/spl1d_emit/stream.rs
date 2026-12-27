//! Refinement D: loops over `text.split TEXT "c"` read the parts straight from
//! the text instead of building a list of copies first (benchmark round 2,
//! 4.2). The parts are lent as &str, so a part is copied only where the body
//! keeps it. A `keep` with a predicate that cannot trap may sit between the
//! split and the loop.
//!
//! The split's own `limit` check runs first, by counting the separators, so
//! traps come in the same order as before: the split's, then each body's.
use super::*;

/// Can evaluating `n` never trap? Only a few reads and comparisons qualify.
fn cannot_trap(n:&CheckedExpr)->bool{
    use CheckedKind::*;
    let all=|xs:&[CheckedExpr]|xs.iter().all(cannot_trap);
    match &n.kind{
        Int(_)|Bool(_)|Text(_)|Local(_)=>true,
        Apply{op:Op::Not|Op::And|Op::Or|Op::Lt|Op::Le|Op::Gt|Op::Ge|Op::Eq|Op::Ne|Op::Len,args}=>all(args),
        TextApply{op:TextOp::Eq|TextOp::Contains|TextOp::Starts|TextOp::Ends|TextOp::Len|TextOp::Bytes|TextOp::IsBlankAscii,args}=>all(args),
        _=>false,
    }
}

impl Emit<'_>{
    /// This scope with `item` bound as a lent &str.
    pub(super) fn str_item_scope(&self,item:LocalId)->Self{
        let mut cx=self.clone();cx.borrowed_params.push(item);cx
    }
    /// Statements and an iterator of &str for a streamable list, if `n` is one.
    pub(super) fn split_stream(&self,n:&CheckedExpr)->Option<(String,String)>{
        self.moves?;
        match &n.kind{
            CheckedKind::VecApply{op:VecOp::Split,args}=>{
                let CheckedKind::Text(d)=&args[1].kind else{return None};
                let mut chars=d.chars();
                let (Some(c),None)=(chars.next(),chars.next()) else{return None};
                let s=format!("split_{}_{}",n.span.line,n.span.col);
                Some((format!("let {s}:&str={};if {s}.matches({c:?}).count()>=SPL_VEC_LIMIT{{{};}}",self.text_ref(&args[0]),self.trap(n,"limit")),format!("{s}.split({c:?})")))
            }
            CheckedKind::Iterate{op:Op::Keep,item,args,..} if cannot_trap(&args[1])=>{
                let (open,inner)=self.split_stream(&args[0])?;
                let cx=self.str_item_scope(*item);
                Some((open,format!("{inner}.filter(|part|{{let {}=*part;{}}})",local(*item),cx.expr(&args[1],false))))
            }
            _=>None,
        }
    }
    /// `fold`, `map`, `keep`, `all` or `any` over a streamable list.
    pub(super) fn streamed(&self,n:&CheckedExpr,op:Op,item:LocalId,acc:Option<LocalId>,args:&[CheckedExpr],seed:Option<String>)->Option<String>{
        let (open,parts)=self.split_stream(&args[0])?;
        let cx=self.str_item_scope(item);let x=local(item);
        let run=match op{
            Op::Fold=>{
                let id=acc.expect("checked fold accumulator");
                cx.note_copies(&args[2],id);
                format!("{parts}.fold({},|{},{x}|{})",seed.unwrap_or_else(||self.expr(&args[1],false)),local(id),cx.consumed(&args[2],id))
            }
            Op::Map=>format!("{parts}.map(|{x}|{}).collect::<{}>()",cx.expr(&args[1],false),rtype(&n.ty,false)),
            Op::Keep=>format!("{parts}.filter(|part|{{let {x}=*part;{}}}).map(str::to_owned).collect::<{}>()",cx.expr(&args[1],false),rtype(&n.ty,false)),
            Op::All|Op::Any=>format!("{parts}.{}(|{x}|{})",op.spelling(),cx.expr(&args[1],false)),
            _=>return None,
        };
        Some(format!("{{{open}{run}}}"))
    }
}
