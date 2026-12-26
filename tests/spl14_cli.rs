mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){fs::write(r.join(n),s).unwrap();}
#[test] fn text_gated_and_long(){
 let r=fresh_dir("spl14-long");
 let src="module app\nmain args input = text.concat text.from_bool text.is_blank_ascii input text.trim_ascii input\n";
 put(&r,"app.s14",src);put(&r,"app.s11",src);
 assert_eq!(spl(&r,&["--dialect","spl11","check","app.s11"]).status,Some(1));
 assert_eq!(spl(&r,&["--dialect","spl14","check","app.s14"]).status,Some(0));
 let c=spl(&r,&["--dialect","spl14","compile","app.s14"]);assert_eq!(c.status,Some(0),"{c:?}");
 let text=" ".repeat(65537);put(&r,"long.txt",&text);
 let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--input","long.txt"]));assert_eq!(n.status,Some(0));assert_eq!(n.stdout,"true\n");
}
#[test] fn suffix_empty_unicode_and_trap_order(){
 let r=fresh_dir("spl14-suffix");put(&r,"app.s14","module app\nmain = [text.ends \"Ω🙂\" \"🙂\" text.ends \"\" \"\" not text.ends \"é\" \"é\" not text.ends \"a\" \"aa\"]\n");
 let c=spl(&r,&["--dialect","spl14","compile","app.s14"]);assert_eq!(c.status,Some(0),"{c:?}");
 let n=run(Command::new(r.join("build/app.exe")).current_dir(&r));assert_eq!(n.stdout,"[true, true, true, true]\n");
 put(&r,"trap.s14","module app\nmain = text.ends text.from_i64 / 1 0 text.from_i64 + 9223372036854775807 1\n");
 let c=spl(&r,&["--dialect","spl14","compile","trap.s14","-o","build/trap.exe"]);assert_eq!(c.status,Some(0),"{c:?}");
 let n=run(Command::new(r.join("build/trap.exe")).current_dir(&r));assert_eq!(n.status,Some(101));assert!(n.stderr.contains("div-by-zero] at trap.s14:2:"),"{n:?}");
}
#[test] fn project_manifest_v14_exact(){
 let r=fresh_dir("spl14-manifest");put(&r,"app.s14","module app\nmain = text.trim_ascii \"  Ω  \"\n");put(&r,"expected.txt","Ω\n");
 let s="spl-project 1\ndialect spl14\nentry app.s14\noutput build/app.exe\ntest sample\nstdout expected.txt\nend\n";put(&r,"spl.project",s);
 let t=spl(&r,&["project","test"]);assert_eq!(t.status,Some(0),"{t:?}");
 put(&r,"spl.project",&s.replace("dialect spl14","dialect spl11"));assert_eq!(spl(&r,&["project","check"]).status,Some(1));
}

