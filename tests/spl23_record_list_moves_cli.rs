//! Benchmark 4.1: a record's list field grown in a loop is changed in place,
//! not copied on every step. Results stay exactly the same.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn rust(r:&Path,b:&str)->String{
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","expand","app.s23","-o","build/app.rs"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    fs::read_to_string(r.join("build/app.rs")).unwrap()
}
// The loop calls the consuming copy of `step`, which never clones the list.
fn consuming_step(rs:&str)->&str{
    assert!(rs.contains("c_f_m0_step(v_"),"loop does not call the consuming step: {rs}");
    rs.lines().find(|l|l.starts_with("fn c_f_m0_step(")).expect("consuming step")
}
fn out(r:&Path,b:&str)->String{
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(r));assert_eq!(n.status,Some(0),"{b}: {n:?}");n.stdout
}
// The benchmark's pattern: PRNG state plus a row, grown by vec.push in a fold.
const PUSH:&str="record G s i64 row [i64]\nstep g c = let s % * G.s g 48271 2147483647 G.new s vec.push G.row g + c len G.row g\nrow n = fold vec.range 0 n G.new 1 [] step acc it\nmain = let g row 6 [G.s g sum G.row g]";
// The AI author's pattern: the field bound by let, then changed with put.
const PUT:&str="record St s i64 row [i64]\nstep st c = let row St.row st St.new + St.s st 1 put row c + at row c len row\nwalk n = fold vec.range 0 n St.new 0 vec.repeat 1 n step acc it\nmain = St.row walk 4";
#[test]fn push_grows_the_field_in_place(){
    let r=fresh_dir("rlm23-push");
    let rs=rust(&r,PUSH);let step=consuming_step(&rs);
    assert!(!step.contains(".clone()"),"{step}");
    assert!(step.contains("out.f1.push("),"{step}");
    assert_eq!(out(&r,PUSH),"[407355683, 30]\n");
}
#[test]fn put_through_let_changes_the_field_in_place(){
    let r=fresh_dir("rlm23-put");
    let rs=rust(&r,PUT);let step=consuming_step(&rs);
    assert!(!step.contains(".clone()")&&!step.contains("to_vec"),"{step}");
    assert_eq!(out(&r,PUT),"[5, 5, 5, 5]\n");
}
#[test]fn reads_after_the_update_still_see_the_old_list(){
    let r=fresh_dir("rlm23-old");
    // The pushed item reads the old row; the new row and its length agree.
    assert_eq!(out(&r,"record B n i64 xs [i64]\ngrow b = B.new len B.xs b vec.push B.xs b len B.xs b\nmain = let b fold vec.range 0 4 B.new 0 [] grow acc B.xs b"),"[0, 1, 2, 3]\n");
    // A list taken out of the record before it grows keeps its old value.
    assert_eq!(out(&r,"record B n i64 xs [i64]\nmain = let b B.new 0 [1 2] let old B.xs b let c B.with_xs b vec.push B.xs b 3 [len old len B.xs c]"),"[2, 3]\n");
}
