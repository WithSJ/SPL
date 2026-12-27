//! A job program as an HTTP server: `accept` waits for one request on an
//! allowed address, `respond` answers it (docs/FUTURE_PLAN.md, section 3).
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,io::{Read,Write},net::{TcpListener,TcpStream},path::Path,process::Command,time::{Duration,Instant}};
const APP:&str="module app\nrecord S step i64 last text args [text] log text\ninit args = S.new 0 \"\" args \"\"\nask s = if > S.step s 6 [] if == S.step s 6 [\"print\" S.log s] if == 0 % S.step s 2 [\"accept\" \"20\" at S.args s 0] [\"respond\" \"200\" S.last s \"x-n\" text.of S.step s]\nreply s status answer = S.new + S.step s 1 if and and == status 0 < S.step s 6 == 0 % S.step s 2 text.fmt \"{} {} [{}] {}\" [at answer 0 at answer 1 at answer 2 text.join res.match vec.slice answer 3 - len answer 3 it [] \",\"] S.last s S.args s text.concat S.log s text.fmt \"{} \" [text.of status]\n";
fn free()->String{format!("127.0.0.1:{}",TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port())}
/// Sends `raw` once the server listens, and returns the whole answer.
fn ask(at:&str,raw:&str)->String{
    let end=Instant::now()+Duration::from_secs(15);
    let mut s=loop{match TcpStream::connect(at){Ok(s)=>break s,Err(e)=>{assert!(Instant::now()<end,"{e}");std::thread::sleep(Duration::from_millis(20))}}};
    s.write_all(raw.as_bytes()).unwrap();let mut out=String::new();s.read_to_string(&mut out).unwrap();out
}
fn serve(r:&Path,interpret:bool){
    let at=free();let allow=format!("listen={at}");
    let args=["--allow",allow.as_str(),"--",at.as_str()];
    let mut c=if interpret{let mut c=Command::new(env!("CARGO_BIN_EXE_spl"));c.args(["run","app.s23"]);c}else{Command::new(r.join("build/app.exe"))};
    c.current_dir(r).args(args);
    let server=std::thread::spawn(move||run(&mut c));
    let a=ask(&at,"GET /a?x=1 HTTP/1.1\r\nHost: t\r\nX-Two: 2\r\n\r\n");
    assert!(a.starts_with("HTTP/1.1 200 OK\r\n")&&a.contains("\r\nx-n: 1\r\n"),"{a}");
    assert!(a.ends_with("\r\n\r\nGET /a?x=1 [] host,t,x-two,2"),"{a}");
    let b=ask(&at,"POST /form HTTP/1.1\r\nContent-Length: 6\r\n\r\nhi, \u{e9}");
    assert!(b.ends_with("\r\n\r\nPOST /form [hi, \u{e9}] content-length,6"),"{b}");
    let c=ask(&at,"NOT HTTP\r\n\r\n");
    assert!(c.starts_with("HTTP/1.1 400 Bad Request\r\n"),"{c}");
    let n=server.join().unwrap();
    // The bad request is status 6, so there is nothing to respond to: 2.
    assert_eq!((n.status,n.stdout.as_str()),(Some(0),"0 0 0 0 6 2 \n"),"{n:?}");
}
#[test]fn a_job_program_answers_http_requests(){
    let r=fresh_dir("job-serve");
    fs::write(r.join("app.s23"),APP).unwrap();
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    serve(&r,false);serve(&r,true);
    // Not allowed: accept is refused at once, and respond has nothing to answer.
    let at=free();
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--allow","net=127.0.0.1:1","--",at.as_str()]));
    assert_eq!(n.stdout,"1 2 1 2 1 2 \n","{n:?}");
    // `allow listen` lines declare it too, and flags may not go beyond them.
    fs::write(r.join("app.s23"),APP.replacen("module app\n",&format!("module app\nallow listen {at}\n"),1)).unwrap();
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--allow","listen=127.0.0.1:2","--",at.as_str()]));
    assert_eq!(n.status,Some(2),"{n:?}");assert!(n.stderr.contains("--allow listen=127.0.0.1:2 is more than the program's allow lines"),"{n:?}");
}
