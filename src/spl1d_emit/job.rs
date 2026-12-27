//! SPL23 job programs: the entry point around `init`, `ask` and `reply`.
//! Safe Rust only, like every program without a window.
use super::*;

const IMPORTS:&str="use std::{ffi::OsString,io::{Read,Write},net::{TcpListener,TcpStream,ToSocketAddrs},path::{Component,Path,PathBuf},process::Stdio,sync::mpsc::{channel,Receiver},time::{Duration,Instant}};use super::spl_host_is_device;";

pub(super) fn entry(output:&mut String,module:&CheckedModule,[init,ask,reply]:[usize;3]){
    output.push('\n');
    output.push_str(include_str!("../spl11_host_runtime.rs"));
    write!(output,"\nmod spl_job{{\n{}\n{}}}\n",IMPORTS,include_str!("../job_runtime.rs")).expect("string formatting");
    let name=|i:usize|&module.funcs[i].name;
    let state=&module.funcs[init].ret;
    let pass=|owned:&str|if is_seq(state){"&s[..]".to_owned()}else if is_dict(state){"&s".to_owned()}else{owned.to_owned()};
    let (args,refuse)=if module.funcs[init].params.is_empty(){("","if !host.args.is_empty(){spl_host_fail(spl_host_invalid(\"this program takes no arguments\"))}")}else{("&host.args[..]","")};
    write!(output,r#"
struct SplJob{{state:Option<{}>}}
impl spl_job::Program for SplJob{{
fn ask(&self)->Vec<String>{{let s=self.state.as_ref().expect("state");f_{}({})}}
fn reply(&mut self,status:i64,answer:Vec<String>){{let s=self.state.take().expect("state");self.state=Some(f_{}({},status,&answer[..]))}}
}}
fn main(){{
let args:Vec<std::ffi::OsString>=std::env::args_os().skip(1).collect();let flags=spl_job::has_flags(&args);
let (allow,rest)=spl_job::options(args.into_iter()).unwrap_or_else(|e|spl_host_fail(spl_host_invalid(e)));
let allow=spl_job::granted(allow,flags,&[{declared}],{identity}).unwrap_or_else(|e|spl_host_fail(spl_host_invalid(e)));
let replay=rest.iter().take_while(|a|*a!="--").any(|a|a=="--input");
let host=spl_host_input_args(if replay{{2}}else{{1}},false,false,rest.into_iter());{refuse}
let mut job=SplJob{{state:Some(f_{}({args}))}};
match spl_job::run(&mut job,&allow,host.input,spl_host_data_limit()){{Ok(code)=>std::process::exit(code),Err(e)=>spl_host_fail(SplHostError{{status:3,message:format!("job: {{e}}")}})}}
}}
"#,rtype(state,false),name(ask),pass("s.clone()"),name(reply),pass("s"),name(init),
    declared=module.allows.iter().map(|(k,v)|format!("({k:?}.to_owned(),{v:?}.to_owned())")).collect::<Vec<_>>().join(","),identity=module.identity).expect("string formatting");
}
