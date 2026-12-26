mod common;
use common::{fresh_dir,spl};
use std::{fs,path::Path};
fn put(r:&Path,n:&str,s:&str){fs::write(r.join(n),s).unwrap()}
fn manifest(args:&[String])->String{
 let mut m="spl-project 1\ndialect spl20\nentry app.s20\noutput build/app.exe\ntest transport\n".to_owned();
 for a in args{m.push_str("arg ");m.push_str(a);m.push('\n');}
 m.push_str("stdout expected.txt\nend\n");m
}
#[cfg(windows)]
#[test]fn platform_transport_exact_not_utf8_cap(){
 let r=fresh_dir("win-transport");put(&r,"app.s20","module app\nmain args = len args\n");
 // 10 * 4000 UTF8 bytes exceeds the Windows UTF16 command line with ASCII, not emoji.
 let ascii=vec!["a".repeat(4000);10];put(&r,"expected.txt","10\n");put(&r,"spl.project",&manifest(&ascii));
 let t=spl(&r,&["project","test"]);assert_ne!(t.status,Some(0));assert!(t.stderr.contains("Windows")&&t.stderr.contains("32767"),"{t:?}");
 assert!(!r.join("build/app.exe").exists());if r.join("build").exists(){assert!(fs::read_dir(r.join("build")).unwrap().next().is_none());}
 let unicode=vec!["\u{1f642}".repeat(1000);10];put(&r,"spl.project",&manifest(&unicode));let t=spl(&r,&["project","test"]);assert_eq!(t.status,Some(0),"{t:?}");
 let valid=vec!["a".repeat(4000);8];put(&r,"expected.txt","8\n");put(&r,"spl.project",&manifest(&valid));let t=spl(&r,&["project","test"]);assert_eq!(t.status,Some(0),"{t:?}");
 // Quotes and backslashes amplify commandline length despite smaller UTF8 payload.
 let quotes=vec!["\\\"".repeat(2000);8];put(&r,"expected.txt","8\n");put(&r,"spl.project",&manifest(&quotes));let t=spl(&r,&["project","test"]);assert_ne!(t.status,Some(0));assert!(t.stderr.contains("32767"),"{t:?}");
}
