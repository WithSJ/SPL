//! SPL23 floats: literals, trapping operators, math functions, f64 record fields.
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
fn traps(r:&Path,b:&str,kind:&str){
    let n=exec(r,b);assert_eq!(n.status,Some(101),"{b}: {n:?}");
    assert!(n.stderr.contains(&format!("trap[{kind}] at app.s23:2:")),"{b}: {n:?}");
}
fn rejects(r:&Path,b:&str,message:&str){
    put(r,"bad.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","check","bad.s23"]);
    assert_eq!(c.status,Some(1),"{b}: {c:?}");assert!(c.stderr.contains(message),"{b}: {c:?}");
}
#[test]fn literals(){
    let r=fresh_dir("f23-literals");
    assert_eq!(out(&r,"main = float.to_text 1.5"),"1.5\n");
    assert_eq!(out(&r,"main = float.to_text -0.25"),"-0.25\n");
    assert_eq!(out(&r,"main = float.to_text 2.5e3"),"2500\n");
    assert_eq!(out(&r,"main = float.to_text 1.0E-2"),"0.01\n");
    assert_eq!(out(&r,"main = float.to_text -0.0"),"-0\n");
    assert_eq!(out(&r,"main = [1.5 2.0]"),"[1.5, 2.0]\n");
    rejects(&r,"main = 1.0e400","float literal outside finite f64");
    rejects(&r,"main = 1.","invalid character");
    rejects(&r,"main = 1.5x","invalid numeric literal");
    rejects(&r,"main = 1.0e","invalid numeric literal");
    rejects(&r,"main = + 1.5 1","");
}
#[test]fn operators_and_comparisons(){
    let r=fresh_dir("f23-ops");
    assert_eq!(out(&r,"main = float.to_text +. 0.5 *. 2.0 -. 3.0 /. 1.0 4.0"),"6\n");
    assert_eq!(out(&r,"main = [<. 1.0 2.0 <=. 2.0 2.0 >. 1.0 2.0 >=. 1.0 2.0 ==. 0.5 0.5 !=. 0.5 0.5]"),"[true, true, false, false, true, false]\n");
    traps(&r,"main = /. 1.0 0.0","div-by-zero");
    traps(&r,"main = *. 1.0e300 1.0e300","overflow");
    traps(&r,"main = +. 1.7e308 1.7e308","overflow");
    traps(&r,"main = -. -1.7e308 1.7e308","overflow");
    // res-returning SPL19 operations stay available.
    assert_eq!(out(&r,"main = res.match float.div 1.0 0.0 1 error.code it"),"1\n");
    rejects(&r,"main = +. 1 2","");
}
#[test]fn math_functions(){
    let r=fresh_dir("f23-math");
    assert_eq!(out(&r,"main = [float.sqrt 2.25 float.floor -1.5 float.ceil 1.2 float.round 2.5 float.round -2.5 float.abs -3.0 float.min 1.0 2.0 float.max 1.0 2.0 float.pow 2.0 10.0]"),"[1.5, -2.0, 2.0, 3.0, -3.0, 3.0, 1.0, 2.0, 1024.0]\n");
    assert_eq!(out(&r,"main = [float.int 7.9 float.int -7.9]"),"[7, -7]\n");
    traps(&r,"main = float.sqrt -1.0","domain");
    traps(&r,"main = float.int 1.0e30","overflow");
    traps(&r,"main = float.pow 10.0 400.0","overflow");
}
#[test]fn record_fields_and_let(){
    let r=fresh_dir("f23-records");
    let src="record V x f64 y f64 z f64\ndot a b = +. +. *. V.x a V.x b *. V.y a V.y b *. V.z a V.z b\nmain = let a V.new 1.0 2.0 2.0 text.join [float.to_text float.sqrt dot a a float.to_text V.x V.with_x a 9.5] \" \"";
    assert_eq!(out(&r,src),"3 9.5\n");
    put(&r,"lib.s23","module geo\nrecord P x f64 y f64\nexport record P\nexport p f64 f64 -> P\nexport size P -> f64\np a b = P.new a b\nsize q = float.sqrt +. *. P.x q P.x q *. P.y q P.y q\n");
    let n=exec(&r,"import g lib.s23\nmain = float.to_text g.size g.p 3.0 4.0");
    assert_eq!(n.stdout,"5\n","{n:?}");
}
#[test]fn older_dialects_are_unchanged(){
    let r=fresh_dir("f23-gates");
    put(&r,"old.s22","module app\nrecord V x f64\nmain = 1\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
    put(&r,"old.s20","module app\nmain = 1.5\n");
    assert_eq!(spl(&r,&["--dialect","spl20","check","old.s20"]).status,Some(1));
    put(&r,"old.s20","module app\nmain = float.sqrt float.from_i64 4\n");
    assert_eq!(spl(&r,&["--dialect","spl20","check","old.s20"]).status,Some(1));
}
