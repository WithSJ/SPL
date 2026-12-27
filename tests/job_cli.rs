//! SPL23 job programs: `init`, `ask` and `reply` instead of `main`. Every
//! script runs compiled and interpreted, with the same result.
mod common;
use common::{fresh_dir, run, spl, Ran};
use std::{fs, io::{Read, Write}, net::TcpListener, path::Path, process::Command, time::{Duration, Instant}};

/// Carries out its arguments: commands separated by ";", words by "|". Each
/// answer is printed as "STATUS answer".
const RUNNER: &str = r#"module app
record S todo [text] i i64 say text
init args = S.new text.split text.join args "" ";" 0 ""
show n a = text.concat text.from_i64 n text.join map a text.concat " " it ""
ask s = if not text.eq S.say s "" ["print" S.say s] if >= S.i s len S.todo s [] text.split at S.todo s S.i s "|"
reply s n a = if text.eq S.say s "" S.new S.todo s + 1 S.i s self.show n a S.with_say s ""
"#;

fn build(name: &str, source: &str) -> std::path::PathBuf {
    let dir = fresh_dir(name);
    fs::write(dir.join("app.s23"), source).unwrap();
    let r = spl(&dir, &["--dialect", "spl23", "compile", "app.s23"]);
    assert_eq!(r.status, Some(0), "{r:?}");
    dir
}

fn compiled(dir: &Path, args: &[&str]) -> Ran { run(Command::new(dir.join("build/app.exe")).current_dir(dir).args(args)) }

fn both(dir: &Path, args: &[&str]) -> Ran {
    let first = compiled(dir, args);
    let second = spl(dir, &[&["run", "app.s23"], args].concat());
    assert_eq!(first, second, "{args:?}");
    first
}

#[test]
fn files_need_permission_and_stay_inside() {
    let dir = build("job-files", RUNNER);
    fs::create_dir_all(dir.join("in/sub")).unwrap();
    fs::create_dir_all(dir.join("काम 1")).unwrap();
    fs::write(dir.join("in/a.txt"), "नमस्ते\n").unwrap();
    fs::write(dir.join("in/raw"), [0u8, 255, 10]).unwrap();
    fs::write(dir.join("secret.txt"), "no").unwrap();
    let ask = |allow: &[&str], commands: &str| {
        let r = both(&dir, &[allow, &["--", commands]].concat());
        assert_eq!((r.status, r.stderr.as_str()), (Some(0), ""), "{commands}");
        r.stdout
    };
    assert_eq!(ask(&[], "read|in/a.txt;list|in;write|x|y;run|5|x;http|5|GET|http://localhost:1/|"), "1 not allowed\n".repeat(5));
    let read = ["--allow", "read=in"];
    assert_eq!(ask(&read, "read|in/a.txt;read_hex|in/raw;list|in"), "0 नमस्ते\n\n0 00ff0a\n0 a.txt raw sub/\n");
    let outside = ask(&read, "read|secret.txt;read|in/../secret.txt;read|in/none;read|in/raw;read|in/sub;write|in/new|x");
    assert_eq!(outside, "1 not allowed\n2 path is not plain\n3 entity not found\n8 not valid UTF-8\n2 is a directory\n1 not allowed\n");

    // Each of the two runs starts from the same files.
    let work = dir.join("काम 1");
    for interpreted in [false, true] {
        for entry in fs::read_dir(&work).unwrap() { fs::remove_file(entry.unwrap().path()).unwrap() }
        let commands = "append|काम 1/log|a;append|काम 1/log|b;write|काम 1/log|c;replace|काम 1/log|new;write_hex|काम 1/raw|00fF;write_hex|काम 1/bad|0;write|secret.txt|x;read|काम 1/log";
        let args = ["--allow", "write=काम 1", "--allow", "read=काम 1", "--", commands];
        let r = if interpreted { spl(&dir, &[&["run", "app.s23"], &args[..]].concat()) } else { compiled(&dir, &args) };
        assert_eq!(r, Ran::new(0, "0\n0\n4 entity already exists\n0\n0\n2 not hexadecimal\n1 not allowed\n0 new\n", ""));
        let mut names: Vec<_> = fs::read_dir(&work).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["log", "raw"]);
        assert_eq!(fs::read(work.join("raw")).unwrap(), [0, 255]);
    }
    assert_eq!(fs::read_to_string(dir.join("secret.txt")).unwrap(), "no");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("secret.txt"), dir.join("in/link")).unwrap();
        assert_eq!(ask(&read, "read|in/link"), "1 not allowed\n");
    }
    #[cfg(windows)]
    assert_eq!(ask(&read, "read|in/a.txt::$DATA;read|in/NUL;read|in/a.txt."), "2 path is not plain\n".repeat(3));
}

