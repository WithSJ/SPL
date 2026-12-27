//! Job programs declare what they may touch with `allow` lines; the user is
//! asked once and a yes is saved (docs/PERMISSIONS_AND_JSON_ERRORS.md, part 1).
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::{Command,Stdio}};
const APP:&str="module app\nallow read in\nrecord S step i64 out text\ninit = S.new 0 \"\"\nask s = if == S.step s 0 [\"read\" \"in/a.txt\"] if == S.step s 1 [\"read\" \"other/b.txt\"] if == S.step s 2 [\"print\" S.out s] []\nreply s status answer = S.new + S.step s 1 text.concat S.out s text.fmt \"{} \" [text.of status]\n";
fn setup(name:&str)->std::path::PathBuf{
    let r=fresh_dir(name);
    for (p,t) in [("in/a.txt","hi\n"),("other/b.txt","no\n"),("app.s23",APP)]{let p=r.join(p);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,t).unwrap()}
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    r
}
fn both(r:&Path,args:&[&str])->(common::Ran,common::Ran){
    let n=run(Command::new(r.join("build/app.exe")).current_dir(r).args(args).stdin(Stdio::null()));
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(r).args([&["run","app.s23"],args].concat()).stdin(Stdio::null()));
    (n,i)
}
#[test]fn declared_access_only(){
    let r=setup("allow-declared");
    // No terminal and no --allow: nothing is granted, and the program is told so.
    let (n,i)=both(&r,&[]);
    assert_eq!(n.stdout,"1 1 \n","{n:?}");assert!(n.stderr.contains("no access granted"),"{n:?}");
    assert_eq!((i.stdout.trim_end(),i.stderr.as_str()),(n.stdout.trim_end(),n.stderr.as_str()));
    // --allow may grant what the program declared...
    let (n,i)=both(&r,&["--allow","read=in"]);
    assert_eq!(n.stdout,"0 1 \n","{n:?}");assert_eq!(i.stdout.trim_end(),n.stdout.trim_end());
    // ...and never more.
    let (n,i)=both(&r,&["--allow","read=other"]);
    assert_eq!(n.status,Some(2),"{n:?}");assert!(n.stderr.contains("is more than the program's allow lines"),"{n:?}");
    assert_eq!(i.status,Some(2),"{i:?}");
}
#[test]fn a_package_cannot_ask_for_access(){
    let r=fresh_dir("allow-package");
    fs::write(r.join("lib.s23"),"module lib\nallow read in\nexport one -> i64\none = 1\n").unwrap();
    fs::write(r.join("app.s23"),"module app\nimport l lib.s23\nmain = l.one\n").unwrap();
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);
    assert_eq!(c.status,Some(1));assert!(c.stderr.contains("only the root module can declare `allow`"),"{c:?}");
}
/// At a terminal the user is asked once; a yes is saved for this exact program.
#[cfg(unix)]
#[test]fn asked_once_at_a_terminal(){
    if Command::new("script").arg("--version").output().is_err(){return}
    let r=setup("allow-ask");
    let asked=|answer:&str|{
        let mut c=Command::new("script");c.current_dir(&r).args(["-qec","./build/app.exe","/dev/null"]).stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child=c.spawn().unwrap();
        use std::io::Write;child.stdin.take().unwrap().write_all(answer.as_bytes()).unwrap();
        String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).replace('\r',"")
    };
    let out=asked("n\n");
    assert!(out.contains("This program asks to:\n  read in\nAllow? [y/N] ")&&out.contains("1 1 "),"{out}");
    assert!(!r.join(".spl/grants").exists());
    let out=asked("y\n");
    assert!(out.contains("0 1 "),"{out}");
    // Saved: the next run, without a terminal, has the access, and so does `spl run`.
    let (n,i)=both(&r,&[]);
    assert_eq!(n.stdout,"0 1 \n","{n:?}");assert_eq!(i.stdout.trim_end(),"0 1");
    // A changed program is asked again.
    fs::write(r.join("app.s23"),APP.replace("[\"print\" S.out s]","[\"print\" text.concat S.out s \"!\"]")).unwrap();
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0));
    let (n,_)=both(&r,&[]);
    assert_eq!(n.stdout,"1 1 !\n","{n:?}");
}
