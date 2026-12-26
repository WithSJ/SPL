//! SPL6 native flat-vector, ownership, growth-limit and early-exit regressions.
mod common;
use common::{fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};
fn put(root:&Path,file:&str,text:&str){let p=root.join(file);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,text).unwrap()}
fn cmd(root:&Path,verb:&str,file:&str)->common::Ran{spl(root,&["--dialect","spl6",verb,file])}
fn native(root:&Path,body:&str)->common::Ran{
    put(root,"main.s6",&format!("module app\n{body}\n"));let c=cmd(root,"compile","main.s6");assert_eq!(c.status,Some(0),"{}",c.stderr);run(&mut Command::new(root.join("build/app.exe")))
}
fn output(root:&Path,body:&str,expected:&str){let n=native(root,body);assert_eq!(n.status,Some(0),"{}",n.stderr);assert_eq!(n.stdout,expected);assert!(n.stderr.is_empty())}
fn reject(root:&Path,body:&str){put(root,"main.s6",&format!("module app\n{body}\n"));let c=cmd(root,"check","main.s6");assert_eq!(c.status,Some(1),"{c:?}")}
#[test]
fn owned_text_vectors_and_existing_collection_operations(){
    let root=fresh_dir("spl6-text-vectors");
    output(&root,r#"main = map ["ab" "cd"] text.concat it it"#,"[\"abab\", \"cdcd\"]\n");
    output(&root,r#"main = sum map ["a" "🙂"] text.len it"#,"2\n");
    output(&root,r#"main = fold ["a" "b"] "" text.concat acc it"#,"ab\n");
    output(&root,"f xs = text.concat at xs 0 at put xs 0 \"x\" 0\nmain = f [\"a\" \"b\"]","ax\n");
    output(&root,r#"main = all ["ab" "ac"] text.starts it "a""#,"true\n");
    output(&root,r#"main = try.at ["a" "b"] 1"#,"Ok(\"b\")\n");
}
#[test]
fn split_join_preserve_empty_fields_and_unicode_scalars(){
    let root=fresh_dir("spl6-text-split");
    output(&root,r#"main = text.join keep text.split "a,,b," "," not text.eq it "" "::""#,"a::b\n");
    output(&root,r#"main = text.split "é🙂" """#,"[\"é\", \"🙂\"]\n");
    output(&root,r#"main = text.split "" """#,"[]\n");
    output(&root,r#"main = text.split "a,,b," ",""#,"[\"a\", \"\", \"b\", \"\"]\n");
    output(&root,r#"main = text.join [] ",""#,"\n");
}
#[test]
fn generic_nominal_record_vectors_and_public_interfaces(){
    let root=fresh_dir("spl6-record-vectors");
    output(&root,"record P x i64\nmain = map [P.new 1 P.new 2] P.x it","[1, 2]\n");
    output(&root,"record P x i64\nmain = vec.find [P.new 1 P.new 3] > P.x it 1","Some(app.P { x: 3 })\n");
    put(&root,"lib.s6","module lib\nrecord Item x i64\nexport record Item\nexport items -> [Item]\nexport score Item -> i64\nitems = [Item.new 1 Item.new 5]\nscore v = Item.x v\n");
    let body="import m lib.s6\nexport pick [m.Item] -> opt m.Item\npick xs = vec.find xs > m.score it 1\nmain = pick m.items";
    output(&root,body,"Some(lib.Item { x: 5 })\n");
    let c=cmd(&root,"check","main.s6");assert_eq!(c.status,Some(0));assert!(c.stdout.contains("app.pick: ([lib.Item]) -> opt lib.Item"));
}
#[test]
fn find_and_find_index_short_circuit_later_predicates(){
    let root=fresh_dir("spl6-early-search");
    output(&root,"main = vec.find [1 0] or == it 1 == / 1 it 1","Some(1)\n");
    output(&root,"main = vec.find_index [1 0] or == it 1 == / 1 it 1","Some(0)\n");
    output(&root,"main = vec.find_index [3 4 5] > it 3","Some(1)\n");
    output(&root,"main = vec.find [] > it 1","None\n");
    output(&root,r#"main = vec.find ["ab" "b"] text.starts it "b""#,"Some(\"b\")\n");
    let n=native(&root,"main = vec.find [0 1] or == it 1 == / 1 it 1");assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[div-by-zero]"));
}
#[test]
fn vector_growth_is_immutable_and_bounded(){
    let root=fresh_dir("spl6-vector-growth");
    output(&root,r#"main = vec.repeat "x" 3"#,"[\"x\", \"x\", \"x\"]\n");
    output(&root,r#"main = text.join vec.concat vec.push ["a"] "b" ["c"] "-""#,"a-b-c\n");
    output(&root,"main = len vec.repeat 0 65536","65536\n");
    for body in ["main = vec.repeat 0 -1","main = vec.repeat 0 65537","main = vec.push vec.repeat 0 65536 1","main = vec.concat vec.repeat 0 65536 [1]"]{
        let n=native(&root,body);assert_eq!(n.status,Some(101),"{body}: {n:?}");assert!(n.stderr.contains("trap[limit]"),"{body}: {}",n.stderr);
    }
    let n=native(&root,r#"main = text.split text.concat text.join vec.repeat "x" 65536 "" "x" """#);assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[limit]"));
}
#[test]
fn invalid_nested_or_mixed_vectors_and_legacy_isolation(){
    let root=fresh_dir("spl6-vector-invalid");
    for body in [r#"main = ["x" 1]"#, "main = [[1]]","main = [opt.some 1]","main = opt.some [1]",r#"main = sum ["x"]"#, "main = vec.find [1] it", "record A x i64\nrecord B x i64\nmain = [A.new 1 B.new 1]", "record vec x i64\nmain = 0"]{reject(&root,body)}
    put(&root,"old.s5","module app\nmain = [\"x\"]\n");assert_eq!(spl(&root,&["--dialect","spl5","check","old.s5"]).status,Some(1));
    put(&root,"old.s5","module app\nmain = vec.find [1] true\n");assert_eq!(spl(&root,&["--dialect","spl5","check","old.s5"]).status,Some(1));
}