#[test]
fn programs_are_named_exactly_and_end_in_time() {
    let dir = build("job-run", RUNNER);
    let (shell, flag) = if cfg!(windows) { ("cmd", "/c") } else { ("sh", "-c") };
    let allow = format!("run={shell}");
    let ask = |command: &str| both(&dir, &["--allow", &allow, "--", command]);
    let r = ask(&format!("run|20|{shell}|{flag}|exit 7"));
    assert_eq!(r, Ran::new(0, "0 7  \n", ""));
    assert!(ask(&format!("run|20|{shell}|{flag}|echo hi")).stdout.starts_with("0 0 hi"));
    assert_eq!(ask("run|20|other").stdout, "1 not allowed\n");
    // The program itself is stopped; one that it started would go on.
    let (slow, args) = if cfg!(windows) { ("ping", "-n|20|127.0.0.1") } else { ("sleep", "20") };
    let start = Instant::now();
    assert_eq!(compiled(&dir, &["--allow", &format!("run={slow}"), "--", &format!("run|1|{slow}|{args}")]).stdout, "5 time is over\n");
    assert!(start.elapsed() < Duration::from_secs(10));
}

/// Answers one request per item and returns what was asked.
fn server(answers: Vec<&'static str>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let place = listener.local_addr().unwrap().to_string();
    let thread = std::thread::spawn(move || answers.into_iter().map(|answer| {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let (mut asked, mut buffer) = (Vec::new(), [0; 4096]);
        while !String::from_utf8_lossy(&asked).split_once("\r\n\r\n").is_some_and(|(head, body)| {
            let size = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap();
            body.len() >= size.parse().unwrap()
        }) {
            let n = stream.read(&mut buffer).unwrap();
            assert_ne!(n, 0);
            asked.extend_from_slice(&buffer[..n]);
        }
        stream.write_all(answer.as_bytes()).unwrap();
        String::from_utf8(asked).unwrap()
    }).collect());
    (place, thread)
}

#[test]
fn http_requests() {
    let dir = build("job-http", RUNNER);
    let answers = vec![
        "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 201 Made\r\nContent-Length: 7\r\nX-A: b\r\n\r\nनm\r\nEXTRA",
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3;x=1\r\nabc\r\n2\r\nde\r\n0\r\n\r\n",
        "HTTP/1.0 404 No\r\n\r\nto the end",
        "HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\ncut",
        "hello\r\n\r\n",
    ];
    for interpreted in [false, true] {
        let (place, thread) = server(answers.clone());
        let url = format!("http://{place}");
        let commands = format!("http|20|POST|{url}/a?b=1#c|body é|X-T|1;http|20|GET|{url}|;http|20|GET|{url}/x|;http|20|GET|{url}|;http|20|GET|{url}|;http|20|GET|{url}|\
            |A|b\r\nC: d;http|20|GET|https://{place}|;http|20|GET|http://user@{place}|;http|20|GET|{url}||Host|x;http|20|GET|http://127.0.0.1:1/|");
        let allow = format!("net={place}");
        let args = ["--allow", &allow, "--", &commands];
        let r = if interpreted { spl(&dir, &[&["run", "app.s23"], &args[..]].concat()) } else { compiled(&dir, &args) };
        assert_eq!(r, Ran::new(0, "0 201 नm\r\nE content-length 7 x-a b\n0 200 abcde transfer-encoding chunked\n0 404 to the end\n6 answer is cut off\n6 answer is not HTTP\n\
            2 bad header\n2 only http:// addresses\n2 bad address or method\n2 bad header\n1 not allowed\n", ""));
        let asked = thread.join().unwrap();
        assert_eq!(asked[0], format!("POST /a?b=1 HTTP/1.1\r\nHost: {place}\r\nConnection: close\r\nContent-Length: 7\r\nX-T: 1\r\n\r\nbody é"));
        assert!(asked[1].starts_with("GET / HTTP/1.1\r\n"));
    }
}

