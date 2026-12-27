//! Benchmark round 3, problem 6: byte-level text scanning. `text.byte`,
//! `text.cut` and the ASCII classes give the same results and traps in
//! compiled programs and in `spl run`.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn both(r:&Path,b:&str,input:&str)->common::Ran{
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));put(r,"in.txt",input);
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(r).args(["--input","in.txt"]));
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(r).args(["run","app.s23","--input","in.txt"]));
    assert_eq!((n.status,&n.stdout,&n.stderr),(i.status,&i.stdout,&i.stderr),"interpreter differs for {b}");
    n
}
#[test]fn bytes_cuts_and_classes(){
    let r=fresh_dir("scan23-ops");
    let n=both(&r,"main args input = text.fmt \"{} {} {} {}\" [text.of text.byte input 0 text.of text.byte input 1 text.cut input 3 2 text.of text.len text.cut input 0 0]","aé12");
    assert_eq!(n.stdout,"97 195 12 0\n","{n:?}");
    let n=both(&r,"main args input = text.join map text.codes input if text.is_digit it \"d\" if text.is_alpha it \"a\" if text.is_space it \"s\" \"o\" \"\"","a1 \tZ_\n");
    assert_eq!(n.stdout,"adssaos\n","{n:?}");
}
#[test]fn out_of_range_traps_index(){
    let r=fresh_dir("scan23-trap");
    for b in ["main args input = text.of text.byte input 4","main args input = text.of text.byte input -1","main args input = text.cut input 2 9",
        // Cutting inside a two-byte character is an index error too.
        "main args input = text.cut input 1 1"]{
        let n=both(&r,b,"aéb");
        assert_eq!(n.status,Some(101),"{b}: {n:?}");assert!(n.stderr.contains("trap[index]"),"{n:?}");
    }
}
#[test]fn a_tokenizer_by_bytes(){
    let r=fresh_dir("scan23-tok");
    // Sum every run of digits: 12 + 7 + 300 = 319.
    let prog="step t s = let i get s 0 let c text.byte t i if text.is_digit c let j loop.while 64 i and < acc text.bytes t text.is_digit text.byte t acc + acc 1 {j + get s 1 res.match text.parse_i64 text.cut t i - j i it 0} {+ i 1 get s 1}\nmain args input = text.of get loop.while 1000 {0 0} < get acc 0 text.bytes input step input acc 1";
    let n=both(&r,prog,"a12 b7,300x");
    assert_eq!(n.stdout,"319\n","{n:?}");
}
