//! SPL23 nested lists: [[T]] and [[[T]]].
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
#[test]fn literals_and_access(){
    let r=fresh_dir("n23-basic");
    assert_eq!(out(&r,"main = [[1 2] [3]]"),"[[1, 2], [3]]\n");
    assert_eq!(out(&r,"cell g x y = at at g y x\nmain = cell [[1 2] [3 4]] 1 0"),"2\n");
    assert_eq!(out(&r,"main = put [[1] [2]] 1 [9 9]"),"[[1], [9, 9]]\n");
    assert_eq!(out(&r,"main = [[[1] [2]] [[3]]]"),"[[[1], [2]], [[3]]]\n");
}
#[test]fn sequence_operations(){
    let r=fresh_dir("n23-ops");
    assert_eq!(out(&r,"main = map [[1 2] [3 4 5]] sum it"),"[3, 12]\n");
    assert_eq!(out(&r,"main = fold [[1 2] [3]] [] vec.concat acc it"),"[1, 2, 3]\n");
    assert_eq!(out(&r,"main = keep [[1] [2 3]] > len it 1"),"[[2, 3]]\n");
    assert_eq!(out(&r,"main = map [[1 2] [3]] map it * it 2"),"[[2, 4], [6]]\n");
    assert_eq!(out(&r,"main = vec.push [[1]] [2 3]"),"[[1], [2, 3]]\n");
    assert_eq!(out(&r,"grid w h = map vec.range 0 h map vec.range 0 w * it 10\nmain = grid 3 2"),"[[0, 10, 20], [0, 10, 20]]\n");
    assert_eq!(out(&r,"main = map text.split \"a b,c d\" \",\" text.split it \" \""),"[[\"a\", \"b\"], [\"c\", \"d\"]]\n");
    assert_eq!(out(&r,"main = map [[1.5] [2.5 1.0]] float.to_text +. at it 0 1.0"),"[\"2.5\", \"3.5\"]\n");
}
#[test]fn in_options_results_and_maps(){
    let r=fresh_dir("n23-adt");
    assert_eq!(out(&r,"main = opt.some [[1] [2]]"),"Some([[1], [2]])\n");
    assert_eq!(out(&r,"main = opt.match vec.find [[1] [2 3]] > len it 1 it []"),"[2, 3]\n");
    assert_eq!(out(&r,"main = opt.match dict.get dict.set dict.empty 4 \"a\" [1 2] \"a\" sum it 0"),"3\n");
}
#[test]fn in_export_signatures(){
    let r=fresh_dir("n23-exports");
    put(&r,"lib/grid.s23","module grid\nexport make i64 i64 -> [[i64]]\nexport total [[i64]] -> i64\nexport rows [[text]] -> opt [[text]]\nmake w h = map vec.range 0 h map vec.range 0 w + it 1\ntotal g = fold g 0 + acc sum it\nrows g = opt.some g\n");
    assert_eq!(out(&r,"import g lib/grid.s23\nmain = g.total g.make 3 2"),"12\n");
    assert_eq!(out(&r,"import g lib/grid.s23\nmain = g.rows [[\"a\"]]"),"Some([[\"a\"]])\n");
    put(&r,"lib/deep.s23","module deep\nexport f [[[[i64]]]] -> i64\nf a = 1\n");
    rejects(&r,"import d lib/deep.s23\nmain = 1","sequence element must be");
}
#[test]fn dictionaries_of_lists_in_export_signatures(){
    let r=fresh_dir("n23-dict-exports");
    put(&r,"lib/ix.s23","module ix\nexport index [text] -> dict [i64]\nexport first dict [i64] text -> i64\nexport names dict [[text]] -> i64\nadd d v i = dict.set d at v i vec.push opt.match dict.get d at v i it [] i\nindex v = fold vec.range 0 len v dict.empty 8 add acc v it\nfirst d k = opt.match dict.get d k at it 0 -1\nnames d = dict.len d\n");
    assert_eq!(out(&r,"import x lib/ix.s23\nmain = opt.match dict.get x.index [\"a\" \"b\" \"a\"] \"a\" it []"),"[0, 2]\n");
    assert_eq!(out(&r,"import x lib/ix.s23\nmain = x.first x.index [\"a\" \"b\"] \"b\""),"1\n");
    assert_eq!(out(&r,"import x lib/ix.s23\nmain = x.names dict.set dict.empty 2 \"k\" [[\"a\"]]"),"1\n");
    put(&r,"lib/wrap.s23","module wrap\nexport f dict opt i64 -> i64\nf a = 1\n");
    rejects(&r,"import d lib/wrap.s23\nmain = 1","dictionary value must be");
    put(&r,"lib/twice.s23","module twice\nexport f dict [dict i64] -> i64\nf a = 1\n");
    rejects(&r,"import d lib/twice.s23\nmain = 1","sequence element must be");
    put(&r,"lib/old.s22","module old\nexport f dict [i64] -> i64\nf a = 1\n");
    put(&r,"old.s22","module app\nimport d lib/old.s22\nmain = 1\n");
    let c=spl(&r,&["--dialect","spl22","check","old.s22"]);
    assert_eq!(c.status,Some(1));assert!(c.stderr.contains("dictionary value must be"),"{c:?}");
}
#[test]fn limits_and_older_dialects(){
    let r=fresh_dir("n23-limits");
    rejects(&r,"main = [[[[1]]]]","sequence element type");
    assert_eq!(exec(&r,"main = at [[1]] 5").status,Some(101));
    put(&r,"old.s22","module app\nmain = [[1]]\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
