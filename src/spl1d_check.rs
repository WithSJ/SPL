//! Monomorphic checked frontend for the frozen SPL1D-r2 dialect.
//! Parser nodes are untrusted until they become typed CheckedExpr values.
use crate::spl1d_parse::{Diagnostic, Expr, ExprKind, Module, Span};
use crate::spl2_iface::Signature as ExportSignature;
use crate::spl3_record::{FieldType,RecordId,RecordOp,RecordSchema,validate_schema};
use crate::spl4_adt::AdtOp;
use crate::spl5_text::TextOp;
use crate::spl6_vec::VecOp;
use crate::spl7_control::ControlOp;
use crate::spl19_float::{FloatMap,FloatOp};
use crate::spl22_dict::{DictMap,DictOp};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scalar { I64, Bool }
impl Scalar {
    pub fn spelling(self) -> &'static str { match self { Self::I64=>"i64", Self::Bool=>"bool" } }
}
/// `F64` is SPL19-only and deliberately not a `Scalar`: it can be a value,
/// parameter, state or opt/res payload, never a tuple/record member. SPL20
/// and later also admit the flat vector `OwnedSeq(F64)`.
/// `Dict` is SPL22-only: a text-keyed map to one flat value type (i64, bool,
/// f64, text or nominal record). It never sits inside another type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type { I64, Bool, Seq(Scalar), Tuple(Vec<Scalar>), Record{id:RecordId,name:String}, Error, Option(Box<Type>), Result(Box<Type>), Text, OwnedSeq(Box<Type>), F64, Dict(Box<Type>) }
impl Type {
    pub fn spelling(&self)->String {
        match self {
            Self::I64=>"i64".into(), Self::Bool=>"bool".into(), Self::F64=>"f64".into(),
            Self::Seq(t)=>format!("[{}]",t.spelling()),
            Self::Tuple(v)=>format!("{{{}}}",v.iter().map(|s|s.spelling()).collect::<Vec<_>>().join(" ")),
            Self::Record{name,..}=>name.clone(),
            Self::Error=>"error".into(), Self::Text=>"text".into(), Self::OwnedSeq(t)=>format!("[{}]",t.spelling()), Self::Option(t)=>format!("opt {}",t.spelling()), Self::Result(t)=>format!("res {}",t.spelling()),
            Self::Dict(t)=>format!("dict {}",t.spelling()),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add, Sub, Mul, Div, Rem, Min, Max, Lt, Le, Gt, Ge, Eq, Ne,
    And, Or, Not, If, Len, Sum, At, Put, Get, Map, Keep, All, Any, Fold,
}
impl Op {
    pub fn parse(name:&str)->Option<Self>{
        use Op::*;
        Some(match name {
            "+"=>Add,"-"=>Sub,"*"=>Mul,"/"=>Div,"%"=>Rem,"min"=>Min,"max"=>Max,
            "<"=>Lt,"<="=>Le,">"=>Gt,">="=>Ge,"=="=>Eq,"!="=>Ne,
            "and"=>And,"or"=>Or,"not"=>Not,"if"=>If,"len"=>Len,"sum"=>Sum,"at"=>At,
            "put"=>Put,"get"=>Get,"map"=>Map,"keep"=>Keep,"all"=>All,"any"=>Any,"fold"=>Fold,
            _=>return None,
        })
    }
    pub fn arity(self)->usize{
        use Op::*;
        match self{ Not|Len|Sum=>1, If|Fold|Put=>3, _=>2 }
    }
    pub fn spelling(self)->&'static str {
        use Op::*;
        match self{
            Add=>"+",Sub=>"-",Mul=>"*",Div=>"/",Rem=>"%",Min=>"min",Max=>"max",
            Lt=>"<",Le=>"<=",Gt=>">",Ge=>">=",Eq=>"==",Ne=>"!=",And=>"and",Or=>"or",
            Not=>"not",If=>"if",Len=>"len",Sum=>"sum",At=>"at",Put=>"put",Get=>"get",
            Map=>"map",Keep=>"keep",All=>"all",Any=>"any",Fold=>"fold",
        }
    }
}
pub type LocalId=usize;
pub type DefId=usize;
pub struct CheckedParam { pub id:LocalId, pub name:String, pub ty:Type }
#[derive(Clone)]
pub struct CheckedExpr { pub kind:CheckedKind, pub ty:Type, pub span:Span }
#[derive(Clone)]
pub enum CheckedKind {
    Int(i64), Bool(bool), Text(String), Local(LocalId),
    Seq(Vec<CheckedExpr>), Tuple(Vec<CheckedExpr>),
    Apply {op:Op,args:Vec<CheckedExpr>},
    RecordApply {op:RecordOp,args:Vec<CheckedExpr>},
    AdtApply {op:AdtOp,args:Vec<CheckedExpr>},
    TextApply {op:TextOp,args:Vec<CheckedExpr>},
    VecApply {op:VecOp,args:Vec<CheckedExpr>},
    VecFind {op:VecOp,item:LocalId,args:Vec<CheckedExpr>},
    ControlApply {op:ControlOp,args:Vec<CheckedExpr>},
    FloatApply {op:FloatOp,args:Vec<CheckedExpr>},
    DictApply {op:DictOp,args:Vec<CheckedExpr>},
    ControlLoop {op:ControlOp,item:Option<LocalId>,acc:LocalId,args:Vec<CheckedExpr>},
    AdtMatch {op:AdtOp,item:LocalId,error:Option<LocalId>,args:Vec<CheckedExpr>},
    Call {func:DefId,args:Vec<CheckedExpr>},
    Iterate {op:Op,item:LocalId,acc:Option<LocalId>,args:Vec<CheckedExpr>},
    /// SPL23 `let`: args are [value, body]; `local` is bound in body only.
    Let {local:LocalId,args:Vec<CheckedExpr>},
    /// SPL23 finite float literal (IEEE-754 bits).
    Float(u64),
}
pub struct CheckedFunc {
    pub name:String, pub params:Vec<CheckedParam>, pub ret:Type,
    pub body:CheckedExpr, pub span:Span,
}
/// Feature flags describe the enabled dialect surface, not observed use.
/// `float` is true exactly for modules from `check_with_project_float`,
/// `check_with_project_float_vec` and `check_with_project_dict`; `dict` is true
/// exactly for the last of these.
pub struct CheckedModule { pub funcs:Vec<CheckedFunc>, pub records:Vec<RecordSchema>, pub adt:bool, pub text:bool, pub vec:bool, pub control:bool, pub float:bool, pub dict:bool, pub spl23:bool,
    /// SPL23: functions that call themselves directly or through others; they get a depth budget.
    pub recursive:BTreeSet<String>,
    /// SPL23 job programs: declared access and the program's identity (set by the CLI).
    pub allows:Vec<(String,String)>, pub identity:u64 }
impl CheckedModule {
    pub fn has_main(&self)->bool { self.funcs.iter().any(|f|f.name=="main") }
    /// The `init`, `view` and `update` of an SPL23 window program.
    /// Whether the program calls `gl.map`.
    pub fn uses_gl(&self)->bool{
        fn calls(n:&CheckedExpr)->bool{matches!(n.kind,CheckedKind::FloatApply{op:FloatOp::GlMap,..})||crate::spl8_opt::operands(n).iter().any(calls)}
        self.funcs.iter().any(|f|calls(&f.body))
    }
    pub fn window(&self)->Option<[usize;3]>{if self.spl23{window_functions(self.funcs.iter().map(|f|f.name.as_str()))}else{None}}
    /// The `init`, `ask` and `reply` of an SPL23 job program.
    pub fn job(&self)->Option<[usize;3]>{if self.spl23{job_functions(self.funcs.iter().map(|f|f.name.as_str()))}else{None}}
    /// Whether the program can start: it has `main` or the functions of a window or job.
    pub fn runs(&self)->bool{self.has_main()||self.window().is_some()||self.job().is_some()}
    pub fn signature_line(&self)->String {
        self.funcs.iter().map(|f|format!("{}: ({}) -> {}",f.name,
            f.params.iter().map(|p|p.ty.spelling()).collect::<Vec<_>>().join(", "),f.ret.spelling()))
            .collect::<Vec<_>>().join("; ")
    }
}
pub fn signature_line(module:&CheckedModule)->String { module.signature_line() }
pub fn has_main(module:&CheckedModule)->bool { module.has_main() }
/// A root module without `main` that defines all three functions is a window
/// program; `m0_` is the prefix that the loader gives to root functions.
fn window_functions<'a>(names:impl Iterator<Item=&'a str>+Clone)->Option<[usize;3]>{
    let at=|name:&str|names.clone().position(|n|n==name);
    if at("main").is_some(){return None}
    Some([at("m0_init")?,at("m0_view")?,at("m0_update")?])
}
/// A root module with neither `main` nor the functions of a window that defines
/// these three is a job program.
fn job_functions<'a>(names:impl Iterator<Item=&'a str>+Clone)->Option<[usize;3]>{
    let at=|name:&str|names.clone().position(|n|n==name);
    if at("main").is_some()||window_functions(names.clone()).is_some(){return None}
    Some([at("m0_init")?,at("m0_ask")?,at("m0_reply")?])
}

type Tid=usize;
#[derive(Clone)]
enum Shape { Unknown, Link(Tid), I64, Bool, Seq(Tid), Tuple(Vec<Tid>), Record(RecordId), Error, Option(Tid), Result(Tid), Text, F64, Dict(Tid) }
/// Arena slot of f64. It exists only when allow_float is set; in every other
/// mode this index belongs to an ordinary inference variable.
const F64_TID:Tid=4;
/// SPL23: deepest list nesting, `[[[i64]]]` is 3.
const MAX_NESTING:usize=3;
/// allow_float_vec (SPL20) implies allow_float and is off unless the caller
/// opts in after construction. allow_dict (SPL22) likewise implies
/// allow_float_vec and is off by default.
struct Types { entries:Vec<Shape>, records:Vec<RecordSchema>, allow_owned_seq:bool, allow_vec_payload:bool, allow_float:bool, allow_float_vec:bool, allow_dict:bool, allow_nested:bool }
fn loc(s:&Span)->Span { Span {line:s.line,col:s.col} }
/// A function's source name: drops the project prefix `mN_` and the `__gN`
/// and `__fN` suffixes of generic and function-argument copies.
fn shown_name(name:&str)->&str{
    let mut n=name;
    if let Some(rest)=n.strip_prefix('m'){ if let Some(i)=rest.find('_'){ if i>0&&rest[..i].bytes().all(|b|b.is_ascii_digit()){n=&rest[i+1..]} } }
    while let Some(i)=n.rfind("__"){ let tail=&n[i+2..]; if tail.len()>1&&(tail.starts_with('g')||tail.starts_with('f'))&&tail[1..].bytes().all(|b|b.is_ascii_digit()){n=&n[..i]}else{break} }
    n
}
fn err(s:&Span,msg:impl Into<String>)->Diagnostic { Diagnostic{span:loc(s),message:msg.into()} }
impl Types {
    fn new(records:&[RecordSchema],allow_owned_seq:bool,allow_vec_payload:bool,allow_float:bool)->Self {
        let mut entries=vec![Shape::I64,Shape::Bool,Shape::Error,Shape::Text];
        if allow_float{entries.push(Shape::F64)}
        Self{entries,records:records.to_vec(),allow_owned_seq,allow_vec_payload,allow_float,allow_float_vec:false,allow_dict:false,allow_nested:false}
    }
    fn add(&mut self,s:Shape)->Tid {let n=self.entries.len();self.entries.push(s);n}
    fn fresh(&mut self)->Tid {self.add(Shape::Unknown)}
    fn root(&self,mut n:Tid)->Tid {
        while let Shape::Link(t)=self.entries[n] {n=t;}
        n
    }
    fn compress(&mut self,n:Tid)->Tid {
        let r=self.root(n); let mut t=n;
        while let Shape::Link(next)=self.entries[t] {self.entries[t]=Shape::Link(r);t=next;}
        r
    }
    fn scalar(&self,n:Tid)->Option<Scalar>{
        match self.entries[self.root(n)]{Shape::I64=>Some(Scalar::I64),Shape::Bool=>Some(Scalar::Bool),_=>None}
    }
    fn resolved(&self,n:Tid)->Option<Type>{
        match &self.entries[self.root(n)]{
            Shape::I64=>Some(Type::I64),Shape::Bool=>Some(Type::Bool),
            Shape::Seq(t)=>{
                if let Some(s)=self.scalar(*t){Some(Type::Seq(s))}
                else if self.allow_owned_seq{
                    let elem=self.flat_element(*t)?;
                    if matches!(elem,Type::Text|Type::Record{..}|Type::F64|Type::Seq(_)|Type::OwnedSeq(_)|Type::Tuple(_)){Some(Type::OwnedSeq(Box::new(elem)))}else{None}
                }else{None}
            }
            Shape::Tuple(xs)=>Some(Type::Tuple(xs.iter().map(|&x|self.scalar(x)).collect::<Option<Vec<_>>>()?)),
            Shape::Record(id)=>Some(Type::Record{id:*id,name:self.records.get(*id)?.name.clone()}),
            Shape::Error=>Some(Type::Error),
            Shape::Text=>Some(Type::Text),
            Shape::F64=>Some(Type::F64),
            Shape::Option(x)=>Some(Type::Option(Box::new(self.payload(*x)?))),
            Shape::Result(x)=>Some(Type::Result(Box::new(self.payload(*x)?))),
            Shape::Dict(x)=>Some(Type::Dict(Box::new(self.dict_value(*x)?))),
            _=>None,
        }
    }
    // Flat like a sequence element, never widened like an ADT payload.
    // flat_element and payload both exclude Dict, so maps cannot nest.
    fn dict_value(&self,n:Tid)->Option<Type>{
        if self.allow_dict{self.flat_element(n)}else{None}
    }
    fn valid_element(&self,n:Tid)->bool{
        if self.allow_owned_seq{self.flat_element(n).is_some()}else{self.scalar(n).is_some()}
    }
    // Even with V15 vector payloads, a sequence element is NEVER another
    // sequence or sum. Separating these constraints prevents accidentally
    // admitting recursive/nested containers through a widened ADT rule.
    fn flat_element(&self,n:Tid)->Option<Type>{
        match &self.entries[self.root(n)]{
            Shape::I64|Shape::Bool|Shape::Record(_)|Shape::Text=>self.resolved(n),
            Shape::F64 if self.allow_float_vec=>Some(Type::F64),
            // SPL23: a list of lists, up to MAX_NESTING levels deep.
            Shape::Seq(_) if self.allow_nested&&self.depth(n)<MAX_NESTING=>self.resolved(n),
            // SPL23: a list of tuples, like `[{i64 i64}]` (benchmark 3, 3).
            Shape::Tuple(_) if self.allow_nested=>self.resolved(n),
            _=>None,
        }
    }
    fn depth(&self,n:Tid)->usize{
        match &self.entries[self.root(n)]{Shape::Seq(t)=>1+self.depth(*t),_=>0}
    }
    fn payload(&self,n:Tid)->Option<Type>{
        if self.allow_vec_payload && matches!(self.entries[self.root(n)],Shape::Seq(_)){
            // resolved(Seq) inspects only flat_element, never payload again.
            self.resolved(n)
        }else if matches!(self.entries[self.root(n)],Shape::F64){
            // A payload in SPL19 too, where flat_element keeps f64 out of sequences.
            Some(Type::F64)
        }else{self.flat_element(n)}
    }
    fn declared_type(&mut self,t:&Type,at:&Span)->Result<Tid,Diagnostic>{
        fn scalar(s:Scalar)->Tid{match s{Scalar::I64=>0,Scalar::Bool=>1}}
        Ok(match t{
            Type::I64=>0,Type::Bool=>1,
            Type::Seq(s)=>self.add(Shape::Seq(scalar(*s))),
            Type::OwnedSeq(x)=>{
                let float_vec=self.allow_float_vec&&matches!(x.as_ref(),Type::F64);
                let nested=self.allow_nested&&matches!(x.as_ref(),Type::Seq(_)|Type::OwnedSeq(_));
                if !self.allow_owned_seq||!(float_vec||nested||matches!(x.as_ref(),Type::Text|Type::Record{..})){return Err(err(at,"text/record sequence requires SPL6 and flat element type"))}
                let elem=self.declared_type(x,at)?;self.add(Shape::Seq(elem))
            }
            Type::Tuple(fields)=>{
                if !(2..=8).contains(&fields.len()){return Err(err(at,"export tuple requires 2 to 8 scalar fields"))}
                self.add(Shape::Tuple(fields.iter().copied().map(scalar).collect()))
            }
            Type::Record{id,name}=>{
                if self.records.get(*id).is_none_or(|r|r.name!=*name){return Err(err(at,"unknown or mismatched nominal record in export signature"))}
                self.add(Shape::Record(*id))
            }
            Type::Error=>2,Type::Text=>3,
            Type::F64=>{
                if !self.allow_float{return Err(err(at,"f64 type requires SPL19"))}
                F64_TID
            }
            Type::Dict(x)=>{
                if !self.allow_dict{return Err(err(at,"dictionary type requires SPL22"))}
                let list=self.allow_nested&&matches!(x.as_ref(),Type::Seq(_)|Type::OwnedSeq(_));
                if !list&&!matches!(x.as_ref(),Type::I64|Type::Bool|Type::F64|Type::Text|Type::Record{..}){
                    return Err(err(at,"dictionary value must be scalar, f64, text or nominal record"))
                }
                let value=self.declared_type(x,at)?;self.add(Shape::Dict(value))
            }
            Type::Option(x)|Type::Result(x)=>{
                // An f64 payload is gated by the recursive call below.
                let flat=matches!(x.as_ref(),Type::I64|Type::Bool|Type::Record{..}|Type::Text|Type::F64);
                let sequence=self.allow_vec_payload&&matches!(x.as_ref(),Type::Seq(_)|Type::OwnedSeq(_));
                if !flat&&!sequence{
                    return Err(err(at,if self.allow_float{"ADT payload must be scalar, f64, nominal record, text or flat sequence"}else if self.allow_vec_payload{"ADT payload must be scalar, nominal record, text or flat sequence"}else{"ADT payload must be scalar, nominal record or text"}))
                }
                let payload=self.declared_type(x,at)?;
                self.add(if matches!(t,Type::Option(_)){Shape::Option(payload)}else{Shape::Result(payload)})
            }
        })
    }
    fn describe(&self,n:Tid)->String {
        // Bound recursive diagnostic formatting even when malformed input has
        // built a deep unresolved/non-flat type graph through cross-function constraints.
        fn desc(t:&Types,n:Tid,depth:usize,budget:&mut usize)->String {
            if depth>12 || *budget==0{return "...".into()}
            *budget-=1;
            match &t.entries[t.root(n)]{
                Shape::I64=>"i64".into(),Shape::Bool=>"bool".into(),Shape::Unknown=>"?".into(),
                Shape::Seq(x)=>format!("[{}]",desc(t,*x,depth+1,budget)),
                Shape::Tuple(xs)=>format!("{{{}}}",xs.iter().map(|&x|desc(t,x,depth+1,budget)).collect::<Vec<_>>().join(" ")),
                Shape::Record(id)=>t.records.get(*id).map_or("<unknown record>".into(),|r|r.name.clone()),
                Shape::Error=>"error".into(),Shape::Text=>"text".into(),Shape::F64=>"f64".into(),
                Shape::Option(x)=>format!("opt {}",desc(t,*x,depth+1,budget)),
                Shape::Result(x)=>format!("res {}",desc(t,*x,depth+1,budget)),
                Shape::Dict(x)=>format!("dict {}",desc(t,*x,depth+1,budget)),
                Shape::Link(_)=>unreachable!(),
            }
        }
        desc(self,n,0,&mut 128)
    }
    fn occurs(&self,needle:Tid,n:Tid)->bool {
        let mut todo=vec![n];let mut seen=BTreeSet::new();
        while let Some(x)=todo.pop(){
            let x=self.root(x);if x==needle{return true}
            if !seen.insert(x){continue}
            match &self.entries[x]{Shape::Seq(t)|Shape::Option(t)|Shape::Result(t)|Shape::Dict(t)=>todo.push(*t),Shape::Tuple(ts)=>todo.extend(ts),_=>{}}
        }false
    }
    fn unify(&mut self,a:Tid,b:Tid,s:&Span)->Result<(),Diagnostic>{
        let mut todo=vec![(a,b)];let mut seen=BTreeSet::new();
        while let Some((a,b))=todo.pop(){
            let a=self.compress(a);let b=self.compress(b);if a==b || !seen.insert((a.min(b),a.max(b))){continue}
            let sa=self.entries[a].clone();let sb=self.entries[b].clone();
            match (sa,sb){
                (Shape::Unknown,_)=>{
                    if self.occurs(a,b){return Err(err(s,"recursive type"))}
                    self.entries[a]=Shape::Link(b);
                }
                (_,Shape::Unknown)=>{
                    if self.occurs(b,a){return Err(err(s,"recursive type"))}
                    self.entries[b]=Shape::Link(a);
                }
                (Shape::I64,Shape::I64)|(Shape::Bool,Shape::Bool)|(Shape::Error,Shape::Error)|(Shape::Text,Shape::Text)|(Shape::F64,Shape::F64)=>{},
                (Shape::Record(x),Shape::Record(y)) if x==y=>{},
                (Shape::Seq(x),Shape::Seq(y))|(Shape::Option(x),Shape::Option(y))|(Shape::Result(x),Shape::Result(y))|(Shape::Dict(x),Shape::Dict(y))=>todo.push((x,y)),
                (Shape::Tuple(x),Shape::Tuple(y)) if x.len()==y.len()=>todo.extend(x.into_iter().zip(y).rev()),
                _=>return Err(err(s,format!("expected compatible types, got {} and {}",self.describe(a),self.describe(b)))),
            }
        }Ok(())
    }
}

