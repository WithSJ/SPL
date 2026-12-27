//! An unchanged program is not built again: its executable comes from
//! build/.spl-cache, keyed by the rustc version, flags and generated Rust.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command,time::Instant};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path)->(u128,String){
    let _=fs::remove_file(r.join("build/app.exe"));
    let t=Instant::now();
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    let ms=t.elapsed().as_millis();
    (ms,run(Command::new(r.join("build/app.exe")).current_dir(r)).stdout)
}
#[test]fn unchanged_programs_come_from_the_cache(){
    let r=fresh_dir("cache-hit");
    put(&r,"app.s23","module app\nmain = text.fmt \"{} {}\" [1 2]\n");
    let (_,first)=build(&r);assert_eq!(first,"1 2\n");
    let cached=fs::read_dir(r.join("build/.spl-cache")).unwrap().filter_map(|e|e.ok()).filter(|e|e.path().extension().is_some_and(|x|x=="exe")).count();
    assert_eq!(cached,1);
    let (_,again)=build(&r);assert_eq!(again,"1 2\n");
    // A change builds again and gives the new result.
    put(&r,"app.s23","module app\nmain = text.fmt \"{} {}\" [3 4]\n");
    let (_,changed)=build(&r);assert_eq!(changed,"3 4\n");
    let cached=fs::read_dir(r.join("build/.spl-cache")).unwrap().filter_map(|e|e.ok()).filter(|e|e.path().extension().is_some_and(|x|x=="exe")).count();
    assert_eq!(cached,2);
}
#[test]fn a_cached_build_is_fast(){
    let r=fresh_dir("cache-fast");
    put(&r,"app.s23","module app\nmain = vec.sort [3 1 2]\n");
    let (cold,_)=build(&r);let (warm,out)=build(&r);
    assert_eq!(out,"[1, 2, 3]\n");
    assert!(warm*3<cold.max(1),"cached build took {warm} ms, first {cold} ms");
}
