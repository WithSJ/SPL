//! Low-level networking for job programs: `tcp`, `udp` and `dns`, only to
//! addresses the operator allowed (docs/FUTURE_PLAN.md, section 3).
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,io::{Read,Write},net::{TcpListener,UdpSocket},process::Command};
const APP:&str="module app\nrecord S step i64 out text args [text]\ninit args = S.new 0 \"\" args\nask s = let a S.args s if == S.step s 0 [\"tcp\" \"5\" at a 0 \"6869\"] if == S.step s 1 [\"udp\" \"5\" at a 1 \"6869\"] if == S.step s 2 [\"dns\" \"localhost\"] if == S.step s 3 [\"tcp\" \"5\" \"127.0.0.1:9\" \"00\"] if == S.step s 4 [\"print\" S.out s] []\nreply s status answer = S.new + S.step s 1 text.concat S.out s text.fmt \"{}:{} \" [text.of status if and == status 0 < S.step s 2 at answer 0 \"-\"] S.args s\n";
#[test]fn tcp_udp_and_dns_to_allowed_addresses(){
    let r=fresh_dir("job-net");
    fs::write(r.join("app.s23"),APP).unwrap();
    let c=spl(&r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{c:?}");
    // A TCP server that answers what it got with "!" after it, and a UDP one.
    let tl=TcpListener::bind("127.0.0.1:0").unwrap();let tp=tl.local_addr().unwrap().port();
    let ul=UdpSocket::bind("127.0.0.1:0").unwrap();let up=ul.local_addr().unwrap().port();
    std::thread::spawn(move||for s in tl.incoming(){let mut s=s.unwrap();let mut b=Vec::new();s.read_to_end(&mut b).unwrap();b.push(b'!');s.write_all(&b).unwrap();});
    std::thread::spawn(move||loop{let mut b=[0;64];let (n,from)=ul.recv_from(&mut b).unwrap();ul.send_to(&b[..n],from).unwrap();});
    let (t,u)=(format!("127.0.0.1:{tp}"),format!("127.0.0.1:{up}"));
    let (nt,nu)=(format!("net={t}"),format!("net={u}"));
    let args=["--allow",nt.as_str(),"--allow",nu.as_str(),"--allow","net=localhost:1","--",t.as_str(),u.as_str()];
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(args));
    assert_eq!(n.stdout,"0:686921 0:6869 0:- 1:- \n","{n:?}");
    let i=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&r).args([&["run","app.s23"][..],&args].concat()));
    assert_eq!(i.stdout.trim_end(),n.stdout.trim_end(),"{i:?}");
    // Nothing allowed: every network command is refused with status 1.
    let n=run(Command::new(r.join("build/app.exe")).current_dir(&r).args(["--",t.as_str(),u.as_str()]));
    assert_eq!(n.stdout,"1:- 1:- 1:- 1:- \n","{n:?}");
}
