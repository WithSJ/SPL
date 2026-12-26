//! Native text CLI regression: UTF-8 scalar semantics, ownership, recovery, interfaces.
mod common;
use common::{fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};
fn put(root:&Path,file:&str,text:&str){let p=root.join(file);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,text).unwrap()}
fn cmd(root:&Path,verb:&str,file:&str)->common::Ran{spl(root,&["--dialect","spl5",verb,file])}
fn native(root:&Path,body:&str)->common::Ran{
    put(root,"main.s5",&format!("module app\n{body}\n"));let c=cmd(root,"compile","main.s5");assert_eq!(c.status,Some(0),"{}",c.stderr);run(&mut Command::new(root.join("build/app.exe")))
}
fn output(root:&Path,body:&str,expected:&str){let n=native(root,body);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(n.stdout,expected);assert!(n.stderr.is_empty())}
fn reject(root:&Path,body:&str){put(root,"main.s5",&format!("module app\n{body}\n"));let c=cmd(root,"check","main.s5");assert_eq!(c.status,Some(1),"{c:?}")}
#[test]
fn literal_escapes_unicode_and_exact_text_operations(){
    let root=fresh_dir("spl5-text-literal");
    output(&root,r#"main = text.concat "नमस्ते" " 🌌 # literal""#,"नमस्ते 🌌 # literal\n");
    output(&root,r#"main = "line\nquote\" slash\\ tab\t""#,"line\nquote\" slash\\ tab\t\n");
    output(&root,r#"main = text.eq "é" "é""#,"false\n");
    output(&root,r#"main = and text.contains "अंतरिक्ष" "रि" text.starts "abc" "ab""#,"true\n");
    output(&root,r#"main = "\"; harmless literal text; #""#,"\"; harmless literal text; #\n");
}
#[test]
fn scalar_lengths_recoverable_index_and_slice_are_unicode_safe(){
    let root=fresh_dir("spl5-text-index");
    output(&root,r#"main = {text.len "é🙂" text.bytes "é🙂"}"#,"(2, 6)\n");
    output(&root,r#"main = text.at "é🙂" 1"#,"Ok(128578)\n");
    output(&root,r#"main = text.slice "aé🙂z" 1 2"#,"Ok(\"é🙂\")\n");
    output(&root,r#"main = text.slice "é🙂" 2 0"#,"Ok(\"\")\n");
    output(&root,r#"main = text.at "é🙂" -1"#,"Err(Index)\n");
    output(&root,r#"main = text.slice "é🙂" 1 9223372036854775807"#,"Err(Index)\n");
}
#[test]
fn strict_ascii_i64_parsing_and_scalar_formatting(){
    let root=fresh_dir("spl5-text-convert");
    output(&root,r#"main = text.parse_i64 "-9223372036854775808""#,"Ok(-9223372036854775808)\n");
    output(&root,r#"main = text.parse_i64 "9223372036854775808""#,"Err(Overflow)\n");
    output(&root,r#"main = text.parse_i64 " 1""#,"Err(InvalidText)\n");
    output(&root,r#"main = text.parse_i64 "१२""#,"Err(InvalidText)\n");
    output(&root,r#"main = text.parse_i64 "+1""#,"Err(InvalidText)\n");
    output(&root,r#"main = res.match text.parse_i64 "bad" it error.code it"#,"4\n");
    output(&root,r#"main = text.concat text.from_i64 -42 text.from_bool true"#,"-42true\n");
}
#[test]
fn immutability_text_fold_and_option_result_text_values(){
    let root=fresh_dir("spl5-text-owned");
    output(&root,"dup s = text.concat s s\nmain = dup \"x\"","xx\n");
    output(&root,r#"main = fold [1 2 3] "" text.concat acc text.from_i64 it"#,"123\n");
    output(&root,r#"main = res.match text.slice "aé🙂z" 1 2 text.concat it it "bad""#,"é🙂é🙂\n");
    output(&root,"two v = text.concat opt.match v it \"\" opt.match v it \"\"\nmain = two opt.some \"ok\"","okok\n");
}
#[test]
fn explicit_text_and_result_text_public_interfaces(){
    let root=fresh_dir("spl5-text-public");
    put(&root,"lib.s5","module lib\nexport decorate text -> text\nexport prefix text i64 -> res text\ndecorate s = text.concat \"[\" text.concat s \"]\"\nprefix s n = text.slice s 0 n\n");
    let body="import m lib.s5\nexport draw res text -> text\ndraw v = res.match v m.decorate it \"error\"\nmain = draw m.prefix \"हेलो\" 2";
    output(&root,body,"[हे]\n");
    let c=cmd(&root,"check","main.s5");assert_eq!(c.status,Some(0),"{}",c.stderr);assert!(c.stdout.contains("app.draw: (res text) -> text"));
}
#[test]
fn malformed_and_unsupported_text_shapes_reject_prior_modes_unchanged(){
    let root=fresh_dir("spl5-text-invalid");
    for body in [r#"main = "\q""#,r#"main = "unclosed"#,r#"main = text.concat "x" 1"#,r#"main = ["x"]"#,r#"main = {"x" true}"#,r#"main = + "x" 1"#,"record P name text\nmain = 0","record text x i64\nmain = 0"]{reject(&root,body)}
    put(&root,"old.s4","module app\nmain = \"x\"\n");assert_eq!(spl(&root,&["--dialect","spl4","check","old.s4"]).status,Some(1));
    let n=native(&root,r#"main = text.at "a" / 1 0"#);assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[div-by-zero]"));
}
