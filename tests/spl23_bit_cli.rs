//! SPL23 bit operations on i64.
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
#[test]fn and_or_xor_not(){
    let r=fresh_dir("b23-logic");
    assert_eq!(out(&r,"main = [bit.and 12 10 bit.or 12 10 bit.xor 12 10 bit.not 0 bit.not -1 bit.and -1 255]"),"[8, 14, 6, -1, 0, 255]\n");
}
#[test]fn shifts(){
    let r=fresh_dir("b23-shift");
    assert_eq!(out(&r,"main = [bit.shl 1 10 bit.shl 1 63 bit.shl 3 62 bit.shr -16 2 bit.ushr -1 60 bit.shr 1024 10 bit.ushr 5 0]"),"[1024, -9223372036854775808, -4611686018427387904, -4, 15, 1, 5]\n");
    traps(&r,"main = bit.shl 1 64","domain");
    traps(&r,"main = bit.shr 1 -1","domain");
    traps(&r,"main = bit.ushr 1 99","domain");
}
#[test]fn bytes_from_a_word(){
    // Split a 32-bit value into bytes, low byte first, then put it back.
    let r=fresh_dir("b23-bytes");
    let lib="byte w i = bit.and bit.ushr w * 8 i 255\npack bs = fold bs 0 bit.or bit.shl acc 8 it\nbytes w = map [3 2 1 0] byte w it\n";
    assert_eq!(out(&r,&format!("{lib}main = bytes 3735928559")),"[222, 173, 190, 239]\n");
    assert_eq!(out(&r,&format!("{lib}main = pack bytes 3735928559")),"3735928559\n");
}
#[test]fn types_and_older_dialects(){
    let r=fresh_dir("b23-gates");
    rejects(&r,"main = bit.and 1.5 2","");
    rejects(&r,"main = bit.not true","");
    put(&r,"old.s20","module app\nmain = bit.and 1 2\n");
    assert_eq!(spl(&r,&["--dialect","spl20","check","old.s20"]).status,Some(1));
}
