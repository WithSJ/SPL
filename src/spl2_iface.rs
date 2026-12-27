//! Public, explicitly typed SPL2 kernel interfaces.
//! No implicit shape defaults, nested aggregates, generic variables, or I/O.
use crate::spl1d_check::{Op,Scalar,Type};
use crate::spl1d_parse::{Diagnostic,Span};
use std::collections::BTreeMap;

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Signature {
    pub params:Vec<Type>,
    pub ret:Type,
}
impl Signature {
    pub fn spelling(&self)->String {
        format!("({}) -> {}",self.params.iter().map(Type::spelling).collect::<Vec<_>>().join(", "),self.ret.spelling())
    }
}

#[derive(Clone,Copy)]
pub(crate) struct Token<'a>{pub(crate) text:&'a str,at:Span}
fn error(at:Span,msg:impl Into<String>)->Diagnostic {Diagnostic{span:at,message:msg.into()}}
pub(crate) fn lex(line:&str,base:Span,qualified:bool)->Result<Vec<Token<'_>>,Diagnostic>{
    if line.len()>4096{return Err(error(base,"export interface line too long"))}
    let mut out=Vec::new();let mut pos=0;let mut col=base.col;
    while pos<line.len(){
        let c=line[pos..].chars().next().expect("UTF-8 boundary");
        if c=='#'{break}
        if c.is_whitespace(){pos+=c.len_utf8();col+=1;continue}
        let at=Span{line:base.line,col};let start=pos;
        if c=='-'&&line[pos..].starts_with("->"){pos+=2;col+=2;}
        else if matches!(c,'['|']'|'{'|'}'){pos+=1;col+=1;}
        else if c=='_'||c.is_ascii_alphabetic(){
            pos+=1;col+=1;
            while pos<line.len()&&(line.as_bytes()[pos].is_ascii_alphanumeric()||line.as_bytes()[pos]==b'_'){pos+=1;col+=1;}
            if qualified && line.as_bytes().get(pos)==Some(&b'.')
                && line.as_bytes().get(pos+1).is_some_and(|b|b.is_ascii_alphabetic()||*b==b'_'){
                pos+=2;col+=2;
                while pos<line.len()&&(line.as_bytes()[pos].is_ascii_alphanumeric()||line.as_bytes()[pos]==b'_'){pos+=1;col+=1;}
            }
        }else{return Err(error(at,"invalid character in export signature"))}
        let text=&line[start..pos];if text.len()>64{return Err(error(at,"interface token too long"))}
        out.push(Token{text,at});
    }
    Ok(out)
}
struct Reader<'a,'r>{ts:Vec<Token<'a>>,i:usize,end:Span,records:Option<&'r BTreeMap<String,Type>>,adt:bool,text:bool,vec:bool,vec_payload:bool,float:bool,float_vec:bool,dict:bool,nested:usize}
impl<'a> Reader<'a,'_>{
    fn peek(&self)->Option<Token<'a>>{self.ts.get(self.i).copied()}
    fn at(&self)->Span{self.peek().map_or(self.end,|t|t.at)}
    fn next(&mut self)->Option<Token<'a>>{
        let t=self.peek();if t.is_some(){self.i+=1}t
    }
    fn require(&mut self,want:&str)->Result<(),Diagnostic>{
        let at=self.at();
        match self.next(){Some(t) if t.text==want=>Ok(()),_=>Err(error(at,format!("expected '{want}' in export signature")))}
    }
    fn scalar(&mut self)->Result<Scalar,Diagnostic>{
        let at=self.at();match self.next().map(|t|t.text){
            Some("i64")=>Ok(Scalar::I64),Some("bool")=>Ok(Scalar::Bool),
            _=>Err(error(at,"expected scalar type i64 or bool (no nested aggregates)")),
        }
    }
    fn flat_type(&mut self)->Result<Type,Diagnostic>{
        let at=self.at();
        match self.peek().map(|t|t.text){
            Some("i64")=>{self.next();Ok(Type::I64)},
            Some("bool")=>{self.next();Ok(Type::Bool)},
            Some("text") if self.text=>{self.next();Ok(Type::Text)},
            // The type keyword wins over a record of that name, as in ty().
            Some("dict") if self.dict=>Err(error(at,"dictionary cannot be nested in another type")),
            Some(name) if !matches!(name,"opt"|"res"|"error")=>{
                if let Some(record@Type::Record{..})=self.records.and_then(|m|m.get(name)){
                    let ty=record.clone();self.next();Ok(ty)
                }else{Err(error(at,"ADT payload must be scalar or visible nominal record"))}
            }
            _=>Err(error(at,"ADT payload must be scalar or visible nominal record")),
        }
    }
    fn payload_type(&mut self)->Result<Type,Diagnostic>{
        // Not in flat_type, which also parses sequence elements.
        if self.float&&self.peek().is_some_and(|t|t.text=="f64"){self.next();return Ok(Type::F64)}
        if self.vec_payload&&self.peek().is_some_and(|t|t.text=="["){self.sequence_type()}else{self.flat_type()}
    }
    /// The value type after `dict`; flat, or a list in SPL23, never a sum.
    fn dict_value_type(&mut self)->Result<Type,Diagnostic>{
        if self.float_vec&&self.peek().is_some_and(|t|t.text=="f64"){self.next();return Ok(Type::F64)}
        if self.nested>0&&self.peek().is_some_and(|t|t.text=="["){return self.sequence_type()}
        self.flat_type().map_err(|e|error(e.span,"dictionary value must be scalar, f64, text or visible nominal record"))
    }
    fn sequence_type(&mut self)->Result<Type,Diagnostic>{
        self.require("[")?;
        // SPL23: `[[T]]` and `[[[T]]]`; `nested` is how many more levels may open.
        if self.nested>0&&self.peek().is_some_and(|t|t.text=="["){
            self.nested-=1;let inner=self.sequence_type();self.nested+=1;
            let inner=inner?;self.require("]")?;return Ok(Type::OwnedSeq(Box::new(inner)))
        }
        if self.float_vec&&self.peek().is_some_and(|t|t.text=="f64"){
            self.next();self.require("]")?;return Ok(Type::OwnedSeq(Box::new(Type::F64)))
        }
        if self.vec{
            // Never call the widened payload parser here: vectors are flat
            // even when a single vector is allowed inside an Option/Result.
            let elem=self.flat_type().map_err(|e|error(e.span,"sequence element must be scalar, text or visible nominal record"))?;
            self.require("]")?;
            match elem{
                Type::I64=>Ok(Type::Seq(Scalar::I64)),
                Type::Bool=>Ok(Type::Seq(Scalar::Bool)),
                t@Type::Text|t@Type::Record{..}=>Ok(Type::OwnedSeq(Box::new(t))),
                _=>unreachable!("checked flat sequence type"),
            }
        }else{
            let elem=self.scalar()?;self.require("]")?;Ok(Type::Seq(elem))
        }
    }
    fn ty(&mut self)->Result<Type,Diagnostic>{
        match self.peek().map(|t|t.text){
            Some("opt") if self.adt=>{self.next();Ok(Type::Option(Box::new(self.payload_type()?)))},
            Some("res") if self.adt=>{self.next();Ok(Type::Result(Box::new(self.payload_type()?)))},
            Some("error") if self.adt=>{self.next();Ok(Type::Error)},
            Some("text") if self.text=>{self.next();Ok(Type::Text)},
            Some("f64") if self.float=>{self.next();Ok(Type::F64)},
            Some("dict") if self.dict=>{self.next();Ok(Type::Dict(Box::new(self.dict_value_type()?)))},
            Some("[")=>self.sequence_type(),
            Some("{")=>{
                let start=self.next().expect("peeked tuple").at;let mut fields=Vec::new();
                while self.peek().is_some_and(|t|t.text!="}"){
                    if fields.len()==8{return Err(error(self.at(),"tuple has more than 8 scalar fields"))}
                    fields.push(self.scalar()?);
                }
                self.require("}")?;
                if fields.len()<2{return Err(error(start,"tuple requires 2 to 8 scalar fields"))}
                Ok(Type::Tuple(fields))
            }
            Some(name) if name!="i64" && name!="bool" && self.records.is_some()=>{
                let at=self.at();
                if let Some(record@Type::Record{..})=self.records.and_then(|m|m.get(name)){
                    let ty=record.clone();self.next();Ok(ty)
                }else{
                    Err(error(at,format!("unknown or non-public record type '{name}'")))
                }
            }
            _=>match self.scalar()?{Scalar::I64=>Ok(Type::I64),Scalar::Bool=>Ok(Type::Bool)},
        }
    }
}
fn identifier(s:&str)->bool{
    let mut b=s.bytes();
    b.next().is_some_and(|c|c.is_ascii_alphabetic()||c==b'_')&&b.all(|c|c.is_ascii_alphanumeric()||c==b'_')
}
/// Parse one complete metadata declaration. span is the source position
/// of the first character of line, including any leading whitespace.
pub fn parse_export(line:&str,span:Span)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,None,false,false,false,false,false,false,false)
}
/// SPL3 only: the loader supplies visible nominal record spellings and stable
/// schema IDs. Imported opaque records use alias.Type; local public record
/// types use Type. No nested records or implicit type resolution.
pub fn parse_export_with_records(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,Some(records),false,false,false,false,false,false,false)
}
/// SPL4 only. ADT type prefixes opt/res bind one flat scalar/visible
/// nominal-record payload; error is a closed primitive, not a payload type.
pub fn parse_export_with_adt(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,Some(records),true,false,false,false,false,false,false)
}
/// SPL5 only: immutable UTF-8 text and opt/res text. Nested aggregates
/// and sequence/tuple/record text fields remain outside this revision.
pub fn parse_export_with_text(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,Some(records),true,true,false,false,false,false,false)
}
/// SPL6 only: flat sequence types extend to text and visible nominal record
/// elements; nested vectors, ADT/tuple/error elements remain disallowed.
pub fn parse_export_with_vec(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,Some(records),true,true,true,false,false,false,false)
}
/// SPL15 only: opt/res can wrap one flat vector; all previous element and
/// public nominal-visibility restrictions remain in force.
pub fn parse_export_with_vector_payload(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,Some(records),true,true,true,true,false,false,false)
}
/// SPL19 only: f64 as a plain type or opt/res payload. Sequence elements,
/// tuple fields and nested sums keep the SPL15 rules and never accept f64.
pub fn parse_export_with_float(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,Some(records),true,true,true,true,true,false,false)
}
/// SPL20 only: SPL19 plus the flat vector [f64], alone or as an opt/res
/// payload. Tuple/record fields, nested vectors and sum elements stay invalid.
pub fn parse_export_with_float_vec(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,Some(records),true,true,true,true,true,true,false)
}
/// SPL22 only: SPL20 plus `dict T` as a whole parameter or result type, where
/// T is a flat vector element type. No other type may contain a dictionary.
pub fn parse_export_with_dict(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl(line,span,Some(records),true,true,true,true,true,true,true)
}/// SPL23: like [`parse_export_with_dict`], plus nested list types up to `[[[T]]]`.
pub fn parse_export_with_spl23(line:&str,span:Span,records:&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>{
    parse_export_impl_nested(2,line,span,Some(records),true,true,true,true,true,true,true)
}
fn parse_export_impl(line:&str,span:Span,records:Option<&BTreeMap<String,Type>>,adt:bool,text:bool,vec:bool,vec_payload:bool,float:bool,float_vec:bool,dict:bool)->Result<(String,Signature),Diagnostic>{
    parse_export_impl_nested(0,line,span,records,adt,text,vec,vec_payload,float,float_vec,dict)
}
fn parse_export_impl_nested(nested:usize,line:&str,span:Span,records:Option<&BTreeMap<String,Type>>,adt:bool,text:bool,vec:bool,vec_payload:bool,float:bool,float_vec:bool,dict:bool)->Result<(String,Signature),Diagnostic>{
    let ts=lex(line,span,records.is_some())?;
    let end=Span{line:span.line,col:span.col+line.chars().count()};
    let mut r=Reader{ts,i:0,end,records,adt,text,vec,vec_payload,float,float_vec,dict,nested};
    r.require("export")?;
    let at=r.at();
    let name=r.next().ok_or_else(||error(at,"expected exported function name"))?;
    if !identifier(name.text){
        return Err(error(name.at,"invalid exported function name"))
    }
    if Op::parse(name.text).is_some()||matches!(name.text,"true"|"false"|"it"|"acc"){
        return Err(error(name.at,format!("invalid exported function name: `{}` is reserved; choose another name",name.text)))
    }
    let mut params=Vec::new();
    loop{
        match r.peek().map(|t|t.text){
            Some("->")=>{r.next();break},
            None=>return Err(error(r.at(),"expected '->' in export signature")),
            _=>{
                if params.len()==16{return Err(error(r.at(),"export has more than 16 parameters"))}
                params.push(r.ty()?);
            }
        }
    }
    let ret=r.ty()?;
    if r.peek().is_some(){return Err(error(r.at(),"unexpected token after export return type"))}
    Ok((name.text.to_owned(),Signature{params,ret}))
}

#[cfg(test)]
mod tests{
    use super::*;
    fn parse(s:&str)->Result<(String,Signature),Diagnostic>{parse_export(s,Span{line:9,col:3})}
    #[test] fn explicit_signature_types(){
        let (name,s)=parse("export f i64 [i64] {bool i64} -> [bool] # note").unwrap();
        assert_eq!(name,"f");
        assert_eq!(s.params,[Type::I64,Type::Seq(Scalar::I64),Type::Tuple(vec![Scalar::Bool,Scalar::I64])]);
        assert_eq!(s.ret,Type::Seq(Scalar::Bool));
        assert_eq!(s.spelling(),"(i64, [i64], {bool i64}) -> [bool]");
        assert_eq!(parse(" export idle -> bool").unwrap().1,Signature{params:vec![],ret:Type::Bool});
        assert_eq!(parse("export f {i64 bool i64 bool i64 bool i64 bool}->i64").unwrap().1.params.len(),1);
    }
    #[test] fn reject_wrong_shapes_and_names(){
        for s in [
            "export f ->", "export -> i64", "export f i64 bool", "export f -> i64 bool",
            "export f [i64 -> i64", "export f [] -> bool", "export f [[i64]] -> bool",
            "export f {[i64] bool} -> bool", "export f {} -> bool", "export f {i64} -> bool",
            "export f {i64 i64 i64 i64 i64 i64 i64 i64 i64} -> bool",
            "export f {i64 bool -> bool", "export f float -> bool", "export sum -> i64",
            "export true -> bool", "export x.y -> bool", "export f -> bool!",
            "export f [bool] -> [bool bool]",
        ]{assert!(parse(s).is_err(),"{s}")}
        let sig=format!("export f {} -> bool","i64 ".repeat(17));assert!(parse(&sig).is_err());
        assert!(parse(&format!("export {} -> i64","x".repeat(65))).is_err());
    }
    #[test] fn diagnostics_keep_declaration_coordinates(){
        let e=parse(" export f [x] -> i64").unwrap_err();
        assert_eq!(e.span,Span{line:9,col:14});
        assert!(e.message.contains("scalar"));
        let e=parse("export f -> i64 }").unwrap_err();
        assert_eq!(e.span.line,9);
        assert!(e.message.contains("unexpected token"));
    }
}

