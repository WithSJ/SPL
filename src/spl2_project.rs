//! Isolated project module loader for SPL2. The R2 AST is linked after parsing,
//! without source text substitutions. All imported files use the host Root policy.
use crate::paths::Root;
use crate::spl1d_check::{CheckedModule, Type};
use crate::spl1d_parse::{self, Diagnostic, Expr, ExprKind, Module, Span};
use crate::spl2_iface::{parse_export, parse_export_with_records, parse_export_with_adt, parse_export_with_text, parse_export_with_vec, Signature};
use crate::spl3_record::{RecordSchema, RecordOp};
use crate::spl3_record_parse::parse_record;
use crate::spl4_adt::{AdtOp,builtins as adt_builtins};
use crate::spl5_text::{TextOp,builtins as text_builtins};
use crate::spl6_vec::{VecOp,builtins as vec_builtins};
use crate::spl7_control::{ControlOp,builtins as control_builtins};
use crate::spl19_float::{FloatOp,builtins as float_builtins};
use crate::spl22_dict::DictMap;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_MODULES: usize = 32;
const MAX_MODULE_BYTES: usize = 128 * 1024;
const MAX_PROJECT_BYTES: usize = 1024 * 1024;
/// Functions in a linked project: 32 modules of at most 128 (the parser's per-module limit).
const MAX_FUNCS: usize = MAX_MODULES * 128;

#[derive(Debug)]
pub struct ProjectError { pub file: String, pub span: Span, pub message: String }
impl ProjectError {
    pub fn show(&self) -> String {
        format!("spl2: {}:{}:{}: {}", self.file, self.span.line, self.span.col, self.message)
    }
}
fn at(line: usize) -> Span { Span { line, col: 1 } }
fn error(file: &str, span: Span, message: impl Into<String>) -> ProjectError {
    ProjectError { file: file.to_owned(), span, message: message.into() }
}
/// Explains the resolution base once, at the import that could not be resolved.
fn import_failure(message: String) -> String {
    format!("{message}; import paths are relative to the project root (current working directory), not the importing file")
}
fn plain_ident(text: &str) -> bool {
    let mut b = text.bytes();
    text.len() <= 48 && b.next().is_some_and(|c|c.is_ascii_alphabetic() || c==b'_') && b.all(|c|c.is_ascii_alphanumeric() || c==b'_')
}
fn plain_alias(text:&str)->bool {
    plain_ident(text) && !matches!(text,"true"|"false"|"it"|"acc"|"not"|"len"|"sum"|"and"|"or"|"min"|"max"|"at"|"get"|"map"|"keep"|"all"|"any"|"if"|"fold"|"put"|"module"|"import"|"export")
}
fn display_path(path: &Path) -> String {
    path.iter().map(|p|p.to_string_lossy()).collect::<Vec<_>>().join("/")
}
#[derive(Debug)]
struct Export { sig: Signature, span: Span }
#[derive(Debug)]
struct Import { alias: String, path: String, span: Span }
struct Source { name: String, path: String, body: String, lines: usize, imports: Vec<Import>, exports: BTreeMap<String, Export>, raw_exports: Vec<(String,Span,Option<Vec<usize>>)>, records: Vec<(RecordSchema,Span)>, public_records: BTreeSet<String> }
struct Unit { source: Source, edges: BTreeMap<String, usize> }

