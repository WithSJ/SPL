//! AI memory, first part: views of program state made for an AI reader.
//!
//! Two opt-in tools, both beside the normal compiler path:
//!
//! - [`instrument`] rewrites already generated Rust so that a trap also prints
//!   a *trap card*: the active call chain with every argument shown as a short,
//!   bounded view. Programs built without `--ai-view` are byte-identical to
//!   before, because this pass never runs for them.
//! - [`schema_map`] prints a compact map of a checked program: records with
//!   their fields and functions with parameter names and types.
//!
//! See docs/AI_MEMORY_RESEARCH.md (sections 4.1 to 4.3) and docs/AI_VIEW.md.

use crate::spl1d_check::{CheckedFunc, CheckedModule};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Turns AI views on for the rest of this process (`spl --ai-view ...`).
pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed)
}

/// True when `--ai-view` was given.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Most frames a card shows; outer frames beyond this are counted, not shown.
pub const CARD_FRAMES: usize = 8;
/// Most characters of one frame line.
pub const FRAME_CHARS: usize = 300;

/// Runtime support appended to instrumented programs.
///
/// A normal run only counts calls: each function entry takes the next call
/// number and keeps it on a small stack until it returns. Nothing is formatted.
/// When a trap fires, the stack holds the numbers of the active calls. SPL runs
/// are deterministic, so the program starts itself again with the same
/// arguments and input, told which call numbers to look at, and that replay
/// formats bounded views of exactly those calls' arguments and prints the card.
/// The normal path stays cheap; the cost of formatting is paid once, on a trap.
const RUNTIME: &str = r#"
struct SplState{seq:u64,stack:Vec<u64>,want:Option<Vec<u64>>,frames:Vec<(u64,String)>,watch:Option<String>,limit:usize,seen:usize,shown:usize}
thread_local!{static SPL_STATE:std::cell::RefCell<SplState>=std::cell::RefCell::new(SplState{seq:0,stack:Vec::new(),want:std::env::var("SPL_VIEW_REPLAY").ok().map(|w|w.split(',').filter_map(|x|x.parse().ok()).collect()),frames:Vec::new(),watch:std::env::var("SPL_VIEW_WATCH").ok(),limit:std::env::var("SPL_VIEW_LIMIT").ok().and_then(|n|n.parse().ok()).unwrap_or(5),seen:0,shown:0});}
struct SplFrame{view:Option<(u64,String)>}
impl Drop for SplFrame{fn drop(&mut self){SPL_STATE.with(|s|{let mut s=s.borrow_mut();let q=s.stack.pop();if q.is_some()&&s.frames.last().map(|f|f.0)==q{s.frames.pop();}})}}
fn spl_enter<F:Fn()->String>(name:&str,view:F)->SplFrame{SPL_STATE.with(|s|{let mut s=s.borrow_mut();s.seq+=1;let q=s.seq;s.stack.push(q);if s.want.as_ref().is_some_and(|w|w.contains(&q)){let text=view();s.frames.push((q,text));}
    // `spl mem ask --fn NAME`: the first calls of NAME are shown with their result.
    if s.watch.as_deref()==Some(name){s.seen+=1;if s.shown<s.limit{s.shown+=1;let n=s.seen;return SplFrame{view:Some((n as u64,view()))}}}SplFrame{view:None}})}