#[cfg(test)]
mod record_interface_tests{
    use super::*;
    fn visible()->BTreeMap<String,Type>{
        BTreeMap::from([("Point".into(),Type::Record{id:0,name:"geo.Point".into()}),
            ("m.Pair".into(),Type::Record{id:1,name:"other.Pair".into()})])
    }
    #[test] fn local_and_imported_nominal_annotations(){
        let m=visible();
        let (name,s)=parse_export_with_records("export make Point m.Pair -> Point",Span{line:4,col:2},&m).unwrap();
        assert_eq!(name,"make");
        assert_eq!(s.params,[Type::Record{id:0,name:"geo.Point".into()},Type::Record{id:1,name:"other.Pair".into()}]);
        assert_eq!(s.ret,Type::Record{id:0,name:"geo.Point".into()});
        assert_eq!(s.spelling(),"(geo.Point, other.Pair) -> geo.Point");
    }
    #[test] fn opaque_and_nested_record_rules(){
        let m=visible();let s=Span{line:2,col:1};
        for text in ["export f Hidden -> bool","export f m.Hidden -> bool","export f [Point] -> bool","export f {Point i64} -> bool","export f -> [m.Pair]","export m.f Point -> Point","export f m..Pair -> bool"]{
            assert!(parse_export_with_records(text,s,&m).is_err(),"{text}");
        }
        assert!(parse_export("export f Point -> i64",s).is_err());
        assert!(parse_export("export f m.Pair -> i64",s).is_err());
        let mut invalid=visible();invalid.insert("Fake".into(),Type::I64);
        assert!(parse_export_with_records("export f Fake -> bool",s,&invalid).is_err());
    }
}

