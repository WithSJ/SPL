//! End-to-end nominal-record tests through the SPL3 host CLI and native EXE.
mod common;
use common::{fresh_dir, run, spl};
use std::{fs,path::Path,process::Command};
fn put(root:&Path,file:&str,source:&str){let p=root.join(file);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,source).unwrap()}
fn cmd(root:&Path,verb:&str,file:&str)->common::Ran{spl(root,&["--dialect","spl3",verb,file])}
fn native(root:&Path,source:&str)->common::Ran{
    put(root,"main.s3",source);let compiled=cmd(root,"compile","main.s3");assert_eq!(compiled.status,Some(0),"{}",compiled.stderr);
    run(&mut Command::new(root.join("build/app.exe")))
}
fn reject(root:&Path,source:&str){put(root,"main.s3",source);let c=cmd(root,"check","main.s3");assert_eq!(c.status,Some(1),"{c:?}")}
#[test]
fn immutable_record_constructor_getter_with_and_debug(){
    let root=fresh_dir("spl3-record-native");
    let c=native(&root,"module app\nrecord Point x i64 y i64\nboth p = + Point.x p Point.x Point.with_x p 9\nmain = both Point.new 4 2\n");
    assert_eq!(c.status,Some(0));assert_eq!(c.stdout,"13\n");
    let c=native(&root,"module app\nrecord Flag count i64 active bool\nmain = Flag.with_active Flag.new 7 false true\n");
    assert_eq!(c.status,Some(0));assert_eq!(c.stdout,"app.Flag { count: 7, active: true }\n");
}
#[test]
fn exported_nominal_type_flows_across_module_interfaces(){
    let root=fresh_dir("spl3-record-public");
    put(&root,"lib.s3","module lib\nrecord Point x i64 y i64\nexport record Point\nexport make i64 i64 -> Point\nexport getx Point -> i64\nexport change Point i64 -> Point\nmake x y = Point.new x y\ngetx p = Point.x p\nchange p x = Point.with_x p x\n");
    let source="module app\nimport math lib.s3\nexport extract math.Point -> i64\nextract p = math.getx p\nmain = extract math.change math.make 2 3 11\n";
    put(&root,"main.s3",source);let c=cmd(&root,"check","main.s3");assert_eq!(c.status,Some(0),"{}",c.stderr);assert!(c.stdout.contains("app.extract: (lib.Point) -> i64"));
    let c=native(&root,source);assert_eq!(c.status,Some(0));assert_eq!(c.stdout,"11\n");
}
#[test]
fn record_identity_is_nominal_not_structural(){
    let root=fresh_dir("spl3-record-nominal");
    reject(&root,"module app\nrecord A x i64\nrecord B x i64\nmain = A.x B.new 1\n");
    reject(&root,"module app\nrecord A x i64\nrecord B x i64\nmain = if true A.new 1 B.new 1\n");
    reject(&root,"module app\nrecord A x i64\nmain = A.with_x A.new 1 true\n");
}
#[test]
fn private_record_types_and_nested_aggregates_are_rejected(){
    let root=fresh_dir("spl3-record-invalid");
    reject(&root,"module app\nrecord Secret x i64\nexport make -> Secret\nmake = Secret.new 2\nmain = 0\n");
    reject(&root,"module app\nexport record Missing\nmain = 0\n");
    reject(&root,"module app\nrecord P x i64\nmain = [P.new 1]\n");
    reject(&root,"module app\nrecord P x i64\nmain = {P.new 1 true}\n");
    reject(&root,"module app\nrecord P new i64\nmain = 0\n");
    reject(&root,"module app\nrecord P x i64 x bool\nmain = 0\n");
}
#[test]
fn eager_record_constructor_traps_even_if_other_field_projected(){
    let root=fresh_dir("spl3-record-trap");
    let c=native(&root,"module app\nrecord P x i64 y bool\nmain = P.y P.new / 1 0 true\n");
    assert_eq!(c.status,Some(101));assert!(c.stdout.is_empty());assert_eq!(c.stderr,"trap[div-by-zero] at main.s3:3:18\n");
}
#[test]
fn legacy_spl2_dialect_does_not_enable_records(){
    let root=fresh_dir("spl3-record-legacy");
    put(&root,"main.s2","module app\nrecord P x i64\nmain = P.new 1\n");
    let c=spl(&root,&["--dialect","spl2","check","main.s2"]);assert_eq!(c.status,Some(1));
    put(&root,"main.s3","module app\nrecord P x i64\nmain = P.x P.new 1\n");
    let c=cmd(&root,"check","main.s3");assert_eq!(c.status,Some(0),"{}",c.stderr);
}