struct Signature { name:String, params:Vec<Tid>, ret:Tid, span:Span }
#[derive(Clone,Copy)] struct Binding{local:LocalId,ty:Tid}
type Env=BTreeMap<String,Binding>;
struct TempExpr{kind:TempKind,ty:Tid,span:Span}
enum TempKind{
    Int(i64),Bool(bool),Text(String),Local(LocalId),Seq(Vec<TempExpr>),Tuple(Vec<TempExpr>),
    Apply{op:Op,args:Vec<TempExpr>},RecordApply{op:RecordOp,args:Vec<TempExpr>},AdtApply{op:AdtOp,args:Vec<TempExpr>},TextApply{op:TextOp,args:Vec<TempExpr>},VecApply{op:VecOp,args:Vec<TempExpr>},VecFind{op:VecOp,item:LocalId,args:Vec<TempExpr>},ControlApply{op:ControlOp,args:Vec<TempExpr>},FloatApply{op:FloatOp,args:Vec<TempExpr>},DictApply{op:DictOp,args:Vec<TempExpr>},ControlLoop{op:ControlOp,item:Option<LocalId>,acc:LocalId,args:Vec<TempExpr>},AdtMatch{op:AdtOp,item:LocalId,error:Option<LocalId>,args:Vec<TempExpr>},Call{func:DefId,args:Vec<TempExpr>},
    Iterate{op:Op,item:LocalId,acc:Option<LocalId>,args:Vec<TempExpr>},
    Let{local:LocalId,args:Vec<TempExpr>},
    Float(u64),
}
struct TempFunc{body:TempExpr,calls:BTreeSet<DefId>}
struct Projection{product:Tid,field:usize,target:Tid,span:Span}
struct Checker{
    types:Types,
    sigs:Vec<Signature>,
    names:BTreeMap<String,DefId>,
    scalars:Vec<(Tid,Span)>,
    projections:Vec<Projection>,
    record_ops:BTreeMap<String,RecordOp>,
    adt_ops:BTreeMap<String,AdtOp>,
    text_ops:BTreeMap<String,TextOp>,
    vec_ops:BTreeMap<String,VecOp>,
    control_ops:BTreeMap<String,ControlOp>,
    float_ops:FloatMap,
    dict_ops:DictMap,
    elements:Vec<(Tid,Span)>,
    /// Element types of empty `[]` literals, for a clearer message.
    empty_seqs:Vec<Tid>,
    payloads:Vec<(Tid,Span)>,
    dict_values:Vec<(Tid,Span)>,
    /// SPL23 values shown as text by text.of and text.fmt.
    shown:Vec<(Tid,Span)>,
    /// SPL23 sort keys: i64, bool, text or f64.
    sort_keys:Vec<(Tid,Span)>,
}
impl Checker{
    fn require_element(&mut self,t:Tid,s:&Span){
        // Preserve legacy scalar-check order and diagnostics in earlier modes.
        if self.types.allow_owned_seq{self.elements.push((t,loc(s)))}else{self.scalars.push((t,loc(s)))}
    }
    fn node(&self,expr:&Expr,kind:TempKind,ty:Tid)->TempExpr { TempExpr{kind,ty,span:loc(&expr.span)} }
    fn infer(&mut self,e:&Expr,env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        let s=&e.span;
        match &e.kind{
            ExprKind::Int(v)=>Ok(self.node(e,TempKind::Int(*v),0)),
            ExprKind::Bool(v)=>Ok(self.node(e,TempKind::Bool(*v),1)),
            ExprKind::Text(v)=>{
                if self.text_ops.is_empty()&&self.vec_ops.is_empty()&&self.control_ops.is_empty()&&!self.types.allow_float{return Err(err(s,"text literals require SPL5"))}
                if v.len()>4096{return Err(err(s,"text literal exceeds 4096 UTF-8 bytes"))}
                Ok(self.node(e,TempKind::Text(v.clone()),3))
            }
            
            ExprKind::Var(n)=>{
                if let Some(b)=env.get(n){return Ok(self.node(e,TempKind::Local(b.local),b.ty))}
                // Some parsers represent zero-arity bare calls as variable-like atoms.
                if let Some(&f)=self.names.get(n){
                    if self.sigs[f].params.is_empty(){calls.insert(f);return Ok(self.node(e,TempKind::Call{func:f,args:Vec::new()},self.sigs[f].ret))}
                }
                Err(err(s,format!("unknown expression: {n}")))
            }
            ExprKind::Seq(xs)=>{
                if xs.len()>4096{return Err(err(s,"array literal too large"))}
                let t=self.types.fresh();self.require_element(t,s);
                if xs.is_empty(){self.empty_seqs.push(t)}
                let mut args=Vec::with_capacity(xs.len());
                for x in xs{
                    let y=self.infer(x,env,next,calls)?;self.types.unify(y.ty,t,s)?;args.push(y)
                }
                let ty=self.types.add(Shape::Seq(t));Ok(self.node(e,TempKind::Seq(args),ty))
            }
            ExprKind::Tuple(xs)=>{
                if !(2..=8).contains(&xs.len()){return Err(err(s,"tuple requires 2 to 8 fields"))}
                let mut args=Vec::with_capacity(xs.len());
                let mut fields=Vec::with_capacity(xs.len());
                for x in xs{
                    let y=self.infer(x,env,next,calls)?;
                    self.scalars.push((y.ty,loc(s)));fields.push(y.ty);args.push(y);
                }
                let ty=self.types.add(Shape::Tuple(fields));Ok(self.node(e,TempKind::Tuple(args),ty))
            }
            ExprKind::Float(bits)=>Ok(self.node(e,TempKind::Float(*bits),F64_TID)),
            ExprKind::FnRef(name)=>Err(err(&e.span,format!("function `{name}` passed where a value is expected"))),
            ExprKind::Let{name,value,body}=>{
                let v=self.infer(value,env,next,calls)?;
                let local=*next;*next+=1;
                let mut scoped=env.clone();scoped.insert(name.clone(),Binding{local,ty:v.ty});
                let b=self.infer(body,&scoped,next,calls)?;
                let ty=b.ty;Ok(self.node(e,TempKind::Let{local,args:vec![v,b]},ty))
            }
            ExprKind::Apply{name,args}=>{
                if let Some(op)=Op::parse(name){return self.apply(e,op,args,env,next,calls)}
                if let Some(&op)=self.record_ops.get(name){return self.record_apply(e,op,args,env,next,calls)}
                if let Some(&op)=self.adt_ops.get(name){return self.adt_apply(e,op,args,env,next,calls)}
                if let Some(&op)=self.text_ops.get(name){return self.text_apply(e,op,args,env,next,calls)}
                if let Some(&op)=self.vec_ops.get(name){return self.vec_apply(e,op,args,env,next,calls)}
                if let Some(&op)=self.control_ops.get(name){return self.control_apply(e,op,args,env,next,calls)}
                if let Some(&op)=self.float_ops.get(name){return self.float_apply(e,op,args,env,next,calls)}
                if let Some(&op)=self.dict_ops.get(name){return self.dict_apply(e,op,args,env,next,calls)}
                let Some(&f)=self.names.get(name) else {return Err(err(s,format!("unknown expression: {name}")))};
                let ps=self.sigs[f].params.clone();let ty=self.sigs[f].ret;
                if ps.len()!=args.len(){return Err(err(s,"wrong argument count"))}
                calls.insert(f);
                let mut result=Vec::with_capacity(args.len());
                for (i,(x,t)) in args.iter().zip(ps).enumerate(){
                    let y=self.infer(x,env,next,calls)?;
                    // Say which argument of which function clashed, so the fix is obvious.
                    let (got,needs)=(self.types.describe(y.ty),self.types.describe(t));
                    self.types.unify(y.ty,t,s).map_err(|mut d|{
                        if d.message.starts_with("expected compatible types"){
                            let name=shown_name(&self.sigs[f].name);
                            d.message=format!("`{name}` needs {needs} as argument {}, got {got} (expected compatible types)",i+1);
                        }
                        d
                    })?;
                    result.push(y);
                }
                Ok(self.node(e,TempKind::Call{func:f,args:result},ty))
            }
        }
    }
    fn record_apply(&mut self,e:&Expr,op:RecordOp,args:&[Expr],env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        let s=&e.span;
        let Some(arity)=op.arity(&self.types.records) else{return Err(err(s,"unknown record operation"))};
        if args.len()!=arity{return Err(err(s,"wrong record operation argument count"))}
        let id=op.record();
        let fields=self.types.records[id].fields.clone().into_iter().map(|(_,t)|self.field_tid(t)).collect::<Vec<_>>();
        let rec=self.types.add(Shape::Record(id));
        let expected=match op{
            RecordOp::New{..}=>fields,
            RecordOp::Get{..}=>vec![rec],
            RecordOp::With{field,..}=>vec![rec,fields[field]],
        };
        let mut checked=Vec::with_capacity(arity);
        for (arg,t) in args.iter().zip(expected){
            let x=self.infer(arg,env,next,calls)?;
            self.types.unify(x.ty,t,s)?;checked.push(x);
        }
        let ty=match op{
            RecordOp::Get{field,..}=>{let t=self.types.records[id].fields[field].1;self.field_tid(t)},
            _=>rec,
        };
        Ok(self.node(e,TempKind::RecordApply{op,args:checked},ty))
    }
    fn adt_apply(&mut self,e:&Expr,op:AdtOp,args:&[Expr],env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        use AdtOp as A;
        let s=&e.span;
        if args.len()!=op.arity(){return Err(err(s,"wrong structured-operation argument count"))}
        let mut out=Vec::with_capacity(args.len());
        macro_rules! arg {
            ($n:expr,$env:expr)=>{{let a=self.infer(&args[$n],$env,next,calls)?;let t=a.ty;out.push(a);t}}
        }
        macro_rules! expect {
            ($n:expr,$env:expr,$t:expr)=>{{let t=arg!($n,$env);self.types.unify(t,$t,s)?;}}
        }
        let ty=match op{
            A::Some|A::Ok=>{
                let payload=arg!(0,env);self.payloads.push((payload,loc(s)));
                self.types.add(if op==A::Some{Shape::Option(payload)}else{Shape::Result(payload)})
            }
            A::None|A::Err=>{
                if op==A::Err{expect!(0,env,2)}
                let payload=self.types.fresh();self.payloads.push((payload,loc(s)));
                self.types.add(if op==A::None{Shape::Option(payload)}else{Shape::Result(payload)})
            }
            A::ErrorZero|A::ErrorOverflow|A::ErrorIndex=>2,
            A::ErrorCode=>{expect!(0,env,2);0}
            A::TryAdd|A::TrySub|A::TryMul|A::TryDiv|A::TryRem=>{
                expect!(0,env,0);expect!(1,env,0);self.types.add(Shape::Result(0))
            }
            A::TryAt=>{
                let elem=self.types.fresh();let seq=self.types.add(Shape::Seq(elem));
                expect!(0,env,seq);expect!(1,env,0);
                self.require_element(elem,s);
                self.types.add(Shape::Result(elem))
            }
            A::OptMatch|A::ResMatch=>{
                let payload=self.types.fresh();self.payloads.push((payload,loc(s)));
                let sum=self.types.add(if op==A::OptMatch{Shape::Option(payload)}else{Shape::Result(payload)});
                expect!(0,env,sum);
                let item=*next;*next+=1;let mut selected=env.clone();
                selected.insert("it".into(),Binding{local:item,ty:payload});
                let result=arg!(1,&selected);
                let error=if op==A::ResMatch{
                    let id=*next;*next+=1;
                    let mut failure=env.clone();failure.insert("it".into(),Binding{local:id,ty:2});
                    expect!(2,&failure,result);Some(id)
                }else{
                    // A None branch inherits the OUTER scope, not a fictional payload.
                    expect!(2,env,result);None
                };
                return Ok(self.node(e,TempKind::AdtMatch{op,item,error,args:out},result))
            }
        };
        Ok(self.node(e,TempKind::AdtApply{op,args:out},ty))
    }
    fn text_apply(&mut self,e:&Expr,op:TextOp,args:&[Expr],env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        use TextOp as X;
        let s=&e.span;
        if args.len()!=op.arity(){return Err(err(s,"wrong text operation argument count"))}
        let mut out=Vec::with_capacity(args.len());
        macro_rules! expect {
            ($n:expr,$ty:expr)=>{{let a=self.infer(&args[$n],env,next,calls)?;self.types.unify(a.ty,$ty,s)?;out.push(a);}}
        }
        let ty=match op{
            X::Concat=>{expect!(0,3);expect!(1,3);3},
            X::Len|X::Bytes=>{expect!(0,3);0},
            X::Eq|X::Contains|X::Starts|X::Ends=>{expect!(0,3);expect!(1,3);1},
            X::IsBlankAscii=>{expect!(0,3);1},
            X::TrimAscii=>{expect!(0,3);3},
            X::FromI64=>{expect!(0,0);3},
            X::FromBool=>{expect!(0,1);3},
            X::At=>{expect!(0,3);expect!(1,0);self.types.add(Shape::Result(0))},
            X::Slice=>{expect!(0,3);expect!(1,0);expect!(2,0);self.types.add(Shape::Result(3))},
            X::ParseI64=>{expect!(0,3);self.types.add(Shape::Result(0))},
            X::ErrorInvalidText=>2,
        };
        Ok(self.node(e,TempKind::TextApply{op,args:out},ty))
    }
    fn vec_apply(&mut self,e:&Expr,op:VecOp,args:&[Expr],env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        use VecOp as V;
        let s=&e.span;
        if args.len()!=op.arity(){return Err(err(s,"wrong vector operation argument count"))}
        let mut out=Vec::with_capacity(args.len());
        macro_rules! arg {
            ($n:expr,$env:expr)=>{{let a=self.infer(&args[$n],$env,next,calls)?;let t=a.ty;out.push(a);t}}
        }
        macro_rules! expect {
            ($n:expr,$env:expr,$t:expr)=>{{let t=arg!($n,$env);self.types.unify(t,$t,s)?;}}
        }
        let ty=match op{
            V::Push|V::Concat|V::Find|V::FindIndex=>{
                let elem=self.types.fresh();let seq=self.types.add(Shape::Seq(elem));
                expect!(0,env,seq);self.require_element(elem,s);
                match op{
                    V::Push=>{expect!(1,env,elem);seq}
                    V::Concat=>{expect!(1,env,seq);seq}
                    V::Find|V::FindIndex=>{
                        let item=*next;*next+=1;let mut scoped=env.clone();
                        scoped.insert("it".into(),Binding{local:item,ty:elem});
                        expect!(1,&scoped,1);
                        let t=self.types.add(Shape::Option(if op==V::Find{elem}else{0}));
                        return Ok(self.node(e,TempKind::VecFind{op,item,args:out},t))
                    }
                    _=>unreachable!()
                }
            }
            V::Repeat=>{
                let elem=arg!(0,env);self.require_element(elem,s);expect!(1,env,0);
                self.types.add(Shape::Seq(elem))
            }
            V::Split=>{expect!(0,env,3);expect!(1,env,3);self.types.add(Shape::Seq(3))}
            V::Join=>{let seq=self.types.add(Shape::Seq(3));expect!(0,env,seq);expect!(1,env,3);3}
            V::Sort=>{
                let elem=self.types.fresh();let seq=self.types.add(Shape::Seq(elem));
                expect!(0,env,seq);self.require_element(elem,s);self.sort_keys.push((elem,loc(s)));seq
            }
            V::SortBy=>{
                let elem=self.types.fresh();let seq=self.types.add(Shape::Seq(elem));
                expect!(0,env,seq);self.require_element(elem,s);
                let item=*next;*next+=1;let mut scoped=env.clone();
                scoped.insert("it".into(),Binding{local:item,ty:elem});
                let key=arg!(1,&scoped);self.sort_keys.push((key,loc(s)));
                return Ok(self.node(e,TempKind::VecFind{op,item,args:out},seq))
            }
            V::Slice=>{
                if !self.types.allow_vec_payload{return Err(err(s,"recoverable vector slicing requires SPL15"))}
                let elem=self.types.fresh();let seq=self.types.add(Shape::Seq(elem));
                expect!(0,env,seq);self.require_element(elem,s);
                expect!(1,env,0);expect!(2,env,0);
                self.types.add(Shape::Result(seq))
            }
        };
        Ok(self.node(e,TempKind::VecApply{op,args:out},ty))
    }
    fn control_apply(&mut self,e:&Expr,op:ControlOp,args:&[Expr],env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        use ControlOp as C;
        let s=&e.span;
        if args.len()!=op.arity(){return Err(err(s,"wrong structured control argument count"))}
        let mut out=Vec::with_capacity(args.len());
        macro_rules! arg {
            ($n:expr,$env:expr)=>{{let a=self.infer(&args[$n],$env,next,calls)?;let t=a.ty;out.push(a);t}}
        }
        macro_rules! expect {
            ($n:expr,$env:expr,$t:expr)=>{{let t=arg!($n,$env);self.types.unify(t,$t,s)?;}}
        }
        match op{
            C::Range=>{
                expect!(0,env,0);expect!(1,env,0);
                let ty=self.types.add(Shape::Seq(0));
                Ok(self.node(e,TempKind::ControlApply{op,args:out},ty))
            }
            C::FoldUntil|C::While=>{
                let mut scoped=env.clone();
                let item=if op==C::FoldUntil{
                    let elem=self.types.fresh();let seq=self.types.add(Shape::Seq(elem));
                    expect!(0,env,seq);self.require_element(elem,s);
                    let i=*next;*next+=1;scoped.insert("it".into(),Binding{local:i,ty:elem});Some(i)
                }else{
                    // No new it binding. If the loop is nested in an outer
                    // iterator, that lexical item remains visible.
                    expect!(0,env,0);None
                };
                // Seed sees the original environment, not its new state/item.
                let ty=arg!(1,env);let acc=*next;*next+=1;
                scoped.insert("acc".into(),Binding{local:acc,ty});
                expect!(2,&scoped,1);expect!(3,&scoped,ty);
                Ok(self.node(e,TempKind::ControlLoop{op,item,acc,args:out},ty))
            }
        }
    }
    /// Type of one record field; an SPL23 list field is a fresh sequence type.
    fn field_tid(&mut self,t:FieldType)->Tid{
        use crate::spl3_record::ListElem as L;
        match t{FieldType::I64=>0,FieldType::Bool=>1,FieldType::Text=>3,FieldType::F64=>F64_TID,
            FieldType::List(e)=>{let elem=match e{L::I64=>0,L::Bool=>1,L::Text=>3,L::F64=>F64_TID};self.types.add(Shape::Seq(elem))}
            FieldType::Dict(e)=>{let elem=match e{L::I64=>0,L::Bool=>1,L::Text=>3,L::F64=>F64_TID};self.types.add(Shape::Dict(elem))}}
    }
    /// SPL19+ only: float_ops is nonempty only when the f64 arena slot exists.
    fn float_apply(&mut self,e:&Expr,op:FloatOp,args:&[Expr],env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        use FloatOp as F;
        let s=&e.span;
        if args.len()!=op.arity(){return Err(err(s,"wrong float operation argument count"))}
        if op==F::Sum&&!self.types.allow_float_vec{return Err(err(s,"float vector sum requires SPL20"))}
        let ints=self.types.add(Shape::Seq(0));
        let operand=match op{F::Parse|F::TextCodes|F::TextToBytes|F::TextCmp=>3,F::TextFromCodes|F::TextFromBytes=>ints,F::FromI64|F::BitAnd|F::BitOr|F::BitXor|F::BitNot|F::Shl|F::Shr|F::Ushr|F::TextFromCode|F::ErrorCustom=>0,F::Sum=>self.types.add(Shape::Seq(F64_TID)),_=>F64_TID};
        // float.pow takes an f64 base and an f64 exponent; all SPL23 ops take f64.
        // float.fixed takes f64 then i64; debug.trace takes text then any value.
        let operands:Vec<Option<Tid>>=match op{F::GlMap=>vec![Some(3),Some(0),Some(self.types.add(Shape::Seq(F64_TID)))],F::Fixed=>vec![Some(F64_TID),Some(0)],F::Trace=>vec![Some(3),None],F::TextOf=>vec![None],F::TextFmt=>vec![Some(3),None],F::TextByte=>vec![Some(3),Some(0)],F::TextCut=>vec![Some(3),Some(0),Some(0)],F::IsDigit|F::IsAlpha|F::IsSpace=>vec![Some(0)],_=>vec![Some(operand);args.len()]};
        let mut out=Vec::with_capacity(args.len());
        for (arg,want) in args.iter().zip(operands){
            let a=self.infer(arg,env,next,calls)?;if let Some(w)=want{self.types.unify(a.ty,w,s)?;}out.push(a);
        }
        match op{
            F::TextOf=>self.shown.push((out[0].ty,loc(s))),
            F::TextFmt=>{let item=self.types.fresh();let seq=self.types.add(Shape::Seq(item));self.types.unify(out[1].ty,seq,s)?;self.require_element(item,s);self.shown.push((item,loc(s)))}
            _=>{}
        }
        let ty=match op{
            F::Parse|F::Add|F::Sub|F::Mul|F::Div|F::Sum=>self.types.add(Shape::Result(F64_TID)),
            F::FromI64|F::Neg|F::AddT|F::SubT|F::MulT|F::DivT|F::Sqrt|F::Floor|F::Ceil|F::Round|F::Abs|F::Min|F::Max|F::Pow=>F64_TID,
            F::Int|F::BitAnd|F::BitOr|F::BitXor|F::BitNot|F::Shl|F::Shr|F::Ushr|F::TextCmp=>0,
            F::TextFromCode|F::TextFromCodes=>3,
            F::ErrorCustom=>2,
            F::TextCodes|F::TextToBytes=>self.types.add(Shape::Seq(0)),
            F::TextFromBytes=>self.types.add(Shape::Result(3)),
            F::GlMap=>{let list=self.types.add(Shape::Seq(F64_TID));self.types.add(Shape::Result(list))}
            F::Ne=>1,
            F::ToI64=>self.types.add(Shape::Result(0)),
            F::ToText|F::Fixed|F::TextOf|F::TextFmt=>3,
            F::Trace=>out[1].ty,
            F::Eq|F::Lt|F::Le|F::Gt|F::Ge|F::IsDigit|F::IsAlpha|F::IsSpace=>1,
            F::TextByte=>0,
            F::TextCut=>3,
        };
        Ok(self.node(e,TempKind::FloatApply{op,args:out},ty))
    }
    /// SPL22 only. Keys are text; capacities are checked at run time, so even
    /// an out-of-range literal is well typed here.
    fn dict_apply(&mut self,e:&Expr,op:DictOp,args:&[Expr],env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        use DictOp as D;
        let s=&e.span;
        if args.len()!=op.arity(){return Err(err(s,"wrong dictionary operation argument count"))}
        let value=self.types.fresh();let dict=self.types.add(Shape::Dict(value));
        self.dict_values.push((value,loc(s)));
        let operands=match op{
            D::Empty=>vec![0],
            D::Len|D::Keys|D::Values=>vec![dict],
            D::Get|D::Has=>vec![dict,3],
            D::Set|D::SetIfRoom=>vec![dict,3,value],
        };
        let mut out=Vec::with_capacity(args.len());
        for (arg,t) in args.iter().zip(operands){
            let a=self.infer(arg,env,next,calls)?;self.types.unify(a.ty,t,s)?;out.push(a);
        }
        let ty=match op{
            D::Empty|D::Set|D::SetIfRoom=>dict,
            D::Get=>self.types.add(Shape::Option(value)),
            D::Has=>1,
            D::Len=>0,
            D::Keys=>self.types.add(Shape::Seq(3)),
            D::Values=>self.types.add(Shape::Seq(value)),
        };
        Ok(self.node(e,TempKind::DictApply{op,args:out},ty))
    }
    fn apply(&mut self,e:&Expr,op:Op,args:&[Expr],env:&Env,next:&mut LocalId,calls:&mut BTreeSet<DefId>)->Result<TempExpr,Diagnostic>{
        use Op::*;
        let s=&e.span;
        if args.len()!=op.arity(){return Err(err(s,"wrong argument count"))}
        let mut out=Vec::with_capacity(args.len());
        // Infer child in the given scope before applying expected type. The order
        // is also the deterministic order of the reference's constraint checks.
        macro_rules! arg {
            ($n:expr,$env:expr)=>{{let a=self.infer(&args[$n],$env,next,calls)?;let t=a.ty;out.push(a);t}}
        }
        macro_rules! expect {
            ($n:expr,$env:expr,$t:expr)=>{{let t=arg!($n,$env);self.types.unify(t,$t,s)?;}}
        }
        let ty=match op {
            Add|Sub|Mul|Div|Rem|Min|Max|Lt|Le|Gt|Ge=>{
                expect!(0,env,0);expect!(1,env,0);
                if matches!(op,Lt|Le|Gt|Ge){1}else{0}
            }
            Eq|Ne=>{let t=arg!(0,env);expect!(1,env,t);self.scalars.push((t,loc(s)));1}
            And|Or=>{expect!(0,env,1);expect!(1,env,1);1}
            Not=>{expect!(0,env,1);1}
            If=>{expect!(0,env,1);let t=arg!(1,env);expect!(2,env,t);t}
            Get=>{
                let product=arg!(0,env);expect!(1,env,0);
                let index=match args[1].kind {ExprKind::Int(v)=>v,_=>return Err(err(&args[1].span,"tuple projection requires integer literal"))};
                if !(0..8).contains(&index){return Err(err(&args[1].span,"tuple field must be 0..7"))}
                let target=self.types.fresh();
                self.projections.push(Projection{product,field:index as usize,target,span:loc(s)});
                self.scalars.push((target,loc(s)));target
            }
            Len|Sum|At|Put|Map|Keep|All|Any|Fold=>{
                let elem=self.types.fresh();let seq=self.types.add(Shape::Seq(elem));
                expect!(0,env,seq);self.require_element(elem,s);
                match op{
                    Len=>0,Sum=>{self.types.unify(elem,0,s)?;0},
                    At=>{expect!(1,env,0);elem},
                    Put=>{expect!(1,env,0);expect!(2,env,elem);seq},
                    Map|Keep|All|Any|Fold=>{
                        let item=*next;*next+=1;
                        let mut scoped=env.clone();scoped.insert("it".into(),Binding{local:item,ty:elem});
                        let (ty,acc)=match op {
                            Map=>{let t=arg!(1,&scoped);self.require_element(t,s);(self.types.add(Shape::Seq(t)),None)},
                            Fold=>{
                                let t=arg!(1,env);let acc=*next;*next+=1;
                                scoped.insert("acc".into(),Binding{local:acc,ty:t});
                                expect!(2,&scoped,t);(t,Some(acc))
                            }
                            _=>{expect!(1,&scoped,1);(if op==Keep{seq}else{1},None)}
                        };
                        return Ok(self.node(e,TempKind::Iterate{op,item,acc,args:out},ty))
                    }
                    _=>unreachable!()
                }
            }
        };
        Ok(self.node(e,TempKind::Apply{op,args:out},ty))
    }
    fn resolve_projections(&mut self)->Result<(),Diagnostic>{
        let mut pending=std::mem::take(&mut self.projections);
        while !pending.is_empty(){
            let mut next=Vec::new();let mut progress=false;
            for p in pending {
                match self.types.entries[self.types.root(p.product)].clone(){
                    Shape::Unknown=>next.push(p),
                    Shape::Tuple(fields)=>{
                        let Some(t)=fields.get(p.field) else{return Err(err(&p.span,"tuple field index out of bounds"))};
                        self.types.unify(p.target,*t,&p.span)?;progress=true;
                    }
                    _=>return Err(err(&p.span,"get requires a tuple")),
                }
            }
            if !progress && !next.is_empty(){return Err(err(&next[0].span,"tuple shape ambiguous; constrain via a tuple seed or a call"))}
            pending=next;
        }
        Ok(())
    }
    fn finish(&self,e:TempExpr)->Result<CheckedExpr,Diagnostic>{
        let ty=self.types.resolved(e.ty).ok_or_else(||err(&e.span,"unresolved expression type"))?;
        let vec_finish=|args:Vec<TempExpr>|args.into_iter().map(|x|self.finish(x)).collect::<Result<Vec<_>,_>>();
        let kind=match e.kind{
            TempKind::Int(x)=>CheckedKind::Int(x),TempKind::Bool(x)=>CheckedKind::Bool(x),TempKind::Text(x)=>CheckedKind::Text(x),TempKind::Local(x)=>CheckedKind::Local(x),
            TempKind::Seq(xs)=>CheckedKind::Seq(vec_finish(xs)?),TempKind::Tuple(xs)=>CheckedKind::Tuple(vec_finish(xs)?),
            TempKind::Apply{op,args}=>CheckedKind::Apply{op,args:vec_finish(args)?},
            TempKind::RecordApply{op,args}=>CheckedKind::RecordApply{op,args:vec_finish(args)?},
            TempKind::AdtApply{op,args}=>CheckedKind::AdtApply{op,args:vec_finish(args)?},
            TempKind::TextApply{op,args}=>CheckedKind::TextApply{op,args:vec_finish(args)?},
            TempKind::VecApply{op,args}=>CheckedKind::VecApply{op,args:vec_finish(args)?},
            TempKind::VecFind{op,item,args}=>CheckedKind::VecFind{op,item,args:vec_finish(args)?},
            TempKind::ControlApply{op,args}=>CheckedKind::ControlApply{op,args:vec_finish(args)?},
            TempKind::FloatApply{op,args}=>CheckedKind::FloatApply{op,args:vec_finish(args)?},
            TempKind::DictApply{op,args}=>CheckedKind::DictApply{op,args:vec_finish(args)?},
            TempKind::ControlLoop{op,item,acc,args}=>CheckedKind::ControlLoop{op,item,acc,args:vec_finish(args)?},
            TempKind::AdtMatch{op,item,error,args}=>CheckedKind::AdtMatch{op,item,error,args:vec_finish(args)?},
            TempKind::Call{func,args}=>CheckedKind::Call{func,args:vec_finish(args)?},
            TempKind::Iterate{op,item,acc,args}=>CheckedKind::Iterate{op,item,acc,args:vec_finish(args)?},
            TempKind::Let{local,args}=>CheckedKind::Let{local,args:vec_finish(args)?},
            TempKind::Float(bits)=>CheckedKind::Float(bits),
        };
        Ok(CheckedExpr{kind,ty,span:e.span})
    }
}
pub fn check(module:&Module)->Result<CheckedModule,Diagnostic>{
    check_with_signatures(module,&BTreeMap::new())
}
/// SPL2 project entry point: explicit public interfaces constrain the same
/// checker before any function body is inferred. Old R2 uses an empty map.
pub fn check_with_signatures(module:&Module,declared:&BTreeMap<String,ExportSignature>)->Result<CheckedModule,Diagnostic>{
    check_with_project(module,declared,&BTreeMap::new(),&[])
}
/// Fully linked SPL3 project. Record op symbols are already resolved by the
/// loader to stable schema indexes. R2/SPL2 supply empty record tables.
pub fn check_with_project(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema])->Result<CheckedModule,Diagnostic>{
    check_with_project_adt(module,declared,record_ops,records,&BTreeMap::new())
}
/// SPL4 only: explicitly resolved ADT operations. An empty map preserves the
/// old dialects and cannot implicitly interpret names as sum constructors.
pub fn check_with_project_adt(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>)->Result<CheckedModule,Diagnostic>{
    check_with_project_text(module,declared,record_ops,records,adt_ops,&BTreeMap::new())
}
/// SPL5-only text operations. Earlier revisions pass an empty text map
/// and cannot introduce text literals or public text annotations.
pub fn check_with_project_text(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>)->Result<CheckedModule,Diagnostic>{
    check_with_project_vec(module,declared,record_ops,records,adt_ops,text_ops,&BTreeMap::new())
}
/// SPL6 only: flat sequences of scalars, owned text, or nominal records,
/// plus general length-bounded growth and short-circuit find operations.
pub fn check_with_project_vec(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>)->Result<CheckedModule,Diagnostic>{
    check_with_project_control(module,declared,record_ops,records,adt_ops,text_ops,vec_ops,&BTreeMap::new())
}
/// SPL7-only bounded structured control. All earlier dialects pass an empty
/// control-op map, preserving their existing accepted syntax and behavior.
pub fn check_with_project_control(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>,control_ops:&BTreeMap<String,ControlOp>)->Result<CheckedModule,Diagnostic>{
    check_project_impl(module,declared,record_ops,records,adt_ops,text_ops,vec_ops,control_ops,&FloatMap::new(),&DictMap::new(),false,false,false,false,false,false)
}
/// SPL11: the host supplies the typed root main parameters. This only enables
/// entry-point typing; no host effect is a language expression.
pub fn check_with_project_host(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>,control_ops:&BTreeMap<String,ControlOp>)->Result<CheckedModule,Diagnostic>{
    check_project_impl(module,declared,record_ops,records,adt_ops,text_ops,vec_ops,control_ops,&FloatMap::new(),&DictMap::new(),true,false,false,false,false,false)
}
/// SPL15 only: a sum can wrap one flat vector with the same immutable value
/// semantics as an ordinary vector. No new sequence element types are allowed.
pub fn check_with_project_vector_payload(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>,control_ops:&BTreeMap<String,ControlOp>)->Result<CheckedModule,Diagnostic>{
    check_project_impl(module,declared,record_ops,records,adt_ops,text_ops,vec_ops,control_ops,&FloatMap::new(),&DictMap::new(),true,true,false,false,false,false)
}
/// SPL16 only: nominal record fields may also be owned immutable Text.
/// Schema field types remain nonrecursive; existing public nominal types and
/// flat vector/ADT restrictions are unchanged.
pub fn check_with_project_text_fields(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>,control_ops:&BTreeMap<String,ControlOp>)->Result<CheckedModule,Diagnostic>{
    check_project_impl(module,declared,record_ops,records,adt_ops,text_ops,vec_ops,control_ops,&FloatMap::new(),&DictMap::new(),true,true,true,false,false,false)
}
/// SPL19 only: finite scalar f64 on top of the SPL16 surface (host main,
/// vector payloads and Text fields). f64 is not a sequence element, tuple
/// field or record field, and has no implicit conversion or core operator.
pub fn check_with_project_float(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>,control_ops:&BTreeMap<String,ControlOp>,float_ops:&FloatMap)->Result<CheckedModule,Diagnostic>{
    check_project_impl(module,declared,record_ops,records,adt_ops,text_ops,vec_ops,control_ops,float_ops,&DictMap::new(),true,true,true,true,false,false)
}
/// SPL20 only: the SPL19 surface plus flat [f64] vectors, usable wherever a
/// flat vector is, and float.sum. Tuples, record fields, nesting and the core
/// sum/equality operators still exclude f64.
pub fn check_with_project_float_vec(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>,control_ops:&BTreeMap<String,ControlOp>,float_ops:&FloatMap)->Result<CheckedModule,Diagnostic>{
    check_project_impl(module,declared,record_ops,records,adt_ops,text_ops,vec_ops,control_ops,float_ops,&DictMap::new(),true,true,true,true,true,false)
}
/// SPL22 only: the SPL20 surface plus bounded text-keyed dictionaries of flat
/// values. A dictionary may be a parameter, result, branch or loop state, but
/// never sits inside another container or a record.
pub fn check_with_project_dict(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>,control_ops:&BTreeMap<String,ControlOp>,float_ops:&FloatMap,dict_ops:&DictMap)->Result<CheckedModule,Diagnostic>{
    check_project_impl(module,declared,record_ops,records,adt_ops,text_ops,vec_ops,control_ops,float_ops,dict_ops,true,true,true,true,true,true)
}
fn check_project_impl(module:&Module,declared:&BTreeMap<String,ExportSignature>,record_ops:&BTreeMap<String,RecordOp>,records:&[RecordSchema],adt_ops:&BTreeMap<String,AdtOp>,text_ops:&BTreeMap<String,TextOp>,vec_ops:&BTreeMap<String,VecOp>,control_ops:&BTreeMap<String,ControlOp>,float_ops:&FloatMap,dict_ops:&DictMap,host:bool,allow_vec_payload:bool,allow_text_fields:bool,allow_float:bool,allow_float_vec:bool,allow_dict:bool)->Result<CheckedModule,Diagnostic>{
    let root=Span{line:1,col:1};
    // Only the SPL23 table registers bit operations.
    let spl23=float_ops.values().any(|op|*op==FloatOp::BitAnd);
    let enable_control=!control_ops.is_empty();
    let enable_vec=!vec_ops.is_empty()||enable_control||host;
    let enable_text=!text_ops.is_empty()||enable_vec;
    let enable_adt=!adt_ops.is_empty()||enable_text;
    if records.len()>128{return Err(err(&root,"too many project record schemas"))}
    let mut record_names=BTreeSet::new();
    for r in records{
        validate_schema(r).map_err(|m|err(&root,m))?;
        if !allow_text_fields&&!r.is_copy(){return Err(err(&root,"text record fields require SPL16"))}
        if !record_names.insert(&r.name){return Err(err(&root,format!("duplicate nominal record '{}'",r.name)))}
    }
    for (name,op) in record_ops{
        if Op::parse(name).is_some()||matches!(name.as_str(),"true"|"false"|"it"|"acc")||op.arity(records).is_none(){
            return Err(err(&root,format!("invalid resolved record operation '{name}'")))
        }
    }
    for name in adt_ops.keys(){
        if Op::parse(name).is_some()||record_ops.contains_key(name)||matches!(name.as_str(),"true"|"false"|"it"|"acc"){
            return Err(err(&root,format!("invalid resolved ADT operation '{name}'")))
        }
    }
    for name in text_ops.keys(){
        if Op::parse(name).is_some()||record_ops.contains_key(name)||adt_ops.contains_key(name)||matches!(name.as_str(),"true"|"false"|"it"|"acc"){
            return Err(err(&root,format!("invalid resolved text operation '{name}'")))
        }
    }
    for name in vec_ops.keys(){
        if Op::parse(name).is_some()||record_ops.contains_key(name)||adt_ops.contains_key(name)||text_ops.contains_key(name)||matches!(name.as_str(),"true"|"false"|"it"|"acc"){
            return Err(err(&root,format!("invalid resolved vector operation '{name}'")))
        }
    }
    for name in control_ops.keys(){
        if Op::parse(name).is_some()||record_ops.contains_key(name)||adt_ops.contains_key(name)||text_ops.contains_key(name)||vec_ops.contains_key(name)||matches!(name.as_str(),"true"|"false"|"it"|"acc"){
            return Err(err(&root,format!("invalid resolved control operation '{name}'")))
        }
    }
    for name in float_ops.keys(){
        if Op::parse(name).is_some()||record_ops.contains_key(name)||adt_ops.contains_key(name)||text_ops.contains_key(name)||vec_ops.contains_key(name)||control_ops.contains_key(name)||matches!(name.as_str(),"true"|"false"|"it"|"acc"){
            return Err(err(&root,format!("invalid resolved float operation '{name}'")))
        }
    }
    for name in dict_ops.keys(){
        if Op::parse(name).is_some()||record_ops.contains_key(name)||adt_ops.contains_key(name)||text_ops.contains_key(name)||vec_ops.contains_key(name)||control_ops.contains_key(name)||float_ops.contains_key(name)||matches!(name.as_str(),"true"|"false"|"it"|"acc"){
            return Err(err(&root,format!("invalid resolved dictionary operation '{name}'")))
        }
    }
    let mut c=Checker{types:Types::new(records,enable_vec,allow_vec_payload,allow_float),float_ops:float_ops.clone(),dict_ops:dict_ops.clone(),dict_values:Vec::new(),shown:Vec::new(),sort_keys:Vec::new(),sigs:Vec::new(),names:BTreeMap::new(),scalars:Vec::new(),projections:Vec::new(),record_ops:record_ops.clone(),adt_ops:adt_ops.clone(),text_ops:text_ops.clone(),vec_ops:vec_ops.clone(),control_ops:control_ops.clone(),elements:Vec::new(),empty_seqs:Vec::new(),payloads:Vec::new()};
    c.types.allow_float_vec=allow_float_vec;
    c.types.allow_dict=allow_dict;
    c.types.allow_nested=spl23;
    if module.funcs.is_empty(){return Err(Diagnostic{span:Span{line:1,col:1},message:"empty module".into()})}
    if module.funcs.len()>4096{return Err(err(&module.funcs[4096].span,"too many functions"))}
    for f in &module.funcs{
        let id=c.sigs.len();
        if c.record_ops.contains_key(&f.name){return Err(err(&f.span,"record operation collides with function"))}
        if c.adt_ops.contains_key(&f.name){return Err(err(&f.span,"structured operation collides with function"))}
        if c.text_ops.contains_key(&f.name){return Err(err(&f.span,"text operation collides with function"))}
        if c.vec_ops.contains_key(&f.name){return Err(err(&f.span,"vector operation collides with function"))}
        if c.control_ops.contains_key(&f.name){return Err(err(&f.span,"control operation collides with function"))}
        if c.float_ops.contains_key(&f.name){return Err(err(&f.span,"float operation collides with function"))}
        if c.dict_ops.contains_key(&f.name){return Err(err(&f.span,"dictionary operation collides with function"))}
        if c.names.insert(f.name.clone(),id).is_some(){return Err(err(&f.span,"duplicate function"))}
        if host && f.name=="main" && f.params.len()>2{return Err(err(&f.span,"host main accepts zero, one or two parameters"))}
        if f.params.len()>16{return Err(err(&f.span,"too many parameters"))}
        if f.params.iter().collect::<BTreeSet<_>>().len()!=f.params.len(){return Err(err(&f.span,"duplicate parameter"))}
        let params=(0..f.params.len()).map(|_|c.types.fresh()).collect::<Vec<_>>();
        let ret=c.types.fresh();
        c.sigs.push(Signature{name:f.name.clone(),params,ret,span:loc(&f.span)});
    }
    // Reject stale/missing export names even if the module loader was bypassed.
    for name in declared.keys(){
        if !c.names.contains_key(name){
            return Err(Diagnostic{span:Span{line:1,col:1},message:format!("exported function '{name}' is not defined")})
        }
    }
    // Seed all interfaces before checking any body/call. This supports
    // independently declared tuple projections, typed empty arrays, and
    // fixed public argument/return types even when no caller uses them.
    for sig in &c.sigs{
        if host && sig.name=="main"{
            // Seed even unused argv/input before body inference and exported
            // calls. The host supplies argv as a flat text sequence, input as
            // strict UTF-8 text. The inferred return type is unchanged.
            // SPL23: an input parameter named `bytes` receives the raw file as
            // [i64], one element per byte (0 to 255), with no UTF-8 check.
            let raw=spl23&&module.funcs.iter().any(|f|f.name=="main"&&f.params.get(1).is_some_and(|p|p=="bytes"||p=="p1_bytes"));
            let parameters=[Type::OwnedSeq(Box::new(Type::Text)),if raw{Type::Seq(Scalar::I64)}else{Type::Text}];
            for (&inferred,explicit) in sig.params.iter().zip(&parameters){
                let t=c.types.declared_type(explicit,&sig.span)?;
                c.types.unify(inferred,t,&sig.span)?;
            }
        }
        if let Some(public)=declared.get(&sig.name){
            fn contains_text(t:&Type)->bool{
                match t{Type::Text=>true,Type::Option(x)|Type::Result(x)=>matches!(x.as_ref(),Type::Text),_=>false}
            }
            if !enable_text && public.params.iter().chain(std::iter::once(&public.ret)).any(contains_text){
                return Err(err(&sig.span,"text interface requires SPL5"))
            }
            if !enable_adt && public.params.iter().chain(std::iter::once(&public.ret)).any(|t|matches!(t,Type::Option(_)|Type::Result(_)|Type::Error)){
                return Err(err(&sig.span,"structured-error interface requires SPL4"))
            }
            if sig.params.len()!=public.params.len(){
                return Err(err(&sig.span,format!("export signature for '{}' expects {} parameters, definition has {}",sig.name,public.params.len(),sig.params.len())))
            }
            for (&inferred,explicit) in sig.params.iter().zip(&public.params){
                let t=c.types.declared_type(explicit,&sig.span)?;
                c.types.unify(inferred,t,&sig.span)?;
            }
            let t=c.types.declared_type(&public.ret,&sig.span)?;
            c.types.unify(sig.ret,t,&sig.span)?;
        }
    }
    if spl23&&host&&let Some([init,view,update])=window_functions(module.funcs.iter().map(|f|f.name.as_str())){
        // init [args] = STATE; view STATE = text; update STATE id value = STATE
        for (i,counts,form) in [(init,0..=1,"init` takes nothing or the arguments"),(view,1..=1,"view` takes the state"),(update,3..=3,"update` takes the state, an id and a value")]{
            if !counts.contains(&c.sigs[i].params.len()){return Err(err(&c.sigs[i].span,format!("window program: `{form}")))}
        }
        let state=c.sigs[init].ret;
        let text=c.types.declared_type(&Type::Text,&c.sigs[view].span)?;
        let args=c.types.declared_type(&Type::OwnedSeq(Box::new(Type::Text)),&c.sigs[init].span)?;
        let pairs=[(init,c.sigs[init].params.first().copied(),args),(view,Some(c.sigs[view].params[0]),state),(view,Some(c.sigs[view].ret),text),
            (update,Some(c.sigs[update].params[0]),state),(update,Some(c.sigs[update].params[1]),text),(update,Some(c.sigs[update].params[2]),text),(update,Some(c.sigs[update].ret),state)];
        for (i,inferred,wanted) in pairs{
            if let Some(t)=inferred{let span=c.sigs[i].span.clone();c.types.unify(t,wanted,&span)?;}
        }
    }
    if spl23&&host&&let Some([init,ask,reply])=job_functions(module.funcs.iter().map(|f|f.name.as_str())){
        // init [args] = STATE; ask STATE = [text]; reply STATE status answer = STATE
        for (i,counts,form) in [(init,0..=1,"init` takes nothing or the arguments"),(ask,1..=1,"ask` takes the state"),(reply,3..=3,"reply` takes the state, a status and an answer")]{
            if !counts.contains(&c.sigs[i].params.len()){return Err(err(&c.sigs[i].span,format!("job program: `{form}")))}
        }
        let state=c.sigs[init].ret;
        let texts=c.types.declared_type(&Type::OwnedSeq(Box::new(Type::Text)),&c.sigs[ask].span)?;
        let number=c.types.declared_type(&Type::I64,&c.sigs[reply].span)?;
        let pairs=[(init,c.sigs[init].params.first().copied(),texts),(ask,Some(c.sigs[ask].params[0]),state),(ask,Some(c.sigs[ask].ret),texts),
            (reply,Some(c.sigs[reply].params[0]),state),(reply,Some(c.sigs[reply].params[1]),number),(reply,Some(c.sigs[reply].params[2]),texts),(reply,Some(c.sigs[reply].ret),state)];
        for (i,inferred,wanted) in pairs{
            if let Some(t)=inferred{let span=c.sigs[i].span.clone();c.types.unify(t,wanted,&span)?;}
        }
    }
    let mut temps=Vec::with_capacity(module.funcs.len());
    for (i,f) in module.funcs.iter().enumerate(){
        if f.params.iter().any(|p|c.names.contains_key(p)){return Err(err(&f.span,"parameter collides with a function"))}
        let sig=&c.sigs[i];
        let env=f.params.iter().zip(&sig.params).enumerate().map(|(j,(n,&ty))|(n.clone(),Binding{local:j,ty})).collect::<Env>();
        let ret=sig.ret;let mut next=env.len();let mut calls=BTreeSet::new();
        let body=c.infer(&f.body,&env,&mut next,&mut calls)?;
        c.types.unify(body.ty,ret,&f.span)?;
        temps.push(TempFunc{body,calls})
    }
    c.resolve_projections()?;
    for (t,s) in &c.scalars{if c.types.scalar(*t).is_none(){return Err(err(s,"element/scalar type ambiguous or not scalar"))}}
    for (t,s) in &c.elements{if !c.types.valid_element(*t){
        let empty=allow_float_vec&&c.empty_seqs.contains(t);
        return Err(err(s,if empty{"sequence element type ambiguous or not flat scalar/f64/text/nominal record; nothing tells the type of this empty `[]`, so write `vec.repeat 0 0` for [i64] or `vec.repeat \"\" 0` for [text]"}else if allow_float_vec{"sequence element type ambiguous or not flat scalar/f64/text/nominal record"}else{"sequence element type ambiguous or not flat scalar/text/nominal record"}))
    }}
    for (t,s) in &c.payloads{if c.types.payload(*t).is_none(){return Err(err(s,if allow_float{"ADT payload type ambiguous or not scalar/f64/nominal record/text/flat sequence"}else if allow_vec_payload{"ADT payload type ambiguous or not scalar/nominal record/text/flat sequence"}else if enable_text{"ADT payload type ambiguous or not scalar/nominal record/text"}else{"ADT payload type ambiguous or not scalar/nominal record"}))}}
    for (t,s) in &c.shown{if !matches!(c.types.resolved(*t),Some(Type::I64|Type::Bool|Type::Text|Type::F64)){return Err(err(s,"text.of and text.fmt show only i64, bool, text or f64"))}}
    for (t,s) in &c.sort_keys{if !matches!(c.types.resolved(*t),Some(Type::I64|Type::Bool|Type::Text|Type::F64)){return Err(err(s,"sort key must be i64, bool, text or f64"))}}
    for (t,s) in &c.dict_values{if c.types.dict_value(*t).is_none(){return Err(err(s,"dictionary value type ambiguous or not flat scalar/f64/text/nominal record"))}}
    for sig in &c.sigs{
        if !sig.params.iter().chain(std::iter::once(&sig.ret)).all(|&x|c.types.resolved(x).is_some()){
            return Err(err(&sig.span,"ambiguous signature; constrain uses or pass typed values"))
        }
        if !host && sig.name=="main" && !sig.params.is_empty(){return Err(err(&sig.span,"main must not have parameters"))}
    }
    // Materialize only fully checked expressions before the emitter can see them.
    let mut result=Vec::with_capacity(c.sigs.len());
    let mut graph=Vec::with_capacity(c.sigs.len());
    for ((f,sig),temp) in module.funcs.iter().zip(&c.sigs).zip(temps){
        let params=f.params.iter().zip(&sig.params).enumerate().map(|(id,(name,&t))|
            CheckedParam{id,name:name.clone(),ty:c.types.resolved(t).expect("resolved parameter")}
        ).collect();
        let ret=c.types.resolved(sig.ret).expect("resolved return");
        let body=c.finish(temp.body)?;
        result.push(CheckedFunc{name:f.name.clone(),params,ret,body,span:loc(&f.span)});
        graph.push(temp.calls);
    }
    // Reference visits definitions in source order and outgoing calls by name.
    fn visit(i:usize,sigs:&[Signature],graph:&[BTreeSet<usize>],color:&mut [u8])->Result<(),Diagnostic>{
        if color[i]==1{return Err(err(&sigs[i].span,"recursive definitions are not supported"))}
        if color[i]==2{return Ok(())}
        color[i]=1;let mut targets=graph[i].iter().copied().collect::<Vec<_>>();
        targets.sort_by_key(|&x|&sigs[x].name);
        for j in targets{visit(j,sigs,graph,color)?}
        color[i]=2;Ok(())
    }
    let mut recursive=BTreeSet::new();
    if spl23{
        // SPL23 allows recursion; a function is recursive if it can reach itself.
        for i in 0..graph.len(){
            let mut seen=BTreeSet::new();let mut stack:Vec<usize>=graph[i].iter().copied().collect();
            while let Some(j)=stack.pop(){
                if j==i{recursive.insert(c.sigs[i].name.clone());break}
                if seen.insert(j){stack.extend(graph[j].iter().copied())}
            }
        }
    }else{
        let mut color=vec![0;c.sigs.len()];
        for i in 0..c.sigs.len(){visit(i,&c.sigs,&graph,&mut color)?}
    }
    Ok(CheckedModule{funcs:result,records:records.to_vec(),adt:enable_adt,text:enable_text,vec:enable_vec,control:enable_control,float:allow_float,dict:allow_dict,spl23,recursive,allows:Vec::new(),identity:0})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::spl1d_parse::parse;
    fn sig(src:&str)->String {check(&parse(src).expect("valid syntax")).ok().expect("valid types").signature_line()}
    fn rejects(src:&str,msg:&str){
        let e=check(&parse(src).expect("valid syntax")).err().expect("must reject");
        assert!(e.message.contains(msg),"{}: {}",src,e.message);
    }
    #[test] fn inferred_arguments_and_forward_calls(){
        assert_eq!(sig("later z = first z\nfirst z = + z 1\nmain = later 4"),"later: (i64) -> i64; first: (i64) -> i64; main: () -> i64");
        assert_eq!(sig("first z = get z 0\nmain = first {true 3}"),"first: ({bool i64}) -> bool; main: () -> bool");
        assert_eq!(sig("count a = sum map a if it 1 0\nmain = count [true false]"),"count: ([bool]) -> i64; main: () -> i64");
        assert_eq!(sig("main = sum empty\nempty = []"),"main: () -> i64; empty: () -> [i64]");
    }
    #[test] fn fold_state_and_nested_bindings(){
        assert_eq!(sig("main = fold [1 2] {0 false} {+ get acc 0 it or get acc 1 > it 2}"),"main: () -> {i64 bool}");
        assert_eq!(sig("main = fold [1] [0 1] put acc 0 + at acc 0 it"),"main: () -> [i64]");
        assert_eq!(sig("main = fold [1 2] {0 true} {+ get acc 0 fold [3] it + acc it get acc 1}"),"main: () -> {i64 bool}");
        assert_eq!(sig("main = fold [1] [0] put acc 0 sum map acc + it 1"),"main: () -> [i64]");
    }
    #[test] fn projection_and_state_shape_errors(){
        rejects("getx a = get a 0","tuple shape ambiguous");
        rejects("main = get {true 2} 2","tuple field index out of bounds");
        rejects("main = get [true] 0","get requires a tuple");
        rejects("main = fold [1] {0 true} {it it}","compatible types");
        rejects("main = fold [1] [0] {it it}","compatible types");
        rejects("main = [{1 2}]","not scalar");
        rejects("main = {1 [2]}","not scalar");
        rejects("main = put [1] 0 true","compatible types");
        rejects("main = len []","ambiguous");
    }
    #[test] fn ambiguity_recursive_types_and_calls(){
        rejects("f a = if true a {0 a}","recursive type");
        rejects("f a = if true a [a]","recursive type");
        rejects("f a = a","ambiguous signature");
        rejects("a = + b 1\nb = + a 1","recursive definitions");
        rejects("f a = + a 1\nmain z = f z","main must not have parameters");
        rejects("main = it","unknown expression");
        rejects("main = fold [1] acc it","unknown expression");
    }
}

