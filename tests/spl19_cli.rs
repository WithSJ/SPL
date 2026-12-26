mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path,b:&str){put(r,"app.s19",&format!("module app\n{b}\n"));let c=spl(r,&["--dialect","spl19","compile","app.s19"]);assert_eq!(c.status,Some(0),"{c:?}")}
fn native(r:&Path)->common::Ran{run(Command::new(r.join("build/app.exe")).current_dir(r))}
#[test]fn finite_parse_signed_zero_and_errors(){
 let r=fresh_dir("spl19-parse");
 build(&r,"main = [res.match float.parse \"-.5e+1\" float.eq it float.from_i64 -5 false res.match float.parse \".5\" float.eq it float.from_i64 0 false res.match float.parse \"NaN\" false == error.code it 4 res.match float.parse \"1e999\" false == error.code it 2 res.match float.parse \"-1e-999\" text.eq float.to_text it \"-0\" false res.match float.parse \" 1\" false == error.code it 4]");
 assert_eq!(native(&r).stdout,"[true, false, true, true, true, true]\n");
}
#[test]fn arithmetic_conversion_and_ownership(){
 let r=fresh_dir("spl19-arith");
 build(&r,"f n = res.match float.parse n res.match float.to_i64 it it 99 98\nmain = [f \"-9223372036854775808\" f \"9223372036854775808\" f \"-3.9\"]");
 assert_eq!(native(&r).stdout,"[-9223372036854775808, 99, -3]\n");
 build(&r,"main = [res.match float.div float.from_i64 1 float.neg float.from_i64 0 false == error.code it 1 res.match float.mul res.match float.parse \"1e308\" it float.from_i64 0 float.from_i64 10 false == error.code it 2 res.match float.add float.from_i64 2 float.from_i64 3 float.eq it float.from_i64 5 false]");
 assert_eq!(native(&r).stdout,"[true, true, true]\n");
}
#[test]fn public_typed_interfaces_and_fold(){
 let r=fresh_dir("spl19-module");put(&r,"lib.s19","module lib\nexport add f64 f64 -> res f64\nexport value opt f64 -> f64\nadd a b = float.add a b\nvalue x = opt.match x it float.from_i64 0\n");
 build(&r,"import m lib.s19\nstep state x = res.match state m.add it float.from_i64 x res.err it\nmain = res.match fold [1 2 3] res.ok float.from_i64 0 step acc it float.to_text m.value opt.some it \"err\"");
 assert_eq!(native(&r).stdout,"6\n");
}
#[test]fn strict_gate_invalid_shapes_and_operand_order(){
 let r=fresh_dir("spl19-invalid");
 put(&r,"old.s18","module app\nmain = float.from_i64 1\n");assert_eq!(spl(&r,&["--dialect","spl18","check","old.s18"]).status,Some(1));
 for b in ["main = [float.from_i64 1]","main = {float.from_i64 1 true}","main = + float.from_i64 1 2","record P x f64\nmain = 0","export f [f64] -> i64\nf x = 1\nmain = 0","export f opt opt f64 -> i64\nf x = 1\nmain = 0"]{put(&r,"bad.s19",&format!("module bad\n{b}\n"));assert_eq!(spl(&r,&["--dialect","spl19","check","bad.s19"]).status,Some(1),"{b}")}
 build(&r,"main = float.div float.from_i64 / 1 0 float.from_i64 + 9223372036854775807 1");let n=native(&r);assert_eq!(n.status,Some(101));assert!(n.stderr.contains("div-by-zero]"),"{n:?}");
}
