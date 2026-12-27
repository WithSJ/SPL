//! spl-mcp: the AI memory tools over MCP (JSON lines on stdin and stdout).
mod common;
use common::fresh_dir;
use std::{fs,io::Write,process::{Command,Stdio}};
#[test]fn session_builds_runs_and_asks(){
    let r=fresh_dir("mcp-session");
    fs::write(r.join("app.s23"),"module app\nindex hs name = opt.match vec.find_index hs text.eq it name it -1\nmain args = let hs [\"id\" \" score\"] at hs index hs at args 0\n").unwrap();
    let mut child=Command::new(env!("CARGO_BIN_EXE_spl-mcp")).current_dir(&r).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let requests=[
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"spl_build","arguments":{"file":"app.s23"}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"spl_ask","arguments":{"function":"app.index","args":["--","score"]}}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"spl_run","arguments":{"name":"../app"}}}"#,
        r#"{"jsonrpc":"2.0","id":6,"method":"nope"}"#,
    ];
    child.stdin.take().unwrap().write_all((requests.join("\n")+"\n").as_bytes()).unwrap();
    let out=String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    let lines:Vec<&str>=out.lines().collect();
    assert_eq!(lines.len(),6,"one reply per request with an id: {out}");
    assert!(lines[0].contains(r#""protocolVersion":"2025-06-18""#),"{}",lines[0]);
    for tool in ["spl_check","spl_map","spl_build","spl_run","spl_ask"]{assert!(lines[1].contains(&format!(r#""name":"{tool}""#)),"{}",lines[1])}
    assert!(lines[2].contains(r#""isError":false"#)&&lines[2].contains("wrote build/app.exe"),"{}",lines[2]);
    assert!(lines[3].contains(r#"call 1 app.index hs=[n=2: \"id\" \" score\"] name=\"score\" -> -1"#),"{}",lines[3]);
    assert!(lines[3].contains("exit 101"),"{}",lines[3]);
    assert!(lines[4].contains(r#""isError":true"#),"{}",lines[4]);
    assert!(lines[5].contains("-32601"),"{}",lines[5]);
}
