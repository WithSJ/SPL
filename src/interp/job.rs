//! SPL23 job programs in the interpreter, on the runtime of compiled ones.
use super::*;

#[allow(dead_code)]
mod spl_job{
    use std::{ffi::OsString,io::{Read,Write},net::{TcpListener,TcpStream,ToSocketAddrs},path::{Component,Path,PathBuf},process::Stdio,sync::mpsc::{channel,Receiver},time::{Duration,Instant}};
    use crate::interp::host::spl_host_is_device;
    include!("../job_runtime.rs");
}
struct Job<'a>{program:&'a Program<'a>,ask:usize,reply:usize,state:Option<Value>}
impl spl_job::Program for Job<'_>{
    fn ask(&self)->Vec<String>{
        let words=Frame::enter(self.program,self.ask,vec![self.state.clone().expect("state")]);
        (0..words.list().len()).map(|i|words.list().get(i).string().to_owned()).collect()
    }
    fn reply(&mut self,status:i64,answer:Vec<String>){
        let state=self.state.take().expect("state");
        self.state=Some(Frame::enter(self.program,self.reply,vec![state,Value::Int(status),Value::strings(answer)]));
    }
}

/// The same command line as a compiled job program, see spl1d_emit/job.rs.
pub(crate) fn run_job(module:&CheckedModule,files:&[(usize,String)],[init,ask,reply]:[usize;3],limits:Limits,args:Vec<OsString>){
    let program=Program::new(module,files,limits);
    let flags=spl_job::has_flags(&args);
    let (allow,rest)=spl_job::options(args.into_iter()).unwrap_or_else(|e|host::spl_host_fail(host::spl_host_invalid(e)));
    let allow=spl_job::granted(allow,flags,&module.allows,module.identity).unwrap_or_else(|e|host::spl_host_fail(host::spl_host_invalid(e)));
    let replay=rest.iter().take_while(|a|*a!="--").any(|a|a=="--input");
    let host=host::spl_host_input_args(if replay{2}else{1},false,false,rest.into_iter());
    let first=&module.funcs[init];
    if first.params.is_empty()&&!host.args.is_empty(){host::spl_host_fail(host::spl_host_invalid("this program takes no arguments"))}
    let slots=if first.params.is_empty(){Vec::new()}else{vec![Value::strings(host.args)]};
    let mut job=Job{program:&program,ask,reply,state:Some(Frame::enter(&program,init,slots))};
    match spl_job::run(&mut job,&allow,host.input,limits.data as usize){
        Ok(code)=>std::process::exit(code),
        Err(e)=>host::spl_host_fail(host::SplHostError{status:3,message:format!("job: {e}")}),
    }
}
