//! SPL23 text.of and text.fmt (benchmark 4.5): output lines in one call.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn exec(r:&Path,b:&str)->common::Ran{
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(r));
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(r).args(["run","app.s23"]));
    assert_eq!((n.status,&n.stdout,&n.stderr),(i.status,&i.stdout,&i.stderr),"interpreter differs for {b}");
    n
}
fn out(r:&Path,b:&str)->String{let n=exec(r,b);assert_eq!(n.status,Some(0),"{b}: {n:?}");n.stdout}
#[test]fn fills_a_template(){
    let r=fresh_dir("fmt23-fill");
    assert_eq!(out(&r,"main = text.fmt \"lines {}\\nvalid {}\" [24000 -3]"),"lines 24000\nvalid -3\n");
    assert_eq!(out(&r,"main = text.fmt \"{}-{}\" [\"a\" \"b\"]"),"a-b\n");
    assert_eq!(out(&r,"main = text.fmt \"mean {} sd {}\" [1.5 0.25]"),"mean 1.5 sd 0.25\n");
    // Mixed values go through text.of.
    assert_eq!(out(&r,"main = text.fmt \"{} {} {}\" [text.of 7 text.of true text.of 2.0]"),"7 true 2\n");
}
#[test]fn counts_must_match(){
    let r=fresh_dir("fmt23-count");
    for b in ["main = text.fmt \"{} {}\" [1]","main = text.fmt \"{}\" [1 2]"]{
        let n=exec(&r,b);assert_eq!(n.status,Some(101),"{b}: {n:?}");
        assert!(n.stderr.contains("trap[domain] at app.s23:2:8"),"{b}: {n:?}");
    }
}
#[test]fn only_simple_values(){
    let r=fresh_dir("fmt23-bad");
    put(&r,"app.s23","module app\nrecord P a i64\nmain = text.of P.new 1\n");
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);assert_eq!(c.status,Some(1));
    assert!(c.stderr.contains("text.of and text.fmt show only i64, bool, text or f64"),"{c:?}");
}
