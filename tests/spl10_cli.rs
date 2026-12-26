//! Whole-program V9/V10 parity for borrowed iteration and materialization boundaries.
mod common;
use common::{fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};
fn file(d:&str)->String{if d=="spl10"{"main.s10".into()}else{"main.s9".into()}}
fn compile_run(root:&Path,d:&str,body:&str)->common::Ran{
 let f=file(d);let out=format!("build/{d}.exe");fs::write(root.join(&f),format!("module app\n{body}\n")).unwrap();
 let c=spl(root,&["--dialect",d,"compile",&f,"-o",&out]);assert_eq!(c.status,Some(0),"{}",c.stderr);run(&mut Command::new(root.join(out)))
}
fn parity(root:&Path,body:&str,want:&str){let old=compile_run(root,"spl9",body);let new=compile_run(root,"spl10",body);assert_eq!(new,old);assert_eq!(new.status,Some(0));assert_eq!(new.stdout,want);}
fn trap(root:&Path,body:&str,kind:&str){let old=compile_run(root,"spl9",body);let new=compile_run(root,"spl10",body);assert_eq!(new.status,old.status);assert_eq!(new.status,Some(101));assert_eq!(new.stdout,old.stdout);assert_eq!(new.stderr.replace(".s10:",".s9:"),old.stderr);assert!(new.stderr.contains(kind));}
#[test]
fn direct_fold_text_item_borrow_and_state_move(){
 let root=fresh_dir("spl10-host-text-fold");
 parity(&root,r#"main = fold ["a" "é" "🙂"] "" text.concat acc it"#,"aé🙂\n");
 parity(&root,r#"main = vec.fold_until ["a" "b" "c"] "" text.eq it "c" text.concat acc it"#,"ab\n");
}
#[test]
fn read_only_text_predicates_keep_selected_values_and_early_exit(){
 let root=fresh_dir("spl10-host-text-predicate");
 parity(&root,r#"main = keep ["ab" "xy" "ac"] text.starts it "a""#,"[\"ab\", \"ac\"]\n");
 parity(&root,r#"main = vec.find ["yes" "later"] or text.eq it "yes" == / 1 0 1"#,"Some(\"yes\")\n");
 parity(&root,r#"main = vec.find_index ["yes" "later"] or text.eq it "yes" == / 1 0 1"#,"Some(0)\n");
 trap(&root,r#"main = any ["bad" "yes"] or text.eq it "yes" == / 1 0 1"#,"trap[div-by-zero]");
}
#[test]
fn text_values_escape_as_owned_results_and_function_arguments(){
 let root=fresh_dir("spl10-host-owned-escape");
 parity(&root,r#"main = map ["a" "b"] it"#,"[\"a\", \"b\"]\n");
 parity(&root,"twice x = text.concat x x\nmain = map [\"x\" \"é\"] twice it","[\"xx\", \"éé\"]\n");
 parity(&root,r#"main = fold ["a" "b"] opt.none opt.some it"#,"Some(\"b\")\n");
}
#[test]
fn nested_borrowed_item_scopes_and_sum_fusion_trap_order(){
 let root=fresh_dir("spl10-host-nested");
 parity(&root,r#"main = fold ["a" "bc"] "" text.concat acc text.from_i64 sum map ["x" "yz"] text.len it"#,"33\n");
 parity(&root,r#"main = sum map ["é" "🙂x"] text.len it"#,"3\n");
 trap(&root,r#"main = sum map ["a" "b" "c"] if text.eq it "a" 9223372036854775807 if text.eq it "b" 1 / 1 0"#,"trap[div-by-zero]");
}
#[test]
fn nominal_record_read_only_and_owned_update_outputs(){
 let root=fresh_dir("spl10-host-records");
 parity(&root,"record P x i64\nmain = map [P.new 1 P.new 2] P.with_x it + P.x it 1","[app.P { x: 2 }, app.P { x: 3 }]\n");
 parity(&root,"record P x i64\nmain = vec.find [P.new 1 P.new 2] > P.x it 1","Some(app.P { x: 2 })\n");
 parity(&root,"record P x i64\nmain = sum map [P.new 1 P.new 2] P.x it","3\n");
}
