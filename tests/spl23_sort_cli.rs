//! SPL23 vec.sort and vec.sort_by (benchmark 4.4): stable, ascending, the same
//! in compiled programs and in `spl run`.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn out(r:&Path,b:&str)->String{
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(r));assert_eq!(n.status,Some(0),"{b}: {n:?}");
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(r).args(["run","app.s23"]));
    assert_eq!(i.stdout,n.stdout,"interpreter differs for {b}: {i:?}");
    n.stdout
}
#[test]fn plain_sort(){
    let r=fresh_dir("sort23-plain");
    assert_eq!(out(&r,"main = vec.sort [3 -1 2 3 0]"),"[-1, 0, 2, 3, 3]\n");
    assert_eq!(out(&r,"main = vec.sort [\"pear\" \"Apple\" \"fig\" \"\"]"),"[\"\", \"Apple\", \"fig\", \"pear\"]\n");
    assert_eq!(out(&r,"main = vec.sort [2.5 -0.5 1.0]"),"[-0.5, 1.0, 2.5]\n");
    assert_eq!(out(&r,"main = vec.sort [true false true]"),"[false, true, true]\n");
    assert_eq!(out(&r,"main = len vec.sort vec.range 0 0"),"0\n");
}
#[test]fn sort_by_key_is_stable(){
    let r=fresh_dir("sort23-by");
    // Descending by value, ties keep their order.
    assert_eq!(out(&r,"main = vec.sort_by [5 -7 2 9] - 0 it"),"[9, 5, 2, -7]\n");
    let rec="record P name text val i64\n";
    // The benchmark's top list: value descending, then name ascending, by two stable sorts.
    assert_eq!(out(&r,&format!("{rec}top ps = vec.sort_by vec.sort_by ps P.name it - 0 P.val it\nmain = text.join map top [P.new \"x\" 5 P.new \"a\" 5 P.new \"m\" 9 P.new \"b\" 1] P.name it \",\"")),"m,a,x,b\n");
    // Equal keys: the input order stays.
    assert_eq!(out(&r,&format!("{rec}main = text.join map vec.sort_by [P.new \"c\" 1 P.new \"a\" 1 P.new \"b\" 0] P.val it P.name it \"\"")),"bca\n");
    assert_eq!(out(&r,"main = vec.sort_by [\"ccc\" \"a\" \"bb\"] text.len it"),"[\"a\", \"bb\", \"ccc\"]\n");
}
#[test]fn keys_must_be_simple_values(){
    let r=fresh_dir("sort23-bad");
    put(&r,"app.s23","module app\nrecord P a i64\nmain = len vec.sort [P.new 1]\n");
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);assert_eq!(c.status,Some(1));
    assert!(c.stderr.contains("sort key must be i64, bool, text or f64"),"{c:?}");
    put(&r,"old.s22","module app\nmain = vec.sort [2 1]\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
