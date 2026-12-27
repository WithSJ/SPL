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
const LOOKUP:&str="module app\nlower t = text.from_codes map text.codes t if and >= it 65 <= it 90 + it 32 it\nindex hs name = opt.match vec.find_index hs text.eq it name it -1\nmain args = let hs map [\"id\" \" Score \"] lower it at hs index hs at args 0\n";
#[test]fn mem_ask_shows_calls_with_their_results(){
    let r=fresh_dir("aiv-ask");
    put(&r,"app.s23",LOOKUP);
    let c=spl(&r,&["--ai-view","--refine","--dialect","spl23","compile","app.s23","-o","build/v.exe"]);assert_eq!(c.status,Some(0),"{c:?}");
    let a=spl(&r,&["mem","ask","build/v.exe","--fn","app.index","--","--","score"]);
    assert_eq!(a.status,Some(0),"{a:?}");
    let lines:Vec<&str>=a.stdout.lines().collect();
    assert_eq!(lines[0],"call 1 app.index hs=[n=2: \"id\" \" score \"] name=\"score\" -> -1","{a:?}");
    assert_eq!(lines[1],"trap[index] at app.s23:4:50","{a:?}");
    assert_eq!(lines[2],"app.index: 1 calls, 1 shown","{a:?}");
    assert_eq!(*lines.last().unwrap(),"exit 101","{a:?}");
    let two=spl(&r,&["mem","ask","build/v.exe","--fn","app.lower","--limit","1","--","--","id"]);
    assert_eq!(two.stdout,"call 1 app.lower t=\"id\" -> \"id\"\napp.lower: 2 calls, 1 shown\nexit 0\n","{two:?}");
}
#[test]fn mem_ask_needs_an_ai_view_build(){
    let r=fresh_dir("aiv-ask-plain");
    put(&r,"app.s23",LOOKUP);
    let c=spl(&r,&["--refine","--dialect","spl23","compile","app.s23","-o","build/p.exe"]);assert_eq!(c.status,Some(0),"{c:?}");
    let a=spl(&r,&["mem","ask","build/p.exe","--fn","app.index","--","--","id"]);
    assert_eq!(a.status,Some(1),"{a:?}");
    assert!(a.stderr.contains("build it with spl --ai-view"),"{a:?}");
    assert_eq!(spl(&r,&["mem","ask","build/p.exe"]).status,Some(2));
}
