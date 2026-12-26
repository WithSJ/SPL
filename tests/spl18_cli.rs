mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path,b:&str){put(r,"app.s18",&format!("module app\n{b}\n"));let c=spl(r,&["--dialect","spl18","compile","app.s18"]);assert_eq!(c.status,Some(0),"{c:?}")}
fn native(r:&Path)->common::Ran{run(Command::new(r.join("build/app.exe")).current_dir(r))}
#[test]fn direct_and_nested_borrowed_text_escapes(){
 let r=fresh_dir("spl18-owned");
 build(&r,"identity s = s\nmeasure s = text.len s\nrepeat s = fold [1 2 3] \"\" text.concat acc s\nwrap s = text.concat identity s repeat s\nmain = wrap \"ab\"");
 assert_eq!(native(&r).stdout,"abababab\n");
 build(&r,"record Item label text\nwrap s = opt.some Item.new s\nshow x = opt.match x Item.label it \"\"\nmain = text.concat show wrap \"a\" show wrap \"b\"");
 assert_eq!(native(&r).stdout,"ab\n");
}
#[test]fn borrowed_iterators_and_computed_text_args(){
 let r=fresh_dir("spl18-iter");
 build(&r,"record Entry name text\nmatch_text a b = text.contains a b\nrun needle = map keep [Entry.new \"alpha\" Entry.new \"beta\" Entry.new \"alphabet\"] match_text Entry.name it needle Entry.name it\nmain = text.join run text.concat \"al\" \"pha\" \"|\"");
 assert_eq!(native(&r).stdout,"alpha|alphabet\n");
}
#[test]fn public_signature_and_trap_order(){
 let r=fresh_dir("spl18-order");
 let source="module app\nuse_text a b = text.eq a b\nmain = use_text text.from_i64 / 1 0 text.from_i64 + 9223372036854775807 1\n";
 put(&r,"app.s18",source);let e=spl(&r,&["--dialect","spl18","expand","app.s18"]);assert_eq!(e.status,Some(0));assert!(e.stdout.contains("pub fn f_")&&e.stdout.contains(":String")&&e.stdout.contains(":&str"));
 let c=spl(&r,&["--dialect","spl18","compile","app.s18"]);assert_eq!(c.status,Some(0),"{c:?}");let n=native(&r);assert_eq!(n.status,Some(101));assert!(n.stderr.contains("div-by-zero]"),"{n:?}");
}
#[test]fn project_manifest_and_legacy_mode(){
 let r=fresh_dir("spl18-project");let s="module app\ncopy s = s\nmain = copy \"text\"\n";put(&r,"app.s18",s);put(&r,"app.s17",s);put(&r,"expected.txt","text\n");
 put(&r,"spl.project","spl-project 1\ndialect spl18\nentry app.s18\noutput build/app.exe\ntest case\nstdout expected.txt\nend\n");assert_eq!(spl(&r,&["project","test"]).status,Some(0));let e=spl(&r,&["--dialect","spl17","expand","app.s17"]);assert_eq!(e.status,Some(0));assert!(!e.stdout.contains("fn b_f_"));
}