#[cfg(test)] mod adt_interface_tests{
    use super::*;
    #[test] fn explicit_closed_error_and_adt_payloads(){
        let m=BTreeMap::from([("m.Point".into(),Type::Record{id:0,name:"geo.Point".into()})]);
        let s=Span{line:3,col:1};
        let (_name,t)=parse_export_with_adt("export f opt i64 res m.Point error -> res bool",s,&m).unwrap();
        assert_eq!(t.spelling(),"(opt i64, res geo.Point, error) -> res bool");
        for bad in ["export f opt [i64] -> bool","export f res opt i64 -> bool","export f opt error -> bool","export f res Hidden -> bool","export f [opt i64] -> bool","export f -> res","export f -> opt {i64 bool}"]{
            assert!(parse_export_with_adt(bad,s,&m).is_err(),"{bad}")
        }
        assert!(parse_export_with_records("export f opt i64 -> bool",s,&m).is_err());
        assert!(parse_export("export f error -> i64",s).is_err());
    }
}



#[cfg(test)]
mod text_interface_tests{
    use super::*;
    #[test] fn text_public_types_are_gated(){
        let r=BTreeMap::new();let s=Span{line:1,col:1};
        let (_,sig)=parse_export_with_text("export join text opt text -> res text",s,&r).unwrap();
        assert_eq!(sig.spelling(),"(text, opt text) -> res text");
        assert!(parse_export_with_text("export f [text] -> i64",s,&r).is_err());
        assert!(parse_export_with_text("export f {i64 text} -> i64",s,&r).is_err());
        assert!(parse_export_with_text("export f opt res text -> i64",s,&r).is_err());
        assert!(parse_export_with_adt("export f text -> text",s,&r).is_err());
        assert!(parse_export_with_records("export f text -> text",s,&r).is_err());
        assert!(parse_export("export f text -> text",s).is_err());
    }
}