fn read_source(root: &Root, path: &str, imported: bool, records_enabled: bool, adt_enabled:bool, text_enabled:bool, vec_enabled:bool, control_enabled:bool, optimized_enabled:bool, scoped_enabled:bool, borrowed_enabled:bool, host_enabled:bool,native_text_enabled:bool,vector_payload_enabled:bool,text_fields_enabled:bool,fused_count_enabled:bool,borrowed_calls_enabled:bool,float_enabled:bool,float_vec_enabled:bool,compact_enabled:bool,dict_enabled:bool,spl23:bool) -> Result<(PathBuf, Source, usize), ProjectError> {
    // SPL23 is a superset of SPL20 and SPL22 (apart from the new word `let`), so
    // an SPL23 project may import .s20 and .s22 modules, such as SPM packages.
    let older=spl23&&imported&&[".s20",".s22"].iter().any(|e|path.ends_with(e));
    let find=if imported {Root::imported_source} else {Root::source_with_extension};
    let relative = find(root, path, if older {&path[path.len()-3..]} else if spl23 {"s23"} else if dict_enabled {"s22"} else if compact_enabled {"s21"} else if float_vec_enabled {"s20"} else if float_enabled {"s19"} else if borrowed_calls_enabled {"s18"} else if fused_count_enabled {"s17"} else if text_fields_enabled {"s16"} else if vector_payload_enabled {"s15"} else if native_text_enabled {"s14"} else if host_enabled {"s11"} else if borrowed_enabled {"s10"} else if scoped_enabled {"s9"} else if optimized_enabled {"s8"} else if control_enabled {"s7"} else if vec_enabled {"s6"} else if text_enabled {"s5"} else if adt_enabled {"s4"} else if records_enabled {"s3"} else {"s2"}).map_err(|m|error(path,at(1),if imported {import_failure(m)} else {m}))?;
    let shown = display_path(&relative);
    let identity = fs::canonicalize(&relative).map_err(|e|error(&shown,at(1),format!("cannot canonicalize source: {e}")))?;
    let mut bytes=Vec::new();
    File::open(&relative).and_then(|f|f.take(MAX_MODULE_BYTES as u64+1).read_to_end(&mut bytes))
        .map_err(|e|error(&shown,at(1),format!("cannot read source: {e}")))?;
    if bytes.len()>MAX_MODULE_BYTES { return Err(error(&shown,at(1),"module source too large")); }
    let source=std::str::from_utf8(&bytes).map_err(|_|error(&shown,at(1),"invalid UTF-8"))?;
    let source=source.strip_prefix('\u{feff}').unwrap_or(source);
    // The module metadata has a single canonical line convention. The original R2
    // lexer remains unchanged; this dialect accepts LF and CRLF source lines.
    if source.replace("\r\n", "").contains('\r') || source.chars().any(|c|matches!(c,'\u{b}'|'\u{c}'|'\u{1c}'..='\u{1e}'|'\u{85}'|'\u{2028}'|'\u{2029}')) {
        return Err(error(&shown,at(1),"use LF or CRLF line endings in project modules"));
    }
    let mut name=None; let mut imports=Vec::new(); let mut aliases=BTreeSet::new();
    let mut exports=BTreeMap::new(); let mut raw_exports=Vec::new(); let mut records=Vec::new(); let mut public_records=BTreeSet::new(); let mut body=String::new(); let mut started=false;
    let mut lines=0usize;
    for (i,line) in source.lines().enumerate() {
        lines=i+1; let span=at(lines);
        let content=line.split('#').next().unwrap_or("").trim();
        let mut words=content.split_whitespace();
        let raw_first=words.next();
        let pub_record=compact_enabled&&raw_first==Some("pub")&&words.clone().next()==Some("record")&&!content.contains('=');
        let inline_pub=compact_enabled&&raw_first==Some("pub")&&content.split('=').next().unwrap_or("").contains("->");
        let first=if pub_record{words.next();Some("record")}else{raw_first};
        let header=matches!(first,Some("module"|"import"|"export")) || records_enabled && first==Some("record");
        if first.is_none(){body.push('\n');continue}
        if name.is_none() && first!=Some("module") { return Err(error(&shown,span,"first declaration must be `module NAME`")); }
        if header && started { return Err(error(&shown,span,if records_enabled{"module metadata declarations must precede functions"}else{"module, import and export declarations must precede functions"})); }
        match first {
            Some("module")=>{
                let n=words.next().filter(|n|if records_enabled{plain_alias(n)}else{plain_ident(n)}).ok_or_else(||error(&shown,span,"expected module NAME"))?;
                if words.next().is_some()||name.is_some(){return Err(error(&shown,span,"duplicate or malformed module declaration"))}
                name=Some(n.to_owned());body.push('\n');
            }
            Some("import")=>{
                let expected=if spl23{"expected import ALIAS PATH.s23"}else if dict_enabled{"expected import ALIAS PATH.s22"}else if compact_enabled{"expected import ALIAS PATH[.s21]"}else if float_vec_enabled{"expected import ALIAS PATH.s20"}else if float_enabled{"expected import ALIAS PATH.s19"}else if borrowed_calls_enabled{"expected import ALIAS PATH.s18"}else if fused_count_enabled{"expected import ALIAS PATH.s17"}else if text_fields_enabled{"expected import ALIAS PATH.s16"}else if vector_payload_enabled{"expected import ALIAS PATH.s15"}else if native_text_enabled{"expected import ALIAS PATH.s14"}else if host_enabled{"expected import ALIAS PATH.s11"}else if borrowed_enabled{"expected import ALIAS PATH.s10"}else if scoped_enabled{"expected import ALIAS PATH.s9"}else if optimized_enabled{"expected import ALIAS PATH.s8"}else if control_enabled{"expected import ALIAS PATH.s7"}else if vec_enabled{"expected import ALIAS PATH.s6"}else if text_enabled{"expected import ALIAS PATH.s5"}else if adt_enabled{"expected import ALIAS PATH.s4"}else if records_enabled{"expected import ALIAS PATH.s3"}else{"expected import ALIAS PATH.s2"};
                let alias=words.next().filter(|n|plain_alias(n)).ok_or_else(||error(&shown,span,expected))?;
                let path=words.next().ok_or_else(||error(&shown,span,expected))?;
                if words.next().is_some(){return Err(error(&shown,span,"import paths must be unquoted project-relative names"))}
                if (adt_enabled && matches!(alias,"opt"|"res"|"error"|"try")) || (text_enabled && alias=="text") || (vec_enabled && alias=="vec") || (control_enabled && alias=="loop") || (scoped_enabled && alias=="self") || (float_enabled && alias=="float") || (dict_enabled && alias=="dict"){return Err(error(&shown,span,if vec_enabled{"reserved intrinsic namespace"}else{"reserved structured-error namespace"}))}
                if !aliases.insert(alias.to_owned()){return Err(error(&shown,span,format!("duplicate import alias `{alias}`")))}
                let imported=if compact_enabled{crate::spl21_compact::compact_import(path).map_err(|m|error(&shown,span,import_failure(m)))?}else{path.to_owned()};
                imports.push(Import{alias:alias.to_owned(),path:imported,span});body.push('\n');
            }
            Some("record") if records_enabled=>{
                let normalized=if compact_enabled{Some(crate::spl21_compact::canonical_record(line,span).map_err(|e|error(&shown,e.span,e.message))?)}else{None};
                let record_line=normalized.as_deref().unwrap_or(line);
                let (record_name,fields)=if spl23{crate::spl3_record_parse::parse_record_with_float(record_line,span)}else if text_fields_enabled{crate::spl3_record_parse::parse_record_with_text(record_line,span)}else{parse_record(line,span).map(|(name,fields)|(name,fields.into_iter().map(|(f,t)|(f,t.into())).collect()))}.map_err(|e|error(&shown,e.span,e.message))?;
                if (adt_enabled && matches!(record_name.as_str(),"opt"|"res"|"error"|"try")) || (text_enabled && record_name=="text") || (vec_enabled && record_name=="vec") || (control_enabled && record_name=="loop") || (scoped_enabled && record_name=="self") || (float_enabled && matches!(record_name.as_str(),"float"|"f64")) || (compact_enabled && record_name=="int") || (dict_enabled && record_name=="dict"){return Err(error(&shown,span,if vec_enabled{"reserved intrinsic namespace"}else{"reserved structured-error namespace"}))}
                if records.iter().any(|(r,_):&(RecordSchema,Span)|r.name==record_name){return Err(error(&shown,span,"duplicate record name"))}
                if pub_record&&!public_records.insert(record_name.clone()){return Err(error(&shown,span,"duplicate record export"))}
                records.push((RecordSchema{name:record_name,fields},span));body.push('\n');
            }
            Some("export") if records_enabled=>{
                if words.next()==Some("record") {
                    let n=words.next().filter(|n|plain_ident(n)).ok_or_else(||error(&shown,span,"expected export record NAME"))?;
                    if words.next().is_some() || !public_records.insert(n.to_owned()){return Err(error(&shown,span,"duplicate or malformed record export"))}
                }else{let export_line=if compact_enabled{crate::spl21_compact::canonical_export(line,span).map_err(|e|error(&shown,e.span,e.message))?}else{line.to_owned()};raw_exports.push((export_line,span,None));}
                body.push('\n');
            }
            Some("export")=>{
                let (f,sig)=parse_export(line,span).map_err(|e|error(&shown,e.span,e.message))?;
                if f=="main" {return Err(error(&shown,span,"main is not an exportable function"))}
                if exports.insert(f.clone(),Export{sig,span}).is_some(){return Err(error(&shown,span,format!("duplicate export `{f}`")))}
                body.push('\n');
            }
            Some("pub") if inline_pub=>{
                let inline=crate::spl21_compact::inline_function(line,span).map_err(|e|error(&shown,e.span,e.message))?;
                raw_exports.push((inline.export_line,span,Some(inline.export_columns)));started=true;body.push_str(&inline.body_line);body.push('\n');
            }
            _=>{started=true;body.push_str(line);body.push('\n');}
        }
    }
    let name=name.ok_or_else(||error(&shown,at(1),"missing module declaration"))?;
    Ok((identity,Source{name,path:shown,body,lines:lines.max(1),imports,exports,raw_exports,records,public_records},bytes.len()))
}

