//! Benchmark 4.2 and 4.3: dictionaries follow the project's list limit, and
//! splitting and keeping read big inputs without extra copies. Results match
//! `spl run`.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn both(r:&Path,limits:&[&str],b:&str)->(common::Ran,common::Ran){
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let mut args=vec!["--dialect","spl23"];for l in limits{args.extend(["--limit",l])}
    args.extend(["compile","app.s23"]);
    let c=spl(r,&args);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(r).args(["--input","in.txt"]));
    let mut a=vec!["run"];for l in limits{a.extend(["--limit",l])}a.extend(["app.s23","--input","in.txt"]);
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(r).args(&a));
    assert_eq!((n.status,&n.stdout),(i.status,&i.stdout),"interpreter differs for {b}");
    (n,i)
}
#[test]fn dictionaries_follow_the_list_limit(){
    let r=fresh_dir("in23-dict");put(&r,"in.txt","");
    let prog="main args input = text.from_i64 dict.len fold vec.range 0 1100000 dict.empty 1100000 dict.set acc text.from_i64 it it";
    let (n,_)=both(&r,&[],prog);assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[limit]"),"{n:?}");
    let (n,_)=both(&r,&["list=2000000"],prog);assert_eq!(n.status,Some(0),"{n:?}");assert_eq!(n.stdout,"1100000\n");
}
#[test]fn split_and_keep_of_big_input(){
    let r=fresh_dir("in23-split");
    let mut text=String::new();
    for i in 0..100_000{text.push_str(&format!("{},u{},{}\n",i%90,i%7,i));}
    text.push_str("bad line\n\n");
    put(&r,"in.txt",&text);
    let prog="ok f = == len f 3\nmain args input = let rows keep map keep text.split input \"\\n\" not text.eq it \"\" text.split it \",\" ok it text.join [text.from_i64 len rows at at rows 99999 1 text.join text.split \"a::b::c\" \"::\" \"-\"] \" \"";
    let (n,_)=both(&r,&["list=2000000","data=4194304"],prog);
    assert_eq!(n.status,Some(0),"{n:?}");assert_eq!(n.stdout,"100000 u4 a-b-c\n");
}