#[cfg(test)] mod vector_interface_tests{
    use super::*;
    #[test] fn flat_text_and_nominal_record_sequence_public_types(){
        let records=BTreeMap::from([("Point".into(),Type::Record{id:0,name:"g.Point".into()}),("m.Pair".into(),Type::Record{id:1,name:"q.Pair".into()})]);
        let at=Span{line:2,col:1};
        let (_,s)=parse_export_with_vec("export f [text] [Point] [m.Pair] [i64] -> [text]",at,&records).unwrap();
        assert_eq!(s.spelling(),"([text], [g.Point], [q.Pair], [i64]) -> [text]");
        for bad in ["export f [[text]] -> bool","export f [opt text] -> bool","export f [error] -> i64","export f [{i64 bool}] -> bool","export f opt [text] -> bool","export f [m.Hidden] -> bool"]{
            assert!(parse_export_with_vec(bad,at,&records).is_err(),"{bad}");
        }
        assert!(parse_export_with_text("export f [text] -> bool",at,&records).is_err());
        assert!(parse_export_with_records("export f [Point] -> bool",at,&records).is_err());
    }
}


#[cfg(test)]
mod vector_payload_v15_iface_tests{
    use super::*;
    fn recs()->BTreeMap<String,Type>{
        BTreeMap::from([("Point".into(),Type::Record{id:0,name:"geo.Point".into()}),("a.Pair".into(),Type::Record{id:1,name:"other.Pair".into()})])
    }
    #[test] fn explicit_flat_vector_payloads_are_versioned(){
        let r=recs();let at=Span{line:2,col:1};
        let (_,s)=parse_export_with_vector_payload("export f opt [i64] res [text] -> opt [a.Pair]",at,&r).unwrap();
        assert_eq!(s.spelling(),"(opt [i64], res [text]) -> opt [other.Pair]");
        assert_eq!(s.params[0],Type::Option(Box::new(Type::Seq(Scalar::I64))));
        let (_,s)=parse_export_with_vector_payload("export f res [bool] -> res [Point]",at,&r).unwrap();
        assert_eq!(s.spelling(),"(res [bool]) -> res [geo.Point]");
        assert!(parse_export_with_vec("export f opt [i64] -> i64",at,&r).is_err());
        assert!(parse_export_with_vec("export f -> res [text]",at,&r).is_err());
    }
    #[test] fn sequence_payload_must_be_one_flat_visible_vector(){
        let r=recs();let at=Span{line:2,col:1};
        for ty in ["opt [[i64]]","[opt i64]","res opt [text]","opt [error]","res [Private]","opt {i64 bool}","opt []","[res [i64]]","res [text text]","opt [res [bool]]"]{
            let line=format!("export f -> {ty}");
            assert!(parse_export_with_vector_payload(&line,at,&r).is_err(),"{line}");
        }
    }
}


