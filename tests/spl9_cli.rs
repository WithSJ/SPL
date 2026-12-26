//! Conventional lexical parameter shadowing and explicit self-qualified calls.
mod common;
use common::{fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};
fn put(root:&Path,file:&str,text:&str){let p=root.join(file);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,text).unwrap()}
fn cmd(root:&Path,verb:&str,file:&str)->common::Ran{spl(root,&["--dialect","spl9",verb,file])}
fn native(root:&Path,body:&str)->common::Ran{put(root,"main.s9",&format!("module app\n{body}\n"));let c=cmd(root,"compile","main.s9");assert_eq!(c.status,Some(0),"{}",c.stderr);run(&mut Command::new(root.join("build/app.exe")))}
fn output(root:&Path,body:&str,want:&str){let n=native(root,body);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(n.stdout,want)}
fn reject(root:&Path,body:&str){put(root,"main.s9",&format!("module app\n{body}\n"));let c=cmd(root,"check","main.s9");assert_eq!(c.status,Some(1),"{c:?}")}
#[test]
fn bare_shadow_and_explicit_self_qualified_function(){
 let root=fresh_dir("spl9-shadow-native");
 output(&root,"add x y = + x y\nf add = + add self.add 1 2\nmain = f 4","7\n");
 output(&root,"id id = id\nmain = self.id 5","5\n");
 output(&root,"f g = g\ng = 9\nmain = + f 2 self.g","11\n");
}
#[test]
fn self_forward_private_call_and_imported_shadowing(){
 let root=fresh_dir("spl9-self-forward");
 output(&root,"first x = self.later x\nlater n = + n 1\nmain = first 4","5\n");
 put(&root,"lib.s9","module lib\nexport pick i64 -> i64\nscore x = + x 2\npick score = + score self.score 1\n");
 output(&root,"import m lib.s9\nmain = m.pick 7","10\n");
}
#[test]
fn shadowing_keeps_lexical_iteration_and_state_scopes(){
 let root=fresh_dir("spl9-shadow-scopes");
 output(&root,"value x = + x 10\nf value = sum map [1 2] + value self.value it\nmain = f 3","29\n");
 output(&root,"f f = loop.while 5 0 < acc f + acc 1\nmain = self.f 3","3\n");
}
#[test]
fn ambiguous_malformed_recursive_and_namespace_spoof_reject(){
 let root=fresh_dir("spl9-shadow-invalid");
 for bad in ["f f = f 1\nmain = 0", "main = self.unknown 1", "f x = self.f x\nmain = f 1", "f x x = x\nmain = 0", "self.f x = x\nmain = 0", "import self lib.s9\nmain = 0", "record self x i64\nmain = 0"]{reject(&root,bad)}
}
#[test]
fn previous_dialect_still_rejects_parameter_collision(){
 let root=fresh_dir("spl9-legacy-shadow");
 put(&root,"old.s8","module app\nid id = id\nmain = id 1\n");let c=spl(&root,&["--dialect","spl8","check","old.s8"]);assert_eq!(c.status,Some(1));assert!(c.stderr.contains("parameter collides with a function"));
}
