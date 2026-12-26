mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn pair(r:&Path,d:&str,file:&str)->(common::Ran,common::Ran){
 let a=spl(r,&["--dialect",d,"compile",file,"-o","build/old.exe"]);assert_eq!(a.status,Some(0),"{a:?}");
 let b=spl(r,&["--refine","--dialect",d,"compile",file,"-o","build/refined.exe"]);assert_eq!(b.status,Some(0),"{b:?}");
 (run(Command::new(r.join("build/old.exe")).current_dir(r)),run(Command::new(r.join("build/refined.exe")).current_dir(r)))
}
#[test] fn immutable_record_helper_borrow_and_owned_escapes(){
 let r=fresh_dir("refine-a-record");
 put(&r,"app.s20","module app\nrecord Item label text n i64\nidentity p = p\nlabel p = Item.label p\nupdate p = Item.with_label p text.concat label p \"!\"\nf p needle = if text.starts label p needle text.concat label identity p label update p \"none\"\nmain = text.join map [Item.new \"a\" 1 Item.new \"b\" 2] f it \"a\" \"|\"\n");
 let (a,b)=pair(&r,"spl20","app.s20");assert_eq!(a,b);assert_eq!(b.stdout,"aa!|none\n");
 let old=spl(&r,&["--dialect","spl20","expand","app.s20"]);let new=spl(&r,&["--refine","--dialect","spl20","expand","app.s20"]);
 assert_eq!(old.status,Some(0));assert_eq!(new.status,Some(0));
 assert!(old.stdout.contains("v_0:R_0"));assert!(new.stdout.contains("v_0:&R_0")&&new.stdout.contains("pub fn")&&new.stdout.contains("v_0:R_0"),"{:?}",new.stderr);
}
#[test] fn exact_trap_order_and_compact_mode(){
 let r=fresh_dir("refine-a-trap");
 put(&r,"app.s21","module app\npub record Item label text n int\npub check p Item needle text -> bool = text.eq Item.label p needle\nmain = check Item.new \"x\" / 1 0 text.from_i64 + 9223372036854775807 1\n");
 let (a,b)=pair(&r,"spl21","app.s21");assert_eq!(a,b);assert_eq!(b.status,Some(101));assert!(b.stderr.contains("div-by-zero]"));
}
#[test] fn actual_project_gate_and_unsupported_modes(){
 let r=fresh_dir("refine-a-project");
 put(&r,"app.s20","module app\nrecord Item label text\nread p = Item.label p\nmain = read Item.new \"hello\"\n");put(&r,"expected.txt","hello\n");
 put(&r,"spl.project","spl-project 1\ndialect spl20\nentry app.s20\noutput build/app.exe\ntest sample\nstdout expected.txt\nend\n");assert_eq!(spl(&r,&["--refine","project","test"]).status,Some(0));
 assert_ne!(spl(&r,&["--refine","--dialect","spl19","--version"]).status,Some(0));
}