struct Loader<'a>{root:&'a Root, units:Vec<Unit>, by_path:BTreeMap<PathBuf,usize>, names:BTreeMap<String,usize>, active:BTreeSet<PathBuf>, total:usize, records_enabled:bool, adt_enabled:bool, text_enabled:bool, vec_enabled:bool, control_enabled:bool, optimized_enabled:bool, scoped_enabled:bool, borrowed_enabled:bool, host_enabled:bool,native_text_enabled:bool,vector_payload_enabled:bool,text_fields_enabled:bool,fused_count_enabled:bool,borrowed_calls_enabled:bool,float_enabled:bool,float_vec_enabled:bool,compact_enabled:bool,dict_enabled:bool,spl23:bool}
impl Loader<'_>{
    fn visit(&mut self, path:&str)->Result<usize,ProjectError>{
        // Resolve and validate again through Root before reading; canonical path
        // identity handles duplicate spelling/case on the host filesystem.
        // The entry is always the first unit, so any later visit is an import.
        let imported=!self.units.is_empty();
        let (identity,source,size)=read_source(self.root,path,imported,self.records_enabled,self.adt_enabled,self.text_enabled,self.vec_enabled,self.control_enabled,self.optimized_enabled,self.scoped_enabled,self.borrowed_enabled,self.host_enabled,self.native_text_enabled,self.vector_payload_enabled,self.text_fields_enabled,self.fused_count_enabled,self.borrowed_calls_enabled,self.float_enabled,self.float_vec_enabled,self.compact_enabled,self.dict_enabled,self.spl23)?;
        if self.active.contains(&identity){return Err(error(&source.path,at(1),"import cycle"))}
        if let Some(&index)=self.by_path.get(&identity){return Ok(index)}
        if self.units.len()>=MAX_MODULES{return Err(error(&source.path,at(1),"too many project modules"))}
        self.total=self.total.checked_add(size).filter(|n|*n<=MAX_PROJECT_BYTES).ok_or_else(||error(&source.path,at(1),"project source too large"))?;
        if self.names.contains_key(&source.name){return Err(error(&source.path,at(1),format!("duplicate module name `{}`",source.name)))}
        let index=self.units.len();
        self.names.insert(source.name.clone(),index);self.by_path.insert(identity.clone(),index);self.active.insert(identity.clone());
        self.units.push(Unit{source,edges:BTreeMap::new()});
        let imports=self.units[index].source.imports.iter().map(|i|(i.alias.clone(),i.path.clone(),i.span)).collect::<Vec<_>>();
        let mut imported=BTreeSet::new();
        for (alias,path,span) in imports {
            let dest=self.visit(&path).map_err(|e|{
                let from=&self.units[index].source.path;
                error(from,span,format!("import `{alias}`: {}:{}:{}: {}",e.file,e.span.line,e.span.col,e.message))
            })?;
            if !imported.insert(dest){return Err(error(&self.units[index].source.path,span,"duplicate imported module"))}
            self.units[index].edges.insert(alias,dest);
        }
        self.active.remove(&identity);
        Ok(index)
    }
}

