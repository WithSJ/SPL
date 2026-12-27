//! SPL23 enums: `enum Tok num name sym` makes `Tok.num` 0, `Tok.name` 1 and
//! `Tok.sym` 2 (benchmark 3, problem 3: named constants).
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,process::Command};
#[test]fn members_are_numbers_in_both_backends(){
    let r=fresh_dir("enum23");
    fs::write(r.join("in.txt"),"x").unwrap();
    fs::write(r.join("app.s23"),"module app\nenum Tok num name sym\nkind t = if text.is_digit text.byte t 0 Tok.num Tok.name\nmain args input = text.fmt \"{} {} {} {}\" [text.of kind \"12\" text.of kind \"ab\" text.of Tok.sym \"Tok.sym\"] # Tok.num\n").unwrap();
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--input","in.txt"]));
    assert_eq!(n.stdout,"0 1 2 Tok.sym\n","{n:?}");
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args(["run","app.s23","--input","in.txt"]));
    assert_eq!(i.stdout,n.stdout);
}
#[test]fn mistakes_are_named_at_their_place(){
    let r=fresh_dir("enum23-bad");
    for (src,msg) in [("enum Tok num name\nmain = + Tok.nam 1","app.s23:3:10: unknown expression: Tok.nam"),
        ("enum Tok a\nenum Tok b\nmain = 1","`Tok` is already a record or enum"),
        ("enum Tok\nmain = 1","an enum needs at least one member"),
        ("enum Tok a a\nmain = 1","duplicate enum member `a`"),
        ("main = 1\nenum Tok a","must precede functions")]{
        fs::write(r.join("app.s23"),format!("module app\n{src}\n")).unwrap();
        let c=spl(&r,&["--dialect","spl23","check","app.s23"]);
        assert_ne!(c.status,Some(0),"{src}");assert!(c.stderr.contains(msg),"{src}: {c:?}");
    }
}
