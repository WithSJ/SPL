mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){fs::write(r.join(n),s).unwrap()}
fn pair(r:&Path,d:&str,file:&str)->(common::Ran,common::Ran){
 let a=spl(r,&["--dialect",d,"compile",file,"-o","build/old.exe"]);assert_eq!(a.status,Some(0),"{a:?}");let b=spl(r,&["--refine","--dialect",d,"compile",file,"-o","build/refined.exe"]);assert_eq!(b.status,Some(0),"{b:?}");
 (run(Command::new(r.join("build/old.exe")).current_dir(r)),run(Command::new(r.join("build/refined.exe")).current_dir(r)))
}
#[test]fn direct_push_reads_old_state_and_preserves_original(){
 let r=fresh_dir("refine-c-state");put(&r,"app.s20","module app\ngrow seed = fold [1 2 3] seed vec.push acc + it len acc\ncompare seed = [sum seed sum grow seed]\nmain = compare [10]\n");
 let (a,b)=pair(&r,"spl20","app.s20");assert_eq!(a,b);assert_eq!(b.stdout,"[10, 22]\n");
}
#[test]fn bounded_control_and_noncopy_text(){
 let r=fresh_dir("refine-c-control");put(&r,"app.s21","module app\nmain = text.join loop.while 4 [\"x\"] < len acc 4 vec.push acc text.concat at acc 0 \"!\" \"|\"\n");
 let (a,b)=pair(&r,"spl21","app.s21");assert_eq!(a,b);assert_eq!(b.stdout,"x|x!|x!|x!\n");
}
#[test]fn cap_rhs_trap_precedence(){
 let r=fresh_dir("refine-c-cap");
 for (body,kind) in [("main = fold [1] vec.repeat 0 65536 vec.push acc / 1 0","div-by-zero"),("main = fold [1] vec.repeat 0 65536 vec.push acc it","limit")]{
 put(&r,"app.s20",&format!("module app\n{body}\n"));let (a,b)=pair(&r,"spl20","app.s20");assert_eq!(a,b);assert_eq!(b.status,Some(101));assert!(b.stderr.contains(kind),"{b:?}");}
}
