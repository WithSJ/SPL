//! Native V11 explicit host input/output fixtures. All files are synthetic and
//! test-local; no arbitrary filesystem operation exists in the SPL language.
mod common;
use common::{fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};
fn put(root:&Path,name:&str,bytes:impl AsRef<[u8]>){let p=root.join(name);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,bytes).unwrap()}
fn build(root:&Path,body:&str){put(root,"main.s11",format!("module app\n{body}\n"));let c=spl(root,&["--dialect","spl11","compile","main.s11"]);assert_eq!(c.status,Some(0),"{}",c.stderr)}
fn native(root:&Path,args:&[&str])->common::Ran{run(Command::new(root.join("build/app.exe")).current_dir(root).args(args))}
fn check_reject(root:&Path,body:&str){put(root,"bad.s11",format!("module app\n{body}\n"));let c=spl(root,&["--dialect","spl11","check","bad.s11"]);assert_eq!(c.status,Some(1),"{c:?}")}
#[test]
fn arity_zero_one_and_literal_argv(){
 let root=fresh_dir("spl11-args");build(&root,"main = 42");let n=native(&root,&[]);assert_eq!(n.status,Some(0));assert_eq!(n.stdout,"42\n");assert_eq!(native(&root,&["--","x"]).status,Some(2));assert_eq!(native(&root,&["--output","x.txt"]).status,Some(2));assert!(!root.join("x.txt").exists());
 build(&root,"main args = text.join args \",\"");let n=native(&root,&["--","--input","नमस्ते"]);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(n.stdout,"--input,नमस्ते\n");assert_eq!(native(&root,&[]).stdout,"\n");assert_eq!(native(&root,&["unlabelled"]).status,Some(2));assert_eq!(native(&root,&["--input","missing.txt"]).status,Some(2));
}
#[test]
fn real_synthetic_filter_application_read_write_stdout_and_no_overwrite(){
 let root=fresh_dir("spl11-app");put(&root,"input.log","INFO start\nERROR disk\nDEBUG ok\nERROR backup\n");
 build(&root,"main args input = text.join keep text.split input \"\\n\" text.contains it at args 0 \"\\n\"");
 let n=native(&root,&["--input","input.log","--","ERROR"]);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(n.stdout,"ERROR disk\nERROR backup\n");
 let n=native(&root,&["--input","input.log","--output","filtered.txt","--","ERROR"]);assert_eq!(n.status,Some(0),"{}",n.stderr);assert!(n.stdout.is_empty());assert_eq!(fs::read(root.join("filtered.txt")).unwrap(),b"ERROR disk\nERROR backup");
 let n=native(&root,&["--input","input.log","--output","filtered.txt","--","INFO"]);assert_eq!(n.status,Some(3));assert_eq!(fs::read(root.join("filtered.txt")).unwrap(),b"ERROR disk\nERROR backup");
 assert_eq!(native(&root,&["--","ERROR"]).status,Some(2));assert_eq!(native(&root,&["--input","input.log","--input","input.log","--","ERROR"]).status,Some(2));
}
#[test]
fn utf8_and_file_size_caps_and_bom_data_preserved(){
 let root=fresh_dir("spl11-input-cap");build(&root,"main args input = input");
 put(&root,"unicode.txt",b"\xef\xbb\xbfhello\0\xf0\x9f\x99\x82");let n=native(&root,&["--input","unicode.txt","--output","copy.txt"]);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(fs::read(root.join("copy.txt")).unwrap(),fs::read(root.join("unicode.txt")).unwrap());
 put(&root,"invalid.txt",[0xff]);assert_eq!(native(&root,&["--input","invalid.txt","--output","invalid-out.txt"]).status,Some(3));assert!(!root.join("invalid-out.txt").exists());
 put(&root,"limit.txt",vec![b'x';1048576]);let n=native(&root,&["--input","limit.txt","--output","limit-out.txt"]);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(fs::metadata(root.join("limit-out.txt")).unwrap().len(),1048576);
 put(&root,"oversize.txt",vec![b'x';1048577]);assert_eq!(native(&root,&["--input","oversize.txt","--output","too-large.txt"]).status,Some(3));assert!(!root.join("too-large.txt").exists());
 let n=native(&root,&["--input","unicode.txt","--output","unicode.txt"]);assert_eq!(n.status,Some(3));assert_eq!(fs::read(root.join("unicode.txt")).unwrap(),b"\xef\xbb\xbfhello\0\xf0\x9f\x99\x82");
}
#[test]
fn path_policy_traversal_reparse_device_and_absolute_rejected(){
 let root=fresh_dir("spl11-paths");put(&root,"safe.txt","safe");build(&root,"main args input = input");
 for path in ["../outside.txt","C:\\outside.txt","\\\\server\\file.txt","safe.txt:stream","CON","nul.txt",".hidden","trailing.","a//b","dir/../safe.txt"]{assert_eq!(native(&root,&["--input",path]).status,Some(2),"input {path}")}
 for path in ["../out.txt","C:\\out.txt","safe.txt:stream","COM1.txt",".hidden","trailing."]{assert_eq!(native(&root,&["--input","safe.txt","--output",path]).status,Some(2),"output {path}")}
 #[cfg(windows)] {
  let outside=root.join("outside");fs::create_dir(&outside).unwrap();put(&root,"outside/data.txt","outside");
  let junction=root.join("junction");
  let c=Command::new("cmd.exe").args(["/d","/c","mklink","/J"]).arg(&junction).arg(&outside).output().unwrap();
  if c.status.success(){assert_eq!(native(&root,&["--input","junction/data.txt"]).status,Some(2));assert_eq!(native(&root,&["--input","safe.txt","--output","junction/new.txt"]).status,Some(2));assert!(!outside.join("new.txt").exists());}
  else{eprintln!("junction fixture unavailable: {}",String::from_utf8_lossy(&c.stderr));}
 }
}
#[test]
fn no_output_creation_on_trap_oversize_or_bad_arguments(){
 let root=fresh_dir("spl11-no-write");put(&root,"safe.txt","safe");
 build(&root,"main args input = text.from_i64 / 1 0");let n=native(&root,&["--input","safe.txt","--output","trap.txt"]);assert_eq!(n.status,Some(101));assert!(!root.join("trap.txt").exists());
 build(&root,"main args input = loop.while 21 \"x\" < text.bytes acc 2097152 text.concat acc acc");let n=native(&root,&["--input","safe.txt","--output","oversize.txt"]);assert_eq!(n.status,Some(3));assert!(!root.join("oversize.txt").exists());
 build(&root,"main args = text.join args \"\"");let mut args=vec!["--"];args.extend(std::iter::repeat_n("x",65));assert_eq!(native(&root,&args).status,Some(2));let long="x".repeat(4097);assert_eq!(native(&root,&["--",&long]).status,Some(2));
}
#[test]
fn host_main_types_and_legacy_isolation(){
 let root=fresh_dir("spl11-main-type");check_reject(&root,"main a b c = 1");check_reject(&root,"main args = + args 1");check_reject(&root,"main args input = + input 1");
 put(&root,"legacy.s10","module app\nmain args = len args\n");let c=spl(&root,&["--dialect","spl10","check","legacy.s10"]);assert_eq!(c.status,Some(1));
 build(&root,"main args input = 1");put(&root,"safe.txt","unused");let n=native(&root,&["--input","safe.txt"]);assert_eq!(n.status,Some(0));assert_eq!(n.stdout,"1\n");
}
