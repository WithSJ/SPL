use super::*;
use std::fmt::{self,Debug};

include!("../spl22_dict_runtime.rs");
include!("../spl_cursor_runtime.rs");

#[derive(Clone,Copy,Debug)]
pub(super) enum SplError { Zero, Overflow, Index, InvalidText, Custom(i64) }

impl SplError {
    pub fn code(self)->i64{
        match self{
            Self::Zero=>1,Self::Overflow=>2,Self::Index=>3,Self::InvalidText=>4,Self::Custom(n)=>n,
        }
    }
}

pub(super) struct Text {
    pub s:String,
    cursor:SplCursor,
}

impl From<String> for Text {
    fn from(s:String)->Self{Self{s,cursor:SplCursor::new()}}
}
impl Clone for Text {
    fn clone(&self)->Self{self.s.clone().into()}
}
impl Text {
    pub fn len(&self)->i64{self.cursor.len(&self.s)}
    pub fn at(&self,i:i64)->Result<i64,SplError>{self.cursor.at(&self.s,i)}
    pub fn slice(&self,i:i64,n:i64)->Result<String,SplError>{self.cursor.slice(&self.s,i,n)}
    pub fn append(&mut self,s:&str){
        self.s.push_str(s);
        self.cursor.len.set(None);
    }
}

#[derive(Clone)]
pub(super) struct Record {
    pub schema:Rc<RecordSchema>,
    pub fields:Vec<Value>,
}

#[derive(Clone)]
pub(super) enum Value {
    Int(i64), Bool(bool), Float(f64), Text(Rc<Text>),
    List(Rc<List>), Tuple(Rc<Vec<Value>>), Record(Rc<Record>), Dict(Rc<SplDict<Value>>),
    Error(SplError), Opt(Option<Rc<Value>>), Res(Result<Rc<Value>,SplError>),
}

impl Debug for Value {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        match self{
            Self::Int(x)=>x.fmt(f),Self::Bool(x)=>x.fmt(f),Self::Float(x)=>x.fmt(f),
            Self::Text(x)=>x.s.fmt(f),Self::Dict(x)=>x.fmt(f),Self::Error(x)=>x.fmt(f),
            Self::Opt(x)=>x.fmt(f),Self::Res(x)=>x.fmt(f),
            Self::List(xs)=>match xs.as_ref(){List::Ints(v)=>v.fmt(f),List::Values(v)=>v.fmt(f)},
            Self::Tuple(xs)=>{
                let mut t=f.debug_tuple("");
                for x in xs.iter(){t.field(x);}
                t.finish()
            }
            Self::Record(r)=>{
                let mut d=f.debug_struct(&r.schema.name);
                for ((name,_),x) in r.schema.fields.iter().zip(&r.fields){d.field(name,x);}
                d.finish()
            }
        }
    }
}

impl Value {
    pub fn dict(op:DictOp,[a,b,c]:[Value;3],ty:&Type,site:Site)->Value{
        use DictOp::*;
        if op==Empty{
            let d=SplDict::new_within(a.int(),site.program.list_limit()).unwrap_or_else(||site.trap("limit"));
            return Self::Dict(Rc::new(d))
        }
        let Self::Dict(mut d)=a else{unreachable!()};
        match op{
            Empty=>unreachable!(),
            Get=>Self::opt(d.get(b.string())),
            Has=>Self::Bool(d.has(b.string())),
            Len=>Self::Int(d.len()),
            Keys=>Self::strings(d.keys()),
            Values if *ty!=Type::Seq(Scalar::I64)=>Self::List(Rc::new(List::Values(d.values()))),
            Values=>{
                let mut xs=List::new(ty,d.entries.len());
                for (_,v) in &d.entries{xs.push(v.clone());}
                Self::List(Rc::new(xs))
            }
            Set|SetIfRoom=>{
                if !Rc::make_mut(&mut d).set(b.string(),c)&&op==Set{site.trap("limit")}
                Self::Dict(d)
            }
        }
    }
    pub fn text(s:String)->Self{Self::Text(Rc::new(s.into()))}
    pub fn ints(xs:Vec<i64>)->Self{Self::List(Rc::new(List::Ints(xs)))}
    pub fn strings(xs:Vec<String>)->Self{
        Self::List(Rc::new(List::Values(xs.into_iter().map(Self::text).collect())))
    }
    pub fn opt(x:Option<Value>)->Self{Self::Opt(x.map(Rc::new))}
    pub fn res(x:Result<Value,SplError>)->Self{Self::Res(x.map(Rc::new))}
    pub fn int(&self)->i64{let Self::Int(x)=self else{unreachable!()};*x}
    pub fn bool(&self)->bool{let Self::Bool(x)=self else{unreachable!()};*x}
    pub fn float(&self)->f64{let Self::Float(x)=self else{unreachable!()};*x}
    pub fn string(&self)->&str{let Self::Text(x)=self else{unreachable!()};&x.s}
    pub fn list(&self)->&List{let Self::List(x)=self else{unreachable!()};x}
    pub fn slice(&self)->&[i64]{let List::Ints(v)=self.list() else{unreachable!()};v}
    pub fn at(&self,i:i64)->Result<Value,SplError>{
        let xs=self.list();
        usize::try_from(i).ok().filter(|&i|i<xs.len()).map(|i|xs.get(i)).ok_or(SplError::Index)
    }
}

#[derive(Clone)]
pub(super) enum List { Ints(Vec<i64>), Values(Vec<Value>) }
impl List {
    pub fn new(ty:&Type,n:usize)->Self{
        if matches!(ty,Type::Seq(Scalar::I64)){Self::Ints(Vec::with_capacity(n))}
        else{Self::Values(Vec::with_capacity(n))}
    }
    pub fn len(&self)->usize{
        match self{Self::Ints(xs)=>xs.len(),Self::Values(xs)=>xs.len()}
    }
    pub fn get(&self,i:usize)->Value{
        match self{Self::Ints(xs)=>Value::Int(xs[i]),Self::Values(xs)=>xs[i].clone()}
    }
    pub fn push(&mut self,x:Value){
        match self{Self::Ints(xs)=>xs.push(x.int()),Self::Values(xs)=>xs.push(x)}
    }
    pub fn put(&mut self,i:usize,x:Value){
        match self{Self::Ints(xs)=>xs[i]=x.int(),Self::Values(xs)=>xs[i]=x}
    }
    pub fn extend(&mut self,rhs:&Self){
        match (self,rhs){
            (Self::Ints(l),Self::Ints(r))=>l.extend_from_slice(r),
            (Self::Values(l),Self::Values(r))=>l.extend_from_slice(r),
            _=>unreachable!("same list type"),
        }
    }
    pub fn slice(&self,start:i64,count:i64)->Result<Value,SplError>{
        let start=usize::try_from(start).map_err(|_|SplError::Index)?;
        let count=usize::try_from(count).map_err(|_|SplError::Index)?;
        let end=start.checked_add(count).filter(|&n|n<=self.len()).ok_or(SplError::Index)?;
        Ok(Value::List(Rc::new(match self{
            Self::Ints(xs)=>Self::Ints(xs[start..end].to_vec()),
            Self::Values(xs)=>Self::Values(xs[start..end].to_vec()),
        })))
    }
}
