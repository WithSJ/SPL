//! SPL23 byte input and output: `main args bytes` and `[i64]` results with --output.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&[u8]){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path,dialect:&str,src:&str)->std::path::PathBuf{
    let ext=&dialect[3..];
    let name=format!("app.s{ext}");
    put(r,&name,format!("module app\n{src}\n").as_bytes());
    let _=fs::remove_file(r.join("build/app.exe"));
    let c=spl(r,&["--dialect",dialect,"compile",&name]);assert_eq!(c.status,Some(0),"{src}: {c:?}");
    r.join("build/app.exe")
}
const BIN:&[u8]=&[0,255,0x89,b'P',b'N',b'G',13,10,26,10,128];
#[test]fn raw_input_reads_every_byte(){
    let r=fresh_dir("y23-in");put(&r,"in.bin",BIN);
    let exe=build(&r,"spl23","main args bytes = bytes");
    let n=run(Command::new(&exe).current_dir(&r).args(["--input","in.bin"]));
    assert_eq!(n.stdout,"[0, 255, 137, 80, 78, 71, 13, 10, 26, 10, 128]\n","{n:?}");
    let exe=build(&r,"spl23","main args bytes = len bytes");
    assert_eq!(run(Command::new(&exe).current_dir(&r).args(["--input","in.bin"])).stdout,"11\n");
}
#[test]fn raw_output_writes_every_byte(){
    let r=fresh_dir("y23-out");put(&r,"in.bin",BIN);
    // Copy, then invert every byte: binary in, binary out.
    let exe=build(&r,"spl23","main args bytes = bytes");
    let n=run(Command::new(&exe).current_dir(&r).args(["--input","in.bin","--output","copy.bin"]));
    assert_eq!(n.status,Some(0),"{n:?}");assert_eq!(n.stdout,"");
    assert_eq!(fs::read(r.join("copy.bin")).unwrap(),BIN);
    let exe=build(&r,"spl23","main args bytes = map bytes bit.xor it 255");
    assert_eq!(run(Command::new(&exe).current_dir(&r).args(["--input","in.bin","--output","inv.bin"])).status,Some(0));
    assert_eq!(fs::read(r.join("inv.bin")).unwrap(),BIN.iter().map(|b|255-b).collect::<Vec<u8>>());
    // No input needed to write a file.
    let exe=build(&r,"spl23","main = [71 73 70 56]");
    assert_eq!(run(Command::new(&exe).current_dir(&r).args(["--output","gif.bin"])).status,Some(0));
    assert_eq!(fs::read(r.join("gif.bin")).unwrap(),b"GIF8");
    assert_eq!(run(Command::new(&exe).current_dir(&r)).stdout,"[71, 73, 70, 56]\n");
}
#[test]fn bad_bytes_and_existing_files_fail(){
    let r=fresh_dir("y23-bad");
    let exe=build(&r,"spl23","main = [1 256]");
    let n=run(Command::new(&exe).current_dir(&r).args(["--output","x.bin"]));
    assert_eq!(n.status,Some(3),"{n:?}");assert_eq!(n.stderr,"host: output byte outside 0..255\n");
    assert!(!r.join("x.bin").exists());
    let exe=build(&r,"spl23","main = [-1]");
    assert_eq!(run(Command::new(&exe).current_dir(&r).args(["--output","x.bin"])).status,Some(3));
    put(&r,"x.bin",b"keep");
    let exe=build(&r,"spl23","main = [1]");
    let n=run(Command::new(&exe).current_dir(&r).args(["--output","x.bin"]));
    assert_eq!(n.status,Some(3),"{n:?}");assert_eq!(fs::read(r.join("x.bin")).unwrap(),b"keep");
}
#[test]fn text_programs_and_older_dialects_are_unchanged(){
    let r=fresh_dir("y23-gates");put(&r,"in.bin",BIN);
    let exe=build(&r,"spl23","main args input = text.len input");
    let n=run(Command::new(&exe).current_dir(&r).args(["--input","in.bin"]));
    assert_eq!(n.status,Some(3));assert_eq!(n.stderr,"host: input is not valid UTF-8\n");
    // In SPL22 a parameter named bytes is ordinary text input.
    put(&r,"t.txt",b"hey");
    let exe=build(&r,"spl22","main args bytes = text.len bytes");
    assert_eq!(run(Command::new(&exe).current_dir(&r).args(["--input","t.txt"])).stdout,"3\n");
    let exe=build(&r,"spl22","main = [1 2]");
    assert_eq!(run(Command::new(&exe).current_dir(&r).args(["--output","o.bin"])).status,Some(2));
}
#[test]fn project_tests_accept_binary_fixtures(){
    let r=fresh_dir("y23-project");
    put(&r,"main.s23",b"module app\nmain args bytes = fold bytes 0 + acc it\n");
    put(&r,"in.bin",BIN);put(&r,"sum.txt",b"808\n");
    put(&r,"spl.project",b"spl-project 1\ndialect spl23\nentry main.s23\noutput build/sum.exe\ntest bin\ninput in.bin\nstdout sum.txt\nend\n");
    let n=spl(&r,&["--refine","project","test"]);
    assert_eq!(n.status,Some(0),"{n:?}");assert!(n.stdout.contains("1/1 cases passed"),"{n:?}");
}
