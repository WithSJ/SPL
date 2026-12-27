//! SPL23 recursion with a depth budget (default 10,000 nested calls).
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn exec(r:&Path,b:&str,extra:&[&str])->common::Ran{
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let mut args=vec!["--dialect","spl23"];args.extend_from_slice(extra);args.extend_from_slice(&["compile","app.s23"]);
    let c=spl(r,&args);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    run(Command::new(r.join("build/app.exe")).current_dir(r))
}
fn out(r:&Path,b:&str)->String{let n=exec(r,b,&[]);assert_eq!(n.status,Some(0),"{b}: {n:?}");n.stdout}
#[test]fn direct_and_mutual(){
    let r=fresh_dir("r23-basic");
    assert_eq!(out(&r,"fact n = if < n 2 1 * n fact - n 1\nmain = fact 20"),"2432902008176640000\n");
    assert_eq!(out(&r,"fib n = if < n 2 n + fib - n 1 fib - n 2\nmain = fib 20"),"6765\n");
    assert_eq!(out(&r,"even n = if == n 0 true odd - n 1\nodd n = if == n 0 false even - n 1\nmain = [even 10 odd 7 even 9999]"),"[true, true, false]\n");
    assert_eq!(out(&r,"sum2 xs i = if >= i len xs 0 + at xs i sum2 xs + i 1\nmain = sum2 vec.range 0 5000 0"),"12497500\n");
}
#[test]fn depth_budget(){
    let r=fresh_dir("r23-depth");
    let deep="down n = if == n 0 0 down - n 1\nmain = down 20000";
    let n=exec(&r,deep,&[]);assert_eq!(n.status,Some(101),"{n:?}");assert_eq!(n.stderr,"trap[limit] at app.s23:2:10\n");
    let n=exec(&r,deep,&["--limit","depth=30000"]);assert_eq!(n.stdout,"0\n","{n:?}");
    let c=spl(&r,&["--dialect","spl23","--limit","depth=100001","check","app.s23"]);assert_eq!(c.status,Some(2));
}
#[test]fn generic_recursive_function(){
    let r=fresh_dir("r23-generic");
    assert_eq!(out(&r,"count xs i = if >= i len xs 0 + 1 count xs + i 1\nmain = [count [1 2 3] 0 count [\"a\"] 0]"),"[3, 1]\n");
}
#[test]fn older_dialects_still_reject(){
    let r=fresh_dir("r23-gates");
    put(&r,"old.s22","module app\nf n = if < n 1 0 f - n 1\nmain = f 3\n");
    let c=spl(&r,&["--dialect","spl22","check","old.s22"]);
    assert_eq!(c.status,Some(1));assert!(c.stderr.contains("recursive definitions are not supported"),"{c:?}");
}