fn spl_ret<T:std::fmt::Debug>(frame:&SplFrame,value:&T){if let Some((n,v))=&frame.view{eprintln!("spl-view call {n} {v} -> {}",spl_v(value,200))}}
struct SplEnd;
impl Drop for SplEnd{fn drop(&mut self){spl_watch_end()}}
fn spl_watch_end(){SPL_STATE.with(|s|{let s=s.borrow();if let Some(w)=&s.watch{eprintln!("spl-view {w}: {} calls, {} shown",s.seen,s.shown)}})}
struct SplCap{s:String,max:usize,cut:bool}
impl std::fmt::Write for SplCap{fn write_str(&mut self,x:&str)->std::fmt::Result{let room=self.max.saturating_sub(self.s.len());if x.len()<=room{self.s.push_str(x);return Ok(())}let mut end=room;while !x.is_char_boundary(end){end-=1}self.s.push_str(&x[..end]);self.cut=true;Err(std::fmt::Error)}}
fn spl_v<T:std::fmt::Debug+?Sized>(v:&T,max:usize)->String{use std::fmt::Write;let mut c=SplCap{s:String::new(),max,cut:false};let _=write!(c,"{:?}",v);if c.cut{c.s.push_str("..")}c.s}
fn spl_vs<T:std::fmt::Debug>(v:&[T])->String{let n=v.len();let e=|x:&T|spl_v(x,32);let items:Vec<String>=if n<=6{v.iter().map(e).collect()}else{let mut a:Vec<String>=v[..3].iter().map(e).collect();a.push("..".into());a.extend(v[n-2..].iter().map(e));a};if n==0{"[n=0]".into()}else{format!("[n={n}: {}]",items.join(" "))}}
fn spl_fr(name:&str,args:&[(&str,String)])->String{let mut s=String::from(name);for (k,v) in args{s.push(' ');s.push_str(k);s.push('=');s.push_str(v);}if s.len()>SPL_FRAME_CHARS{let mut end=SPL_FRAME_CHARS;while !s.is_char_boundary(end){end-=1}s.truncate(end);s.push_str("..");}s}
fn spl_card(){
    spl_watch_end();
    let (stack,replay,frames)=SPL_STATE.with(|s|{let s=s.borrow();(s.stack.clone(),s.want.is_some(),s.frames.iter().map(|f|f.1.clone()).collect::<Vec<_>>())});
    if replay{
        // The replay prints the card; its first line marks where it starts.
        eprintln!("SPL-VIEW-CARD");for f in &frames{eprintln!("  {f}")}return;
    }
    if stack.is_empty(){return}
    let skip=stack.len().saturating_sub(SPL_CARD_FRAMES);
    let want=stack[skip..].iter().map(|q|q.to_string()).collect::<Vec<_>>().join(",");
    if skip>0{eprintln!("calls (innermost last, {skip} outer not shown):")}else{eprintln!("calls (innermost last):")}
    let child=std::env::current_exe().and_then(|exe|std::process::Command::new(exe).args(std::env::args_os().skip(1)).env("SPL_VIEW_REPLAY",&want).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).output());
    let card=child.ok().and_then(|o|{let text=String::from_utf8_lossy(&o.stderr).into_owned();text.split_once("SPL-VIEW-CARD\n").map(|(_,c)|c.to_owned())});
    match card{Some(c) if !c.trim().is_empty()=>eprint!("{c}"),_=>eprintln!("  (the replay did not reproduce this trap)")}
}
"#;

/// Adds trap cards to generated Rust. `names` maps internal function names to
/// the names a reader knows (`m0_dot` to `app.dot`).
pub fn instrument(rust: &str, module: &CheckedModule, names: &BTreeMap<String, String>, params: &BTreeMap<String, Vec<String>>) -> String {
    let funcs: BTreeMap<&str, &CheckedFunc> = module.funcs.iter().map(|f| (f.name.as_str(), f)).collect();
    let mut out = String::with_capacity(rust.len() + rust.len() / 4 + RUNTIME.len());
    let mut traps = 0;
    for line in rust.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("#[cold] #[inline(never)] fn trap(") {
            // Same first line as before, then the card.
            let close = rest.find("std::process::exit(101)").expect("generated trap ends in exit");
            out.push_str("#[cold] #[inline(never)] fn trap(");
            out.push_str(&rest[..close]);
            out.push_str("spl_card();");
            out.push_str(&rest[close..]);
            traps += 1;
            continue;
        }
        if let Some(rest) = line.strip_prefix("fn main(){") {
            // Reports what `spl mem ask` watched when the program ends normally.
            out.push_str("fn main(){let _spl_end=SplEnd;");
            out.push_str(rest);
            continue;
        }
        // The replay finds calls by their number: they must come in one order.
        if line.starts_with("const SPL_PARALLEL:bool=true;") {
            out.push_str("const SPL_PARALLEL:bool=false;\n");
            continue;
        }
        match frame_insert(line, &funcs, names, params) {
            Some((open, close, frame)) => {
                // `{BODY}` becomes `{frame; let r={BODY}; report r; r}`.
                out.push_str(&line[..open]);
                out.push_str(&frame);
                out.push_str("let _spl_r={");
                out.push_str(&line[open..close]);
                out.push_str("};spl_ret(&_spl_frame,&_spl_r);_spl_r");
                out.push_str(&line[close..]);
            }
            None => out.push_str(line),
        }
    }
    assert_eq!(traps, 1, "generated program has one trap function");
    out.push_str(&format!("const SPL_CARD_FRAMES:usize={CARD_FRAMES};\nconst SPL_FRAME_CHARS:usize={FRAME_CHARS};\n"));
    out.push_str(RUNTIME);
    out
}

