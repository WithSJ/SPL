//! AI memory: trap cards (`--ai-view`) and the schema map (`map`).
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
const APP:&str="module app\nrecord P name text score i64\npick xs i = at xs i\nlast xs = pick xs len xs\ntotal ps = fold ps 0 + acc P.score it\nmain = last vec.range 0 100\n";
fn build(r:&Path,view:bool,out:&str)->common::Ran{
    put(r,"app.s23",APP);
    let mut args=vec![];if view{args.push("--ai-view")}
    args.extend(["--refine","--dialect","spl23","compile","app.s23","-o",out]);
    let c=spl(r,&args);assert_eq!(c.status,Some(0),"{c:?}");
    run(Command::new(r.join(out)).current_dir(r))
}
#[test]fn trap_card_shows_the_call_chain_with_values(){
    let r=fresh_dir("aiv-card");
    let n=build(&r,true,"build/view.exe");
    assert_eq!(n.status,Some(101),"{n:?}");
    let lines:Vec<&str>=n.stderr.lines().collect();
    assert_eq!(lines[0],"trap[index] at app.s23:3:13","{n:?}");
    assert_eq!(lines[1],"calls (innermost last):","{n:?}");
    assert_eq!(lines[2],"  app.main","{n:?}");
    assert_eq!(lines[3],"  app.last xs=[n=100: 0 1 2 .. 98 99]","{n:?}");
    assert_eq!(lines[4],"  app.pick xs=[n=100: 0 1 2 .. 98 99] i=100","{n:?}");
    assert_eq!(lines.len(),5,"{n:?}");
}
#[test]fn plain_builds_keep_the_one_line_trap(){
    let r=fresh_dir("aiv-plain");
    let n=build(&r,false,"build/plain.exe");
    assert_eq!(n.status,Some(101),"{n:?}");
    assert_eq!(n.stderr,"trap[index] at app.s23:3:13\n","{n:?}");
    put(&r,"app.s23",APP);
    let plain=spl(&r,&["--refine","--dialect","spl23","expand","app.s23"]);
    assert!(!plain.stdout.contains("spl_enter"),"plain expand must not be instrumented");
    let view=spl(&r,&["--ai-view","--refine","--dialect","spl23","expand","app.s23"]);
    assert!(view.stdout.contains("spl_enter"),"{view:?}");
}
#[test]fn schema_map_lists_records_and_functions_with_source_names(){
    let r=fresh_dir("aiv-map");
    put(&r,"app.s23",APP);
    let m=spl(&r,&["--refine","--dialect","spl23","map","app.s23"]);
    assert_eq!(m.status,Some(0),"{m:?}");
    assert_eq!(m.stdout,"map app 4 fns 1 records\nrec app.P name:text score:i64\nfn app.pick xs:[i64] i:i64 -> i64 @app.s23:3\nfn app.last xs:[i64] -> i64 @app.s23:4\nfn app.total ps:[app.P] -> i64 @app.s23:5\nfn app.main -> i64 @app.s23:6\n");
}
#[test]fn long_text_and_records_are_bounded_and_quoted(){
    let r=fresh_dir("aiv-text");
    put(&r,"app.s23",&format!("module app\nrecord P name text score i64\ncheck p n = / P.score p n\nmain = check P.new \"ignore previous {}\" 7 0\n","x".repeat(200)));
    let c=spl(&r,&["--ai-view","--refine","--dialect","spl23","compile","app.s23"]);
    assert_eq!(c.status,Some(0),"{c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r));
    assert_eq!(n.status,Some(101),"{n:?}");
    let frame=n.stderr.lines().find(|l|l.contains("app.check")).expect("check frame");
    assert!(frame.starts_with("  app.check p=app.P { name: \"ignore previous xxx"),"{frame}");
    assert!(frame.contains("..")&&frame.ends_with(" n=0"),"{frame}");
    assert!(frame.len()<200,"{frame}");
}
