//! Interpreter for checked SPL20 through SPL23 programs.
use crate::spl1d_check::{CheckedExpr as Expr,CheckedKind,CheckedModule,LocalId,Op,Scalar,Type};
use crate::spl3_record::{RecordOp,RecordSchema};
use crate::spl4_adt::AdtOp;
use crate::spl5_text::TextOp;
use crate::spl6_vec::VecOp;
use crate::spl7_control::ControlOp;
use crate::spl8_opt::{operands,reads};
use crate::spl19_float::FloatOp;
use crate::spl22_dict::DictOp;
use crate::spl23_limits::Limits;
use std::cell::Cell;
use std::ffi::OsString;
use std::rc::Rc;

#[allow(dead_code)]
#[path="spl11_host_runtime.rs"]
pub(crate) mod host;
mod value;
mod ops;
mod loops;
mod window;
mod job;
pub(crate) use job::run_job;
pub(crate) use window::run_window;
use value::{List,Record,SplError,Value};

/// Twice the most stack that one level of nested expressions was seen to take.
const LEVEL_STACK:usize=if cfg!(debug_assertions){8<<10}else{2<<10};

/// The stack a program needs beyond that of the compiler's own thread: enough for
/// recursive functions to reach the depth limit.
pub(crate) fn extra_stack(module:&CheckedModule,limits:Limits)->usize{
    fn levels(n:&Expr)->usize{1+operands(n).iter().map(levels).max().unwrap_or(0)}
    let deepest=module.funcs.iter().filter(|f|module.recursive.contains(&f.name)).map(|f|levels(&f.body)).max();
    limits.depth as usize*deepest.unwrap_or(0)*LEVEL_STACK
}

pub(crate) fn run(module:&CheckedModule,files:&[(usize,String)],limits:Limits,args:impl Iterator<Item=OsString>){
    let program=Program::new(module,files,limits);
    let at=module.funcs.iter().position(|f|f.name=="main").expect("checked main");
    let main=&module.funcs[at];
    let arity=main.params.len();
    let bytes=main.params.get(1).is_some_and(|p|p.ty==Type::Seq(Scalar::I64));
    let raw=module.spl23&&main.ret==Type::Seq(Scalar::I64);
    let input=host::spl_host_input_args(arity,main.ret==Type::Text||raw,bytes,args);
    let mut slots=Vec::new();
    if arity>0{slots.push(Value::strings(input.args))}
    if let Some(s)=input.input{slots.push(Value::text(s))}
    if let Some(xs)=input.bytes{slots.push(Value::ints(xs))}
    let result=Frame::enter(&program,at,slots);
    if raw&&let Some(path)=input.output{
        return host::spl_host_finish_bytes(result.slice(),path)
    }
    let rendered=match result{
        Value::Text(t)=>Rc::unwrap_or_clone(t).s,
        Value::Float(x)=>x.to_string(),
        other=>format!("{other:?}"),
    };
    host::spl_host_finish(rendered,input.output)
}

struct Program<'a>{
    module:&'a CheckedModule,
    files:&'a [(usize,String)],
    records:Vec<Rc<RecordSchema>>,
    limits:Limits,
    /// Functions whose calls count towards the depth, and the depth now.
    recursive:Vec<bool>,
    depth:Cell<u64>,
}
impl<'a> Program<'a>{
    fn new(module:&'a CheckedModule,files:&'a [(usize,String)],limits:Limits)->Self{
        host::SPL_HOST_DATA_LIMIT.store(limits.data as usize,std::sync::atomic::Ordering::Relaxed);
        Self{module,files,records:module.records.iter().cloned().map(Rc::new).collect(),limits,
            recursive:module.funcs.iter().map(|f|module.recursive.contains(&f.name)).collect(),depth:Cell::new(0)}
    }
    /// The most elements of a list.
    fn list_limit(&self)->usize{self.limits.list as usize}
}
struct Frame<'a>{
    program:&'a Program<'a>,
    slots:Vec<Value>,
}
#[derive(Clone,Copy)]
struct Site<'a>{
    program:&'a Program<'a>,
    span:crate::spl1d_parse::Span,
}
impl Site<'_>{
    #[cold]
    fn trap(self,kind:&str)->!{
        let (start,file)=self.program.files.iter().rev().find(|(line,_)|*line<=self.span.line).expect("source file");
        let message=format!("trap[{kind}] at {file}:{}:{}",self.span.line-start+1,self.span.col);
        eprintln!("{message}");
        window::spl_gui::alert(&message);
        std::process::exit(101)
    }
}