fn symbol(index:usize,name:&str)->String {
    if index==0 && name=="main" { "main".to_owned() } else {format!("m{index}_{name}")}
}
fn rewrite(expr:&mut Expr, offset:usize, index:usize, locals:&BTreeSet<String>, externs:&BTreeMap<String,String>, params:&BTreeMap<String,String>){
    let mut next=0;rewrite_scoped(expr,offset,index,locals,externs,params,&mut next)
}
/// `next` numbers SPL23 `let` names, which are alpha-renamed to `lN` so they
/// cannot collide with parameters (`pN`) or linked function symbols.
fn rewrite_scoped(expr:&mut Expr, offset:usize, index:usize, locals:&BTreeSet<String>, externs:&BTreeMap<String,String>, params:&BTreeMap<String,String>, next:&mut usize){
    expr.span.line+=offset;
    match &mut expr.kind {
        ExprKind::Let{name,value,body}=>{
            rewrite_scoped(value,offset,index,locals,externs,params,next);
            let renamed=format!("l{next}");*next+=1;
            let mut inner=params.clone();inner.insert(name.clone(),renamed.clone());*name=renamed;
            rewrite_scoped(body,offset,index,locals,externs,&inner,next);
            return
        }
        ExprKind::Seq(xs)|ExprKind::Tuple(xs)=>for x in xs {rewrite_scoped(x,offset,index,locals,externs,params,next)},
        ExprKind::Var(name)=>if let Some(linked)=params.get(name){*name=linked.clone()},
        ExprKind::Apply{name,args}=>{
            // A call of a function parameter (SPL23 `cmp/2`) follows the parameter's renaming.
            if let Some(linked)=params.get(name){*name=linked.clone()}
            else if let Some(linked)=externs.get(name){*name=linked.clone()}
            else if locals.contains(name){*name=symbol(index,name)}
            for x in args {rewrite_scoped(x,offset,index,locals,externs,params,next)}
        }
        ExprKind::FnRef(name)=>{
            if let Some(linked)=params.get(name){*name=linked.clone()}
            else if let Some(linked)=externs.get(name){*name=linked.clone()}
            else if let Some(local)=name.strip_prefix("self.").filter(|n|locals.contains(*n)).or(Some(name.as_str()).filter(|n|locals.contains(*n))){*name=symbol(index,local)}
        }
        _=>{}
    }
}

