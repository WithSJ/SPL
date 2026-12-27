//! A project may link more functions than one module may define.
mod common;
use common::{fresh_dir, run};
use std::fmt::Write as _;
use std::process::Command;

fn check(per_module: usize) -> common::Ran {
    let dir = fresh_dir(&format!("project-function-limit-{per_module}"));
    let mut main = String::from("module app\n");
    for m in 0..3 {
        let mut text = format!("module m{m}\nexport f0 i64 -> i64\n");
        for f in 0..per_module {
            let _ = writeln!(text, "f{f} n = + n {f}");
        }
        std::fs::write(dir.join(format!("m{m}.s20")), text).unwrap();
        let _ = writeln!(main, "import a{m} m{m}.s20");
    }
    main.push_str("main = a0.f0 a1.f0 a2.f0 1\n");
    std::fs::write(dir.join("main.s20"), main).unwrap();
    run(Command::new(env!("CARGO_BIN_EXE_spl"))
        .current_dir(&dir)
        .args(["--refine", "--dialect", "spl20", "check", "main.s20"]))
}

#[test]
fn modules_share_a_project_limit_above_128() {
    let ran = check(100);
    assert_eq!(ran.status, Some(0), "{ran:?}");
}

#[test]
fn one_module_is_still_limited_to_128() {
    assert_eq!(check(128).status, Some(0));
    let ran = check(129);
    assert_eq!(ran.status, Some(1), "{ran:?}");
    assert!(ran.stderr.contains("too many functions"), "{ran:?}");
}
