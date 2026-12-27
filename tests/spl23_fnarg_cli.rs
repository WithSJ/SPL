//! SPL23 function arguments: parameters written NAME/N take a function by name.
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
fn rejects(r:&Path,b:&str,message:&str){
    put(r,"bad.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","check","bad.s23"]);
    assert_eq!(c.status,Some(1),"{b}: {c:?}");assert!(c.stderr.contains(message),"{b}: {c:?}");
}
const SORT:&str="insert lt/2 xs x = let i fold xs 0 if lt at xs acc x + acc 1 acc vec.concat res.match vec.slice xs 0 i it [] vec.concat [x] res.match vec.slice xs i - len xs i it []\nsortby lt/2 xs = fold xs [] insert lt acc it\n";
#[test]fn local_and_builtin_functions(){
    let r=fresh_dir("fa23-basic");
    assert_eq!(out(&r,"twice f/1 x = f f x\ninc x = + x 1\nmain = twice inc 5"),"7\n");
    assert_eq!(out(&r,"apply2 f/2 a b = f a b\nmain = [apply2 + 3 4 apply2 * 3 4 apply2 max 3 4]"),"[7, 12, 4]\n");
    assert_eq!(out(&r,"mapf f/1 xs = map xs f it\ndbl x = * 2 x\nmain = mapf dbl [1 2 3]"),"[2, 4, 6]\n");
}
#[test]fn passed_on_and_generic(){
    let r=fresh_dir("fa23-nested");
    assert_eq!(out(&r,"outer f/1 x = inner f x\ninner g/1 y = g + y 1\nsq x = * x x\nmain = outer sq 3"),"16\n");
    // One sort, many orders and element types.
    assert_eq!(out(&r,&format!("{SORT}desc a b = > a b\nmain = [sortby < [3 1 2] sortby desc [3 1 2]]")),"[[1, 2, 3], [3, 2, 1]]\n");
    assert_eq!(out(&r,&format!("{SORT}before a b = < text.cmp a b 0\nmain = sortby before [\"pear\" \"fig\" \"apple\"]")),"[\"apple\", \"fig\", \"pear\"]\n");
}
#[test]fn imported_functions(){
    let r=fresh_dir("fa23-import");
    put(&r,"lib/s.s23","module s\nexport f i64 -> i64\nf x = twice inc x\ntwice g/1 y = g g y\ninc y = + y 1\n");
    assert_eq!(out(&r,"import s lib/s.s23\nmain = s.f 3"),"5\n");
    assert_eq!(out(&r,"import s lib/s.s23\ntwice g/1 y = g g y\nmain = twice s.f 3"),"7\n");
}
#[test]fn errors(){
    let r=fresh_dir("fa23-errors");
    rejects(&r,"twice f/1 x = f f x\nmain = twice 5 5","expected a function name, found `5`");
    rejects(&r,"twice f/9 x = f x\nmain = 1","a function parameter is written NAME/N with N from 1 to 8");
    put(&r,"old.s22","module app\ntwice f/1 x = f f x\nmain = 1\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
