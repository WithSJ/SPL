mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path,b:&str){put(r,"app.s20",&format!("module app\n{b}\n"));let c=spl(r,&["--dialect","spl20","compile","app.s20"]);assert_eq!(c.status,Some(0),"{c:?}")}
fn native(r:&Path)->common::Ran{run(Command::new(r.join("build/app.exe")).current_dir(r))}
#[test]fn exact_float_vectors_and_sum(){
 let r=fresh_dir("spl20-vector");build(&r,"p s = res.match float.parse s it float.from_i64 0\nmain = [res.match float.sum [p \"1.25\" p \"2.5\" p \"-0.75\"] float.eq it p \"3\" false res.match float.sum [] text.eq float.to_text it \"0\" false res.match float.sum [p \"-0\"] text.eq float.to_text it \"0\" false res.match float.sum [p \"1e308\" p \"1e308\"] false == error.code it 2]");assert_eq!(native(&r).stdout,"[true, true, true, true]\n");
}
#[test]fn slice_map_find_put_and_adt_reuse(){
 let r=fresh_dir("spl20-transforms");build(&r,"export plus [f64] -> res [f64]\nplus xs = vec.slice map xs res.match float.add it float.from_i64 1 it float.from_i64 0 0 len xs\nshow state = res.match state text.join map it float.to_text it \"|\" \"err\"\nmain = text.concat show plus [float.from_i64 1 float.from_i64 2] show res.ok put [float.from_i64 4] 0 float.from_i64 5");assert_eq!(native(&r).stdout,"2|35\n");
 build(&r,"main = opt.match vec.find [float.from_i64 1 float.from_i64 2] float.gt it float.from_i64 1 float.to_text it \"none\"");assert_eq!(native(&r).stdout,"2\n");
}
#[test]fn old_gate_and_no_implicit_sum(){
 let r=fresh_dir("spl20-invalid");put(&r,"old.s19","module app\nmain = [float.from_i64 1]\n");assert_eq!(spl(&r,&["--dialect","spl19","check","old.s19"]).status,Some(1));
 for b in ["main = sum [float.from_i64 1]","main = [[float.from_i64 1]]","main = [res.ok float.from_i64 1]","main = {float.from_i64 1 true}","record P x f64\nmain = 0","export f [[f64]] -> i64\nf x = 1\nmain = 0"]{put(&r,"bad.s20",&format!("module bad\n{b}\n"));assert_eq!(spl(&r,&["--dialect","spl20","check","bad.s20"]).status,Some(1),"{b}");}
}
#[test]fn eager_producer_trap_and_project(){
 let r=fresh_dir("spl20-eager");build(&r,"p s = res.match float.parse s it float.from_i64 0\nmain = float.sum [p \"1e308\" p \"1e308\" float.from_i64 / 1 0]");let n=native(&r);assert_eq!(n.status,Some(101));assert!(n.stderr.contains("div-by-zero]"),"{n:?}");
 put(&r,"app.s20","module app\nmain = res.match float.sum [float.from_i64 1 float.from_i64 2] float.to_text it \"err\"\n");put(&r,"expected.txt","3\n");put(&r,"spl.project","spl-project 1\ndialect spl20\nentry app.s20\noutput build/new.exe\ntest sample\nstdout expected.txt\nend\n");assert_eq!(spl(&r,&["project","test"]).status,Some(0));
}
