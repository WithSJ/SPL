mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn compile(r:&Path,entry:&str,dialect:&str,output:&str){let c=spl(r,&["--dialect",dialect,"compile",entry,"-o",output]);assert_eq!(c.status,Some(0),"{c:?}")}
fn native(r:&Path,exe:&str)->common::Ran{run(Command::new(r.join(exe)).current_dir(r))}
#[test]fn compact_and_canonical_module_parity(){
 let r=fresh_dir("spl21-parity");
 put(&r,"lib.s20","module lib\nrecord Item label text n i64\nexport record Item\nexport make text i64 -> Item\nexport name Item -> text\nexport read [f64] -> res f64\nmake label n = Item.new label n\nname x = Item.label x\nread xs = float.sum xs\n");
 put(&r,"main.s20","module app\nimport m lib.s20\nmain = text.concat m.name m.make \"x#= \" 1 res.match m.read [float.from_i64 2 float.from_i64 3] float.to_text it \"bad\"\n");
 put(&r,"lib.s21","module lib\npub record Item label text n int\npub make label text n int -> Item = Item.new label n\npub name x Item -> text = Item.label x\npub read xs [float] -> res float = float.sum xs\n");
 put(&r,"main.s21","module app\nimport m lib\nmain = text.concat m.name m.make \"x#= \" 1 res.match m.read [float.from_i64 2 float.from_i64 3] float.to_text it \"bad\"\n");
 compile(&r,"main.s20","spl20","build/a.exe");compile(&r,"main.s21","spl21","build/b.exe");
 assert_eq!(native(&r,"build/a.exe").stdout,"x#= 5\n");assert_eq!(native(&r,"build/b.exe").stdout,native(&r,"build/a.exe").stdout);
 assert_eq!(spl(&r,&["--dialect","spl21","check","main.s21"]).stdout,spl(&r,&["--dialect","spl20","check","main.s20"]).stdout);
 let deps=spl(&r,&["--dialect","spl21","deps","main.s21"]);assert!(deps.stdout.contains("lib.s21"),"{deps:?}");
}
#[test]fn inline_trap_exact_source_and_literal(){
 let r=fresh_dir("spl21-trap");
 let line="  pub calculate x int -> int = / x 0";
 put(&r,"app.s21",&format!("module app\n{line}\nmain = calculate 1\n"));
 compile(&r,"app.s21","spl21","build/a.exe");let n=native(&r,"build/a.exe");assert_eq!(n.status,Some(101));
 let col=line.find('/').unwrap()+1;assert_eq!(n.stderr,format!("trap[div-by-zero] at app.s21:2:{col}\n"));
 put(&r,"lit.s21","module app\npub data -> text = \"literal # = pub int float\"\nmain = data\n");
 compile(&r,"lit.s21","spl21","build/b.exe");assert_eq!(native(&r,"build/b.exe").stdout,"literal # = pub int float\n");
}
#[test]fn type_context_alias_and_invalid_input(){
 let r=fresh_dir("spl21-invalid");
 put(&r,"app.s21","module app\npub fn1 int int -> int = int\nmain = fn1 4\n");compile(&r,"app.s21","spl21","build/a.exe");assert_eq!(native(&r,"build/a.exe").stdout,"4\n");
 for b in ["pub f x -> int = x\nmain = 1","pub f x int -> int x = x\nmain = 1","pub f x int -> int =\nmain = 1","pub main -> int = 1","pub record int n int\nmain = 0","pub f x [opt int] -> int = 0\nmain = 0","import m ../outside\nmain = 0","import m lib.s20\nmain = 0","export f i64 -> i64\npub f x int -> int = x\nmain = 0"]{
  put(&r,"bad.s21",&format!("module bad\n{b}\n"));assert_ne!(spl(&r,&["--dialect","spl21","check","bad.s21"]).status,Some(0),"{b}");}
 put(&r,"old.s20","module app\npub f x i64 -> i64 = x\nmain = f 2\n");assert_ne!(spl(&r,&["--dialect","spl20","check","old.s20"]).status,Some(0));
 put(&r,"canonical.s21","module app\nexport f int -> float\nf x = float.from_i64 x\nmain = f 2\n");compile(&r,"canonical.s21","spl21","build/c.exe");assert_eq!(native(&r,"build/c.exe").stdout,"2\n");
}
#[test]fn project_manifest_compact_and_mixed_public_definitions(){
 let r=fresh_dir("spl21-manifest");
 put(&r,"app.s21","module app\nhelper x = + x 1\npub f x int -> int = helper x\nmain = f 4\n");put(&r,"expected.txt","5\n");put(&r,"spl.project","spl-project 1\ndialect spl21\nentry app.s21\noutput build/app.exe\ntest sample\nstdout expected.txt\nend\n");assert_eq!(spl(&r,&["project","test"]).status,Some(0));
}

#[test]fn ordinary_pub_identifier_not_stolen(){
 let r=fresh_dir("spl21-pub-ident");
 put(&r,"app.s21","module app\npub record = record\nmain = pub 9\n");compile(&r,"app.s21","spl21","build/pub.exe");assert_eq!(native(&r,"build/pub.exe").stdout,"9\n");
}
