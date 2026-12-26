mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){fs::write(r.join(n),s).unwrap()}
fn pair(r:&Path,file:&str)->(common::Ran,common::Ran){
 let a=spl(r,&["--dialect","spl20","compile",file,"-o","build/old.exe"]);assert_eq!(a.status,Some(0),"{a:?}");let b=spl(r,&["--refine","--dialect","spl20","compile",file,"-o","build/refined.exe"]);assert_eq!(b.status,Some(0),"{b:?}");
 (run(Command::new(r.join("build/old.exe")).current_dir(r)),run(Command::new(r.join("build/refined.exe")).current_dir(r)))
}
#[test]fn count_keep_noncopy_and_empty(){
 let r=fresh_dir("refine-b-count");put(&r,"app.s20","module app\nrecord Item label text\nmain = [len keep [Item.new \"abc\" Item.new \"bad\" Item.new \"axy\"] text.starts Item.label it \"a\" len keep [1 2 3] > it 1 len keep [1 2] false]\n");
 let (a,b)=pair(&r,"app.s20");assert_eq!(a,b);assert_eq!(b.stdout,"[2, 2, 0]\n");
}
#[test]fn predicate_and_eager_producer_traps(){
 let r=fresh_dir("refine-b-traps");
 for body in ["main = len keep [1 0] or == it 1 == / 1 it 1","main = len keep map [1 0] / 1 it false"]{
  put(&r,"app.s20",&format!("module app\n{body}\n"));let (a,b)=pair(&r,"app.s20");assert_eq!(a,b);assert_eq!(b.status,Some(101));assert!(b.stderr.contains("div-by-zero]"));
 }
}