#[cfg(test)]
mod project_signature_tests{
    use super::*;
    use crate::{spl1d_parse::parse,spl2_iface::parse_export};
    fn declarations(lines:&[&str])->BTreeMap<String,ExportSignature>{
        lines.iter().enumerate().map(|(i,line)|parse_export(line,Span{line:i+1,col:1}).unwrap()).collect()
    }
    #[test] fn explicit_apis_seed_inference_without_callers(){
        let ast=parse("first p = get p 0\nempty = []\nunused n = true\nidentity a = a").unwrap();
        assert!(check(&ast).is_err(),"unchanged R2 rejects ambiguous definitions");
        let d=declarations(&["export first {bool i64} -> bool","export empty -> [i64]","export unused i64 -> bool","export identity [bool] -> [bool]"]);
        let checked=check_with_signatures(&ast,&d).ok().expect("typed public interfaces");
        assert_eq!(checked.signature_line(),"first: ({bool i64}) -> bool; empty: () -> [i64]; unused: (i64) -> bool; identity: ([bool]) -> [bool]");
    }
    #[test] fn interface_constraints_are_global_and_invariant(){
        let ast=parse("main = choose []\nchoose x = get pair x 1\npair x = {len x true}").unwrap();
        let d=declarations(&["export choose [i64] -> bool","export pair [i64] -> {i64 bool}"]);
        let checked=check_with_signatures(&ast,&d).ok().unwrap();
        assert_eq!(checked.signature_line(),"main: () -> bool; choose: ([i64]) -> bool; pair: ([i64]) -> {i64 bool}");
        let ast=parse("main = f true\nf x = x").unwrap();
        let d=declarations(&["export f i64 -> i64"]);
        let err=check_with_signatures(&ast,&d).err().unwrap();
        assert!(err.message.contains("compatible types"));assert_eq!(err.span.line,1);
        let ast=parse("f x = + x 1").unwrap();
        let d=declarations(&["export f i64 -> bool"]);
        assert!(check_with_signatures(&ast,&d).err().unwrap().message.contains("compatible types"));
    }
    #[test] fn malformed_declared_interfaces_rejected_defensively(){
        let ast=parse("f x = x").unwrap();
        let d=declarations(&["export absent i64 -> i64"]);
        assert!(check_with_signatures(&ast,&d).err().unwrap().message.contains("not defined"));
        let d=declarations(&["export f -> i64"]);
        assert!(check_with_signatures(&ast,&d).err().unwrap().message.contains("expects 0 parameters"));
        let mut d=BTreeMap::new();d.insert("f".into(),ExportSignature{params:vec![Type::Tuple(vec![Scalar::Bool])],ret:Type::I64});
        assert!(check_with_signatures(&ast,&d).err().unwrap().message.contains("2 to 8"));
    }
}