pub struct Project {
    pub ast: Module,
    pub signatures:BTreeMap<String,Signature>,
    pub source_map:Vec<(usize,String)>,
    pub display_names:BTreeMap<String,String>,
    /// Source parameter names by function symbol, in declaration order.
    /// Checked parameters are renamed `p0`, `p1`, ...; AI views show these.
    pub param_names:BTreeMap<String,Vec<String>>,
    pub root_name:String,
    pub records:Vec<RecordSchema>,
    pub record_ops:BTreeMap<String,RecordOp>,
    pub adt_ops:BTreeMap<String,AdtOp>,
    pub text_ops:BTreeMap<String,TextOp>,
    pub vec_ops:BTreeMap<String,VecOp>,
    pub control_ops:BTreeMap<String,ControlOp>,
    pub float_ops:BTreeMap<String,FloatOp>,
    pub dict_ops:DictMap,
}
impl Project{
    pub fn diagnostic(&self,e:Diagnostic)->ProjectError{
        // Virtual lines are strictly increasing disjoint module ranges.
        let (start,file)=self.source_map.iter().rev().find(|(start,_)|*start<=e.span.line).unwrap_or(&self.source_map[0]);
        error(file,Span{line:e.span.line.saturating_sub(*start)+1,col:settle(e.span.col)},e.message)
    }
    /// SPL23 generic functions. When checking fails at a call of a project
    /// function `f`, the call may just use `f` at a second type. This gives
    /// that call its own copy of `f` and returns true, so the caller checks
    /// again. Copies keep their source lines; their columns move by
    /// [`COPY_COL_STEP`] per copy so that every call stays unique, and
    /// [`Project::settle_copies`] removes the offsets once checking passes.
    pub fn specialize(&mut self,at:Span,copies:usize)->bool{
        let names:BTreeSet<String>=self.ast.funcs.iter().map(|f|f.name.clone()).collect();
        let mut target=None;
        for f in &mut self.ast.funcs{
            if let Some(name)=find_call(&mut f.body,at,&names){target=Some(name);break}
        }
        let Some((callee,slot))=target else{return false};
        if callee=="main"{return false}
        // Copy the callee and everything it calls, so the copy shares no
        // types with the original. There is no recursion, so this ends.
        let names_all:BTreeSet<String>=self.ast.funcs.iter().map(|f|f.name.clone()).collect();
        let mut group=vec![callee.clone()];let mut i=0;
        while i<group.len(){
            let Some(f)=self.ast.funcs.iter().find(|f|f.name==group[i]) else{return false};
            let mut out=Vec::new();collect_calls(&f.body,&names_all,&mut out);
            for n in out{ if n!="main"&&!group.contains(&n){group.push(n)} }
            i+=1;
        }
        if self.ast.funcs.len()+group.len()>MAX_GENERIC_FUNCS{return false}
        let renamed:BTreeMap<String,String>=group.iter().map(|n|(n.clone(),format!("{n}__g{copies}"))).collect();
        for name in &group{
            let mut f=self.ast.funcs.iter().find(|f|&f.name==name).cloned().expect("function in group");
            f.name=renamed[name].clone();
            shift_cols(&mut f.body,copies*COPY_COL_STEP);f.span.col=settle(f.span.col)+copies*COPY_COL_STEP;
            rename_all(&mut f.body,&renamed);
            if let Some(shown)=self.display_names.get(name).cloned(){self.display_names.insert(f.name.clone(),shown);}
            if let Some(ps)=self.param_names.get(name).cloned(){self.param_names.insert(f.name.clone(),ps);}
            self.ast.funcs.push(f);
        }
        let copy=renamed[&callee].clone();
        // Rename only the one failing call.
        for f in &mut self.ast.funcs{ if rename_call(&mut f.body,at,&slot,&copy){break} }
        self.callees_first();
        true
    }
    /// Orders functions so each comes after every function it calls. The
    /// checker infers bodies in list order, so a function's type is settled
    /// before any caller uses it and a clash shows up at the call.
    pub fn callees_first(&mut self){
        let names:BTreeSet<String>=self.ast.funcs.iter().map(|f|f.name.clone()).collect();
        let index:BTreeMap<String,usize>=self.ast.funcs.iter().enumerate().map(|(i,f)|(f.name.clone(),i)).collect();
        let calls:Vec<Vec<usize>>=self.ast.funcs.iter().map(|f|{let mut out=Vec::new();collect_calls(&f.body,&names,&mut out);out.iter().filter_map(|n|index.get(n).copied()).collect()}).collect();
        fn visit(i:usize,calls:&[Vec<usize>],state:&mut [u8],order:&mut Vec<usize>){
            if state[i]!=0{return}
            state[i]=1;
            for &j in &calls[i]{visit(j,calls,state,order)}
            state[i]=2;order.push(i);
        }
        let mut state=vec![0u8;calls.len()];let mut order=Vec::with_capacity(calls.len());
        for i in 0..calls.len(){visit(i,&calls,&mut state,&mut order)}
        let mut old:Vec<Option<_>>=std::mem::take(&mut self.ast.funcs).into_iter().map(Some).collect();
        self.ast.funcs=order.into_iter().map(|i|old[i].take().expect("each function once")).collect();
    }
    /// SPL23 function arguments. Each call that passes functions by name to a
    /// function gets a copy with those parameters replaced by the functions
    /// passed, so no function values exist at run time. Functions left with
    /// unfilled function parameters are templates and are removed.
    pub fn expand_fn_args(&mut self)->Result<(),Diagnostic>{
        let mut made:BTreeMap<(String,Vec<Option<String>>),String>=BTreeMap::new();
        for _round in 0..MAX_FN_ARG_ROUNDS{
            let mut found=None;
            // Templates are only copied, never searched: their calls pass parameters on.
            'search: for f in &self.ast.funcs{ if calls_param(&f.body,&f.params){continue} if let Some(c)=first_fn_call(&f.body){found=Some(c);break 'search} }
            let Some((callee,targets))=found else{break};
            let key=(callee.clone(),targets.clone());
            let copy=if let Some(existing)=made.get(&key){existing.clone()}else{
                let Some(template)=self.ast.funcs.iter().find(|f|f.name==callee).cloned() else{
                    return Err(Diagnostic{span:Span{line:1,col:1},message:format!("cannot pass functions to `{}`",self.display_names.get(&callee).unwrap_or(&callee))})
                };
                if self.ast.funcs.len()>=MAX_GENERIC_FUNCS{return Err(Diagnostic{span:template.span,message:"too many function-argument copies".into()})}
                let name=format!("{callee}__f{}",made.len());
                let mut f=template;f.name=name.clone();
                let mut map=BTreeMap::new();let mut keep=Vec::new();
                for (p,t) in f.params.iter().zip(&targets){ match t{Some(t)=>{map.insert(p.clone(),t.clone());}None=>keep.push(p.clone())} }
                f.params=keep;substitute_fns(&mut f.body,&map);
                if let Some(shown)=self.display_names.get(&callee).cloned(){self.display_names.insert(name.clone(),shown);}
                if let Some(ps)=self.param_names.get(&callee).cloned(){self.param_names.insert(name.clone(),ps);}
                self.ast.funcs.push(f);made.insert(key,name.clone());name
            };
            for f in &mut self.ast.funcs{ if calls_param(&f.body,&f.params){continue} if replace_fn_call(&mut f.body,&callee,&targets,&copy){break} }
        }
        // Drop templates: functions that still call one of their own parameters.
        let templates:BTreeSet<String>=self.ast.funcs.iter().filter(|f|calls_param(&f.body,&f.params)).map(|f|f.name.clone()).collect();
        if let Some(f)=self.ast.funcs.iter().find(|f|f.name=="main"&&templates.contains(&f.name)){
            return Err(Diagnostic{span:f.span,message:"main cannot take functions".into()})
        }
        self.ast.funcs.retain(|f|!templates.contains(&f.name));
        Ok(())
    }
    /// Drops the column offsets of copies so diagnostics and traps show the
    /// original positions.
    pub fn settle_copies(&mut self){
        for f in &mut self.ast.funcs{ settle_cols(&mut f.body); f.span.col=settle(f.span.col); }
    }
    pub fn signature_line(&self,checked:&CheckedModule)->String{
        checked.funcs.iter().map(|f|format!("{}: ({}) -> {}",self.display_names.get(&f.name).unwrap_or(&f.name),f.params.iter().map(|p|p.ty.spelling()).collect::<Vec<_>>().join(", "),f.ret.spelling())).collect::<Vec<_>>().join("; ")
    }
}

