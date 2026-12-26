//! Host-level SPL2 multi-file integration, executed against the native compiler.
mod common;
use common::{fresh_dir, run, spl};
use std::{fs, path::Path, process::Command};
fn put(root:&Path,file:&str,source:&str){let path=root.join(file);fs::create_dir_all(path.parent().unwrap()).unwrap();fs::write(path,source).unwrap()}
fn cmd(root:&Path,verb:&str,file:&str)->common::Ran{spl(root,&["--dialect","spl2",verb,file])}
fn reject(root:&Path,file:&str,needle:&str){let c=cmd(root,"check",file);assert_eq!(c.status,Some(1),"{c:?}");assert!(c.stderr.contains(needle),"{}",c.stderr)}

#[test]
fn nested_typed_imports_and_namespace_compile(){
    let root=fresh_dir("spl2-nested-project");
    put(&root,"main.s2","module app\nimport math lib/math.s2\nimport util lib/util.s2\nmain = + math.double 5 util.double 5\n");
    put(&root,"lib/math.s2","module math\nimport util lib/util.s2\nexport double i64 -> i64\ndouble x = + util.double x 1\n");
    put(&root,"lib/util.s2","module util\nexport double i64 -> i64\ndouble x = * x 2\n");
    let d=cmd(&root,"deps","main.s2");assert_eq!(d.status,Some(0));assert_eq!(d.stdout,"main.s2\nlib/math.s2\nlib/util.s2\n");
    let checked=cmd(&root,"check","main.s2");assert_eq!(checked.status,Some(0),"{}",checked.stderr);assert!(checked.stdout.contains("math.double: (i64) -> i64"));assert!(checked.stdout.contains("util.double: (i64) -> i64"));
    let c=cmd(&root,"compile","main.s2");assert_eq!(c.status,Some(0),"{}",c.stderr);assert_eq!(c.stdout,"wrote build/app.exe\n");
    let actual=run(&mut Command::new(root.join("build/app.exe")));assert_eq!(actual.status,Some(0));assert_eq!(actual.stdout,"21\n");
}
#[test]
fn export_signatures_anchor_unreferenced_aggregate_type(){
    let root=fresh_dir("spl2-interface-anchor");
    put(&root,"lib.s2","module library\nexport first {i64 bool} -> i64\nexport values [i64] -> [i64]\nfirst v = get v 0\nvalues a = a\n");
    let checked=cmd(&root,"check","lib.s2");assert_eq!(checked.status,Some(0),"{}",checked.stderr);assert!(checked.stdout.contains("library.first: ({i64 bool}) -> i64"));
    let c=cmd(&root,"compile","lib.s2");assert_eq!(c.status,Some(1));assert!(c.stderr.contains("requires zero-argument root main"));
}
#[test]
fn export_arity_type_and_visibility_are_enforced(){
    let root=fresh_dir("spl2-export-reject");
    put(&root,"main.s2","module main\nimport m math.s2\nmain = m.hidden 1\n");
    put(&root,"math.s2","module math\nexport visible i64 -> i64\nvisible x = x\nhidden x = + x 1\n");
    reject(&root,"main.s2","unknown expression");
    put(&root,"main.s2","module main\nimport m math.s2\nmain = m.visible true\n");
    reject(&root,"main.s2","type");
    put(&root,"main.s2","module main\nimport m math.s2\nmain = m.visible 1 2\n");
    put(&root,"math.s2","module math\nexport visible i64 i64 -> i64\nvisible x = x\n");
    reject(&root,"main.s2","arity");
    put(&root,"math.s2","module math\nexport nope i64 -> i64\nvisible x = + x 1\n");
    reject(&root,"main.s2","unknown expression");
    reject(&root,"math.s2","no definition");
}
#[test]
fn import_cycles_duplicate_module_alias_path_and_root_escape(){
    let root=fresh_dir("spl2-import-reject");
    put(&root,"main.s2","module app\nimport m middle.s2\nmain = 0\n");
    put(&root,"middle.s2","module middle\nimport app main.s2\nf x = + x 1\n");
    reject(&root,"main.s2","import cycle");
    put(&root,"middle.s2","module app\nf x = + x 1\n");
    reject(&root,"main.s2","duplicate module name");
    put(&root,"main.s2","module app\nimport m middle.s2\nimport m middle.s2\nmain = 0\n");
    reject(&root,"main.s2","duplicate import alias");
    put(&root,"middle.s2","module middle\nf x = + x 1\n");
    put(&root,"main.s2","module app\nimport m middle.s2\nimport n middle.s2\nmain = 0\n");
    reject(&root,"main.s2","duplicate imported module");
    put(&root,"main.s2","module app\nimport m ../outside.s2\nmain = 0\n");
    reject(&root,"main.s2","plain relative path");
}
#[test]
fn runtime_trap_maps_back_to_library_file_and_line(){
    let root=fresh_dir("spl2-trap-file");
    put(&root,"root.s2","module app\nimport m lib/math.s2\nmain = m.divide 0\n");
    put(&root,"lib/math.s2","module math\nexport divide i64 -> i64\ndivide x = / 1 x\n");
    let c=cmd(&root,"compile","root.s2");assert_eq!(c.status,Some(0),"{}",c.stderr);
    let actual=run(&mut Command::new(root.join("build/app.exe")));assert_eq!(actual.status,Some(101));assert_eq!(actual.stdout,"");assert_eq!(actual.stderr,"trap[div-by-zero] at lib/math.s2:3:12\n");
}
#[test]
fn private_names_and_linked_symbols_do_not_collide_with_locals(){
    let root=fresh_dir("spl2-link-hygiene");
    put(&root,"main.s2","module app\nimport a a.s2\nmain = a.f 5\n");
    put(&root,"a.s2","module a\nexport f i64 -> i64\nf m0_main = + m0_main 1\n");
    let c=cmd(&root,"compile","main.s2");assert_eq!(c.status,Some(0),"{}",c.stderr);
    let actual=run(&mut Command::new(root.join("build/app.exe")));assert_eq!(actual.stdout,"6\n");
}
