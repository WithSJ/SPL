mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path,body:&str){put(r,"app.s16",&format!("module app\n{body}\n"));let c=spl(r,&["--dialect","spl16","compile","app.s16"]);assert_eq!(c.status,Some(0),"{c:?}")}
fn native(r:&Path)->common::Ran{run(Command::new(r.join("build/app.exe")).current_dir(r))}
#[test]fn owned_copied_immutable_record_fields(){
 let r=fresh_dir("spl16-immutable");
 build(&r,"record Item name text score i64 ready bool\nrenamed x = Item.with_name x \"new\"\ncompare x = text.concat Item.name x Item.name renamed x\nmain = compare Item.new \"old\" 4 true");
 assert_eq!(native(&r).stdout,"oldnew\n");
 build(&r,"record Item name text score i64 ready bool\nmain = Item.with_name Item.new \"Ω\" 4 true \"नमस्ते\"");
 assert_eq!(native(&r).stdout,format!("app.Item {{ name: {:?}, score: 4, ready: true }}\n","\u{0928}\u{092e}\u{0938}\u{094d}\u{0924}\u{0947}"));
}
#[test]fn repeated_owned_adt_vector_and_readonly_borrow(){
 let r=fresh_dir("spl16-adt");
 build(&r,"record Item name text score i64\nfirst xs = vec.find xs text.starts Item.name it \"a\"\nreuse x = text.concat opt.match x Item.name it \"\" opt.match x Item.name it \"\"\nmain = reuse first [Item.new \"ab\" 1 Item.new \"b\" 2]");
 assert_eq!(native(&r).stdout,"abab\n");
 build(&r,"record Item name text score i64\nmain = text.join res.match vec.slice [Item.new \"a\" 1 Item.new \"b\" 2] 0 2 map it Item.name it [] \"|\"");
 assert_eq!(native(&r).stdout,"a|b\n");
}
#[test]fn opaque_across_module_and_legacy_rejection(){
 let r=fresh_dir("spl16-opaque");
 put(&r,"lib.s16","module lib\nrecord Label name text ok bool\nexport record Label\nexport make text -> Label\nexport name Label -> text\nmake n = Label.new n true\nname x = Label.name x\n");
 build(&r,"import m lib.s16\nmain = m.name m.make \"opaque\"");assert_eq!(native(&r).stdout,"opaque\n");
 put(&r,"bad.s16","module bad\nimport m lib.s16\nmain = m.Label.new \"x\" true\n");assert_eq!(spl(&r,&["--dialect","spl16","check","bad.s16"]).status,Some(1));
 put(&r,"old.s15","module old\nrecord Label name text\nmain = Label.new \"x\"\n");assert_eq!(spl(&r,&["--dialect","spl15","check","old.s15"]).status,Some(1));
 for body in ["record X both opt\nmain = 1","record X items [i64]\nmain = 1","record X child X\nmain = 1","record X name text\nmain = X.new 1"]{put(&r,"bad.s16",&format!("module bad\n{body}\n"));assert_eq!(spl(&r,&["--dialect","spl16","check","bad.s16"]).status,Some(1),"{body}");}
}
#[test]fn project_manifest_and_operand_order(){
 let r=fresh_dir("spl16-trap");build(&r,"record Item label text value i64\nmain = Item.with_label Item.new \"x\" / 1 0 text.from_i64 + 9223372036854775807 1");
 let n=native(&r);assert_eq!(n.status,Some(101));assert!(n.stderr.contains("div-by-zero]"),"{n:?}");
 put(&r,"app.s16","module app\nrecord Item label text\nmain = Item.label Item.new \"data\"\n");put(&r,"expected.txt","data\n");put(&r,"spl.project","spl-project 1\ndialect spl16\nentry app.s16\noutput build/new.exe\ntest sample\nstdout expected.txt\nend\n");
 assert_eq!(spl(&r,&["project","test"]).status,Some(0));
}