/// Column offset per generic copy; real columns stay far below it.
pub const COPY_COL_STEP:usize=10_000_000;
/// Upper bound on project functions once generic copies are added.
const MAX_GENERIC_FUNCS:usize=1024;
pub fn settle(col:usize)->usize{col%COPY_COL_STEP}
fn children(e:&mut Expr)->Vec<&mut Expr>{
    match &mut e.kind{
        ExprKind::Seq(xs)|ExprKind::Tuple(xs)|ExprKind::Apply{args:xs,..}=>xs.iter_mut().collect(),
        ExprKind::Let{value,body,..}=>vec![value.as_mut(),body.as_mut()],
        _=>Vec::new(),
    }
}
fn find_call(e:&mut Expr,at:Span,names:&BTreeSet<String>)->Option<(String,String)>{
    if e.span==at{ if let ExprKind::Apply{name,..}=&e.kind{ if names.contains(name){return Some((name.clone(),name.clone()))} } }
    for c in children(e){ if let Some(found)=find_call(c,at,names){return Some(found)} }
    None
}
fn rename_call(e:&mut Expr,at:Span,from:&str,to:&str)->bool{
    if e.span==at{ if let ExprKind::Apply{name,..}=&mut e.kind{ if name==from{*name=to.to_owned();return true} } }
    children(e).into_iter().any(|c|rename_call(c,at,from,to))
}
const MAX_FN_ARG_ROUNDS:usize=4096;
/// The first call that passes a function by name: callee and, per argument,
/// the function passed (or None for an ordinary argument).
fn first_fn_call(e:&Expr)->Option<(String,Vec<Option<String>>)>{
    if let ExprKind::Apply{name,args}=&e.kind{
        if args.iter().any(|a|matches!(a.kind,ExprKind::FnRef(_))){
            return Some((name.clone(),args.iter().map(|a|if let ExprKind::FnRef(n)=&a.kind{Some(n.clone())}else{None}).collect()))
        }
    }
    match &e.kind{
        ExprKind::Apply{args:xs,..}|ExprKind::Seq(xs)|ExprKind::Tuple(xs)=>xs.iter().find_map(first_fn_call),
        ExprKind::Let{value,body,..}=>first_fn_call(value).or_else(||first_fn_call(body)),
        _=>None,
    }
}
fn replace_fn_call(e:&mut Expr,callee:&str,targets:&[Option<String>],copy:&str)->bool{
    if let ExprKind::Apply{name,args}=&mut e.kind{
        let same=name==callee&&args.len()==targets.len()&&args.iter().zip(targets).all(|(a,t)|match (&a.kind,t){(ExprKind::FnRef(n),Some(t))=>n==t,(ExprKind::FnRef(_),None)=>false,(_,Some(_))=>false,_=>true});
        if same{*name=copy.to_owned();args.retain(|a|!matches!(a.kind,ExprKind::FnRef(_)));return true}
    }
    children(e).into_iter().any(|c|replace_fn_call(c,callee,targets,copy))
}
fn substitute_fns(e:&mut Expr,map:&BTreeMap<String,String>){
    match &mut e.kind{
        ExprKind::Apply{name,..}|ExprKind::FnRef(name)=>if let Some(t)=map.get(name){*name=t.clone()},
        _=>{}
    }
    for c in children(e){substitute_fns(c,map)}
}
fn calls_param(e:&Expr,params:&[String])->bool{
    let here=match &e.kind{ExprKind::Apply{name,..}|ExprKind::FnRef(name)=>params.contains(name),_=>false};
    here||match &e.kind{
        ExprKind::Apply{args:xs,..}|ExprKind::Seq(xs)|ExprKind::Tuple(xs)=>xs.iter().any(|x|calls_param(x,params)),
        ExprKind::Let{value,body,..}=>calls_param(value,params)||calls_param(body,params),
        _=>false,
    }
}
fn collect_calls(e:&Expr,names:&BTreeSet<String>,out:&mut Vec<String>){
    match &e.kind{
        ExprKind::Apply{name,args}=>{ if names.contains(name){out.push(name.clone())} for a in args{collect_calls(a,names,out)} }
        ExprKind::Seq(xs)|ExprKind::Tuple(xs)=>for x in xs{collect_calls(x,names,out)},
        ExprKind::Let{value,body,..}=>{collect_calls(value,names,out);collect_calls(body,names,out)}
        _=>{}
    }
}
fn rename_all(e:&mut Expr,renamed:&BTreeMap<String,String>){
    if let ExprKind::Apply{name,..}=&mut e.kind{ if let Some(to)=renamed.get(name){*name=to.clone()} }
    for c in children(e){rename_all(c,renamed)}
}
// Each copy gets its own offset, even a copy of a copy, so no two calls share a position.
fn shift_cols(e:&mut Expr,by:usize){ e.span.col=settle(e.span.col)+by; for c in children(e){shift_cols(c,by)} }
fn settle_cols(e:&mut Expr){ e.span.col=settle(e.span.col); for c in children(e){settle_cols(c)} }

