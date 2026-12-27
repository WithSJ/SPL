//! Benchmark round 3, problem 3: character literals, lists of tuples and
//! dictionaries inside records. Compiled programs and `spl run` agree, and a
//! record's dictionary is updated in place inside a loop.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn both(r:&Path,b:&str,input:&str)->(common::Ran,String){
    let _=fs::remove_file(r.join("build/app.exe"));let _=fs::remove_file(r.join("build/app.rs"));
    put(r,"app.s23",&format!("module app\n{b}\n"));put(r,"in.txt",input);
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    let e=spl(r,&["--dialect","spl23","expand","app.s23","-o","build/app.rs"]);assert_eq!(e.status,Some(0));
    let n=run(Command::new(r.join("build/app.exe")).current_dir(r).args(["--input","in.txt"]));
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(r).args(["run","app.s23","--input","in.txt"]));
    assert_eq!((n.status,&n.stdout,&n.stderr),(i.status,&i.stdout,&i.stderr),"interpreter differs for {b}");
    (n,fs::read_to_string(r.join("build/app.rs")).unwrap())
}
#[test]fn character_literals_are_code_points(){
    let r=fresh_dir("data23-char");
    let (n,_)=both(&r,"main args input = text.fmt \"{} {} {} {} {}\" ['a' '\\n' '\\'' 'é' len keep text.codes input == it ',']","a,b,c");
    assert_eq!(n.stdout,"97 10 39 233 2\n","{n:?}");
    for bad in ["main args input = 'ab'","main args input = ''","main args input = '\\q'"]{
        put(&r,"app.s23",&format!("module app\n{bad}\n"));
        let c=spl(&r,&["--dialect","spl23","check","app.s23"]);
        assert_eq!(c.status,Some(1),"{bad}");assert!(c.stderr.contains("invalid character literal"),"{c:?}");
    }
    // spl fmt keeps the spelling.
    put(&r,"app.s23","module app\nmain   =   ['a'  '\\n']\n");
    assert_eq!(run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args(["fmt","app.s23"])).status,Some(0));
    assert_eq!(fs::read_to_string(r.join("app.s23")).unwrap(),"module app\nmain = ['a' '\\n']\n");
}
#[test]fn lists_of_tuples(){
    let r=fresh_dir("data23-tuple");
    let (n,_)=both(&r,"pair a b = {a b}\nmain args input = let ps fold text.split input \",\" [] vec.push acc pair text.len it len acc let s vec.sort_by ps get it 0 text.fmt \"{} {} {}\" [sum map ps get it 0 get at s 0 1 opt.match vec.find ps == get it 1 2 get it 0 -1]","aaa,b,cc");
    assert_eq!(n.stdout,"6 1 2\n","{n:?}");
    let (n,_)=both(&r,"main args input = at [{1 true} {2 false}] 5","");
    assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[index]"),"{n:?}");
}
#[test]fn dictionaries_in_records(){
    let r=fresh_dir("data23-dict");
    let words="b\na\nb\nc\nb\n";
    let (n,rs)=both(&r,"record W n i64 seen dict i64\nmain args input = let w fold text.split input \"\\n\" W.new 0 dict.empty 10 W.with_seen W.with_n acc + W.n acc 1 dict.set W.seen acc it + 1 opt.match dict.get W.seen acc it it 0 text.fmt \"{} {} {}\" [text.of W.n w text.of dict.len W.seen w text.of opt.match dict.get W.seen w \"b\" it 0]",words);
    assert_eq!(n.stdout,"6 4 3\n","{n:?}");
    // The dictionary moves: no copy of the field inside the loop.
    assert!(!rs.contains(".f1.clone()"),"{rs}");
    // A new key into a full dictionary traps where `dict.set` is, as before.
    let (n,_)=both(&r,"record W n i64 seen dict i64\nmain args input = W.n fold text.split input \"\\n\" W.new 0 dict.empty 2 W.with_n W.with_seen acc dict.set W.seen acc it 1 + W.n acc 1",words);
    assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[limit] at app.s23:3:"),"{n:?}");
    // A record with a dictionary prints and passes through functions.
    let (n,_)=both(&r,"record W seen dict text\nget1 w = opt.match dict.get W.seen w \"k\" it \"?\"\nmain args input = text.concat get1 W.new dict.set dict.empty 2 \"k\" \"v\" text.of dict.len W.seen W.new dict.empty 0","");
    assert_eq!(n.stdout,"v0\n","{n:?}");
}
#[test]fn records_hold_up_to_16_fields(){
    let r=fresh_dir("data23-fields");
    let fields:String=(1..=16).map(|i|format!(" f{i} text")).collect();
    let values:String=(1..=16).map(|i|format!(" \"v{i}\"")).collect();
    let (n,_)=both(&r,&format!("record R{fields}\nmain args input = text.concat R.f1 R.with_f1 R.new{values} \"a\" R.f16 R.new{values}"),"");
    assert_eq!(n.stdout,"av16\n","{n:?}");
    let fields:String=(1..=17).map(|i|format!(" f{i} i64")).collect();
    put(&r,"app.s23",&format!("module app\nrecord R{fields}\nmain args input = \"\"\n"));
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);
    assert_eq!(c.status,Some(1));assert!(c.stderr.contains("record has more than 16 fields"),"{c:?}");
}
