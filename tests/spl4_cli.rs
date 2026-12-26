//! Native end-to-end tests of SPL4 recoverable results and exhaustive lazy match.
mod common;
use common::{fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};
fn put(root:&Path,file:&str,text:&str){let p=root.join(file);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,text).unwrap()}
fn cmd(root:&Path,verb:&str,file:&str)->common::Ran{spl(root,&["--dialect","spl4",verb,file])}
fn native(root:&Path,body:&str)->common::Ran{
    put(root,"main.s4",&format!("module app\n{body}\n"));let c=cmd(root,"compile","main.s4");assert_eq!(c.status,Some(0),"{}",c.stderr);run(&mut Command::new(root.join("build/app.exe")))
}
fn output(root:&Path,body:&str,expected:&str){let n=native(root,body);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(n.stdout,expected);assert!(n.stderr.is_empty())}
fn reject(root:&Path,body:&str){put(root,"main.s4",&format!("module app\n{body}\n"));let c=cmd(root,"check","main.s4");assert_eq!(c.status,Some(1),"{c:?}")}
#[test]
fn checked_recoverable_arithmetic_and_closed_error_codes(){
    let root=fresh_dir("spl4-try-arithmetic");
    output(&root,"main = res.match try.div 12 3 + it 1 error.code it","5\n");
    output(&root,"main = res.match try.div 1 0 / 1 0 error.code it","1\n");
    output(&root,"main = res.match try.add 9223372036854775807 1 / 1 0 error.code it","2\n");
    output(&root,"main = res.match try.div -9223372036854775808 -1 it error.code it","2\n");
    output(&root,"main = res.match try.rem 1 0 it error.code it","1\n");
    output(&root,"main = res.match try.mul 7 6 it error.code it","42\n");
}
#[test]
fn recoverable_bounds_and_typed_debug_tags(){
    let root=fresh_dir("spl4-try-index");
    output(&root,"main = res.match try.at [3 4] 1 it error.code it","4\n");
    output(&root,"main = res.match try.at [3 4] -1 it error.code it","3\n");
    output(&root,"main = res.match try.at [true false] 1 if it 1 0 error.code it","0\n");
    output(&root,"main = try.at [3] 9","Err(Index)\n");
    output(&root,"main = try.add 20 22","Ok(42)\n");
    output(&root,"main = res.ok 1","Ok(1)\n");
    output(&root,"main = opt.some true","Some(true)\n");
    output(&root,"export empty -> opt i64\nempty = opt.none\nmain = empty","None\n");
}
#[test]
fn exhaustive_matches_are_lazy_with_lexically_bound_payload(){
    let root=fresh_dir("spl4-match-lazy");
    output(&root,"main = opt.match opt.some 7 + it 1 / 1 0","8\n");
    output(&root,"main = opt.match opt.none + it 1 5","5\n");
    output(&root,"main = sum map [2 3] opt.match opt.none + it 1 it","5\n");
    output(&root,"main = res.match res.ok 9 + it 1 / 1 error.code it","10\n");
    output(&root,"export failure -> res i64\nfailure = res.err error.overflow\nmain = res.match failure / 1 0 error.code it","2\n");
}
#[test]
fn typed_public_record_payloads_flow_through_result_interfaces(){
    let root=fresh_dir("spl4-record-result");
    put(&root,"lib.s4","module lib\nrecord Point x i64 active bool\nexport record Point\nexport make i64 bool -> res Point\nexport value Point -> i64\nmake x b = if b res.ok Point.new x b res.err error.index\nvalue p = Point.x p\n");
    let body="import m lib.s4\nexport f res m.Point -> i64\nf r = res.match r m.value it error.code it\nmain = + f m.make 7 true f m.make 0 false";
    output(&root,body,"10\n");
    let c=cmd(&root,"check","main.s4");assert_eq!(c.status,Some(0),"{}",c.stderr);assert!(c.stdout.contains("app.f: (res lib.Point) -> i64"));
}
#[test]
fn unresolved_nested_non_error_and_incompatible_branches_reject(){
    let root=fresh_dir("spl4-invalid");
    for case in ["main = opt.none","main = res.err error.zero","main = res.err 1","main = error.code true","main = opt.some [1]","main = opt.some opt.some 1","main = opt.some error.zero","main = opt.match opt.some 1 true 0","main = res.match try.div 1 1 true 0","main = opt.match opt.none 1 2","main = res.match try.div 1 1 1", "record opt v i64\nmain = 1"]{reject(&root,case)}
}
#[test]
fn operand_traps_remain_traps_and_legacy_modes_do_not_change(){
    let root=fresh_dir("spl4-trap-preserve");
    let n=native(&root,"main = try.div / 1 0 1");assert_eq!(n.status,Some(101));assert_eq!(n.stderr,"trap[div-by-zero] at main.s4:2:16\n");
    let n=native(&root,"main = / 1 0");assert_eq!(n.status,Some(101));assert_eq!(n.stderr,"trap[div-by-zero] at main.s4:2:8\n");
    put(&root,"old.s3","module app\nmain = try.div 1 0\n");let c=spl(&root,&["--dialect","spl3","check","old.s3"]);assert_eq!(c.status,Some(1));
}
