//! SPL23 text: code points, UTF-8 bytes and ordering.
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
#[test]fn code_points(){
    let r=fresh_dir("t23-codes");
    assert_eq!(out(&r,"main = text.from_codes [72 105 32 9731 128512]"),"Hi \u{2603}\u{1F600}\n");
    assert_eq!(out(&r,"main = text.concat text.from_code 65 text.from_code 2325"),"A\u{915}\n");
    assert_eq!(out(&r,"main = text.codes \"a\u{e9}\u{2603}\""),"[97, 233, 9731]\n");
    assert_eq!(out(&r,"main = text.from_codes []"),"\n");
    traps(&r,"main = text.from_code 55296","domain");
    traps(&r,"main = text.from_code 1114112","domain");
    traps(&r,"main = text.from_codes [65 -1]","domain");
}
#[test]fn utf8_bytes(){
    let r=fresh_dir("t23-bytes");
    assert_eq!(out(&r,"main = text.to_bytes \"a\u{e9}\""),"[97, 195, 169]\n");
    assert_eq!(out(&r,"main = res.match text.from_bytes [104 105 226 152 131] it \"bad\""),"hi\u{2603}\n");
    // Invalid UTF-8 and values outside 0..255 are error.invalid_text (code 4).
    assert_eq!(out(&r,"main = [res.match text.from_bytes [255] 0 error.code it res.match text.from_bytes [300] 0 error.code it]"),"[4, 4]\n");
}
#[test]fn ordering(){
    let r=fresh_dir("t23-cmp");
    assert_eq!(out(&r,"main = [text.cmp \"a\" \"b\" text.cmp \"b\" \"a\" text.cmp \"x\" \"x\" text.cmp \"Z\" \"a\" text.cmp \"ab\" \"a\" text.cmp \"\" \"a\"]"),"[-1, 1, 0, -1, 1, -1]\n");
    // The smallest of three names, a small use of text.cmp.
    assert_eq!(out(&r,"low a b = if < text.cmp a b 0 a b\nmain = low low \"pear\" \"apple\" \"fig\""),"apple\n");
}
#[test]fn older_dialects_are_unchanged(){
    let r=fresh_dir("t23-gates");
    put(&r,"old.s22","module app\nmain = text.from_code 65\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
