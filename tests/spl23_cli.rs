//! SPL23: SPL22 plus `let NAME VALUE BODY`.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path,b:&str){
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}")
}
fn out(r:&Path,b:&str)->String{
    build(r,b);let n=run(Command::new(r.join("build/app.exe")).current_dir(r));
    assert_eq!(n.status,Some(0),"{b}: {n:?}");n.stdout
}
fn rejects(r:&Path,b:&str,message:&str){
    put(r,"bad.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","check","bad.s23"]);
    assert_eq!(c.status,Some(1),"{b}: {c:?}");assert!(c.stderr.contains(message),"{b}: {c:?}");
}

#[test]fn binds_values_of_every_kind(){
    let r=fresh_dir("spl23-kinds");
    assert_eq!(out(&r,"main = let x * 6 7 x"),"42\n");
    // Owned text and vectors are reused without moving.
    assert_eq!(out(&r,"main = let t \"ab\" text.concat t t"),"abab\n");
    assert_eq!(out(&r,"main = let v [1 2 3] + sum v len v"),"9\n");
    assert_eq!(out(&r,"record P a i64 b text\nmain = let p P.new 1 \"z\" text.concat P.b p P.b p"),"zz\n");
    assert_eq!(out(&r,"main = let o opt.some 5 opt.match o + it 1 0"),"6\n");
    assert_eq!(out(&r,"main = let f float.from_i64 3 float.to_text f"),"3\n");
    assert_eq!(out(&r,"main = let d dict.set dict.empty 4 \"k\" 1 dict.len d"),"1\n");
}

#[test]fn scoping_shadowing_and_nesting(){
    let r=fresh_dir("spl23-scope");
    // The value is evaluated outside the new name's scope.
    assert_eq!(out(&r,"f x = let x + x 1 let x * x 10 x\nmain = f 4"),"50\n");
    // A let name shadows a function only inside its body.
    assert_eq!(out(&r,"sq x = * x x\nmain = + let sq 5 + sq sq sq 3"),"19\n");
    // Binders keep working inside and around let.
    assert_eq!(out(&r,"main = map [1 2 3] let d * it 2 + d it"),"[3, 6, 9]\n");
    assert_eq!(out(&r,"main = fold [1 2 3] 0 let s + acc it * s 2"),"22\n");
    assert_eq!(out(&r,"main = let k 10 map [1 2] + it k"),"[11, 12]\n");
    assert_eq!(out(&r,"main = let a 1 let b + a 1 let c + b 1 [a b c]"),"[1, 2, 3]\n");
}

#[test]fn evaluates_once_eagerly_and_traps_at_the_value(){
    let r=fresh_dir("spl23-traps");
    // The value is evaluated even when the body does not use it.
    build(&r,"main = let x / 1 0 7");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r));
    assert_eq!(n.status,Some(101),"{n:?}");assert!(n.stderr.contains("trap[div-by-zero] at app.s23:2:"),"{n:?}");
    // Lazy branches stay lazy.
    assert_eq!(out(&r,"main = if false let x / 1 0 x 5"),"5\n");
}

#[test]fn rejects_bad_names_and_shapes(){
    let r=fresh_dir("spl23-invalid");
    rejects(&r,"main = let it 1 it","`it` is reserved");
    rejects(&r,"main = let acc 1 acc","`acc` is reserved");
    rejects(&r,"main = let len 1 len","`len` is reserved");
    rejects(&r,"main = let let 1 2","`let` is reserved");
    rejects(&r,"main = let 3 1 2","invalid declaration name");
    rejects(&r,"main = let \"x\" 1 2","invalid declaration name");
    rejects(&r,"main = let x 1","missing expression");
    rejects(&r,"main = let","let requires a name");
    rejects(&r,"main = + let x 1 x x","unknown expression: x");
    rejects(&r,"let = 1\nmain = 0","`let` is reserved");
    rejects(&r,"f let = 1\nmain = 0","`let` is reserved");
    // A let name takes no arguments.
    rejects(&r,"sq x = * x x\nmain = let sq 2 sq 3","unexpected trailing token");
    // Mismatched use is a type error.
    rejects(&r,"main = let t \"a\" + t 1","");
}

#[test]fn older_dialects_are_unchanged(){
    let r=fresh_dir("spl23-gates");
    put(&r,"old.s22","module app\nlet x = x\nmain = let 5\n");
    let c=spl(&r,&["--dialect","spl22","check","old.s22"]);assert_eq!(c.status,Some(0),"{c:?}");
    put(&r,"old.s20","module app\nmain = let x 1 x\n");
    let c=spl(&r,&["--dialect","spl20","check","old.s20"]);assert_eq!(c.status,Some(1),"{c:?}");
}

#[test]fn modules_projects_and_refine(){
    let r=fresh_dir("spl23-project");
    put(&r,"src/geo.s23","module geo\nexport hyp i64 i64 -> i64\nexport label i64 -> text\nhyp a b = let s + * a a * b b loop.while 100 s < / + acc / s acc 2 acc / + acc / s acc 2\nlabel n = let t text.from_i64 n text.concat t text.concat \"/\" t\n");
    put(&r,"src/main.s23","module app\nimport g src/geo.s23\np0 = 1\nmain = let p0 g.hyp 3 4 let l1 g.label p0 text.concat l1 text.from_i64 self.p0\n");
    put(&r,"expected.txt","5/51\n");
    put(&r,"spl.project","spl-project 1\ndialect spl23\nentry src/main.s23\noutput build/app.exe\ntest sample\nstdout expected.txt\nend\n");
    assert_eq!(spl(&r,&["project","check"]).status,Some(0));
    let t=spl(&r,&["--refine","project","test"]);assert_eq!(t.status,Some(0),"{t:?}");
    let t=spl(&r,&["project","test"]);assert_eq!(t.status,Some(0),"{t:?}");
    let a=spl(&r,&["--dialect","spl23","expand","src/main.s23"]);
    let b=spl(&r,&["--refine","--dialect","spl23","expand","src/main.s23"]);
    assert_eq!(a,b);
    assert!(spl(&r,&["--dialect","spl23","--version"]).stdout.contains("spl23"));
}
