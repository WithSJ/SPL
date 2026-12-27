//! `map` and `keep` on several threads give the results and traps of one thread.
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("parallel-tests").join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Exit code, stdout and stderr with the given number of threads ("" for all).
fn run(source: &str, name: &str, flags: &[&str]) -> [(Option<i32>, String, String); 2] {
    let dir = folder(name);
    fs::write(dir.join("p.s23"), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_spl")).args(flags).args(["--dialect", "spl23", "compile", "p.s23", "-o", "p.exe"]).current_dir(&dir).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let results = ["1", ""].map(|threads| {
        let out = Command::new(dir.join("p.exe")).env("SPL_THREADS", threads).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
    });
    fs::remove_dir_all(&dir).unwrap();
    results
}
const WORK: &str = "work n = fold vec.range 0 3000 n % + * acc 31 it 1000003\n";

#[test]
fn results_keep_their_order() {
    let source = format!(
        "module p\nrecord R n i64 name text\n{WORK}\
         named s n = R.new work n text.concat s text.from_i64 n\n\
         heads s = map vec.range 0 900 text.at_or_dash s % work it 40\n\
         text.at_or_dash s i = res.match text.slice s i 1 it \"-\"\n\
         main = text.join [text.join map map vec.range 0 900 named \"n\" it R.name it \" \" \
         text.from_i64 sum map vec.range 0 900 work it text.from_i64 len keep vec.range 0 900 == 0 % work it 3 \
         text.join map keep text.split \"a bb ccc dddd eeeee\" \" \" > work text.len it 500000 text.concat it \"!\" \" \" \
         text.join heads \"zażółć gęślą jaźń\" \"\"] \"\\n\"\n"
    )
    .replace("text.at_or_dash", "at_or_dash");
    let [one, all] = run(&source, "order", &[]);
    assert_eq!(one.0, Some(0), "{}", one.2);
    assert_eq!(one, all);
    assert!(one.1.starts_with("n0 n1 n2 n3 "), "{}", &one.1[..40]);
}

#[test]
fn the_first_trap_in_the_list_wins() {
    // Item 300 takes long and divides by zero; items from 320 on overflow at once.
    let source = format!(
        "module p\n{WORK}one i = if == i 300 / fold vec.range 0 40 0 + acc work it 0 if >= i 320 * 9223372036854775807 i work i\n\
         main = len map vec.range 0 2000 one it\n"
    );
    let [one, all] = run(&source, "trap", &[]);
    assert_eq!((one.0, one.2.starts_with("trap[div-by-zero] at p.s23:3:")), (Some(101), true), "{}", one.2);
    assert_eq!(one, all);
    // Trap cards replay the program by call numbers, so it keeps to one thread.
    let [one, all] = run(&source, "card", &["--ai-view"]);
    assert_eq!(one, all);
    assert!(all.2.contains("one i=300"), "{}", all.2);
}

#[test]
fn workers_start_at_the_depth_of_the_list() {
    // The list is made 6 calls deep, so item 9995 is the first beyond 10,000.
    let source = "module p\ndown n = if == n 0 0 down - n 1\nhalf n = if == n 0 sum map vec.range 9000 LAST down it half - n 1\nmain = half 5\n";
    let [one, all] = run(&source.replace("LAST", "9994"), "depth", &[]);
    assert_eq!((one.0, one.1.as_str()), (Some(0), "0\n"), "{}", one.2);
    assert_eq!(one, all);
    let [one, all] = run(&source.replace("LAST", "9995"), "depth", &[]);
    assert_eq!((one.0, one.2.as_str()), (Some(101), "trap[limit] at p.s23:2:10\n"));
    assert_eq!(one, all);
}

#[test]
fn only_lists_with_slow_bodies_are_candidates() {
    let dir = folder("emit");
    for (body, parallel) in [("map vec.range 0 9 * it it", false), ("map vec.range 0 9 work it", true), ("map vec.range 0 9 sum vec.range 0 it", false), ("keep vec.range 0 9 any vec.range 0 it == it 3", true)] {
        fs::write(dir.join("p.s23"), format!("module p\n{WORK}main = len {body}\n")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_spl")).args(["--dialect", "spl23", "expand", "p.s23"]).current_dir(&dir).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(String::from_utf8(out.stdout).unwrap().contains("spl_parallel("), parallel, "{body}");
    }
    fs::remove_dir_all(&dir).unwrap();
}
