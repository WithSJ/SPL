//! SPL23 projects may import .s20 and .s22 modules, such as SPM packages.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
#[test]fn imports_older_modules(){
    let r=fresh_dir("i23-older");
    put(&r,"lib/twice.s20","module twice\nexport twice i64 -> i64\ntwice x = * x 2\n");
    put(&r,"lib/names.s22","module names\nexport hello text -> text\nhello n = text.concat \"hi \" n\n");
    put(&r,"app.s23","module app\nimport t lib/twice.s20\nimport n lib/names.s22\nmain = let x t.twice 21 text.concat n.hello \"sam \" text.from_i64 x\n");
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    assert_eq!(run(Command::new(r.join("build/app.exe")).current_dir(&r)).stdout,"hi sam 42\n");
}
#[test]fn the_entry_stays_s23_and_older_dialects_are_unchanged(){
    let r=fresh_dir("i23-gates");
    put(&r,"app.s20","module app\nmain = 1\n");
    assert_eq!(spl(&r,&["--dialect","spl23","check","app.s20"]).status,Some(1));
    put(&r,"lib/twice.s20","module twice\nexport twice i64 -> i64\ntwice x = * x 2\n");
    put(&r,"old.s22","module app\nimport t lib/twice.s20\nmain = t.twice 2\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