#[cfg(test)]
mod nominal_record_tests{
    use super::*;
    use crate::spl1d_parse::parse_with_imports;
    use std::collections::HashMap;
    fn schemas()->Vec<RecordSchema>{
        vec![RecordSchema{name:"geo.Point".into(),fields:vec![("x".into(),FieldType::I64),("on".into(),FieldType::Bool)]},
             RecordSchema{name:"other.Pair".into(),fields:vec![("x".into(),FieldType::I64),("on".into(),FieldType::Bool)]}]
    }
    fn ops()->BTreeMap<String,RecordOp>{
        let mut m=BTreeMap::new();
        for (i,n) in ["P","Q"].into_iter().enumerate(){
            m.insert(format!("{n}.new"),RecordOp::New{record:i});
            m.insert(format!("{n}.x"),RecordOp::Get{record:i,field:0});
            m.insert(format!("{n}.on"),RecordOp::Get{record:i,field:1});
            m.insert(format!("{n}.with_x"),RecordOp::With{record:i,field:0});
        }m
    }
    fn checked(src:&str,declared:&BTreeMap<String,ExportSignature>)->Result<CheckedModule,Diagnostic>{
        let rs=schemas();let ops=ops();
        let arities:HashMap<_,_>=ops.iter().map(|(name,op)|(name.clone(),op.arity(&rs).unwrap())).collect();
        let ast=parse_with_imports(src,&arities)?;
        check_with_project(&ast,declared,&ops,&rs)
    }
    #[test] fn nominal_types_and_record_fold(){
        let result=checked("shift p = P.with_x p + P.x p 1\nmain = fold [2 4] P.new 0 true P.with_x acc + P.x acc it",&BTreeMap::new()).ok().unwrap();
        assert_eq!(result.signature_line(),"shift: (geo.Point) -> geo.Point; main: () -> geo.Point");
        assert_eq!(result.records.len(),2);
    }
    #[test] fn reject_non_nominal_compatibility_and_nested_aggregates(){
        for (src,error) in [
            ("main = P.x Q.new 1 true","compatible types"),
            ("main = P.new true false","compatible types"),
            ("main = P.with_x P.new 1 false true","compatible types"),
            ("main = [P.new 1 true]","not scalar"),
            ("main = {P.new 1 true false}","not scalar"),
            ("main = == P.new 1 true P.new 1 true","not scalar"),
            ("main = if true P.new 1 true Q.new 1 true","compatible types"),
            ("main = fold [1] P.new 1 false Q.new it true","compatible types")
        ]{
            let e=checked(src,&BTreeMap::new()).err().unwrap();assert!(e.message.contains(error),"{src}: {}",e.message);
        }
    }
    #[test] fn record_public_types_are_explicit_and_nominal(){
        let mut d=BTreeMap::new();
        d.insert("pass".into(),ExportSignature{params:vec![Type::Record{id:0,name:"geo.Point".into()}],ret:Type::Record{id:0,name:"geo.Point".into()}});
        let result=checked("pass p = p\nmain = pass P.new 3 true",&d).ok().unwrap();
        assert!(result.signature_line().contains("pass: (geo.Point) -> geo.Point"));
        assert!(checked("pass p = p\nmain = pass Q.new 3 true",&d).err().unwrap().message.contains("compatible types"));
        d.insert("pass".into(),ExportSignature{params:vec![Type::Record{id:0,name:"other.Pair".into()}],ret:Type::I64});
        assert!(checked("pass p = P.x p",&d).err().unwrap().message.contains("mismatched nominal record"));
    }
}

