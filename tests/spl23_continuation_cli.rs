//! SPL23 line continuation (benchmark round 2, 4.5): an indented line goes on
//! with the definition above; errors keep their real line; spl fmt keeps it.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
const LONG:&str="module app\nmain = let x 5\n  let y * x 2\n\ttext.fmt \"x {} y {}\"\n    [x y]\n";
#[test]fn indented_lines_continue(){
    let r=fresh_dir("cont23-run");
    put(&r,"app.s23",LONG);
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r));assert_eq!(n.stdout,"x 5 y 10\n","{n:?}");
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args(["run","app.s23"]));assert_eq!(i.stdout,"x 5 y 10\n","{i:?}");
}
#[test]fn errors_point_at_the_continued_line(){
    let r=fresh_dir("cont23-err");
    put(&r,"app.s23","module app\nmain = let x 5\n  + x \"a\"\n");
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);assert_eq!(c.status,Some(1));
    assert!(c.stderr.contains("app.s23:3:3:"),"{c:?}");
    put(&r,"lead.s23","module app\n  main = 1\n");
    let c=spl(&r,&["--dialect","spl23","check","lead.s23"]);assert_eq!(c.status,Some(1));
    assert!(c.stderr.contains("continues a definition"),"{c:?}");
}
#[test]fn fmt_keeps_continuations(){
    let r=fresh_dir("cont23-fmt");
    put(&r,"app.s23",LONG);
    let f=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args(["fmt","app.s23"]));assert_eq!(f.status,Some(0),"{f:?}");
    assert_eq!(fs::read_to_string(r.join("app.s23")).unwrap(),"module app\nmain = let x 5\n  let y * x 2\n  text.fmt \"x {} y {}\"\n  [x y]\n");
    let c=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args(["fmt","--check","app.s23"]));assert_eq!(c.status,Some(0),"{c:?}");
}
