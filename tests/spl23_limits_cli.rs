//! SPL23 project limits: --limit and `limit` manifest lines raise caps within maxima.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&[u8]){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
#[test]fn cli_limits_raise_caps(){
    let r=fresh_dir("l23-cli");
    put(&r,"app.s23",b"module app\nmain args bytes = fold vec.range 0 len bytes 0 + acc 1\n");
    put(&r,"big.bin",&vec![7u8;3_000_000]);
    assert_eq!(spl(&r,&["--dialect","spl23","compile","app.s23"]).status,Some(0));
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--input","big.bin"]));
    assert_eq!(n.status,Some(3));assert_eq!(n.stderr,"host: input is too large (limit 1048576 bytes)\n");
    fs::remove_file(r.join("build/app.exe")).unwrap();
    let c=spl(&r,&["--dialect","spl23","--limit","data=8000000","--limit","list=4000000","compile","app.s23"]);
    assert_eq!(c.status,Some(0),"{c:?}");
    assert_eq!(run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--input","big.bin"])).stdout,"3000000\n");
}
#[test]fn loop_fuel(){
    let r=fresh_dir("l23-loop");
    put(&r,"app.s23",b"module app\nmain = loop.while 2000000 0 < acc 1999999 + acc 1\n");
    assert_eq!(spl(&r,&["--dialect","spl23","compile","app.s23"]).status,Some(0));
    assert_eq!(run(Command::new(r.join("build/app.exe")).current_dir(&r)).status,Some(101));
    fs::remove_file(r.join("build/app.exe")).unwrap();
    assert_eq!(spl(&r,&["--dialect","spl23","--limit","loop=2000000","compile","app.s23"]).status,Some(0));
    assert_eq!(run(Command::new(r.join("build/app.exe")).current_dir(&r)).stdout,"1999999\n");
}
#[test]fn bad_limits_are_refused(){
    let r=fresh_dir("l23-bad");
    put(&r,"app.s23",b"module app\nmain = 1\n");
    for (setting,message) in [("data=67108865","limit data must be between 1048576 and 67108864"),("list=10","limit list must be between 65536 and 16777216"),("size=5","unknown limit `size`"),("loop=x","limit loop must be a positive whole number")]{
        let c=spl(&r,&["--dialect","spl23","--limit",setting,"check","app.s23"]);
        assert_eq!(c.status,Some(2),"{c:?}");assert!(c.stderr.contains(message),"{c:?}");
    }
    put(&r,"old.s22",b"module app\nmain = 1\n");
    assert_eq!(spl(&r,&["--dialect","spl22","--limit","data=2000000","check","old.s22"]).status,Some(2));
}
#[test]fn project_manifest_limits(){
    let r=fresh_dir("l23-project");
    put(&r,"main.s23",b"module app\nmain args bytes = len bytes\n");
    put(&r,"big.bin",&vec![1u8;2_000_000]);put(&r,"n.txt",b"2000000\n");
    let manifest="spl-project 1\ndialect spl23\nentry main.s23\noutput build/n.exe\nlimit data 4000000\ntest big\ninput big.bin\nstdout n.txt\nend\n";
    put(&r,"spl.project",manifest.as_bytes());
    let n=spl(&r,&["--refine","project","test"]);
    assert_eq!(n.status,Some(0),"{n:?}");assert!(n.stdout.contains("1/1 cases passed"),"{n:?}");
    // Without the limit line the 2 MB fixture is refused before any build.
    put(&r,"spl.project",manifest.replace("limit data 4000000\n","").as_bytes());
    assert_ne!(spl(&r,&["--refine","project","test"]).status,Some(0));
    put(&r,"spl.project",manifest.replace("limit data 4000000","limit data 99999999999").as_bytes());
    assert_ne!(spl(&r,&["--refine","project","check"]).status,Some(0));
}