#[cfg(test)]
mod adt_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_adt_imports,spl4_adt::builtins};
    use std::collections::HashMap;
    fn adts()->BTreeMap<String,AdtOp>{builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect()}
    fn checked(src:&str,declared:&BTreeMap<String,ExportSignature>)->Result<CheckedModule,Diagnostic>{
        let ops=adts();let arity:HashMap<_,_>=ops.iter().map(|(n,o)|(n.clone(),o.arity())).collect();
        let m=parse_with_adt_imports(src,&arity)?;
        check_with_project_adt(&m,declared,&BTreeMap::new(),&[],&ops)
    }
    #[test] fn recoverable_closed_errors_and_lazy_match_types(){
        let m=checked("main = res.match try.div 7 0 it error.code it",&BTreeMap::new()).ok().unwrap();
        assert_eq!(m.signature_line(),"main: () -> i64");
        let m=checked("main = opt.match opt.some true if it 7 8 9",&BTreeMap::new()).ok().unwrap();
        assert_eq!(m.signature_line(),"main: () -> i64");
        let m=checked("main = try.at [true false] 0",&BTreeMap::new()).ok().unwrap();
        assert_eq!(m.signature_line(),"main: () -> res bool");
        let m=checked("main = fold [1] opt.some 0 opt.match acc opt.some + it 1 opt.some 0",&BTreeMap::new()).ok().unwrap();
        assert_eq!(m.signature_line(),"main: () -> opt i64");
    }
    #[test] fn context_resolves_empty_and_error_payload(){
        let mut d=BTreeMap::new();d.insert("missing".into(),ExportSignature{params:vec![],ret:Type::Option(Box::new(Type::Bool))});
        d.insert("failed".into(),ExportSignature{params:vec![],ret:Type::Result(Box::new(Type::I64))});
        let m=checked("missing = opt.none\nfailed = res.err error.index",&d).ok().unwrap();
        assert_eq!(m.signature_line(),"missing: () -> opt bool; failed: () -> res i64");
        assert!(checked("main = opt.none",&BTreeMap::new()).is_err());
        assert!(checked("main = res.err error.zero",&BTreeMap::new()).is_err());
        let m=checked("main = res.match res.err error.zero + it 0 error.code it",&BTreeMap::new()).ok().unwrap();
        assert_eq!(m.signature_line(),"main: () -> i64");
    }
    #[test] fn reject_bad_payloads_branches_unbound_values_and_errors(){
        for src in [
            "main = opt.some [1]",
            "main = res.ok {1 false}",
            "main = opt.some opt.some 1",
            "main = res.ok error.zero",
            "main = res.err 3",
            "main = error.code false",
            "main = opt.match opt.some 1 it it",
            "main = opt.match opt.some 1 it false",
            "main = res.match try.add 1 2 it it",
            "main = [res.ok 1]",
            "main = {opt.some true 1}",
            "main = == error.zero error.index",
        ]{assert!(checked(src,&BTreeMap::new()).is_err(),"{src}")}
    }
    #[test] fn opaque_record_payloads_and_error_branches(){
        let records=[RecordSchema{name:"model.Point".into(),fields:vec![("x".into(),FieldType::I64)]}];
        let ro=BTreeMap::from([("P.new".to_string(),RecordOp::New{record:0}),("P.x".to_string(),RecordOp::Get{record:0,field:0})]);
        let ops=adts();let mut arity:HashMap<_,_>=ops.iter().map(|(n,o)|(n.clone(),o.arity())).collect();
        arity.extend(ro.iter().map(|(n,o)|(n.clone(),o.arity(&records).unwrap())));
        let m=parse_with_adt_imports("main = opt.match opt.some P.new 7 P.x it 0",&arity).unwrap();
        let c=check_with_project_adt(&m,&BTreeMap::new(),&ro,&records,&ops).ok().unwrap();
        assert_eq!(c.signature_line(),"main: () -> i64");
    }
}




