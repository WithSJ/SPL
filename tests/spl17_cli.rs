mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){fs::write(r.join(n),s).unwrap()}
#[test]fn fused_count_matches_exact_unicode_and_legacy(){
 let r=fresh_dir("spl17-split");
 let body="module app\nmain = [len text.split \"\" \"\" len text.split \"\" \"|\" len text.split \"Ω🙂é\" \"\" len text.split \"|x||\" \"|\" len text.split \"aaaaa\" \"aa\"]\n";
 for (d,e) in [("spl16","s16"),("spl17","s17")]{let f=format!("app.{e}");put(&r,&f,body);let c=spl(&r,&["--dialect",d,"compile",&f]);assert_eq!(c.status,Some(0),"{c:?}");let n=run(Command::new(r.join("build/app.exe")).current_dir(&r));assert_eq!(n.stdout,"[0, 1, 4, 4, 3]\n");}
 let old=spl(&r,&["--dialect","spl16","expand","app.s16"]);let new=spl(&r,&["--dialect","spl17","expand","app.s17"]);
 let old_fn=old.stdout.lines().find(|x|x.starts_with("pub fn f_main")).unwrap();let new_fn=new.stdout.lines().find(|x|x.starts_with("pub fn f_main")).unwrap();assert!(old_fn.contains("part.to_owned()"));assert!(!new_fn.contains("part.to_owned()")&&new_fn.contains("take(SPL_VEC_LIMIT+1)"));
}
#[test]fn fused_cap_and_ltr_trap_source(){
 let r=fresh_dir("spl17-cap");put(&r,"app.s17","module app\nmain args input = len text.split input at args 0\n");
 let c=spl(&r,&["--dialect","spl17","compile","app.s17"]);assert_eq!(c.status,Some(0),"{c:?}");
 put(&r,"limit.txt",&"x".repeat(65536));put(&r,"over.txt",&"x".repeat(65537));
 let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--input","limit.txt","--",""]));assert_eq!(n.stdout,"65536\n");
 let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--input","over.txt","--",""]));assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[limit] at app.s17:2:23"),"{n:?}");
 put(&r,"trap.s17","module app\nmain = len text.split text.from_i64 / 1 0 text.from_i64 + 9223372036854775807 1\n");
 let c=spl(&r,&["--dialect","spl17","compile","trap.s17","-o","build/trap.exe"]);assert_eq!(c.status,Some(0),"{c:?}");let n=run(Command::new(r.join("build/trap.exe")).current_dir(&r));assert_eq!(n.status,Some(101));assert!(n.stderr.contains("div-by-zero]"),"{n:?}");
}
#[test]fn manifest_and_nonfused_behavior(){
 let r=fresh_dir("spl17-manifest");put(&r,"app.s17","module app\nmain = text.split \"a|b|\" \"|\"\n");put(&r,"expected.txt","[\"a\", \"b\", \"\"]\n");
 let p="spl-project 1\ndialect spl17\nentry app.s17\noutput build/app.exe\ntest literal\nstdout expected.txt\nend\n";put(&r,"spl.project",p);assert_eq!(spl(&r,&["project","test"]).status,Some(0));
}
