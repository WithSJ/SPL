//! Benchmark round 2, 4.2: loops over `text.split` read the parts in place,
//! and a list read only by one `keep` (and `len`) is consumed. Results, traps
//! and their order stay the same, in compiled programs and in `spl run`.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn both(r:&Path,b:&str,input:&str)->(common::Ran,String){
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));put(r,"in.txt",input);
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    let e=spl(r,&["--dialect","spl23","expand","app.s23","-o","build/app.rs"]);assert_eq!(e.status,Some(0));
    let n=run(Command::new(r.join("build/app.exe")).current_dir(r).args(["--input","in.txt"]));
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(r).args(["run","app.s23","--input","in.txt"]));
    assert_eq!((n.status,&n.stdout,&n.stderr),(i.status,&i.stdout,&i.stderr),"interpreter differs for {b}");
    (n,fs::read_to_string(r.join("build/app.rs")).unwrap())
}
const LINES:&str="3,a\n\n5,b\nx,c\n";
#[test]fn folds_and_maps_read_parts_in_place(){
    let r=fresh_dir("stream23-fold");
    let (n,rs)=both(&r,"num t = res.match text.parse_i64 t it 0\nmain args input = text.of fold text.split input \"\\n\" 0 + acc num res.match vec.slice text.split it \",\" 0 1 at it 0 \"0\"",LINES);
    assert_eq!(n.stdout,"8\n","{n:?}");assert!(rs.contains(".split('\\n').fold("),"{rs}");
    let (n,rs)=both(&r,"main args input = text.join map keep text.split input \"\\n\" not text.eq it \"\" text.concat \"<\" it \"\"",LINES);
    assert_eq!(n.stdout,"<3,a<5,b<x,c\n","{n:?}");assert!(rs.contains(".split('\\n').filter("),"{rs}");
    let (n,_)=both(&r,"main args input = [any text.split input \"\\n\" text.eq it \"5,b\" all text.split input \"\\n\" > text.len it 0]",LINES);
    assert_eq!(n.stdout,"[true, false]\n","{n:?}");
}
#[test]fn traps_keep_their_order(){
    let r=fresh_dir("stream23-trap");
    // The body traps on the second line; the split itself is fine.
    let (n,_)=both(&r,"main args input = text.of fold text.split input \"\\n\" 0 + acc / 10 text.len it",LINES);
    assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[div-by-zero]"),"{n:?}");
    // Too many parts traps `limit` at the split, before any body runs.
    // 1 MiB of newlines splits into 1,048,577 parts, one more than the list limit.
    let many="\n".repeat(1048576);
    let (n,_)=both(&r,"main args input = text.of fold text.split input \"\\n\" 0 + acc / 10 text.len it",&many);
    assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[limit]"),"{n:?}");
}
#[test]fn a_list_read_once_by_keep_is_consumed(){
    let r=fresh_dir("stream23-keep");
    let (n,rs)=both(&r,"main args input = let ls map text.split input \"\\n\" text.concat it \"!\" let ok keep ls > text.len it 1 text.fmt \"{} {} {}\" [len ls len ok len ls]",LINES);
    assert_eq!(n.stdout,"5 3 5\n","{n:?}");
    assert!(rs.contains(").into_iter().filter("),"{rs}");
}
#[test]fn lines_are_parsed_on_several_cores_from_slices(){
    let r=fresh_dir("stream23-par");
    let mut text=String::new();for i in 0..30_000{text.push_str(&format!("{},{},x\n",i,i%13));}
    let (n,rs)=both(&r,"row l = let f text.split l \",\" res.match text.parse_i64 at f 1 it -1\nmain args input = text.of sum map keep text.split input \"\\n\" not text.eq it \"\" row it",&text);
    let want:i64=(0..30_000).map(|i|i%13).sum();
    assert_eq!(n.stdout,format!("{want}\n"),"{n:?}");
    assert!(rs.contains("spl_parallel(")&&rs.contains("collect::<Vec<&str>>()"),"{rs}");
}