/// For a function line, the byte offsets just inside its body braces and the
/// frame statement to insert. Wrappers that only forward to `b_f_` get none.
fn frame_insert(line: &str, funcs: &BTreeMap<&str, &CheckedFunc>, names: &BTreeMap<String, String>, sources: &BTreeMap<String, Vec<String>>) -> Option<(usize, usize, String)> {
    let start = ["pub fn f_", "fn b_f_", "fn c_f_"].iter().find_map(|p| line.starts_with(p).then_some(p.len()))?;
    let open = start + line[start..].find('(')?;
    let name = &line[start..open];
    let func = funcs.get(name)?;
    let close = matching_paren(line, open)?;
    let params = split_top(&line[open + 1..close]);
    if params.len() != func.params.len() {
        return None;
    }
    let body = close + line[close..].find('{')? + 1;
    if line[body..].starts_with(&format!("b_f_{name}(")) {
        return None;
    }
    let close_body = line.trim_end_matches(['\n', '\r']).len().checked_sub(1)?;
    if line.as_bytes().get(close_body) != Some(&b'}') || close_body < body {
        return None;
    }
    let args = func
        .params
        .iter()
        .zip(&params)
        .map(|(p, text)| {
            let (var, ty) = text.split_once(':')?;
            let ty = ty.trim();
            let view = if ty.starts_with("&[") || ty.starts_with("Vec<") {
                format!("spl_vs(&{var}[..])")
            } else {
                format!("spl_v(&{var},64)")
            };
            Some(format!("({:?},{view})", param_name(name, &p.name, sources)))
        })
        .collect::<Option<Vec<_>>>()?;
    let shown = display_name(name, names);
    Some((body, close_body, format!("let _spl_frame=spl_enter({shown:?},||spl_fr({shown:?},&[{}]));", args.join(","))))
}

/// Source name of a checked parameter: `p1` of `m0_dot` is `b` when the
/// source said `dot a b`. Unknown names are shown as they are.
pub fn param_name(func: &str, checked: &str, sources: &BTreeMap<String, Vec<String>>) -> String {
    let base = func.split("__g").next().unwrap_or(func);
    let index = checked.strip_prefix('p').and_then(|r| r.split('_').next()).and_then(|d| d.parse::<usize>().ok());
    match (index, sources.get(func).or_else(|| sources.get(base))) {
        (Some(i), Some(list)) => list.get(i).cloned().unwrap_or_else(|| checked.to_owned()),
        _ => checked.to_owned(),
    }
}

/// Name a reader knows: the project's display name, else the internal name
/// without its module prefix and generic copy suffix.
pub fn display_name(name: &str, names: &BTreeMap<String, String>) -> String {
    if let Some(shown) = names.get(name) {
        return shown.clone();
    }
    let base = name.split("__g").next().unwrap_or(name);
    if let Some(shown) = names.get(base) {
        return shown.clone();
    }
    match base.strip_prefix('m').and_then(|r| r.split_once('_')) {
        Some((digits, rest)) if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => rest.to_owned(),
        _ => base.to_owned(),
    }
}

fn matching_paren(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in s[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Splits a parameter list on commas outside brackets.
fn split_top(s: &str) -> Vec<&str> {
    if s.trim().is_empty() {
        return Vec::new();
    }
    let (mut out, mut depth, mut from) = (Vec::new(), 0i32, 0);
    for (i, c) in s.char_indices() {
        match c {
            '(' | '[' | '<' => depth += 1,
            ')' | ']' | '>' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[from..]);
    out
}

/// A compact map of a checked program for an AI reader: one line per record
/// and per function, with parameter names, types and the source line.
pub fn schema_map(module: &CheckedModule, names: &BTreeMap<String, String>, sources: &BTreeMap<String, Vec<String>>, source_map: &[(usize, String)], root_name: &str) -> String {
    let mut out = format!("map {root_name} {} fns {} records\n", module.funcs.len(), module.records.len());
    for r in &module.records {
        let fields: Vec<String> = r.fields.iter().map(|(n, t)| format!("{n}:{}", t.spelling())).collect();
        out.push_str(&format!("rec {} {}\n", r.name, fields.join(" ")));
    }
    for f in &module.funcs {
        let params: Vec<String> = f.params.iter().map(|p| format!("{}:{}", param_name(&f.name, &p.name, sources), p.ty.spelling())).collect();
        let sep = if params.is_empty() { "" } else { " " };
        out.push_str(&format!("fn {}{sep}{} -> {} @{}\n", display_name(&f.name, names), params.join(" "), f.ret.spelling(), place(source_map, f.span.line)));
    }
    out
}

/// `file:line` for a project line, as trap sites resolve it.
fn place(map: &[(usize, String)], line: usize) -> String {
    let upper = map.partition_point(|(start, _)| *start <= line);
    if upper == 0 {
        return line.to_string();
    }
    let (start, file) = &map[upper - 1];
    match line.checked_sub(*start) {
        Some(l) => format!("{file}:{}", l + 1),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_parameters_outside_brackets() {
        assert_eq!(split_top("v_0:&[i64],v_1:(i64,i64),v_2:Result<Vec<R_0>,SplError>"), vec!["v_0:&[i64]", "v_1:(i64,i64)", "v_2:Result<Vec<R_0>,SplError>"]);
        assert!(split_top("").is_empty());
    }

    #[test]
    fn display_names_fall_back_to_the_source_name() {
        let mut names = BTreeMap::new();
        names.insert("m0_dot".to_owned(), "app.dot".to_owned());
        assert_eq!(display_name("m0_dot", &names), "app.dot");
        assert_eq!(display_name("m0_dot__g2", &names), "app.dot");
        assert_eq!(display_name("m3_sum", &names), "sum");
        assert_eq!(display_name("main", &names), "main");
    }
}
