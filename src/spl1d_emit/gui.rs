//! SPL23 window programs: the entry point around `init`, `view` and `update`.
//!
//! Code from SPL source stays safe Rust. Only the fixed runtime modules that
//! call the system's own widget library may use `unsafe`, and only programs of
//! this kind contain them.
use super::*;

/// Replaces the `forbid` line of every other program.
pub(super) const HEADER:&str="#![deny(unsafe_code)]\n#![windows_subsystem=\"windows\"]\n";

const CORE:&str=include_str!("../gui_runtime/core.rs");
const DL:&str=include_str!("../gui_runtime/dl.rs");
const GL:&str=include_str!("../gui_runtime/gl.rs");
const SHARED:&str=include_str!("../gui_runtime/shared.rs");
const WINDOWS:&str=include_str!("../gui_runtime/win.rs");
const GTK:&str=include_str!("../gui_runtime/gtk.rs");

/// The fixed runtime of `gl.map`, also in programs without a window.
pub(super) fn graphics(output:&mut String){
    let (map,call)=(include_str!("../gl_runtime/map.rs"),include_str!("../gl_runtime/entry.rs"));
    write!(output,"#[allow(unsafe_code,dead_code)]\nmod spl_gl{{\n#[macro_use]\nmod dl{{\n{DL}}}\n{map}}}\n{call}").expect("string formatting");
}
pub(super) fn entry(output:&mut String,module:&CheckedModule,[init,view,update]:[usize;3]){
    let native=|system:&str,code:&str|format!("#[cfg({system})] #[allow(unsafe_code)]\nmod native{{use super::*;use super::dl::*;\n{code}{GL}{SHARED}}}\n");
    write!(output,"\nmod spl_gui{{\n{CORE}#[allow(unsafe_code)] #[macro_use]\nmod dl{{\n{DL}}}\n{}{}}}\n",native("windows",WINDOWS),native("unix",GTK)).expect("string formatting");
    output.push_str(include_str!("../spl11_host_runtime.rs"));
    let name=|i:usize|&module.funcs[i].name;
    let state=&module.funcs[init].ret;
    let pass=|owned:&str|if is_seq(state){"&s[..]".to_owned()}else if is_dict(state){"&s".to_owned()}else{owned.to_owned()};
    let (args,refuse)=if module.funcs[init].params.is_empty(){("","if !host.args.is_empty(){spl_host_fail(spl_host_invalid(\"this program takes no arguments\"))}")}else{("&host.args[..]","")};
    write!(output,r#"
struct SplWindow{{state:Option<{}>}}
impl spl_gui::Program for SplWindow{{
fn view(&self)->String{{let s=self.state.as_ref().expect("state");f_{}({})}}
fn event(&mut self,id:String,value:String){{let s=self.state.take().expect("state");self.state=Some(f_{}({},id,value))}}
}}
fn main(){{
let flag=std::env::args_os().nth(1).is_some_and(|a|a!="--");
if flag{{spl_gui::attach_console()}}
let replay=std::env::args_os().skip(1).take_while(|a|a!="--").any(|a|a=="--input");
let host=if replay{{spl_host_input_mode(2,1,false)}}else{{spl_host_input_mode(1,0,false)}};{refuse}
let window=SplWindow{{state:Some(f_{}({args}))}};
if let Some(view)=spl_gui::run(Box::new(window),host.input){{spl_host_finish(view,host.output)}}
}}
"#,rtype(state,false),name(view),pass("s.clone()"),name(update),pass("s"),name(init)).expect("string formatting");
}