pub fn load(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false)}
pub fn load_records(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false)}
pub fn load_adt(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false)}
pub fn load_text(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false)}
pub fn load_vec(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false)}
pub fn load_control(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false)}
pub fn load_optimized(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false)}
pub fn load_scoped(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false)}
pub fn load_borrowed(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false)}
pub fn load_host(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false)}
pub fn load_native_text(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false)}
pub fn load_vector_payload(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false)}
pub fn load_text_fields(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false)}
pub fn load_fused_count(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false)}
pub fn load_borrowed_calls(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false)}
pub fn load_float(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false)}
pub fn load_float_vec(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false)}
pub fn load_compact(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false)}
pub fn load_dict(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal(root,entry,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,true)}
/// SPL23: SPL22 plus `let` expressions, with `.s23` sources.
pub fn load_spl23(root:&Root,entry:&str)->Result<Project,ProjectError>{load_internal_ext(root,entry,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,true,true)}
fn load_internal(root:&Root,entry:&str,records_enabled:bool,adt_enabled:bool,text_enabled:bool,vec_enabled:bool,control_enabled:bool,optimized_enabled:bool,scoped_enabled:bool,borrowed_enabled:bool,host_enabled:bool,native_text_enabled:bool,vector_payload_enabled:bool,text_fields_enabled:bool,fused_count_enabled:bool,borrowed_calls_enabled:bool,float_enabled:bool,float_vec_enabled:bool,compact_enabled:bool,dict_enabled:bool)->Result<Project,ProjectError>{
    load_internal_ext(root,entry,records_enabled,adt_enabled,text_enabled,vec_enabled,control_enabled,optimized_enabled,scoped_enabled,borrowed_enabled,host_enabled,native_text_enabled,vector_payload_enabled,text_fields_enabled,fused_count_enabled,borrowed_calls_enabled,float_enabled,float_vec_enabled,compact_enabled,dict_enabled,false)
}
fn load_internal_ext(root:&Root,entry:&str,records_enabled:bool,adt_enabled:bool,text_enabled:bool,vec_enabled:bool,control_enabled:bool,optimized_enabled:bool,scoped_enabled:bool,borrowed_enabled:bool,host_enabled:bool,native_text_enabled:bool,vector_payload_enabled:bool,text_fields_enabled:bool,fused_count_enabled:bool,borrowed_calls_enabled:bool,float_enabled:bool,float_vec_enabled:bool,compact_enabled:bool,dict_enabled:bool,spl23:bool)->Result<Project,ProjectError>{
    let mut loader=Loader{root,units:Vec::new(),by_path:BTreeMap::new(),names:BTreeMap::new(),active:BTreeSet::new(),total:0,records_enabled,adt_enabled,text_enabled,vec_enabled,control_enabled,optimized_enabled,scoped_enabled,borrowed_enabled,host_enabled,native_text_enabled,vector_payload_enabled,text_fields_enabled,fused_count_enabled,borrowed_calls_enabled,float_enabled,float_vec_enabled,compact_enabled,dict_enabled,spl23};
    loader.visit(entry)?;
    let root_name=loader.units[0].source.name.clone();
    let mut records=Vec::new();let mut record_ids=vec![BTreeMap::<String,usize>::new();loader.units.len()];
    for (index,unit) in loader.units.iter().enumerate(){
        for (r,span) in &unit.source.records{
            if records.len()>=128{return Err(error(&unit.source.path,*span,"too many project records"))}
            if unit.edges.contains_key(&r.name){return Err(error(&unit.source.path,*span,"record name collides with import alias"))}
            let id=records.len();record_ids[index].insert(r.name.clone(),id);
            records.push(RecordSchema{name:format!("{}.{}",unit.source.name,r.name),fields:r.fields.clone()});
        }
        for name in &unit.source.public_records{
            if !record_ids[index].contains_key(name){return Err(error(&unit.source.path,at(1),format!("export record `{name}` has no declaration")))}
        }
    }
    // Resolve explicitly visible nominal interface types before parsing call arities.
    if records_enabled{
        for index in 0..loader.units.len(){
            let unit=&loader.units[index];let mut visible=BTreeMap::new();
            for name in &unit.source.public_records{
                let id=record_ids[index][name];visible.insert(name.clone(),Type::Record{id,name:records[id].name.clone()});
            }
            for (alias,&dest) in &unit.edges{
                for name in &loader.units[dest].source.public_records{
                    let id=record_ids[dest][name];visible.insert(format!("{alias}.{name}"),Type::Record{id,name:records[id].name.clone()});
                }
            }
            let mut exports=BTreeMap::new();
            for (line,span,origin) in &unit.source.raw_exports{
                let (name,sig)=if spl23{crate::spl2_iface::parse_export_with_spl23(line,*span,&visible)}else if dict_enabled{crate::spl2_iface::parse_export_with_dict(line,*span,&visible)}else if float_vec_enabled{crate::spl2_iface::parse_export_with_float_vec(line,*span,&visible)}else if float_enabled{crate::spl2_iface::parse_export_with_float(line,*span,&visible)}else if vector_payload_enabled{crate::spl2_iface::parse_export_with_vector_payload(line,*span,&visible)}else if vec_enabled{parse_export_with_vec(line,*span,&visible)}else if text_enabled{parse_export_with_text(line,*span,&visible)}else if adt_enabled{parse_export_with_adt(line,*span,&visible)}else{parse_export_with_records(line,*span,&visible)}.map_err(|mut e|{
                    if let Some(columns)=origin{
                        if let Some(col)=e.span.col.checked_sub(span.col).and_then(|i|columns.get(i)){
                            e.span.col=*col;
                        }
                    }
                    error(&unit.source.path,e.span,e.message)
                })?;
                if name=="main" {return Err(error(&unit.source.path,*span,"main is not an exportable function"))}
                if exports.insert(name.clone(),Export{sig,span:*span}).is_some(){return Err(error(&unit.source.path,*span,format!("duplicate export `{name}`")))}
            }
            loader.units[index].source.exports=exports;
        }
    }
    let mut record_ops=BTreeMap::new();let mut adt_ops=BTreeMap::new();let mut text_ops=BTreeMap::new();let mut vec_ops=BTreeMap::new();let mut control_ops=BTreeMap::new();let mut float_ops=BTreeMap::new();let mut dict_ops=DictMap::new();
    let mut funcs=Vec::new();let mut signatures=BTreeMap::new();let mut source_map=Vec::new();let mut display_names=BTreeMap::new();let mut param_names=BTreeMap::new();let mut offset=0;
    for (index,unit) in loader.units.iter().enumerate(){
        let mut arities=HashMap::new();let mut external_names=BTreeMap::new();
        for (alias,&dest) in &unit.edges {
            for (name,ex) in &loader.units[dest].source.exports {
                let key=format!("{alias}.{name}");
                arities.insert(key.clone(),ex.sig.params.len());external_names.insert(key,symbol(dest,name));
            }
        }
        // Register local record operations as nominal typed intrinsics, not syntactic rewrites.
        for (name,&id) in &record_ids[index]{
            let mut ops=vec![(format!("{name}.new"),format!("rec{id}_new"),RecordOp::New{record:id})];
            for (field,(field_name,_)) in records[id].fields.iter().enumerate(){
                ops.push((format!("{name}.{field_name}"),format!("rec{id}_get{field}"),RecordOp::Get{record:id,field}));
                ops.push((format!("{name}.with_{field_name}"),format!("rec{id}_with{field}"),RecordOp::With{record:id,field}));
            }
            for (qualified,internal,op) in ops{
                let arity=op.arity(&records).expect("validated record operation");
                if arities.insert(qualified.clone(),arity).is_some(){return Err(error(&unit.source.path,at(1),"duplicate record operation"))}
                external_names.insert(qualified,internal.clone());record_ops.insert(internal,op);
            }
        }
        // SPL4 only: reserved qualified structured-error intrinsics. The parser
        // consumes their fixed arities; the checked backend owns all semantics.
        if adt_enabled{
            for (name,op) in adt_builtins(){
                if arities.insert(name.to_owned(),op.arity()).is_some(){return Err(error(&unit.source.path,at(1),"duplicate structured-error operation"))}
                external_names.insert(name.to_owned(),op.symbol().to_owned());adt_ops.insert(op.symbol().to_owned(),op);
            }
        }
        if text_enabled{
            for (name,op) in if native_text_enabled{crate::spl5_text::builtins_v14()}else{text_builtins()}{
                if arities.insert(name.to_owned(),op.arity()).is_some(){return Err(error(&unit.source.path,at(1),"duplicate text operation"))}
                external_names.insert(name.to_owned(),op.symbol().to_owned());text_ops.insert(op.symbol().to_owned(),op);
            }
        }
        if vec_enabled{
            for (name,op) in if vector_payload_enabled{crate::spl6_vec::builtins_v15()}else{vec_builtins()}{
                if arities.insert(name.to_owned(),op.arity()).is_some(){return Err(error(&unit.source.path,at(1),"duplicate vector operation"))}
                external_names.insert(name.to_owned(),op.symbol().to_owned());vec_ops.insert(op.symbol().to_owned(),op);
            }
        }
        if float_enabled{
            for (name,op) in if spl23{crate::spl19_float::builtins_v23()}else if float_vec_enabled{crate::spl19_float::builtins_v20()}else{float_builtins()}{
                if arities.insert(name.to_owned(),op.arity()).is_some(){return Err(error(&unit.source.path,at(1),"duplicate float operation"))}
                external_names.insert(name.to_owned(),op.symbol().to_owned());float_ops.insert(op.symbol().to_owned(),op);
            }
        }
        if control_enabled{
            for (name,op) in control_builtins(){
                if arities.insert(name.to_owned(),op.arity()).is_some(){return Err(error(&unit.source.path,at(1),"duplicate control operation"))}
                external_names.insert(name.to_owned(),op.symbol().to_owned());control_ops.insert(op.symbol().to_owned(),op);
            }
        }
        if dict_enabled{
            for (name,op) in crate::spl22_dict::builtins(){
                if arities.insert(name.to_owned(),op.arity()).is_some(){return Err(error(&unit.source.path,at(1),"duplicate dictionary operation"))}
                external_names.insert(name.to_owned(),op.symbol().to_owned());dict_ops.insert(op.symbol().to_owned(),op);
            }
        }
        let mut module=if spl23{spl1d_parse::parse_with_spl23_imports(&unit.source.body,&arities)}else if dict_enabled{spl1d_parse::parse_with_dict_imports(&unit.source.body,&arities)}else if float_vec_enabled{spl1d_parse::parse_with_float_vec_imports(&unit.source.body,&arities)}else if scoped_enabled{spl1d_parse::parse_with_scoped_imports(&unit.source.body,&arities)}else if text_enabled{spl1d_parse::parse_with_text_imports(&unit.source.body,&arities)}else if adt_enabled{spl1d_parse::parse_with_adt_imports(&unit.source.body,&arities)}else{spl1d_parse::parse_with_imports(&unit.source.body,&arities)}.map_err(|e|error(&unit.source.path,e.span,e.message))?;
        let locals=module.funcs.iter().map(|f|f.name.clone()).collect::<BTreeSet<_>>();
        if scoped_enabled {
            // Explicit self-qualified calls bypass source-local shadowing.
            for name in &locals { external_names.insert(format!("self.{name}"),symbol(index,name)); }
        }
        if index!=0 && locals.contains("main"){return Err(error(&unit.source.path,at(1),"only the root module may declare main"))}
        for (name,ex) in &unit.source.exports {
            let f=module.funcs.iter().find(|f|f.name==*name).ok_or_else(||error(&unit.source.path,ex.span,format!("export `{name}` has no definition")))?;
            if f.params.len()!=ex.sig.params.len(){return Err(error(&unit.source.path,ex.span,format!("export `{name}` arity does not match definition")))}
            signatures.insert(symbol(index,name),ex.sig.clone());
        }
        if funcs.len()+module.funcs.len()>MAX_FUNCS{return Err(error(&unit.source.path,at(1),"too many project functions"))}
        source_map.push((offset+1,unit.source.path.clone()));
        for f in &mut module.funcs {
            let original=f.name.clone();f.name=symbol(index,&original);
            display_names.insert(f.name.clone(),format!("{}.{}",unit.source.name,original));
            param_names.insert(f.name.clone(),f.params.clone());
            // Alpha-rename parameters to a namespace disjoint from all linked function symbols.
            // SPL23: root `main args bytes` keeps a marker the checker reads as raw input.
            let raw=spl23&&index==0&&original=="main";
            let params=f.params.iter().enumerate().map(|(id,p)|(p.clone(),if raw&&id==1&&p=="bytes"{"p1_bytes".to_owned()}else{format!("p{id}")})).collect::<BTreeMap<_,_>>();
            for p in &mut f.params{*p=params.get(p).expect("parameter mapped").clone()}
            f.span.line+=offset;rewrite(&mut f.body,offset,index,&locals,&external_names,&params);
        }
        funcs.extend(module.funcs);offset+=unit.source.lines;
    }
    Ok(Project{ast:Module{funcs},signatures,source_map,display_names,param_names,root_name,records,record_ops,adt_ops,text_ops,vec_ops,control_ops,float_ops,dict_ops})
}
