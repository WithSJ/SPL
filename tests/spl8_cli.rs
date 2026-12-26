//! Opt-in owned-state optimizer native parity and exact checked-pattern boundaries.
mod common;
use common::{fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};
fn compile_run(root:&Path,dialect:&str,source:&str)->common::Ran{
    let ext=if dialect=="spl8"{"s8"}else{"s7"};let file=format!("main.{ext}");let out=format!("build/{dialect}.exe");
    fs::write(root.join(&file),format!("module app\n{source}\n")).unwrap();
    let c=spl(root,&["--dialect",dialect,"compile",&file,"-o",&out]);assert_eq!(c.status,Some(0),"{}",c.stderr);
    run(&mut Command::new(root.join(out)))
}
fn parity(root:&Path,source:&str,want:&str){
    let old=compile_run(root,"spl7",source);let new=compile_run(root,"spl8",source);
    assert_eq!(old.status,Some(0));assert_eq!(new,old);assert_eq!(new.stdout,want)
}
fn expand(root:&Path,dialect:&str,source:&str)->String{
    let ext=if dialect=="spl8"{"s8"}else{"s7"};let file=format!("main.{ext}");fs::write(root.join(&file),format!("module app\n{source}\n")).unwrap();
    let c=spl(root,&["--dialect",dialect,"expand",&file]);assert_eq!(c.status,Some(0),"{}",c.stderr);c.stdout
}
#[test]
fn optimized_fold_until_and_while_match_old_native_semantics(){
    let root=fresh_dir("spl8-state-parity");
    parity(&root,r#"main = fold [1 2 3] "" text.concat acc text.from_i64 it"#,"123\n");
    parity(&root,r#"main = vec.fold_until [1 2 3 4] "" == it 3 text.concat acc text.from_i64 it"#,"12\n");
    parity(&root,r#"main = loop.while 4 "" < text.len acc 4 text.concat acc "é""#,"éééé\n");
}
#[test]
fn suffix_can_read_the_old_accumulator_and_preserve_owned_value(){
    let root=fresh_dir("spl8-suffix-self");
    parity(&root,r#"main = fold [1 2 3] "x" text.concat acc acc"#,"xxxxxxxx\n");
    parity(&root,r#"main = fold [1 2 3] "x" text.concat acc text.from_i64 text.len acc"#,"x123\n");
    parity(&root,r#"main = fold ["a" "b"] "" text.concat acc text.concat acc it"#,"aab\n");
}
#[test]
fn optimized_trap_order_and_skipped_suffix_are_exact(){
    let root=fresh_dir("spl8-traps");
    let body=r#"main = fold [0] "x" text.concat acc text.from_i64 / 1 it"#;
    let old=compile_run(&root,"spl7",body);let new=compile_run(&root,"spl8",body);
    assert_eq!(old.status,Some(101));assert_eq!(new.status,old.status);assert_eq!(new.stdout,old.stdout);
    assert_eq!(new.stderr.replace(".s8",".s7"),old.stderr);
    parity(&root,r#"main = vec.fold_until [1 0] "" == it 0 text.concat acc text.from_i64 / 1 it"#,"1\n");
}
#[test]
fn only_proven_direct_state_concat_is_optimized(){
    let root=fresh_dir("spl8-expansion");
    let direct=r#"main = fold [1 2] "" text.concat acc text.from_i64 it"#;
    let old=expand(&root,"spl7",direct);let new=expand(&root,"spl8",direct);
    assert!(!old.contains("let mut out="),"unexpected prior optimization");assert!(new.contains("let mut out="),"direct state-move rule missing");
    for source in [r#"main = fold [1 2] "" text.concat "x" acc"#,r#"main = fold [1 2] "" text.concat text.concat acc "x" "y""#,r#"main = text.concat "a" "b""#]{
        let old=expand(&root,"spl7",source);let new=expand(&root,"spl8",source);
        assert!(!new.contains("let mut out="),"non-direct pattern unexpectedly rewritten");
        assert_eq!(new.replace(".s8",".s7"),old);
    }
}
