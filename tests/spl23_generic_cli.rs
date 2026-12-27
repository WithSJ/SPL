//! SPL23 generic functions: one definition used at several types.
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
fn rejects(r:&Path,b:&str,expected:&str){
    put(r,"bad.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","check","bad.s23"]);
    assert_eq!(c.status,Some(1),"{b}: {c:?}");assert_eq!(c.stderr,expected,"{b}");
}
#[test]fn one_function_many_types(){
    let r=fresh_dir("g23-many");
    assert_eq!(out(&r,"first xs = at xs 0\nmain = text.concat text.from_i64 first [3 4] first [\"a\" \"b\"]"),"3a\n");
    assert_eq!(out(&r,"pick c a b = if c a b\nmain = text.concat text.from_i64 pick true 1 2 pick false \"x\" \"y\""),"1y\n");
    assert_eq!(out(&r,"len2 xs = * 2 len xs\nmain = [len2 [1] len2 [\"a\" \"b\"] len2 [true] len2 [1.5 2.5 3.5]]"),"[2, 4, 2, 6]\n");
}
#[test]fn generic_through_other_functions(){
    let r=fresh_dir("g23-nested");
    assert_eq!(out(&r,"first xs = at xs 0\nwrap xs = first xs\nmain = text.concat text.from_i64 wrap [3 4] wrap [\"a\" \"b\"]"),"3a\n");
    let src="keep2 xs = vec.slice xs 0 2\nshow xs = res.match xs len it 0\nmain = [show keep2 [1 2 3] show keep2 [\"a\" \"b\" \"c\"]]";
    assert_eq!(out(&r,src),"[2, 2]\n");
}
#[test]fn order_does_not_matter(){
    let r=fresh_dir("g23-order");
    assert_eq!(out(&r,"main = [show keep2 [1 2 3] show keep2 [\"a\" \"b\" \"c\"]]\nkeep2 xs = vec.slice xs 0 2\nshow xs = res.match xs len it 0"),"[2, 2]\n");
    // A generic helper inside an imported module.
    put(&r,"lib/pairs.s23","module pairs\nexport count2 [i64] [text] -> i64\nn xs = len xs\ncount2 a b = + n a n b\n");
    assert_eq!(out(&r,"import p lib/pairs.s23\nmain = p.count2 [1 2 3] [\"x\"]"),"4\n");
}
#[test]fn check_lists_each_copy(){
    let r=fresh_dir("g23-check");
    put(&r,"app.s23","module app\nfirst xs = at xs 0\nmain = text.concat text.from_i64 first [3 4] first [\"a\" \"b\"]\n");
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);
    assert_eq!(c.stdout,"app.first: ([i64]) -> i64; app.first: ([text]) -> text; app.main: () -> text\n","{c:?}");
}
#[test]fn traps_and_errors_keep_source_positions(){
    let r=fresh_dir("g23-pos");
    let n=exec(&r,"first xs = at xs 5\nmain = text.concat text.from_i64 first [3 4 5 6 7 8] first [\"a\" \"b\"]");
    assert_eq!(n.status,Some(101));assert_eq!(n.stderr,"trap[index] at app.s23:2:12\n");
    // A real type error is still reported where it first appears.
    rejects(&r,"f x = + x 1\nmain = f \"a\"","spl23: bad.s23:3:8: `f` needs i64 as argument 1, got text (expected compatible types)\n");
}
#[test]fn older_dialects_stay_monomorphic(){
    let r=fresh_dir("g23-gates");
    put(&r,"old.s22","module app\nfirst xs = at xs 0\nmain = text.concat text.from_i64 first [3 4] first [\"a\" \"b\"]\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
