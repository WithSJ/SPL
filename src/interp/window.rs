//! SPL23 window programs in the interpreter, on the runtime of compiled ones.
use super::*;
use super::host::{spl_host_output_target,spl_host_path_parts};

#[allow(dead_code)]
pub(super) mod spl_gui{
    include!("../gui_runtime/core.rs");
    #[allow(unsafe_code)] #[macro_use]
    mod dl{include!("../gui_runtime/dl.rs");}
    #[cfg(windows)] #[allow(unsafe_code)]
    mod native{use super::*;use super::dl::*;include!("../gui_runtime/win.rs");include!("../gui_runtime/gl.rs");include!("../gui_runtime/shared.rs");}
    #[cfg(unix)] #[allow(unsafe_code)]
    mod native{use super::*;use super::dl::*;include!("../gui_runtime/gtk.rs");include!("../gui_runtime/gl.rs");include!("../gui_runtime/shared.rs");}
}

struct Window{program:&'static Program<'static>,view:usize,update:usize,state:Option<Value>}
impl Window{
    fn call(&self,func:usize,slots:Vec<Value>)->Value{
        // The state is parameter 0; `update` may change it in place.
        Frame{program:self.program,slots}.eval(&self.program.module.funcs[func].body,Some(0))
    }
}
impl spl_gui::Program for Window{
    fn view(&self)->String{
        let state=self.state.clone().expect("state");
        self.call(self.view,vec![state]).string().to_owned()
    }
    fn event(&mut self,id:String,value:String){
        let state=self.state.take().expect("state");
        self.state=Some(self.call(self.update,vec![state,Value::text(id),Value::text(value)]));
    }
}

/// The same command line as a compiled window program, see spl1d_emit/gui.rs.
pub(crate) fn run_window(module:CheckedModule,files:Vec<(usize,String)>,[init,view,update]:[usize;3],args:Vec<OsString>){
    // The window owns its program, and the process ends with it.
    let module:&'static CheckedModule=Box::leak(Box::new(module));
    let program:&'static Program=Box::leak(Box::new(Program{module,files:Box::leak(files.into_boxed_slice()),records:module.records.iter().cloned().map(Rc::new).collect()}));
    let replay=args.iter().take_while(|a|*a!="--").any(|a|a=="--input");
    let host=host::spl_host_input_args(if replay{2}else{1},replay,false,args.into_iter());
    let first=&module.funcs[init];
    if first.params.is_empty()&&!host.args.is_empty(){host::spl_host_fail(host::spl_host_invalid("this program takes no arguments"))}
    let slots=if first.params.is_empty(){Vec::new()}else{vec![Value::strings(host.args)]};
    let state=Some(Frame{program,slots}.expr(&first.body));
    if let Some(view)=spl_gui::run(Box::new(Window{program,view,update,state}),host.input){host::spl_host_finish(view,host.output)}
}
