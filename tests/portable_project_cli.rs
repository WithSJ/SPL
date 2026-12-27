//! A project that works on one system works on the others: names in source files
//! and manifests are exact and use `/`. Also the order of project test reports.
mod common;
use common::{fresh_dir,spl};
use std::{fs,path::Path};

fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}

#[test] fn imports_use_exact_names_and_forward_slashes(){
    let r=fresh_dir("portable-imports");
    put(&r,"lib/math.s20","module math\nexport two -> i64\ntwo = 2\n");
    for (path,ok) in [("lib/math.s20",true),("lib/Math.s20",false),("Lib/math.s20",false),(r"lib\math.s20",false)]{
        put(&r,"app.s20",&format!("module app\nimport m {path}\nmain = m.two\n"));
        let c=spl(&r,&["--dialect","spl20","check","app.s20"]);
        assert_eq!(c.status,Some(if ok{0}else{1}),"{path}: {c:?}");
        if !ok{assert!(c.stderr.starts_with("spl20: "),"{c:?}")}
        if cfg!(windows)&&path.contains("ath.s20")&&!ok&&path.contains('/'){
            assert!(c.stderr.contains("is named `lib/math.s20`; use the exact name"),"{c:?}");
        }
        if path.contains('\\'){assert!(c.stderr.contains("must use `/` between directories"),"{c:?}")}
    }
}
#[test] fn manifests_use_exact_names(){
    let r=fresh_dir("portable-manifest");
    put(&r,"src/main.s20","module app\nmain = 1\n");put(&r,"fixtures/one.txt","1\n");
    for (entry,fixture,ok) in [("src/main.s20","fixtures/one.txt",true),("src/Main.s20","fixtures/one.txt",false),("src/main.s20","Fixtures/one.txt",false)]{
        put(&r,"spl.project",&format!("spl-project 1\ndialect spl20\nentry {entry}\noutput build/app.exe\ntest one\nstdout {fixture}\nend\n"));
        let c=spl(&r,&["project","check"]);assert_eq!(c.status==Some(0),ok,"{entry} {fixture}: {c:?}");
    }
}
#[test] fn cases_are_reported_in_manifest_order(){
    let r=fresh_dir("project-order");
    // Earlier cases take longer, so they finish last.
    put(&r,"app.s20","module app\nspin n = loop.while n 0 < acc n + acc 1\nmain args = self.spin res.match text.parse_i64 at args 0 it 0\n");
    let mut manifest="spl-project 1\ndialect spl20\nentry app.s20\noutput build/app.exe\n".to_owned();let mut want=String::new();
    for i in 0..12{
        let n=(12-i)*80_000;put(&r,&format!("out/{i}.txt"),&format!("{}\n",if i==5{7}else{n}));
        manifest+=&format!("test case-{i}\narg {n}\nstdout out/{i}.txt\nend\n");
        want+=&if i==5{format!("FAIL case-{i}: stdout differs at byte 0 (expected 2 bytes, actual {} bytes)\n",n.to_string().len()+1)}else{format!("PASS case-{i}\n")};
    }
    put(&r,"spl.project",&manifest);
    let t=spl(&r,&["project","test"]);
    assert_eq!(t.status,Some(3),"{t:?}");
    assert!(t.stderr.contains(&format!("{want}11/12 cases passed\n")),"{t:?}");
}
#[test] fn an_existing_build_directory_may_have_another_spelling(){
    let r=fresh_dir("portable-build");fs::create_dir(r.join("Build")).unwrap();
    put(&r,"app.s20","module app\nmain = 1\n");put(&r,"one.txt","1\n");
    put(&r,"spl.project","spl-project 1\ndialect spl20\nentry app.s20\noutput build/app.exe\ntest one\nstdout one.txt\nend\n");
    // On Linux this is another directory, and `build` is created beside it.
    let t=spl(&r,&["project","test"]);assert_eq!((t.status,t.stdout.as_str()),(Some(0),"PASS one\n1/1 cases passed\n"),"{t:?}");
}
