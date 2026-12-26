mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path,body:&str){put(r,"app.s15",&format!("module app\n{body}\n"));let c=spl(r,&["--dialect","spl15","compile","app.s15"]);assert_eq!(c.status,Some(0),"{c:?}")}
fn native(r:&Path)->common::Ran{run(Command::new(r.join("build/app.exe")).current_dir(r))}
#[test]fn checked_slice_bounds_and_immutable_reuse(){
 let r=fresh_dir("spl15-slice");
 build(&r,"part xs = vec.slice xs 1 2\nmain = res.match part [1 2 3 4] it []");assert_eq!(native(&r).stdout,"[2, 3]\n");
 build(&r,"main = res.match vec.slice [1 2] 2 0 len it -1");assert_eq!(native(&r).stdout,"0\n");
 build(&r,"main = res.match vec.slice [1 2] 9223372036854775807 9223372036854775807 0 error.code it");assert_eq!(native(&r).stdout,"3\n");
 build(&r,"reuse value = res.match value len it 0\nmain = if == reuse res.ok [1 2] 2 res.match vec.slice [\"a\" \"b\"] 1 1 it [] []");assert_eq!(native(&r).stdout,"[\"b\"]\n");
}
#[test]fn typed_cross_module_nominal_vector_payload(){
 let r=fresh_dir("spl15-record");
 put(&r,"lib.s15","module lib\nrecord Point x i64\nexport record Point\nexport make i64 -> Point\nexport slice [Point] i64 i64 -> res [Point]\nexport val Point -> i64\nmake x = Point.new x\nslice xs start count = vec.slice xs start count\nval p = Point.x p\n");
 build(&r,"import lib lib.s15\nmain = sum res.match lib.slice [lib.make 2 lib.make 4 lib.make 8] 1 2 map it lib.val it []");assert_eq!(native(&r).stdout,"12\n");
}
#[test]fn scoped_modes_and_reject_nested_payloads(){
 let r=fresh_dir("spl15-gates");
 put(&r,"old.s14","module app\nmain = vec.slice [1] 0 1\n");assert_eq!(spl(&r,&["--dialect","spl14","check","old.s14"]).status,Some(1));
 for b in ["main = opt.some [[1]]","main = opt.some opt.some 1","main = [res.ok 1]","export f res [[i64]] -> i64\nf x = 1\nmain = 0","export f res [opt i64] -> i64\nf x = 1\nmain = 0","main = opt.none"]{
 put(&r,"bad.s15",&format!("module app\n{b}\n"));assert_eq!(spl(&r,&["--dialect","spl15","check","bad.s15"]).status,Some(1),"{b}");}
}
#[test]fn left_to_right_operand_traps_and_project(){
 let r=fresh_dir("spl15-project");build(&r,"main = vec.slice [ / 1 0 ] -1 + 9223372036854775807 1");let n=native(&r);assert_eq!(n.status,Some(101));assert!(n.stderr.contains("div-by-zero]"),"{n:?}");
 put(&r,"app.s15","module app\nmain = vec.slice [1 2 3] -1 1\n");put(&r,"expected.txt","Err(Index)\n");
 put(&r,"spl.project","spl-project 1\ndialect spl15\nentry app.s15\noutput build/new.exe\ntest invalid\nstdout expected.txt\nend\n");
 assert_eq!(spl(&r,&["project","test"]).status,Some(0));
}
