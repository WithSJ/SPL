//! SPL23 float.fixed (fixed decimals) and debug.trace (a message on stderr).
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn exec(r:&Path,b:&str)->common::Ran{
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    run(Command::new(r.join("build/app.exe")).current_dir(r))
}
fn out(r:&Path,b:&str)->String{let n=exec(r,b);assert_eq!(n.status,Some(0),"{b}: {n:?}");n.stdout}
#[test]fn fixed_decimals(){
    let r=fresh_dir("t23-fixed");
    assert_eq!(out(&r,"main = float.fixed 3.14159 2"),"3.14\n");
    assert_eq!(out(&r,"main = float.fixed 2.5 0"),"2\n");
    assert_eq!(out(&r,"main = float.fixed 1.0 3"),"1.000\n");
    assert_eq!(out(&r,"main = float.fixed -0.125 1"),"-0.1\n");
    assert_eq!(out(&r,"main = float.fixed /. 1.0 3.0 4"),"0.3333\n");
    let n=exec(&r,"main = float.fixed 1.0 18");assert_eq!(n.status,Some(101),"{n:?}");
    assert!(n.stderr.contains("trap[domain] at app.s23:2:"),"{n:?}");
    let n=exec(&r,"main = float.fixed 1.0 -1");assert_eq!(n.status,Some(101),"{n:?}");
}
#[test]fn trace_returns_value_and_writes_stderr(){
    let r=fresh_dir("t23-trace");
    let n=exec(&r,"main = + 1 debug.trace \"before add\" 41");
    assert_eq!(n.status,Some(0),"{n:?}");assert_eq!(n.stdout,"42\n");assert_eq!(n.stderr,"before add\n");
    // Any value type passes through, and traces run in evaluation order.
    let n=exec(&r,"main = len debug.trace \"two\" debug.trace \"one\" [1 2 3]");
    assert_eq!(n.stdout,"3\n");assert_eq!(n.stderr,"one\ntwo\n");
    let n=exec(&r,"step x = debug.trace text.concat \"x=\" text.from_i64 x * x 2\nmain = step step 3");
    assert_eq!(n.stdout,"12\n");assert_eq!(n.stderr,"x=3\nx=6\n");
}
#[test]fn older_dialects_are_unchanged(){
    let r=fresh_dir("t23-tf-gates");
    put(&r,"old.s22","module app\nmain = float.fixed 1.0 2\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
#[test]fn interpreter_matches(){
    let r=fresh_dir("t23-tf-run");
    put(&r,"app.s23","module app\nmain = + 1 debug.trace text.concat \"f=\" float.fixed 3.14159 2 41\n");
    let n=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args(["run","app.s23"]));
    assert_eq!(n.status,Some(0),"{n:?}");assert_eq!(n.stdout,"42\n");assert_eq!(n.stderr,"f=3.14\n");
}
