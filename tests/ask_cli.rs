//! `spl ask`: every recipe builds and runs, and common questions find the
//! right one (docs/STABILITY_AND_ASK.md).
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,process::Command};
#[test]fn every_recipe_runs(){
    let r=fresh_dir("ask-recipes");
    fs::write(r.join("in.txt"),"a b a\nc 12 x\n").unwrap();fs::write(r.join("in.bin"),"ab").unwrap();
    let recipes=spl::ask::recipes();
    assert!(recipes.len()>=60,"{}",recipes.len());
    // Only project lines and package commands may skip the run.
    assert!(recipes.iter().filter(|x|x.program=="none").count()<=3);
    for x in recipes.iter().filter(|x|x.program!="none"){
        assert!(x.program.contains(&x.example),"{}: the program must hold the example",x.words);
        fs::write(r.join("app.s23"),format!("module app\n{}\n",x.program)).unwrap();
        let _=fs::remove_file(r.join("out.txt"));
        let mut a=vec!["run","app.s23"];
        if x.program.contains("main args input"){a.extend(["--input","in.txt"])}
        if x.program.contains("main args bytes"){a.extend(["--input","in.bin"])}
        let n=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args(&a));
        assert_eq!(n.status,Some(0),"recipe `{}` fails: {}\n{n:?}",x.words,x.program);
    }
}
#[test]fn questions_find_their_recipe(){
    let r=fresh_dir("ask-find");
    for (q,want) in [("count words","dict.set"),("sort descending","vec.sort_by xs - 0 it"),("read lines","text.split input"),
        ("parse int","text.parse_i64"),("hash a string","2166136261"),("is digit","text.is_digit"),("outer it in nested loop","let r it"),
        ("while loop","loop.while"),("error handling","res.match")]{
        let a=spl(&r,&["ask",q]);
        assert_eq!(a.status,Some(0));assert!(a.stdout.contains(want),"{q}: {a:?}");
        assert!(a.stdout.lines().count()<=2,"{q}: {a:?}");
    }
    let a=spl(&r,&["ask","quantum","teleport"]);
    assert!(a.stdout.starts_with("no recipe"),"{a:?}");
}
