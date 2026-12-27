//! Benchmark round 3, problems 4 and 5: a 1 MiB input needs no `limit list`,
//! and two common mistakes get messages that say what to write.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,process::Command};
#[test]fn a_missing_operand_names_the_operator(){
    let r=fresh_dir("msg23-arity");
    for (b,m) in [("main = fold [1 2] + acc it","2:8: `fold` takes 3 operands (LIST SEED BODY, as in `fold xs 0 + acc it`), but the definition ends after 2"),
        ("main = map [1]","2:8: `map` takes 2 operands (LIST BODY), but the definition ends after 1"),
        ("main = len []","nothing tells the type of this empty `[]`, so write `vec.repeat 0 0` for [i64]")]{
        fs::write(r.join("app.s23"),format!("module app\n{b}\n")).unwrap();
        let c=spl(&r,&["--dialect","spl23","check","app.s23"]);
        assert_eq!(c.status,Some(1),"{c:?}");assert!(c.stderr.contains(m),"{b}: {c:?}");
    }
    // An empty list whose use fixes the type is fine.
    fs::write(r.join("app.s23"),"module app\nmain = text.join vec.push [] \"a\" \",\"\n").unwrap();
    assert_eq!(spl(&r,&["--dialect","spl23","check","app.s23"]).status,Some(0));
}
#[test]fn a_one_mib_input_fits_the_default_limits(){
    let r=fresh_dir("msg23-mib");
    // 1 MiB of short lines: about 350,000 parts, past the old 65,536.
    let mut text=String::new();let mut i=0;
    while text.len()<1_048_000{text.push_str(&format!("{}\n",i%100));i+=1}
    fs::write(r.join("in.txt"),&text).unwrap();
    fs::write(r.join("app.s23"),"module app\nmain args input = text.of len keep text.split input \"\\n\" text.eq it \"7\"\n").unwrap();
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--input","in.txt"]));
    assert_eq!(n.status,Some(0),"{n:?}");assert_eq!(n.stdout,format!("{}\n",(0..i).filter(|k|k%100==7).count()));
    // Older projects that set a lower list limit still build, with the default.
    let i2=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args(["run","--limit","list=70000","app.s23","--input","in.txt"]));
    assert_eq!((i2.status,&i2.stdout),(n.status,&n.stdout),"{i2:?}");
}