#[cfg(test)]
mod float_v19_iface_tests{
    use super::*;
    const AT:Span=Span{line:2,col:1};
    fn point(name:&str)->BTreeMap<String,Type>{
        BTreeMap::from([(name.to_owned(),Type::Record{id:0,name:format!("geo.{name}")})])
    }
    #[test] fn plain_and_sum_f64_are_accepted(){
        let (name,s)=parse_export_with_float("export f f64 opt f64 [i64] opt [text] Point -> res f64",AT,&point("Point")).unwrap();
        assert_eq!(name,"f");
        assert_eq!(s.params[..2],[Type::F64,Type::Option(Box::new(Type::F64))]);
        assert_eq!(s.ret,Type::Result(Box::new(Type::F64)));
        assert_eq!(s.spelling(),"(f64, opt f64, [i64], opt [text], geo.Point) -> res f64");
        assert_eq!(parse_export_with_float("export f -> f64",AT,&BTreeMap::new()).unwrap().1.ret,Type::F64);
    }
    #[test] fn aggregate_and_nested_f64_are_rejected(){
        let r=point("Point");
        for ty in ["[f64]","{f64 bool}","{i64 f64}","opt [f64]","res [f64]","opt opt f64","res opt f64","opt {f64 bool}","[opt f64]","F64","f32","m.f64","f64 f64"]{
            let line=format!("export f -> {ty}");
            assert!(parse_export_with_float(&line,AT,&r).is_err(),"{line}");
        }
    }
    #[test] fn earlier_interfaces_reject_f64_unless_it_is_a_nominal_record(){
        type Parse=fn(&str,Span,&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>;
        let old:[Parse;5]=[parse_export_with_records,parse_export_with_adt,parse_export_with_text,parse_export_with_vec,parse_export_with_vector_payload];
        for parse in old{
            for ty in ["f64","opt f64","res f64"]{
                assert!(parse(&format!("export f -> {ty}"),AT,&BTreeMap::new()).is_err(),"{ty}");
            }
            assert_eq!(parse("export f -> f64",AT,&point("f64")).unwrap().1.ret,Type::Record{id:0,name:"geo.f64".into()});
        }
        assert!(parse_export("export f -> f64",AT).is_err());
    }
    #[test] fn v20_accepts_flat_f64_vectors_and_payloads(){
        let floats=Type::OwnedSeq(Box::new(Type::F64));
        let (name,s)=parse_export_with_float_vec("export f [f64] opt [f64] f64 opt f64 [i64] [text] [Point] -> res [f64]",AT,&point("Point")).unwrap();
        assert_eq!(name,"f");
        assert_eq!(s.params[..2],[floats.clone(),Type::Option(Box::new(floats.clone()))]);
        assert_eq!(s.ret,Type::Result(Box::new(floats.clone())));
        assert_eq!(s.spelling(),"([f64], opt [f64], f64, opt f64, [i64], [text], [geo.Point]) -> res [f64]");
        // As for plain f64, the builtin wins over a record of that name.
        assert_eq!(parse_export_with_float_vec("export f -> [f64]",AT,&point("f64")).unwrap().1.ret,floats);
    }
    #[test] fn v20_rejects_nested_and_aggregate_f64(){
        let r=point("Point");
        for ty in ["[[f64]]","{f64 bool}","{i64 f64}","{[f64] i64}","[opt f64]","[res f64]","[{f64 f64}]","opt [[f64]]","opt opt [f64]","res opt [f64]","opt {f64 bool}","[f64","[f64 f64]","[F64]","[f32]","[m.f64]"]{
            let line=format!("export f -> {ty}");
            assert!(parse_export_with_float_vec(&line,AT,&r).is_err(),"{line}");
        }
    }
    #[test] fn earlier_interfaces_reject_f64_vectors(){
        type Parse=fn(&str,Span,&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>;
        let old:[Parse;6]=[parse_export_with_records,parse_export_with_adt,parse_export_with_text,parse_export_with_vec,parse_export_with_vector_payload,parse_export_with_float];
        for parse in old{
            for ty in ["[f64]","opt [f64]","res [f64]"]{
                assert!(parse(&format!("export f -> {ty}"),AT,&BTreeMap::new()).is_err(),"{ty}");
            }
        }
        assert!(parse_export("export f -> [f64]",AT).is_err());
    }
}