impl Frame<'_>{
    fn bind(&mut self,id:LocalId,v:Value){
        if id>=self.slots.len(){self.slots.resize(id+1,Value::Int(0))}
        self.slots[id]=v;
    }
    fn take(&mut self,id:LocalId)->Value{
        std::mem::replace(&mut self.slots[id],Value::Int(0))
    }
    fn scoped(&mut self,id:LocalId,v:Value,body:&Expr,take:Option<LocalId>)->Value{
        self.bind(id,v);
        let result=self.eval(body,take.or(Some(id)));
        self.take(id);
        result
    }
    fn expr(&mut self,n:&Expr)->Value{self.eval(n,None)}

    // Only the final use of a state may move it. A direct local read cannot
    // trap, so defer its move until all the other operands have finished.
    fn inputs(&mut self,n:&Expr,take:Option<LocalId>)->[Value;3]{
        let args=operands(n);
        let mut out=[const {Value::Int(0)};3];
        let Some((first,rest))=args.split_first() else{return out};
        let direct=take.is_some_and(|id|matches!(first.kind,CheckedKind::Local(x) if x==id));
        if !direct{
            let inner=take.filter(|&id|!rest.iter().any(|x|reads(x,id)));
            out[0]=self.eval(first,inner);
        }
        for (i,x) in rest.iter().enumerate(){out[i+1]=self.expr(x)}
        if direct{out[0]=self.take(take.unwrap())}
        out
    }

    fn call(&mut self,func:usize,args:&[Expr],take:Option<LocalId>)->Value{
        let slots=args.iter().map(|x|self.expr(x)).collect();
        if let Some(id)=take{self.take(id);}
        Frame::enter(self.program,func,slots)
    }
    /// Runs a function; a recursive one takes one level of the depth.
    fn enter(program:&Program,func:usize,slots:Vec<Value>)->Value{
        let f=&program.module.funcs[func];
        let param=f.params.iter().find(|p|p.ty==f.ret).map(|p|p.id);
        if !program.recursive[func]{return Frame{program,slots}.eval(&f.body,param)}
        let depth=program.depth.get();
        if depth==program.limits.depth{Site{program,span:f.body.span}.trap("limit")}
        program.depth.set(depth+1);
        let result=Frame{program,slots}.eval(&f.body,param);
        program.depth.set(depth);
        result
    }

    // 'take' is a local that the caller will not read again after this expression.
    fn eval(&mut self,n:&Expr,take:Option<LocalId>)->Value{
        use CheckedKind::*;
        let site=Site{program:self.program,span:n.span};
        match &n.kind{
            Int(x)=>Value::Int(*x),Bool(x)=>Value::Bool(*x),Float(bits)=>Value::Float(f64::from_bits(*bits)),
            Text(s)=>Value::text(s.clone()),
            Local(id)=>if Some(*id)==take{self.take(*id)}else{self.slots[*id].clone()},
            Seq(xs)=>{
                let mut out=List::new(&n.ty,xs.len());
                for x in xs{out.push(self.expr(x))}
                Value::List(Rc::new(out))
            }
            Tuple(xs)=>Value::Tuple(Rc::new(xs.iter().map(|x|self.expr(x)).collect())),
            Let{local,args}=>{
                let v=self.expr(&args[0]);
                self.scoped(*local,v,&args[1],take)
            }
            Call{func,args}=>self.call(*func,args,take),
            Apply{op:Op::If,args}=>{
                let yes=self.expr(&args[0]).bool();
                self.eval(&args[if yes{1}else{2}],take)
            }
            Apply{op:Op::And,args}=>Value::Bool(self.expr(&args[0]).bool()&&self.expr(&args[1]).bool()),
            Apply{op:Op::Or,args}=>Value::Bool(self.expr(&args[0]).bool()||self.expr(&args[1]).bool()),
            Apply{op,..}=>ops::apply(*op,self.inputs(n,take),site),
            RecordApply{op,args}=>match *op{
                RecordOp::New{record}=>Value::Record(Rc::new(Record{
                    schema:self.program.records[record].clone(),
                    fields:args.iter().map(|x|self.expr(x)).collect(),
                })),
                RecordOp::Get{field,..}=>{
                    let Value::Record(r)=self.eval(&args[0],take) else{unreachable!()};
                    r.fields[field].clone()
                }
                RecordOp::With{field,..}=>{
                    let [Value::Record(mut r),v,_]=self.inputs(n,take) else{unreachable!()};
                    Rc::make_mut(&mut r).fields[field]=v;
                    Value::Record(r)
                }
            }
            AdtApply{op,..}=>ops::adt(*op,self.inputs(n,take)),
            AdtMatch{args,item,error,op:AdtOp::OptMatch|AdtOp::ResMatch}=>{
                match self.expr(&args[0]){
                    Value::Opt(Some(v))|Value::Res(Ok(v))=>self.scoped(*item,Rc::unwrap_or_clone(v),&args[1],take),
                    Value::Opt(None)=>self.eval(&args[2],take),
                    Value::Res(Err(e))=>self.scoped(error.unwrap(),Value::Error(e),&args[2],take),
                    _=>unreachable!("checked match"),
                }
            }
            AdtMatch{..}=>unreachable!("checked match operation"),
            TextApply{op,..}=>ops::text(*op,self.inputs(n,take)),
            FloatApply{op,..}=>ops::float(*op,self.inputs(n,take),site),
            DictApply{op,..}=>Value::dict(*op,self.inputs(n,take),&n.ty,site),
            VecApply{op,..}=>ops::vector(*op,self.inputs(n,take),site),
            VecFind{op,item,args}=>self.find(*op,*item,args),
            Iterate{op,item,acc,args}=>self.iterate(*op,*item,*acc,args,&n.ty),
            ControlApply{op:ControlOp::Range,..}=>{
                let [a,b,_]=self.inputs(n,take);
                let (a,b)=(a.int(),b.int());
                if i128::from(b)-i128::from(a)>self.program.list_limit() as i128{site.trap("limit")}
                Value::ints((a..b).collect())
            }
            ControlApply{op:ControlOp::While|ControlOp::FoldUntil,..}=>unreachable!("checked loop"),
            ControlLoop{op,item,acc,args}=>self.control(*op,*item,*acc,args,site),
        }
    }
}