#[cfg(test)]
mod text_tests {
    use super::*;
    use crate::{spl1d_parse::parse_with_text_imports,spl4_adt,spl5_text};
    use std::collections::HashMap;
    fn checked(src:&str,declared:&BTreeMap<String,ExportSignature>)->Result<CheckedModule,Diagnostic>{
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=adts.iter().map(|(n,o)|(n.clone(),o.arity())).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_text_imports(src,&arities)?;
        check_with_project_text(&ast,declared,&BTreeMap::new(),&[],&adts,&texts)
    }
    #[test] fn immutable_text_and_unicode_ops_are_typed(){
        let m=checked("main = text.concat \"नमस्ते\" text.from_i64 42",&BTreeMap::new()).ok().unwrap();
        assert_eq!(m.signature_line(),"main: () -> text");
        let m=checked("main = text.at \"😀\" 0",&BTreeMap::new()).ok().unwrap();assert_eq!(m.signature_line(),"main: () -> res i64");
        let m=checked("main = text.slice \"अब\" 1 1",&BTreeMap::new()).ok().unwrap();assert_eq!(m.signature_line(),"main: () -> res text");
        let m=checked("main = fold [1 2] \"\" text.concat acc text.from_i64 it",&BTreeMap::new()).ok().unwrap();assert_eq!(m.signature_line(),"main: () -> text");
        let m=checked("main = opt.match opt.some \"x\" text.concat it \"!\" \"no\"",&BTreeMap::new()).ok().unwrap();assert_eq!(m.signature_line(),"main: () -> text");
        let m=checked("main = res.match text.parse_i64 \"-30\" text.from_i64 it text.from_i64 error.code it",&BTreeMap::new()).ok().unwrap();assert_eq!(m.signature_line(),"main: () -> text");
    }
    #[test] fn text_type_boundaries_and_previous_api(){
        for s in ["main = [\"x\"]","main = {\"x\" 1}","main = == \"x\" \"y\"","main = text.concat 1 \"x\"","main = text.at \"x\" false","main = text.slice \"x\" 0 true","main = text.parse_i64 9","main = opt.some opt.some \"x\""]{
            assert!(checked(s,&BTreeMap::new()).is_err(),"{s}");
        }
        let mut d=BTreeMap::new();d.insert("f".into(),ExportSignature{params:vec![Type::Text],ret:Type::Text});
        let module=crate::spl1d_parse::parse("f x = x").unwrap();
        assert!(check_with_signatures(&module,&d).err().unwrap().message.contains("SPL5"));
        let m=checked("f x = x",&d).ok().unwrap();assert_eq!(m.signature_line(),"f: (text) -> text");
    }
}



#[cfg(test)]
mod owned_sequence_tests {
    use super::*;
    use crate::{spl1d_parse::parse_with_text_imports,spl4_adt,spl5_text,spl6_vec};
    use std::collections::HashMap;
    fn checked(src:&str,declared:&BTreeMap<String,ExportSignature>)->Result<CheckedModule,Diagnostic>{
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let vecs:BTreeMap<_,_>=spl6_vec::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=adts.iter().map(|(n,o)|(n.clone(),o.arity())).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(vecs.iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_text_imports(src,&arities)?;
        check_with_project_vec(&ast,declared,&BTreeMap::new(),&[],&adts,&texts,&vecs)
    }
    #[test] fn flat_text_sequences_map_fold_and_find(){
        for (s,t) in [
            ("main = [\"a\" \"b\"]","[text]"),
            ("main = map [1 2] text.from_i64 it","[text]"),
            ("main = sum map [\"a\" \"bc\"] text.len it","i64"),
            ("main = keep [\"a\" \"bc\"] > text.len it 1","[text]"),
            ("main = at [\"a\"] 0","text"),
            ("main = try.at [\"a\"] -1","res text"),
            ("main = put [\"a\"] 0 \"b\"","[text]"),
            ("main = fold [\"a\" \"b\"] [\"z\"] vec.push acc it","[text]"),
            ("main = vec.concat [\"a\"] [\"b\"]","[text]"),
            ("main = vec.repeat \"a\" 3","[text]"),
            ("main = text.split \"a,b\" \",\"","[text]"),
            ("main = text.join [\"a\" \"b\"] \",\"","text"),
            ("main = vec.find [\"a\" \"b\"] text.eq it \"b\"","opt text"),
            ("main = vec.find_index [\"a\" \"b\"] text.eq it \"b\"","opt i64"),
            ("main = vec.find [true false] it","opt bool")
        ]{
            let c=checked(s,&BTreeMap::new()).ok().expect(s);
            assert_eq!(c.signature_line(),format!("main: () -> {t}"));
        }
    }
    #[test] fn no_nested_or_mixed_vectors_and_predicate_types(){
        for s in ["main = [[1]]","main = [opt.some 1]","main = [error.zero]","main = [1 \"x\"]","main = {\"x\" [\"y\"]}","main = vec.concat [1] [\"x\"]","main = vec.push [true] \"x\"","main = vec.repeat res.ok 1 2","main = text.join [1] \"x\"","main = vec.find [1] it","main = vec.find_index [\"x\"] it","main = res.ok [\"x\"]"]{
            assert!(checked(s,&BTreeMap::new()).is_err(),"{s}");
        }
    }
    #[test] fn record_sequences_are_nominal_and_find_payloads_are_typed(){
        let records=[
            RecordSchema{name:"model.P".into(),fields:vec![("x".into(),FieldType::I64)]},
            RecordSchema{name:"other.P".into(),fields:vec![("x".into(),FieldType::I64)]}
        ];
        let ro=BTreeMap::from([("P.new".to_string(),RecordOp::New{record:0}),("P.x".to_string(),RecordOp::Get{record:0,field:0}),("Q.new".to_string(),RecordOp::New{record:1})]);
        let vecs:BTreeMap<_,_>=spl6_vec::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let mut arity:HashMap<_,_>=vecs.iter().map(|(n,o)|(n.clone(),o.arity())).collect();
        arity.extend(ro.iter().map(|(n,o)|(n.clone(),o.arity(&records).unwrap())));
        let ast=parse_with_text_imports("main = vec.find [P.new 1 P.new 2] > P.x it 1",&arity).unwrap();
        let c=check_with_project_vec(&ast,&BTreeMap::new(),&ro,&records,&BTreeMap::new(),&BTreeMap::new(),&vecs).ok().unwrap();
        assert_eq!(c.signature_line(),"main: () -> opt model.P");
        let ast=parse_with_text_imports("main = [P.new 1 Q.new 1]",&arity).unwrap();
        assert!(check_with_project_vec(&ast,&BTreeMap::new(),&ro,&records,&BTreeMap::new(),&BTreeMap::new(),&vecs).is_err());
    }
}



#[cfg(test)]
mod structured_control_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_text_imports,spl4_adt,spl5_text,spl6_vec,spl7_control};
    use std::collections::HashMap;
    fn checked(src:&str)->Result<CheckedModule,Diagnostic>{
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let vecs:BTreeMap<_,_>=spl6_vec::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let controls:BTreeMap<_,_>=spl7_control::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=adts.iter().map(|(n,o)|(n.clone(),o.arity())).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(vecs.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(controls.iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_text_imports(src,&arities)?;
        check_with_project_control(&ast,&BTreeMap::new(),&BTreeMap::new(),&[],&adts,&texts,&vecs,&controls)
    }
    #[test] fn state_inference_lexical_scopes_and_ranges(){
        for (s,t) in [
          ("main = vec.range -3 4","[i64]"),
          ("main = vec.fold_until [1 2] 0 > it 1 + acc it","i64"),
          ("main = vec.fold_until [\"a\" \"b\"] \"\" text.eq it \"b\" text.concat acc it","text"),
          ("main = vec.fold_until [1 2] [] > it 1 vec.push acc it","[i64]"),
          ("main = loop.while 5 0 < acc 3 + acc 1","i64"),
          ("main = loop.while 5 \"\" < text.len acc 3 text.concat acc \"a\"","text"),
          ("main = fold [1 2] 0 + acc loop.while 2 0 < acc it + acc 1","i64"),
          ("main = loop.while 1 opt.some \"a\" false acc","opt text")
        ]{let c=checked(s).ok().expect(s);assert_eq!(c.signature_line(),format!("main: () -> {t}"))}
    }
    #[test] fn reject_bad_control_shapes_conditions_and_bindings(){
        for s in ["main = vec.range true 2","main = vec.fold_until 1 0 true acc","main = vec.fold_until [1] 0 it acc","main = vec.fold_until [1] 0 true false","main = loop.while true 0 false acc","main = loop.while 2 0 acc acc","main = loop.while 2 0 true false","main = loop.while 2 0 > it 0 acc","main = loop.while 2 acc false acc","main = vec.fold_until [1] it false acc","main = vec.fold_until [] 0 false acc"]{
            assert!(checked(s).is_err(),"{s}");
        }
    }
}


#[cfg(test)]
mod host_entry_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_text_imports,spl4_adt,spl5_text,spl6_vec,spl7_control};
    use std::collections::HashMap;
    fn both(src:&str,host:bool)->Result<CheckedModule,Diagnostic>{
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let vecs:BTreeMap<_,_>=spl6_vec::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let controls:BTreeMap<_,_>=spl7_control::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=adts.iter().map(|(n,o)|(n.clone(),o.arity())).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(vecs.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(controls.iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_text_imports(src,&arities)?;
        if host{
            check_with_project_host(&ast,&BTreeMap::new(),&BTreeMap::new(),&[],&adts,&texts,&vecs,&controls)
        }else{
            check_with_project_control(&ast,&BTreeMap::new(),&BTreeMap::new(),&[],&adts,&texts,&vecs,&controls)
        }
    }
    #[test] fn seeds_all_host_parameter_types_before_inference(){
        for (src,sig) in [
            ("main = 7","main: () -> i64"),
            ("main argv = 7","main: ([text]) -> i64"),
            ("main argv input = true","main: ([text], text) -> bool"),
            ("main a b = a","main: ([text], text) -> [text]"),
            ("main a b = b","main: ([text], text) -> text"),
            ("main a = vec.find a > text.len it 2","main: ([text]) -> opt text"),
            ("main a b = helper a b\nhelper xs s = text.concat text.join xs \":\" s","main: ([text], text) -> text; helper: ([text], text) -> text"),
            ("main a x = map a text.concat it x","main: ([text], text) -> [text]")
        ]{assert_eq!(both(src,true).ok().expect(src).signature_line(),sig)}
    }
    #[test] fn invalid_host_arity_and_incompatible_constraints(){
        for src in ["main a b c = 0","main a = sum a","main a b = + b 1","main a = vec.push a a","main a = f a\nf x = main x"]{
            assert!(both(src,true).is_err(),"{src}");
        }
        assert!(both("main a b c = 0",true).err().unwrap().message.contains("zero, one or two"));
        assert!(both("main a = len a",false).is_err());
        assert!(both("main a = text.join a \"\"",false).err().unwrap().message.contains("main must not"));
    }
    #[test] fn unchanged_pure_library_and_legacy_main(){
        for src in ["f a = text.len a","main = [1 2]"]{
            assert_eq!(both(src,true).ok().unwrap().signature_line(),both(src,false).ok().unwrap().signature_line());
        }
    }
}


#[cfg(test)]
mod native_text_v14_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_text_imports,spl5_text};
    use std::collections::HashMap;
    fn checked(src:&str,v14:bool)->Result<CheckedModule,Diagnostic>{
        let builtins=if v14{spl5_text::builtins_v14()}else{spl5_text::builtins()};
        let texts:BTreeMap<_,_>=builtins.into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=texts.iter().map(|(n,o)|(n.clone(),o.arity())).collect();
        let ast=parse_with_text_imports(src,&arities)?;
        check_with_project_host(&ast,&BTreeMap::new(),&BTreeMap::new(),&[],&BTreeMap::new(),&texts,&BTreeMap::new(),&BTreeMap::new())
    }
    #[test] fn new_text_types_and_legacy_gating(){
        for (s,t) in [
            ("main a data = text.is_blank_ascii data","bool"),
            ("main a data = text.trim_ascii data","text"),
            ("main a data = text.ends data \"x\"","bool"),
            ("main = text.ends text.trim_ascii \" x\\t\" \"x\"","bool")
        ]{
            let c=checked(s,true).ok().unwrap();
            assert_eq!(c.funcs[0].ret.spelling(),t);
            assert!(checked(s,false).is_err());
        }
    }
    #[test] fn reject_wrong_text_operands_arity_and_return_constraints(){
        for s in [
            "main = text.is_blank_ascii 1","main = text.trim_ascii true",
            "main = text.ends \"a\" 0","main = text.ends \"a\"",
            "main = text.trim_ascii \"a\" \"b\"","main = + text.is_blank_ascii \"\" 1",
            "main = and text.trim_ascii \"\" true"
        ]{assert!(checked(s,true).is_err(),"{s}")}
    }
}


#[cfg(test)]
mod vector_payload_v15_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_text_imports,spl4_adt,spl5_text,spl6_vec,spl7_control};
    use std::collections::HashMap;
    fn checked(src:&str,v15:bool,declared:&BTreeMap<String,ExportSignature>)->Result<CheckedModule,Diagnostic>{
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins_v14().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let vecs:BTreeMap<_,_>=spl6_vec::builtins_v15().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let controls:BTreeMap<_,_>=spl7_control::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=adts.iter().map(|(n,o)|(n.clone(),o.arity())).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(vecs.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(controls.iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_text_imports(src,&arities)?;
        if v15{check_with_project_vector_payload(&ast,declared,&BTreeMap::new(),&[],&adts,&texts,&vecs,&controls)}
        else{check_with_project_host(&ast,declared,&BTreeMap::new(),&[],&adts,&texts,&vecs,&controls)}
    }
    #[test] fn vector_payload_inference_and_exhaustive_matches(){
        for (src,ty) in [
            ("main = res.ok [1 2]","res [i64]"),
            ("main = opt.some [\"a\" \"b\"]","opt [text]"),
            ("main = vec.slice [true false] 0 1","res [bool]"),
            ("main = res.match vec.slice [1 2] 0 2 sum it -1","i64"),
            ("main = opt.match opt.none sum it 0","i64"),
            ("main = res.match res.err error.index text.join it \"\" \"\"","text"),
            ("main = fold [1 2] res.ok [0] res.match acc res.ok vec.push it 3 acc","res [i64]"),
            ("main = opt.match opt.some [1 2] map it + it 1 []","[i64]"),
            ("main a = res.match vec.slice a 0 len a text.join it \"|\" \"\"","text")
        ]{
            let c=checked(src,true,&BTreeMap::new()).ok().expect(src);
            assert_eq!(c.funcs[0].ret.spelling(),ty);
        }
    }
    #[test] fn rejects_nesting_ambiguity_and_invalid_slice_parameters(){
        for src in [
            "main = res.ok [[1]]","main = opt.some [res.ok 1]","main = res.ok opt.some [1]",
            "main = opt.some res.err error.index","main = res.ok {1 2}",
            "main = vec.slice [1] true 1","main = vec.slice [1] 0 false","main = vec.slice [] 0 0",
            "main = res.ok []","main = opt.some []","main = vec.slice [error.zero] 0 1",
            "main = map [1] res.ok [it]","main = fold [1] opt.none opt.some acc",
            "main = opt.some [opt.some [1]]"
        ]{assert!(checked(src,true,&BTreeMap::new()).is_err(),"{src}")}
    }
    #[test] fn legacy_payload_gating_and_explicit_empty_vector_signatures(){
        for src in ["main = res.ok [1]","main = opt.some [\"a\"]","main = vec.slice [1] 0 1"]{
            assert!(checked(src,false,&BTreeMap::new()).is_err(),"{src}");
        }
        assert!(checked("main = opt.some 1",false,&BTreeMap::new()).is_ok());
        let d=BTreeMap::from([("empty".into(),ExportSignature{params:vec![],ret:Type::Result(Box::new(Type::Seq(Scalar::I64)))})]);
        let c=checked("empty = res.ok []",true,&d).ok().unwrap();
        assert_eq!(c.signature_line(),"empty: () -> res [i64]");
        assert!(checked("empty = res.ok []",false,&d).is_err());
        let bad=BTreeMap::from([("f".into(),ExportSignature{params:vec![Type::Option(Box::new(Type::Option(Box::new(Type::Seq(Scalar::I64)))))],ret:Type::I64})]);
        assert!(checked("f x = 0",true,&bad).is_err());
    }
}


