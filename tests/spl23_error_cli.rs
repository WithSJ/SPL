//! SPL23 custom error codes: error.custom N (N >= 100).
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
#[test]fn custom_codes_flow_through_res(){
    let r=fresh_dir("e23-custom");
    let src="age t = res.match text.parse_i64 t if < it 0 res.err error.custom 101 res.ok it res.err it\nshow r = res.match r text.from_i64 it text.concat \"error \" text.from_i64 error.code it\nmain = text.join [show age \"42\" show age \"-3\" show age \"x\"] \" \"";
    let n=exec(&r,src);assert_eq!(n.stdout,"42 error 101 error 4\n","{n:?}");
    let n=exec(&r,"main = [error.code error.custom 100 error.code error.custom 9000 error.code error.overflow]");
    assert_eq!(n.stdout,"[100, 9000, 2]\n","{n:?}");
}
#[test]fn small_codes_trap(){
    let r=fresh_dir("e23-small");
    for code in ["99","4","0","-1"]{
        let n=exec(&r,&format!("main = error.code error.custom {code}"));
        assert_eq!(n.status,Some(101),"{n:?}");assert_eq!(n.stderr,"trap[domain] at app.s23:2:19\n");
    }
}
#[test]fn older_dialects_are_unchanged(){
    let r=fresh_dir("e23-gates");
    put(&r,"old.s22","module app\nmain = error.code error.custom 100\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
