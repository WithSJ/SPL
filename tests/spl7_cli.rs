//! Native bounded loop, early-break fold and range semantics.
mod common;
use common::{fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};
fn put(root:&Path,file:&str,text:&str){let p=root.join(file);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,text).unwrap()}
fn cmd(root:&Path,verb:&str,file:&str)->common::Ran{spl(root,&["--dialect","spl7",verb,file])}
fn native(root:&Path,body:&str)->common::Ran{put(root,"main.s7",&format!("module app\n{body}\n"));let c=cmd(root,"compile","main.s7");assert_eq!(c.status,Some(0),"{}",c.stderr);run(&mut Command::new(root.join("build/app.exe")))}
fn output(root:&Path,body:&str,want:&str){let n=native(root,body);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(n.stdout,want);assert!(n.stderr.is_empty())}
fn trap(root:&Path,body:&str,kind:&str){let n=native(root,body);assert_eq!(n.status,Some(101),"{body}: {n:?}");assert!(n.stderr.contains(&format!("trap[{kind}]")),"{}",n.stderr);}
fn reject(root:&Path,body:&str){put(root,"main.s7",&format!("module app\n{body}\n"));let c=cmd(root,"check","main.s7");assert_eq!(c.status,Some(1),"{c:?}")}
#[test]
fn fuel_exact_boundary_and_lazy_predicate_body(){
    let root=fresh_dir("spl7-fuel");
    output(&root,"main = loop.while 10 0 < acc 5 + acc 1","5\n");
    output(&root,"main = loop.while 5 0 < acc 5 + acc 1","5\n");
    output(&root,"main = loop.while 0 7 false / 1 0","7\n");
    trap(&root,"main = loop.while 0 7 true / 1 0","limit");
    trap(&root,"main = loop.while 4 0 < acc 5 + acc 1","limit");
    trap(&root,"main = loop.while -1 / 1 0 false 0","div-by-zero");
    trap(&root,"main = loop.while 1000001 1 false 1","limit");
}
#[test]
fn fold_until_stops_before_body_and_preserves_eager_producer_traps(){
    let root=fresh_dir("spl7-fold-until");
    output(&root,"main = vec.fold_until [1 2 0] 0 == it 2 + acc / 1 it","1\n");
    output(&root,"main = vec.fold_until [] 5 > it 0 + acc it","5\n");
    output(&root,"main = vec.fold_until [1 2 3] 9 true / 1 0","9\n");
    output(&root,"main = vec.fold_until [1 2 3] 0 false + acc it","6\n");
    trap(&root,"main = vec.fold_until [1 / 1 0] 0 true + acc it","div-by-zero");
}
#[test]
fn range_half_open_bounds_and_no_overflow(){
    let root=fresh_dir("spl7-range");
    output(&root,"main = vec.range -2 2","[-2, -1, 0, 1]\n");
    output(&root,"main = vec.range 5 2","[]\n");
    output(&root,"main = vec.range 9223372036854775806 9223372036854775807","[9223372036854775806]\n");
    output(&root,"main = len vec.range -32768 32768","65536\n");
    trap(&root,"main = vec.range -9223372036854775808 9223372036854775807","limit");
    trap(&root,"main = vec.range 0 65537","limit");
}
#[test]
fn general_binary_search_and_nested_scope(){
    let root=fresh_dir("spl7-algorithms");
    let body="mid bounds = / + get bounds 0 get bounds 1 2\nsearch a target = get loop.while 64 {0 len a} < get acc 0 get acc 1 if < at a mid acc target {+ mid acc 1 get acc 1} {get acc 0 mid acc} 0\nmain = {search [1 3 5 7 9] 5 search [1 3 5 7 9] 6}";
    output(&root,body,"(2, 3)\n");
    output(&root,"main = map [1 2 3] loop.while 4 0 < acc it + acc 1","[1, 2, 3]\n");
}
#[test]
fn typed_vector_text_and_nominal_state_preserve_values(){
    let root=fresh_dir("spl7-owned-state");
    output(&root,"main = loop.while 4 [] < len acc 3 vec.push acc len acc","[0, 1, 2]\n");
    output(&root,r#"main = loop.while 3 "" < text.len acc 3 text.concat acc "é""#,"ééé\n");
    output(&root,"record Counter x i64\nmain = loop.while 5 Counter.new 0 < Counter.x acc 3 Counter.with_x acc + Counter.x acc 1","app.Counter { x: 3 }\n");
    output(&root,"main = vec.fold_until [1 2 3 4] [] == it 3 vec.push acc it","[1, 2]\n");
}
#[test]
fn malformed_types_and_past_dialect_isolation(){
    let root=fresh_dir("spl7-invalid");
    for bad in ["main = loop.while true 0 false 1","main = loop.while 1 0 1 2","main = loop.while 1 0 true false","main = vec.fold_until [1] 0 1 acc","main = vec.fold_until [1] 0 false true","main = vec.range true 1","main = loop.while 1 0 false it"]{reject(&root,bad)}
    put(&root,"old.s6","module app\nmain = loop.while 1 0 false 1\n");assert_eq!(spl(&root,&["--dialect","spl6","check","old.s6"]).status,Some(1));
}