#[cfg(test)]
mod text_record_v16_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_text_imports,spl4_adt,spl5_text,spl6_vec,spl7_control};
    use std::collections::HashMap;
    fn checked(src:&str,v16:bool)->Result<CheckedModule,Diagnostic>{
        let fields=vec![("n".into(),FieldType::I64),("label".into(),FieldType::Text),("valid".into(),FieldType::Bool)];
        let records=[RecordSchema{name:"model.P".into(),fields:fields.clone()},RecordSchema{name:"other.Q".into(),fields}];
        let ro=BTreeMap::from([
            ("P.new".to_owned(),RecordOp::New{record:0}),
            ("P.n".to_owned(),RecordOp::Get{record:0,field:0}),
            ("P.label".to_owned(),RecordOp::Get{record:0,field:1}),
            ("P.with_label".to_owned(),RecordOp::With{record:0,field:1}),
            ("Q.new".to_owned(),RecordOp::New{record:1})
        ]);
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins_v14().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let vecs:BTreeMap<_,_>=spl6_vec::builtins_v15().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let controls:BTreeMap<_,_>=spl7_control::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=ro.iter().map(|(n,o)|(n.clone(),o.arity(&records).unwrap())).chain(adts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(vecs.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(controls.iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_text_imports(src,&arities)?;
        if v16{check_with_project_text_fields(&ast,&BTreeMap::new(),&ro,&records,&adts,&texts,&vecs,&controls)}
        else{check_with_project_vector_payload(&ast,&BTreeMap::new(),&ro,&records,&adts,&texts,&vecs,&controls)}
    }
    #[test] fn text_fields_infer_through_calls_vectors_and_sum_payloads(){
        for (src,ty) in [
            ("main = P.new 1 \"x\" true","model.P"),
            ("main = P.label P.new 1 \"x\" true","text"),
            ("main = P.with_label P.new 1 \"x\" true \"new\"","model.P"),
            ("main = opt.some P.new 1 \"x\" true","opt model.P"),
            ("main = res.ok [P.new 1 \"x\" true]","res [model.P]"),
            ("main = res.match vec.slice [P.new 1 \"x\" true] 0 1 text.join map it P.label it \"|\" \"\"","text"),
            ("main = fold [1 2] P.new 0 \"\" false P.with_label acc text.concat P.label acc text.from_i64 it","model.P"),
            ("main = fold [P.new 1 \"x\" true] \"\" text.concat acc P.label it","text"),
            ("main = res.match res.ok P.new 1 \"x\" true opt.some it opt.none","opt model.P"),
            ("main = res.match vec.slice [P.new 1 \"x\" true] 0 1 map it P.with_label it \"new\" []","[model.P]")
        ]{assert_eq!(checked(src,true).ok().expect(src).funcs[0].ret.spelling(),ty)}
    }
    #[test] fn reject_incompatible_fields_nominal_shape_and_legacy_schema(){
        for src in [
            "main = P.new 1 2 true","main = P.new \"x\" \"y\" true",
            "main = P.with_label P.new 1 \"x\" true false",
            "main = P.label Q.new 1 \"x\" true",
            "main = [P.new 1 \"x\" true Q.new 1 \"x\" true]",
            "main = P.new 1 [\"x\"] true","main = P.new 1 opt.some \"x\" true",
            "main = res.ok [[P.new 1 \"x\" true]]"
        ]{assert!(checked(src,true).is_err(),"{src}")}
        assert!(checked("main = P.new 1 \"x\" true",false).err().unwrap().message.contains("SPL16"));
    }
}


#[cfg(test)]
mod float_v19_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_text_imports,spl4_adt,spl5_text,spl6_vec,spl7_control,spl19_float};
    use std::collections::HashMap;
    fn floats()->FloatMap{spl19_float::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect()}
    /// None selects the SPL16 entry point; float names still parse there.
    fn run(src:&str,declared:&BTreeMap<String,ExportSignature>,float_ops:Option<&FloatMap>)->Result<CheckedModule,Diagnostic>{
        let records=[RecordSchema{name:"model.P".into(),fields:vec![("n".into(),FieldType::I64)]}];
        let ro=BTreeMap::from([("P.new".to_owned(),RecordOp::New{record:0}),("P.with_n".to_owned(),RecordOp::With{record:0,field:0})]);
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins_v14().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let vecs:BTreeMap<_,_>=spl6_vec::builtins_v15().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let controls:BTreeMap<_,_>=spl7_control::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=ro.iter().map(|(n,o)|(n.clone(),o.arity(&records).unwrap())).chain(adts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(vecs.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(controls.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(floats().iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_text_imports(src,&arities).expect("valid syntax");
        match float_ops{
            Some(ops)=>check_with_project_float(&ast,declared,&ro,&records,&adts,&texts,&vecs,&controls,ops),
            None=>check_with_project_text_fields(&ast,declared,&ro,&records,&adts,&texts,&vecs,&controls),
        }
    }
    fn checked(src:&str)->Result<CheckedModule,Diagnostic>{run(src,&BTreeMap::new(),Some(&floats()))}
    fn message(src:&str)->String{checked(src).err().expect(src).message}
    fn export(name:&str,params:Vec<Type>,ret:Type)->BTreeMap<String,ExportSignature>{
        BTreeMap::from([(name.to_owned(),ExportSignature{params,ret})])
    }
    #[test] fn exact_operation_signatures(){
        for (src,sig) in [
            ("f a = float.parse a","f: (text) -> res f64"),
            ("f a = float.from_i64 a","f: (i64) -> f64"),
            ("f a = float.to_i64 a","f: (f64) -> res i64"),
            ("f a = float.to_text a","f: (f64) -> text"),
            ("f a = float.neg a","f: (f64) -> f64"),
            ("main = float.parse \"1.5\"","main: () -> res f64"),
            ("main a b = res.match float.parse b it float.from_i64 0","main: ([text], text) -> f64")
        ]{assert_eq!(checked(src).ok().expect(src).signature_line(),sig)}
        for (ops,ret) in [(&["add","sub","mul","div"][..],"res f64"),(&["eq","lt","le","gt","ge"][..],"bool")]{
            for op in ops{
                let c=checked(&format!("f a b = float.{op} a b")).ok().expect(op);
                assert_eq!(c.signature_line(),format!("f: (f64, f64) -> {ret}"));
                assert!(matches!(&c.funcs[0].body.kind,CheckedKind::FloatApply{op:o,args} if args.len()==2&&o.symbol()==format!("floatop_{op}")));
            }
        }
    }
    #[test] fn payloads_branches_and_control_state(){
        for (src,ty) in [
            ("main = opt.some float.from_i64 1","opt f64"),
            ("main = res.ok float.from_i64 1","res f64"),
            ("main = opt.match opt.some float.from_i64 1 float.neg it float.from_i64 0","f64"),
            ("main = res.match float.parse \"1\" float.div it float.from_i64 2 res.err it","res f64"),
            ("main = if true float.from_i64 1 float.neg float.from_i64 2","f64"),
            ("main = fold [1 2] float.from_i64 0 res.match float.add acc float.from_i64 it it acc","f64"),
            ("main = fold [1 2] opt.none opt.some float.from_i64 it","opt f64"),
            ("main = vec.fold_until [1] float.from_i64 0 false float.from_i64 it","f64"),
            ("main = loop.while 5 float.from_i64 1 float.lt acc float.from_i64 9 float.neg acc","f64"),
            ("main = map [1 2] float.lt float.from_i64 it float.from_i64 2","[bool]"),
            ("main = keep [1 2] float.gt float.from_i64 it float.from_i64 1","[i64]")
        ]{
            let c=checked(src).ok().expect(src);
            assert_eq!(c.funcs[0].ret.spelling(),ty,"{src}");assert!(c.float);
        }
    }
    #[test] fn no_implicit_conversion_or_core_operators(){
        for src in [
            "main = float.add 1 2","main = float.neg 1","main = float.to_i64 1","main = float.to_text 1",
            "main = float.parse 1","main = float.from_i64 float.from_i64 1","main = float.from_i64 true",
            "main = float.eq float.from_i64 1 1","main = float.add float.parse \"1\" float.from_i64 1",
            "main = + float.from_i64 1 1","main = < float.from_i64 1 float.from_i64 2",
            "main = max float.from_i64 1 float.from_i64 2","main = if true float.from_i64 1 1",
            "main = if float.from_i64 1 1 2","main = fold [1] 0 float.from_i64 acc"
        ]{assert!(message(src).contains("expected compatible types"),"{src}")}
        assert!(message("main = == float.from_i64 1 float.from_i64 1").contains("not scalar"));
    }
    #[test] fn never_an_element_field_or_nested_payload(){
        for src in [
            "main = [float.from_i64 1]","main = map [1] float.from_i64 it","main = vec.push [] float.from_i64 1",
            "f xs = map xs float.lt it it","f xs = fold xs float.from_i64 0 float.neg it",
            "main = opt.some [float.from_i64 1]"
        ]{assert!(message(src).contains("sequence element type"),"{src}")}
        for src in ["main = {float.from_i64 1 2}","main = {1 float.from_i64 2}","main = get {float.from_i64 1 2} 0"]{
            assert!(message(src).contains("not scalar"),"{src}");
        }
        for src in ["main = P.new float.from_i64 1","main = P.with_n P.new 1 float.from_i64 1"]{
            assert!(message(src).contains("expected compatible types"),"{src}");
        }
        for src in ["main = res.ok float.parse \"1\"","main = opt.some opt.some float.from_i64 1"]{
            assert!(message(src).contains("ADT payload type"),"{src}");
        }
    }
    #[test] fn explicit_public_signatures(){
        let ops=floats();
        let wrap=|t:Type|[Type::Option(Box::new(t.clone())),Type::Result(Box::new(t))];
        let c=run("f x = x",&export("f",vec![Type::F64],Type::F64),Some(&ops)).ok().unwrap();
        assert_eq!(c.signature_line(),"f: (f64) -> f64");
        for t in wrap(Type::F64){
            let spelling=t.spelling();
            let c=run("f x = x",&export("f",vec![t.clone()],t),Some(&ops)).ok().unwrap();
            assert_eq!(c.signature_line(),format!("f: ({spelling}) -> {spelling}"));
        }
        let [nested,_]=wrap(Type::Option(Box::new(Type::F64)));
        for bad in [Type::OwnedSeq(Box::new(Type::F64)),nested]{
            assert!(run("f x = 0",&export("f",vec![bad],Type::I64),Some(&ops)).is_err());
        }
        assert!(run("f = 1",&export("f",vec![],Type::F64),Some(&ops)).is_err());
    }
    #[test] fn earlier_dialects_have_no_f64(){
        let e=run("main = float.from_i64 1",&BTreeMap::new(),None).err().unwrap();
        assert_eq!(e.message,"unknown expression: float.from_i64");
        for t in [Type::F64,Type::Option(Box::new(Type::F64)),Type::Result(Box::new(Type::F64))]{
            let d=export("f",vec![t],Type::I64);
            assert_eq!(run("f x = 0",&d,None).err().unwrap().message,"f64 type requires SPL19");
            let ast=crate::spl1d_parse::parse("f x = 0").unwrap();
            assert!(check_with_signatures(&ast,&d).is_err());
        }
        let c=run("main = opt.some [1]",&BTreeMap::new(),None).ok().unwrap();
        assert!(!c.float);
        assert_eq!(Types::new(&[],true,true,false).entries.len(),F64_TID);
        assert!(matches!(Types::new(&[],true,true,true).entries[F64_TID],Shape::F64));
    }
    #[test] fn colliding_float_names_are_rejected(){
        for name in ["+","it","P.new","opt.some","text.len","vec.push","loop.while"]{
            let ops=FloatMap::from([(name.to_owned(),FloatOp::Neg)]);
            let e=run("main = 1",&BTreeMap::new(),Some(&ops)).err().expect(name);
            assert_eq!(e.message,format!("invalid resolved float operation '{name}'"));
        }
        let ops=FloatMap::from([("negate".to_owned(),FloatOp::Neg)]);
        let e=run("negate = 1",&BTreeMap::new(),Some(&ops)).err().unwrap();
        assert_eq!(e.message,"float operation collides with function");
    }
}