#[test]
fn replies_from_a_file_have_no_side_effects() {
    let dir = build("job-replay", RUNNER);
    fs::write(dir.join("replies.txt"), "0\ta\\tb\\n\n3\tentity not found\n").unwrap();
    let replay = |args: &[&str]| both(&dir, &[&["--input", "replies.txt", "--"], args].concat());
    assert_eq!(replay(&["write|x|1\n2;read|y"]), Ran::new(0, "write\tx\t1\\n2\nprint\t0 a\\tb\\n\nread\ty\nprint\t3 entity not found\n\n", ""));
    assert!(!dir.join("x").exists());
    assert_eq!(replay(&["time"]).stderr, "host: job: replies are left over after the end\n");
    assert_eq!(replay(&["time;time;time"]).stderr, "host: job: no reply left for `time`\n");
}

#[test]
fn exit_codes_and_mistakes() {
    let dir = build("job-exit", RUNNER);
    assert_eq!(both(&dir, &["--", "exit|7"]), Ran::new(7, "", ""));
    assert_eq!(both(&dir, &["--", "error|e;sleep|1"]), Ran::new(0, "0\n0\n", "e\n"));
    assert!(both(&dir, &["--", "sleep|0"]).stdout == "0\n");
    for wrong in ["exit|200", "exit|-1", "fly", "read", "http|5|GET|u|b|H", "run|x|y"] {
        let r = both(&dir, &["--", wrong]);
        assert_eq!(r.status, Some(3), "{wrong}: {r:?}");
        assert!(r.stderr.starts_with("host: job: `ask` returned an unknown or incomplete command: "), "{r:?}");
    }
    for (option, message) in [("read=none", "`none` is not a directory"), ("all", "requires KIND=VALUE"), ("fly=x", "expected read, write, run, net or listen")] {
        let r = both(&dir, &["--allow", option, "--", "time"]);
        assert_eq!(r.status, Some(2));
        assert!(r.stderr.contains(message), "{r:?}");
    }
}

#[test]
fn states_and_signatures() {
    let dir = build("job-count", "module app\ninit = [3]\nask s = if == at s 0 0 [\"exit\" \"4\"] [\"print\" text.from_i64 at s 0]\nreply s n a = [- at s 0 1]\n");
    assert_eq!(both(&dir, &[]), Ran::new(4, "3\n2\n1\n", ""));
    assert_eq!(both(&dir, &["--", "x"]).status, Some(2));
    for (source, message) in [
        ("init = 0\nask s = \"x\"\nreply s n a = s\n", "expected"),
        ("init = 0\nask s = [\"time\"]\nreply s n = s\n", "job program: `reply` takes the state, a status and an answer"),
    ] {
        fs::write(dir.join("app.s23"), format!("module app\n{source}")).unwrap();
        let r = spl(&dir, &["--dialect", "spl23", "check", "app.s23"]);
        assert_eq!(r.status, Some(1));
        assert!(r.stderr.contains(message), "{r:?}");
    }
}
