//! Benchmark round 3, problem 1: a list or dictionary handed to a helper, a
//! nested loop or a `let` that is its last reader is moved, not copied. The
//! results, traps and their order stay the same, in compiled programs and in
//! `spl run`.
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
/// Does any loop start from a copy of a local?
fn copies_a_seed(rs:&str)->bool{
    rs.match_indices("fold(").any(|(i,_)|{
        let rest=&rs[i+5..];
        rest.strip_prefix("v_").is_some_and(|r|r.trim_start_matches(|c:char|c.is_ascii_digit()).starts_with(".clone()"))
            
    })||rs.contains("let mut fuel")&&rs.split("let mut v_").skip(1).any(|r|r.split_once(';').is_some_and(|(d,_)|d.ends_with(".clone()")))
}
const WORDS:&str="a b a\nc\n\nb b d\n";
#[test]fn nested_loops_and_helpers_update_in_place(){
    let r=fresh_dir("moves23-nested");
    let count="text.fmt \"{} {} {}\" [text.of dict.len d text.of opt.match dict.get d \"b\" it 0 text.of opt.match dict.get d \"a\" it 0]";
    // A nested fold seeded by the outer accumulator.
    let (n,rs)=both(&r,&format!("main args input = let d fold map text.split input \"\\n\" text.split it \" \" dict.empty 100 fold it acc dict.set acc it + 1 opt.match dict.get acc it it 0 {count}"),WORDS);
    assert_eq!(n.stdout,"5 3 2\n","{n:?}");assert!(!copies_a_seed(&rs),"{rs}");
    // The same work in a helper: the helper takes the dictionary by value.
    let (n,rs)=both(&r,&format!("add d xs = fold xs d dict.set acc it + 1 opt.match dict.get acc it it 0\nmain args input = let d fold map text.split input \"\\n\" text.split it \" \" dict.empty 100 add acc it {count}"),WORDS);
    assert_eq!(n.stdout,"5 3 2\n","{n:?}");assert!(rs.contains("c_f_m0_add(v_"),"{rs}");
    // A `let` in the body that reads the accumulator before the move.
    let (n,rs)=both(&r,"main args input = let xs fold text.split input \"\\n\" vec.repeat 0 0 let k len acc loop.while 10 acc < len acc + k 2 vec.push acc k text.join map xs text.of it \",\"",WORDS);
    assert_eq!(n.stdout,"0,0,2,2,4,4,6,6,8,8\n","{n:?}");assert!(!copies_a_seed(&rs),"{rs}");
}
#[test]fn a_value_read_later_is_still_copied(){
    let r=fresh_dir("moves23-copy");
    // The inner body reads the old dictionary through `o`, so `o` stays whole.
    let (n,_)=both(&r,"main args input = let d fold map text.split input \"\\n\" text.split it \" \" dict.empty 100 let o acc fold it o dict.set acc it dict.len o text.fmt \"{} {}\" [text.of dict.len d text.of opt.match dict.get d \"d\" it 9]",WORDS);
    assert_eq!(n.stdout,"5 4\n","{n:?}");
    // A list used after the call that changes it keeps its old items.
    let (n,_)=both(&r,"grow xs = fold [1 2] xs vec.push acc it\nmain args input = let xs [7] let ys grow xs text.fmt \"{} {}\" [text.join map xs text.of it \",\" text.join map ys text.of it \",\"]","");
    assert_eq!(n.stdout,"7 7,1,2\n","{n:?}");
}
#[test]fn traps_keep_their_order(){
    let r=fresh_dir("moves23-trap");
    // The third distinct key does not fit; the trap is the same in both.
    let (n,_)=both(&r,"main args input = text.of dict.len fold map text.split input \"\\n\" text.split it \" \" dict.empty 2 fold it acc dict.set acc it 1",WORDS);
    assert_eq!(n.status,Some(101));assert!(n.stderr.contains("trap[limit]"),"{n:?}");
}
#[test]fn check_warns_where_a_loop_step_copies(){
    let r=fresh_dir("moves23-warn");
    put(&r,"app.s23","module app\nmain args input = let d fold text.split input \"\\n\" dict.empty 10 let o acc fold [\"x\"] o dict.set acc it dict.len o text.of dict.len d\n");
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    assert!(c.stderr.contains("warning: app.s23:2:")&&c.stderr.contains("copies the whole dictionary"),"{c:?}");
    // In place: no warning.
    put(&r,"app.s23","module app\nmain args input = let d fold text.split input \"\\n\" dict.empty 10 fold [\"x\"] acc dict.set acc it 1 text.of dict.len d\n");
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");assert_eq!(c.stderr,"","{c:?}");
}
/// A record's list field kept or grown under a condition moves, and a range
/// that a loop walks is not built as a list (found writing the regex package).
#[test]fn fields_grown_under_a_condition_and_walked_ranges(){
    let r=fresh_dir("moves23-branch");
    let b="record F pos i64 out [i64]\nmain args input = let w > text.len input 1 text.join map F.out loop.while 9 F.new 0 [] < F.pos acc 6 F.new + F.pos acc 1 if w if == 0 % F.pos acc 2 vec.push F.out acc * 10 F.pos acc vec.concat F.out acc [F.pos acc 7] F.out acc text.of it \",\"";
    let (n,rs)=both(&r,b,"xyz");
    assert_eq!(n.stdout,"0,1,7,20,3,7,40,5,7\n","{n:?}");assert!(!rs.contains("(v_1).f1.clone()")&&rs.contains("std::mem::take"),"{rs}");
    let (n,_)=both(&r,b,"x");assert_eq!(n.stdout,"\n","{n:?}");
    // The field read again elsewhere in the step still copies, and stays right.
    let (n,_)=both(&r,"record F pos i64 out [i64]\nmain args input = len F.out loop.while 9 F.new 0 [] < F.pos acc 4 F.new + len F.out acc 1 if > text.len input 0 vec.push F.out acc 1 F.out acc","ab");
    assert_eq!(n.stdout,"4\n","{n:?}");
    // Ranges: same results, the limit still traps, nothing is collected.
    let (n,rs)=both(&r,"main args input = text.fmt \"{} {} {}\" [text.of sum map vec.range 0 1000 * it it text.of any vec.range 5 2 true text.join map keep vec.range -2 3 > it 0 text.of it \",\"]","");
    assert_eq!(n.stdout,"332833500 false 1,2\n","{n:?}");assert!(!rs.contains("collect::<Vec<i64>>()}})[..]).iter()"),"{rs}");
    let (n,_)=both(&r,"main args input = any vec.range 0 99999999999 == it 3","");
    assert_eq!(n.status,Some(101),"{n:?}");assert!(n.stderr.starts_with("trap[limit]"),"{n:?}");
}