#[cfg(test)]
mod float_vec_v20_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_float_vec_imports,spl4_adt,spl5_text,spl6_vec,spl7_control,spl19_float};
    use std::collections::HashMap;
    /// Both modes receive the SPL20 table, so v20=false tests the checker's own gate.
    fn run(src:&str,declared:&BTreeMap<String,ExportSignature>,v20:bool)->Result<CheckedModule,Diagnostic>{
        let records=[RecordSchema{name:"model.P".into(),fields:vec![("n".into(),FieldType::I64),("label".into(),FieldType::Text)]}];
        let ro=BTreeMap::from([("P.new".to_owned(),RecordOp::New{record:0}),("P.n".to_owned(),RecordOp::Get{record:0,field:0})]);
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins_v14().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let vecs:BTreeMap<_,_>=spl6_vec::builtins_v15().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let controls:BTreeMap<_,_>=spl7_control::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let floats:FloatMap=spl19_float::builtins_v20().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=ro.iter().map(|(n,o)|(n.clone(),o.arity(&records).unwrap())).chain(adts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(vecs.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(controls.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(floats.iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_float_vec_imports(src,&arities).expect("valid syntax");
        let check=if v20{check_with_project_float_vec}else{check_with_project_float};
        check(&ast,declared,&ro,&records,&adts,&texts,&vecs,&controls,&floats)
    }
    fn checked(src:&str)->Result<CheckedModule,Diagnostic>{run(src,&BTreeMap::new(),true)}
    fn message(src:&str,v20:bool)->String{run(src,&BTreeMap::new(),v20).err().expect(src).message}
    fn export(params:Vec<Type>,ret:Type)->BTreeMap<String,ExportSignature>{
        BTreeMap::from([("f".to_owned(),ExportSignature{params,ret})])
    }
    fn floats()->Type{Type::OwnedSeq(Box::new(Type::F64))}
    #[test] fn generic_vector_operations_accept_f64_elements(){
        for (src,ty) in [
            ("main = [float.from_i64 1 float.from_i64 2]","[f64]"),
            ("main = map [1 2] float.from_i64 it","[f64]"),
            ("main = map [float.from_i64 1] float.neg it","[f64]"),
            ("main = keep [float.from_i64 1] float.gt it float.from_i64 0","[f64]"),
            ("main = any [float.from_i64 1] float.lt it it","bool"),
            ("main = all [float.from_i64 1] float.lt it it","bool"),
            ("main = len [float.from_i64 1]","i64"),
            ("main = at [float.from_i64 1] 0","f64"),
            ("main = try.at [float.from_i64 1] 0","res f64"),
            ("main = put [float.from_i64 1] 0 float.from_i64 2","[f64]"),
            ("main = fold [float.from_i64 1] float.from_i64 0 float.neg it","f64"),
            ("main = fold [1 2] [float.from_i64 0] vec.push acc float.from_i64 it","[f64]"),
            ("main = vec.push [] float.from_i64 1","[f64]"),
            ("main = vec.concat [] [float.from_i64 1]","[f64]"),
            ("main = vec.repeat float.from_i64 0 3","[f64]"),
            ("main = vec.find [float.from_i64 1] float.gt it float.from_i64 0","opt f64"),
            ("main = vec.find_index [float.from_i64 1] float.gt it float.from_i64 0","opt i64"),
            ("main = vec.slice [float.from_i64 1] 0 1","res [f64]"),
            ("main = vec.fold_until [float.from_i64 1] 0 float.lt it float.from_i64 0 + acc 1","i64"),
            ("main = loop.while 3 [float.from_i64 1] true vec.push acc float.from_i64 0","[f64]"),
            ("main = if true [float.from_i64 1] []","[f64]"),
            ("main = map [P.new 1 \"x\"] float.from_i64 P.n it","[f64]")
        ]{
            let c=checked(src).ok().expect(src);
            assert_eq!(c.funcs[0].ret.spelling(),ty,"{src}");assert!(c.float);
        }
        let c=checked("f xs = map xs float.lt it it").ok().unwrap();
        assert_eq!(c.signature_line(),"f: ([f64]) -> [bool]");
        assert_eq!(c.funcs[0].params[0].ty,floats());
    }
    #[test] fn sum_takes_a_float_vector_and_infers_empty(){
        assert_eq!(checked("f xs = float.sum xs").ok().unwrap().signature_line(),"f: ([f64]) -> res f64");
        for src in ["main = float.sum []","main = float.sum [float.from_i64 1]","main = float.sum map [1 2] float.from_i64 it"]{
            let c=checked(src).ok().expect(src);
            assert_eq!(c.funcs[0].ret,Type::Result(Box::new(Type::F64)),"{src}");
            assert!(matches!(&c.funcs[0].body.kind,CheckedKind::FloatApply{op:FloatOp::Sum,args} if args.len()==1&&args[0].ty==floats()),"{src}");
        }
        for src in ["main = float.sum [1]","main = float.sum float.from_i64 1","main = float.sum 1","main = float.sum [\"a\"]","main = float.sum float.sum []"]{
            assert!(message(src,true).contains("expected compatible types"),"{src}");
        }
    }
    #[test] fn float_vectors_are_adt_payloads(){
        for (src,ty) in [
            ("main = res.ok [float.from_i64 1]","res [f64]"),
            ("main = opt.some [float.from_i64 1]","opt [f64]"),
            ("main = opt.match opt.none float.sum it res.err error.index","res f64"),
            ("main = res.match vec.slice [float.from_i64 1] 0 1 float.sum it res.err it","res f64"),
            ("main = res.match res.ok [float.from_i64 1] map it float.neg it []","[f64]")
        ]{assert_eq!(checked(src).ok().expect(src).funcs[0].ret.spelling(),ty,"{src}")}
    }
    #[test] fn invalid_shapes_and_core_operators_are_rejected(){
        for src in [
            "main = sum [float.from_i64 1]","main = [float.from_i64 1 2]","main = at [float.from_i64 1] float.from_i64 0",
            "main = put [float.from_i64 1] 0 2","main = P.new float.from_i64 1 \"x\"","main = P.new [float.from_i64 1] \"x\"",
            "main = float.sum [[float.from_i64 1]]"
        ]{assert!(message(src,true).contains("expected compatible types"),"{src}")}
        for src in [
            "main = == [float.from_i64 1] [float.from_i64 1]","main = == float.from_i64 1 float.from_i64 1",
            "main = {float.from_i64 1 2}","main = {[float.from_i64 1] 2}"
        ]{assert!(message(src,true).contains("not scalar"),"{src}")}
        for src in [
            "main = [[float.from_i64 1]]","main = [float.parse \"1\"]","main = res.ok [[float.from_i64 1]]",
            "main = map [1] [float.from_i64 it]","main = []","main = res.ok []","main = vec.slice [] 0 0"
        ]{assert!(message(src,true).contains("sequence element type ambiguous or not flat scalar/f64"),"{src}")}
        assert!(message("main = opt.some opt.some [float.from_i64 1]",true).contains("ADT payload type"));
    }
    #[test] fn explicit_public_float_vector_signatures(){
        for t in [floats(),Type::Option(Box::new(floats())),Type::Result(Box::new(floats()))]{
            let d=export(vec![t.clone()],t.clone());
            let c=run("f x = x",&d,true).ok().expect("typed interface");
            assert_eq!(c.signature_line(),format!("f: ({}) -> {}",t.spelling(),t.spelling()));
            assert_eq!(run("f x = x",&d,false).err().unwrap().message,"text/record sequence requires SPL6 and flat element type");
        }
        assert!(run("f = []",&export(vec![],floats()),true).is_ok());
        assert!(run("f = [1]",&export(vec![],floats()),true).is_err());
        for bad in [
            Type::OwnedSeq(Box::new(floats())),Type::OwnedSeq(Box::new(Type::Option(Box::new(Type::F64)))),
            Type::Option(Box::new(Type::Option(Box::new(floats()))))
        ]{assert!(run("f x = 0",&export(vec![bad],Type::I64),true).is_err())}
    }
    #[test] fn spl19_still_rejects_float_vectors(){
        for src in ["main = [float.from_i64 1]","main = map [1] float.from_i64 it","main = opt.some [float.from_i64 1]"]{
            assert_eq!(message(src,false),"sequence element type ambiguous or not flat scalar/text/nominal record","{src}");
        }
        for src in ["main = float.sum []","f xs = float.sum xs"]{
            assert_eq!(message(src,false),"float vector sum requires SPL20","{src}");
        }
        for src in ["f a b = float.add a b","main = float.parse \"1.5\"","main = opt.some float.from_i64 1"]{
            let old=run(src,&BTreeMap::new(),false).ok().expect(src);
            assert_eq!(old.signature_line(),checked(src).ok().expect(src).signature_line());
        }
        assert!(!Types::new(&[],true,true,true).allow_float_vec);
    }
}


#[cfg(test)]
mod dict_v22_tests{
    use super::*;
    use crate::{spl1d_parse::parse_with_dict_imports,spl4_adt,spl5_text,spl6_vec,spl7_control,spl19_float,spl22_dict};
    use std::collections::HashMap;
    fn dicts()->DictMap{spl22_dict::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect()}
    /// None selects the SPL20 entry point; dictionary names still parse there.
    fn run(src:&str,declared:&BTreeMap<String,ExportSignature>,dict_ops:Option<&DictMap>)->Result<CheckedModule,Diagnostic>{
        let records=[RecordSchema{name:"model.P".into(),fields:vec![("n".into(),FieldType::I64),("label".into(),FieldType::Text)]}];
        let ro=BTreeMap::from([("P.new".to_owned(),RecordOp::New{record:0}),("P.n".to_owned(),RecordOp::Get{record:0,field:0})]);
        let adts:BTreeMap<_,_>=spl4_adt::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let texts:BTreeMap<_,_>=spl5_text::builtins_v14().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let vecs:BTreeMap<_,_>=spl6_vec::builtins_v15().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let controls:BTreeMap<_,_>=spl7_control::builtins().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let floats:FloatMap=spl19_float::builtins_v20().into_iter().map(|(n,o)|(n.to_owned(),o)).collect();
        let arities:HashMap<_,_>=ro.iter().map(|(n,o)|(n.clone(),o.arity(&records).unwrap())).chain(adts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(texts.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(vecs.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(controls.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(floats.iter().map(|(n,o)|(n.clone(),o.arity()))).chain(dicts().iter().map(|(n,o)|(n.clone(),o.arity()))).collect();
        let ast=parse_with_dict_imports(src,&arities).expect("valid syntax");
        match dict_ops{
            Some(ops)=>check_with_project_dict(&ast,declared,&ro,&records,&adts,&texts,&vecs,&controls,&floats,ops),
            None=>check_with_project_float_vec(&ast,declared,&ro,&records,&adts,&texts,&vecs,&controls,&floats),
        }
    }
    fn checked(src:&str)->Result<CheckedModule,Diagnostic>{run(src,&BTreeMap::new(),Some(&dicts()))}
    fn message(src:&str)->String{checked(src).err().expect(src).message}
    fn export(params:Vec<Type>,ret:Type)->BTreeMap<String,ExportSignature>{
        BTreeMap::from([("f".to_owned(),ExportSignature{params,ret})])
    }
    fn dict(t:Type)->Type{Type::Dict(Box::new(t))}
    fn point()->Type{Type::Record{id:0,name:"model.P".into()}}
    #[test] fn exact_operation_signatures_for_every_value_type(){
        let ops=dicts();
        for (t,seq) in [
            (Type::I64,Type::Seq(Scalar::I64)),(Type::Bool,Type::Seq(Scalar::Bool)),
            (Type::F64,Type::OwnedSeq(Box::new(Type::F64))),(Type::Text,Type::OwnedSeq(Box::new(Type::Text))),
            (point(),Type::OwnedSeq(Box::new(point())))
        ]{
            let d=dict(t.clone());
            assert_eq!(d.spelling(),format!("dict {}",t.spelling()));
            let cases=[
                ("dict.empty",vec![Type::I64],d.clone()),
                ("dict.get",vec![d.clone(),Type::Text],Type::Option(Box::new(t.clone()))),
                ("dict.has",vec![d.clone(),Type::Text],Type::Bool),
                ("dict.len",vec![d.clone()],Type::I64),
                ("dict.keys",vec![d.clone()],Type::OwnedSeq(Box::new(Type::Text))),
                ("dict.values",vec![d.clone()],seq),
                ("dict.set",vec![d.clone(),Type::Text,t.clone()],d.clone()),
                ("dict.set_if_room",vec![d.clone(),Type::Text,t.clone()],d.clone())
            ];
            assert_eq!(cases.len(),ops.len());
            for (name,params,ret) in cases{
                let names=["a","b","c"][..params.len()].join(" ");
                let src=format!("f {names} = {name} {names}");
                let c=run(&src,&export(params.clone(),ret.clone()),Some(&ops)).ok().expect(&src);
                let f=&c.funcs[0];
                assert_eq!(f.params.iter().map(|p|p.ty.clone()).collect::<Vec<_>>(),params,"{src}");
                assert_eq!((&f.ret,&f.body.ty),(&ret,&ret),"{src}");
                assert!(matches!(&f.body.kind,CheckedKind::DictApply{op,args} if *op==ops[name]&&args.len()==op.arity()),"{src}");
                assert!(c.dict&&c.float);
            }
        }
    }
    #[test] fn value_types_are_inferred_from_use(){
        for (src,ty) in [
            ("main = dict.set dict.empty 4 \"a\" 1","dict i64"),
            ("main = dict.set dict.empty 4 \"a\" true","dict bool"),
            ("main = dict.set dict.empty 4 \"a\" float.from_i64 1","dict f64"),
            ("main = dict.set_if_room dict.empty 4 \"a\" \"x\"","dict text"),
            ("main = dict.set dict.empty 4 \"a\" P.new 1 \"x\"","dict model.P"),
            ("main = dict.get dict.set dict.empty 4 \"a\" 1 \"a\"","opt i64"),
            ("main = dict.keys dict.set dict.empty 4 \"a\" 1","[text]"),
            ("main = map dict.values dict.set dict.empty 4 \"a\" P.new 1 \"x\" P.n it","[i64]"),
            ("main = opt.match dict.get dict.set dict.empty 4 \"a\" 1 \"a\" it 0","i64")
        ]{assert_eq!(checked(src).ok().expect(src).funcs[0].ret.spelling(),ty,"{src}")}
        assert_eq!(checked("f c = dict.set dict.empty c \"a\" 1").ok().unwrap().signature_line(),"f: (i64) -> dict i64");
        assert_eq!(checked("f d k = dict.set d k + 1 2").ok().unwrap().signature_line(),"f: (dict i64, text) -> dict i64");
    }
    #[test] fn functions_branches_and_loop_state(){
        for src in [
            "main = if true dict.empty 4 dict.set dict.empty 4 \"a\" 1",
            "main = fold [1 2] dict.empty 4 dict.set acc text.from_i64 it it",
            "main = vec.fold_until [1 2] dict.empty 4 dict.has acc \"b\" dict.set acc \"a\" it",
            "main = loop.while 3 dict.empty 4 < dict.len acc 2 dict.set acc \"a\" 1",
            "main = opt.match opt.some 1 dict.set dict.empty 4 \"a\" it dict.empty 4",
            "main = g dict.empty 4\ng d = dict.set d \"b\" 2"
        ]{assert_eq!(checked(src).ok().expect(src).funcs[0].ret,dict(Type::I64),"{src}")}
    }
    #[test] fn capacity_literals_are_not_checked_statically(){
        for cap in ["0","9223372036854775807"]{
            assert!(checked(&format!("main = dict.set dict.empty {cap} \"a\" 1")).is_ok(),"{cap}");
        }
    }
    #[test] fn wrong_operand_types_are_rejected(){
        for src in [
            "main = dict.empty true","main = dict.empty \"4\"","main = dict.len [1]","main = dict.keys 1",
            "main = dict.get dict.set dict.empty 4 \"a\" 1 1","main = dict.set dict.empty 4 1 1",
            "main = dict.set dict.set dict.empty 4 \"a\" 1 \"b\" true",
            "main = dict.set dict.set dict.empty 4 \"a\" float.from_i64 1 \"b\" 1",
            "main = if true dict.set dict.empty 4 \"a\" 1 [1]","main = len dict.empty 4",
            "main = P.new dict.empty 4 \"x\""
        ]{assert!(message(src).contains("expected compatible types"),"{src}")}
        assert_eq!(message("main = + dict.empty 4 1"),"expected compatible types, got dict ? and i64");
    }
    #[test] fn dictionaries_and_containers_never_nest(){
        const D:&str="dict.set dict.empty 4 \"a\" 1";
        for (src,expected) in [
            (format!("main = [{D}]"),"sequence element type"),
            ("main = map [1] dict.set dict.empty 4 \"a\" it".to_owned(),"sequence element type"),
            (format!("main = vec.repeat {D} 2"),"sequence element type"),
            (format!("main = {{{D} 2}}"),"not scalar"),
            (format!("main = == {D} {D}"),"not scalar"),
            (format!("main = opt.some {D}"),"ADT payload type"),
            (format!("main = res.ok {D}"),"ADT payload type"),
            (format!("main = dict.set dict.empty 4 \"b\" {D}"),"dictionary value type"),
            ("main = dict.set dict.empty 4 \"b\" [1]".to_owned(),"dictionary value type"),
            ("main = dict.set dict.empty 4 \"b\" {1 2}".to_owned(),"dictionary value type"),
            ("main = dict.set dict.empty 4 \"b\" opt.some 1".to_owned(),"dictionary value type"),
            ("main = dict.set dict.empty 4 \"b\" error.index".to_owned(),"dictionary value type")
        ]{assert!(message(&src).contains(expected),"{src}")}
        assert_eq!(message("f d = dict.set d \"a\" d"),"recursive type");
    }
    #[test] fn undetermined_values_are_ambiguous(){
        for src in ["main = dict.empty 4","main = dict.len dict.empty 4","f d = dict.len d","f d k = dict.get d k"]{
            assert_eq!(message(src),"dictionary value type ambiguous or not flat scalar/f64/text/nominal record","{src}");
        }
        assert!(run("f = dict.empty 4",&export(vec![],dict(Type::Text)),Some(&dicts())).is_ok());
    }
    #[test] fn invalid_declared_dictionaries_are_rejected(){
        let nested=dict(Type::I64);
        for bad in [
            dict(Type::Seq(Scalar::I64)),dict(Type::OwnedSeq(Box::new(Type::Text))),dict(Type::Tuple(vec![Scalar::I64,Scalar::Bool])),
            dict(Type::Error),dict(Type::Option(Box::new(Type::I64))),dict(nested.clone()),
            dict(Type::Record{id:1,name:"model.Q".into()}),
            Type::OwnedSeq(Box::new(nested.clone())),Type::Option(Box::new(nested.clone())),Type::Result(Box::new(nested))
        ]{
            let spelling=bad.spelling();
            assert!(run("f x = 0",&export(vec![bad],Type::I64),Some(&dicts())).is_err(),"{spelling}");
        }
    }
    #[test] fn earlier_dialects_have_no_dictionaries(){
        let e=run("f c = dict.empty c",&BTreeMap::new(),None).err().unwrap();
        assert_eq!(e.message,"unknown expression: dict.empty");
        let e=run("f x = 0",&export(vec![dict(Type::I64)],Type::I64),None).err().unwrap();
        assert_eq!(e.message,"dictionary type requires SPL22");
        for src in ["f a b = float.add a b","main = map [1 2] float.from_i64 it","main = opt.some [1]"]{
            let old=run(src,&BTreeMap::new(),None).ok().expect(src);let new=checked(src).ok().expect(src);
            assert_eq!(old.signature_line(),new.signature_line());assert!(!old.dict&&new.dict);
        }
    }
    #[test] fn only_mapped_noncolliding_names_are_operations(){
        let e=run("f c = dict.empty c",&BTreeMap::new(),Some(&DictMap::new())).err().unwrap();
        assert_eq!(e.message,"unknown expression: dict.empty");
        for name in ["get","it","P.new","opt.some","text.len","vec.push","loop.while","float.neg"]{
            let ops=DictMap::from([(name.to_owned(),DictOp::Len)]);
            let e=run("main = 1",&BTreeMap::new(),Some(&ops)).err().expect(name);
            assert_eq!(e.message,format!("invalid resolved dictionary operation '{name}'"));
        }
        let ops=DictMap::from([("size".to_owned(),DictOp::Len)]);
        let e=run("size = 1",&BTreeMap::new(),Some(&ops)).err().unwrap();
        assert_eq!(e.message,"dictionary operation collides with function");
    }
}
