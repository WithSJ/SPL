//! `--json`: problems as one JSON line each, with a fix where known
//! (docs/PERMISSIONS_AND_JSON_ERRORS.md, part 2).
mod common;
use common::{fresh_dir,spl};
use std::fs;
#[test]fn check_errors_and_warnings_as_json(){
    let r=fresh_dir("json-check");
    fs::write(r.join("app.s23"),"module app\nmain = fold [1 2] + acc it\n").unwrap();
    let c=spl(&r,&["--dialect","spl23","check","app.s23","--json"]);
    assert_eq!(c.status,Some(1));
    assert!(c.stderr.starts_with(r#"{"file":"app.s23","line":2,"col":8,"error":"#),"{c:?}");
    assert!(c.stderr.trim_end().ends_with(r#","fix":"fold xs 0 + acc it"}"#),"{c:?}");
    assert_eq!(c.stderr.lines().count(),1,"{c:?}");
    // The flag may also come first; a warning is a JSON line with "warning".
    fs::write(r.join("app.s23"),"module app\nmain args input = let d fold text.split input \"\\n\" dict.empty 10 let o acc fold [\"x\"] o dict.set acc it dict.len o text.of dict.len d\n").unwrap();
    let c=spl(&r,&["--json","--dialect","spl23","check","app.s23"]);
    assert_eq!(c.status,Some(0),"{c:?}");
    assert!(c.stderr.starts_with(r#"{"file":"app.s23","line":2,"#)&&c.stderr.contains(r#""warning":"this loop step copies"#),"{c:?}");
    // Without the flag nothing changes.
    let c=spl(&r,&["--dialect","spl23","check","app.s23"]);
    assert!(c.stderr.starts_with("spl23: warning: app.s23:2:"),"{c:?}");
    // A usage error is one JSON line too.
    let c=spl(&r,&["--json","nonsense"]);
    assert_eq!(c.status,Some(2));assert!(c.stderr.starts_with(r#"{"error":"bad usage"#)&&c.stderr.lines().count()==1,"{c:?}");
}
