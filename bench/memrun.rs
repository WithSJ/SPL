// memrun CMD ARGS...: runs CMD with stdout passed through and stderr dropped,
// then prints "maxrss_kb cpu_us" of the child on stderr. A tiny launcher, so
// the child's peak RSS is not inflated by the harness (fork of a big parent).
use std::process::{Command, Stdio};

#[repr(C)]
struct Timeval { sec: i64, usec: i64 }
#[repr(C)]
struct Rusage { utime: Timeval, stime: Timeval, maxrss: i64, rest: [i64; 13] }
unsafe extern "C" { fn getrusage(who: i32, usage: *mut Rusage) -> i32; }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let status = Command::new(&args[0]).args(&args[1..]).stderr(Stdio::null()).status().expect("spawn");
    let mut ru = Rusage { utime: Timeval { sec: 0, usec: 0 }, stime: Timeval { sec: 0, usec: 0 }, maxrss: 0, rest: [0; 13] };
    unsafe { getrusage(-1, &mut ru) };
    let cpu = (ru.utime.sec + ru.stime.sec) * 1_000_000 + ru.utime.usec + ru.stime.usec;
    eprintln!("{} {}", ru.maxrss, cpu);
    std::process::exit(status.code().unwrap_or(1));
}
