//! Nominal, flat, immutable SPL3 record schema and resolved operations.
use crate::spl1d_check::{Op,Scalar};
use std::collections::BTreeSet;

pub type RecordId=usize;
/// Type of one flat record field. `Text` is owned, so it is not `Copy` in
/// generated code; the declaration parser admits it only in opt-in dialects.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FieldType {I64,Bool,Text,F64,
    /// SPL23: a flat list field, `[i64]`, `[bool]`, `[text]` or `[f64]`.
    List(ListElem),
    /// SPL23: a dictionary field, `dict i64` and so on (benchmark 3, 3).
    Dict(ListElem)}
/// Element of an SPL23 list field.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ListElem {I64,Bool,Text,F64}
impl FieldType {
    pub fn spelling(self)->&'static str{
        match self{Self::I64=>"i64",Self::Bool=>"bool",Self::Text=>"text",Self::F64=>"f64",
            Self::List(ListElem::I64)=>"[i64]",Self::List(ListElem::Bool)=>"[bool]",Self::List(ListElem::Text)=>"[text]",Self::List(ListElem::F64)=>"[f64]",
            Self::Dict(ListElem::I64)=>"dict i64",Self::Dict(ListElem::Bool)=>"dict bool",Self::Dict(ListElem::Text)=>"dict text",Self::Dict(ListElem::F64)=>"dict f64"}
    }
    /// Rust type of the field in generated code.
    pub fn rust(self)->&'static str{
        match self{Self::I64=>"i64",Self::Bool=>"bool",Self::Text=>"String",Self::F64=>"f64",
            Self::List(ListElem::I64)=>"Vec<i64>",Self::List(ListElem::Bool)=>"Vec<bool>",Self::List(ListElem::Text)=>"Vec<String>",Self::List(ListElem::F64)=>"Vec<f64>",
            Self::Dict(ListElem::I64)=>"SplDict<i64>",Self::Dict(ListElem::Bool)=>"SplDict<bool>",Self::Dict(ListElem::Text)=>"SplDict<String>",Self::Dict(ListElem::F64)=>"SplDict<f64>"}
    }
    /// True for fields that own heap data (text or a list), which makes the record Clone only.
    pub fn owned(self)->bool{matches!(self,Self::Text|Self::List(_)|Self::Dict(_))}
}
impl From<Scalar> for FieldType {
    fn from(scalar:Scalar)->Self{
        match scalar{Scalar::I64=>Self::I64,Scalar::Bool=>Self::Bool}
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RecordSchema {
    /// Fully qualified module.Type spelling. Index in project's schema
    /// table, not field shape or spelling alone, is the nominal identity.
    pub name:String,
    /// Source order determines constructor argument order and Debug output.
    pub fields:Vec<(String,FieldType)>,
}
impl RecordSchema {
    /// True iff no field owns text.
    pub fn is_copy(&self)->bool{
        self.fields.iter().all(|(_,ty)|!ty.owned())
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RecordOp {
    New{record:RecordId},
    Get{record:RecordId,field:usize},
    With{record:RecordId,field:usize},
}
impl RecordOp {
    pub fn record(self)->RecordId{
        match self{Self::New{record}|Self::Get{record,..}|Self::With{record,..}=>record}
    }
    pub fn arity(self,schemas:&[RecordSchema])->Option<usize>{
        let schema=schemas.get(self.record())?;
        if !(1..=8).contains(&schema.fields.len()){return None}
        match self{
            Self::New{..}=>Some(schema.fields.len()),
            Self::Get{field,..}=>schema.fields.get(field).map(|_|1),
            Self::With{field,..}=>schema.fields.get(field).map(|_|2),
        }
    }
}
fn identifier(s:&str)->bool{
    if s.is_empty()||s.len()>64||Op::parse(s).is_some()||matches!(s,"true"|"false"|"it"|"acc"|"i64"|"bool"|"module"|"import"|"export"|"record"){return false}
    let mut b=s.bytes();
    b.next().is_some_and(|c|c.is_ascii_alphabetic()||c==b'_')&&b.all(|c|c.is_ascii_alphanumeric()||c==b'_')
}
/// Defend even non-loader clients of the checked-project API. The metadata
/// parser/loader can use this early to produce the declaration's source span.
pub fn validate_schema(schema:&RecordSchema)->Result<(),String>{
    let Some((module,record))=schema.name.split_once('.') else {
        return Err(format!("record '{}' must have a qualified module.Type name",schema.name))
    };
    if !identifier(module)||!identifier(record){return Err("invalid nominal record name".into())}
    if !(1..=8).contains(&schema.fields.len()){return Err(format!("record '{}' requires 1 to 8 scalar fields",schema.name))}
    if record.len()+4>64{return Err("record constructor exceeds qualified token limit".into())}
    let mut ops=BTreeSet::from(["new".to_owned()]);
    for (field,_) in &schema.fields{
        if !identifier(field)||field=="new"||field.starts_with("with_"){
            return Err(format!("invalid or reserved record field '{field}'"));
        }
        let update=format!("with_{field}");
        if record.len()+1+update.len()>64{return Err("record operation exceeds qualified token limit".into())}
        if !ops.insert(field.clone())||!ops.insert(update){
            return Err(format!("duplicate or conflicting record field '{field}'"));
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn schema_shapes_and_operation_arity(){
        let schemas=vec![RecordSchema{name:"model.Point".into(),fields:vec![("x".into(),FieldType::I64),("ready".into(),FieldType::Bool)]}];
        assert!(validate_schema(&schemas[0]).is_ok());
        assert_eq!(RecordOp::New{record:0}.arity(&schemas),Some(2));
        assert_eq!(RecordOp::Get{record:0,field:1}.arity(&schemas),Some(1));
        assert_eq!(RecordOp::With{record:0,field:1}.arity(&schemas),Some(2));
        assert!(RecordOp::Get{record:0,field:2}.arity(&schemas).is_none());
        assert!(RecordOp::New{record:1}.arity(&schemas).is_none());
    }
    #[test] fn field_types_and_copyability(){
        assert_eq!(FieldType::from(Scalar::I64),FieldType::I64);
        assert_eq!(FieldType::from(Scalar::Bool),FieldType::Bool);
        assert_eq!([FieldType::I64,FieldType::Bool,FieldType::Text].map(FieldType::spelling),["i64","bool","text"]);
        let schema=|types:&[FieldType]|RecordSchema{name:"a.P".into(),fields:types.iter().enumerate().map(|(i,ty)|(format!("f{i}"),*ty)).collect()};
        assert!(schema(&[FieldType::I64,FieldType::Bool]).is_copy());
        for types in [&[FieldType::Text][..],&[FieldType::Text,FieldType::I64],&[FieldType::I64,FieldType::Text]]{
            let s=schema(types);
            assert!(!s.is_copy(),"{types:?}");
            assert!(validate_schema(&s).is_ok(),"{types:?}");
        }
        assert!(validate_schema(&schema(&[FieldType::Text;8])).is_ok());
        assert!(validate_schema(&schema(&[FieldType::Text;9])).is_err());
        assert!(validate_schema(&schema(&[])).is_err());
    }
    #[test] fn invalid_and_conflicting_schema_names(){
        for name in ["Point","model..Point","model.record","a.true","bad-name.Point"]{
            let s=RecordSchema{name:name.into(),fields:vec![("x".into(),FieldType::I64)]};assert!(validate_schema(&s).is_err(),"{name}");
        }
        for field in ["new","with_x","false","x.y","bad-name"]{
            let s=RecordSchema{name:"a.Point".into(),fields:vec![(field.into(),FieldType::Bool)]};assert!(validate_schema(&s).is_err(),"{field}");
        }
        let s=RecordSchema{name:"a.Point".into(),fields:vec![("x".into(),FieldType::Bool),("x".into(),FieldType::I64)]};
        assert!(validate_schema(&s).is_err());
    }
}