#[cfg(test)]
mod dict_v22_iface_tests{
    use super::*;
    const AT:Span=Span{line:2,col:1};
    fn records()->BTreeMap<String,Type>{
        // One record shares its name with the type keyword.
        BTreeMap::from([("Point".into(),Type::Record{id:0,name:"geo.Point".into()}),("m.Pair".into(),Type::Record{id:1,name:"other.Pair".into()}),("dict".into(),Type::Record{id:2,name:"geo.dict".into()})])
    }
    #[test] fn flat_dictionaries_are_accepted(){
        let r=records();
        for (ty,value) in [("i64",Type::I64),("bool",Type::Bool),("f64",Type::F64),("text",Type::Text),("Point",r["Point"].clone()),("m.Pair",r["m.Pair"].clone())]{
            let line=format!("export f dict {ty} text -> dict {ty}");
            let (name,s)=parse_export_with_dict(&line,AT,&r).expect(&line);
            let dict=Type::Dict(Box::new(value));
            assert_eq!(name,"f");
            assert_eq!(s,Signature{params:vec![dict.clone(),Type::Text],ret:dict});
        }
        let (_,s)=parse_export_with_dict("export f dict i64 [f64] opt [text] m.Pair {i64 bool} -> res f64",AT,&r).unwrap();
        assert_eq!(s.spelling(),"(dict i64, [f64], opt [text], other.Pair, {i64 bool}) -> res f64");
    }
    #[test] fn nested_and_incomplete_dictionaries_are_rejected(){
        let r=records();
        for ty in [
            "dict","dict dict i64","dict [i64]","dict [f64]","dict {i64 bool}","dict opt i64","dict res text","dict error","dict Hidden","dict m.Hidden",
            "[dict i64]","[dict]","{dict i64 bool}","{i64 dict}","opt dict i64","opt dict","res dict text","opt [dict i64]","dict i64 i64","Dict i64","m.dict i64"
        ]{
            let line=format!("export f -> {ty}");
            assert!(parse_export_with_dict(&line,AT,&r).is_err(),"{line}");
        }
        assert!(parse_export_with_dict("export f dict -> i64",AT,&r).is_err());
    }
    #[test] fn earlier_interfaces_do_not_reserve_dict(){
        type Parse=fn(&str,Span,&BTreeMap<String,Type>)->Result<(String,Signature),Diagnostic>;
        let old:[Parse;7]=[parse_export_with_records,parse_export_with_adt,parse_export_with_text,parse_export_with_vec,parse_export_with_vector_payload,parse_export_with_float,parse_export_with_float_vec];
        let r=records();
        for parse in old{
            assert!(parse("export f -> dict i64",AT,&r).is_err());
            assert!(parse("export f -> dict i64",AT,&BTreeMap::new()).is_err());
            assert_eq!(parse("export f -> dict",AT,&r).unwrap().1.ret,r["dict"]);
        }
        assert!(parse_export("export f -> dict i64",AT).is_err());
    }
}
