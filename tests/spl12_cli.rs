mod common;
use common::{fresh_dir,spl};
use std::{fs,path::Path};
fn put(root:&Path,name:&str,data:&str){let p=root.join(name);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,data).unwrap();}
const HEAD:&str="spl-project 1\ndialect spl11\nentry src/main.s11\noutput build/app.exe\n";
fn setup(name:&str)->std::path::PathBuf{
 let r=fresh_dir(name);put(&r,"src/main.s11","module app\nmain args = text.join args \" | \"\n");put(&r,"fixtures/expected.txt","--input | hello world\n");r
}
#[test] fn project_build_and_test(){
 let r=setup("project");
 put(&r,"spl.project",&format!("{HEAD}test smoke\narg --input\narg hello world\nstdout fixtures/expected.txt\nend\n"));
 assert_eq!(spl(&r,&["project","check"]).status,Some(0));
 assert_eq!(spl(&r,&["project","deps"]).status,Some(0));
 assert_eq!(spl(&r,&["project","build"]).status,Some(0));
 let t=spl(&r,&["project","test"]);assert_eq!(t.status,Some(0),"{t:?}");assert!(t.stdout.contains("smoke"));assert!(r.join("build/app.exe").is_file());
}
#[test] fn invalid_manifest_fixtures_prebuild(){
 let r=setup("bad-project");
 for s in [format!("{HEAD}test a\nstdout ../outside.txt\nend\n"),format!("{HEAD}test a\nstdout fixtures/missing.txt\nend\n"),format!("{HEAD}test a\nstdout build/app.exe\nend\n"),format!("{HEAD}output build/other.exe\n")]{
  put(&r,"spl.project",&s);assert_ne!(spl(&r,&["project","test"]).status,Some(0));assert!(!r.join("build/app.exe").exists());
 }
}
#[test] fn mismatch_and_explicit_manifest(){
 let r=setup("mismatch");
 put(&r,"other.project",&format!("{HEAD}test bad\narg nope\nstdout fixtures/expected.txt\nend\n"));
 let t=spl(&r,&["project","test","other.project"]);assert_ne!(t.status,Some(0));assert!(t.stderr.contains("bad"),"{t:?}");
}
