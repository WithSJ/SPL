//! `gl.map` in compiled and interpreted programs. Systems without OpenGL 4.3
//! must say so with error code 5; the others must compute.
mod common;
use common::{Ran, fresh_dir, run, spl};
use std::{fs, path::Path, process::Command};

/// The same result from the native program and from `spl run`.
fn both(dir: &Path, source: &str) -> Ran {
    both_mode(dir, source, true)
}
fn both_mode(dir: &Path, source: &str, trusted: bool) -> Ran {
    let _ = fs::remove_file(dir.join("build/app.exe"));
    fs::write(dir.join("app.s23"), format!("module app\n{source}\n")).unwrap();
    let out = spl(dir, &["--dialect", "spl23", "compile", "app.s23"]);
    assert_eq!(out.status, Some(0), "{out:?}");
    let launch=|cmd: &mut Command| { cmd.current_dir(dir).env_remove("SPL_TRUSTED_GPU"); if trusted {cmd.env("SPL_TRUSTED_GPU","1");} run(cmd) };
    let native=launch(&mut Command::new(dir.join("build/app.exe")));
    assert_eq!(launch(Command::new(env!("CARGO_BIN_EXE_spl")).args(["run","app.s23"])),native,"{source}");
    native
}

#[test]
fn lists_from_the_graphics_card() {
    let dir = fresh_dir("gl-map");
    let probe = both(&dir, "main = gl.map \"float f(int i) { return x[i] * 2.0 + float(n); }\" 3 [1.5 -2.0 0.25]");
    if probe.stdout == "Err(Custom(5))\n" {
        assert_eq!(probe, Ran::new(0, "Err(Custom(5))\n", ""));
        println!("no supported robust GPU context; tested fallback only");
        return;
    }
    assert_eq!(probe, Ran::new(0, "Ok([6.0, -1.0, 3.5])\n", ""));
    println!("trusted compute confirmed on robust context in both native and interpreted modes");
    for (source, stdout) in [
        // Every width, more than one piece, and an empty input.
        ("pick xs = [at xs 0 at xs 1 at xs - len xs 1]\nmain = res.match gl.map \"vec3 f(int i) { return vec3(i, n, i % 7); }\" 21000 [] pick it []", "[0.0, 21000.0, 6.0]\n"),
        ("main = gl.map \"vec2 f(int i) { return vec2(i, 5 - i); }\" 2 []", "Ok([0.0, 5.0, 1.0, 4.0])\n"),
        ("main = res.match gl.map \"vec4 f(int i) { return vec4(1, 2, 3, i); }\" 16384 [] len it 0", "65536\n"),
        ("main = gl.map \"float f(int i) { return 1.0; }\" 0 [1.0]", "Ok([])\n"),
        // Numbers without a value in SPL, coming and going.
        ("main = gl.map \"float f(int i) { return 1.0 / x[0]; }\" 1 [0.0]", "Err(Overflow)\n"),
        ("main = gl.map \"float f(int i) { return 1.0; }\" 1 [1.0e200]", "Err(Overflow)\n"),
        // Two programs in turn, from the threads of a parallel map.
        ("one k = res.match gl.map if == 0 % k 2 \"float f(int i) { return float(i) + x[0]; }\" \"float f(int i) { return float(i) * x[0]; }\" 100 [float.from_i64 k] float.int at it 99 -1\nslow k = + one k * 0 fold vec.range 0 60000 0 % + acc it 7\nmain = sum map vec.range 0 40 slow it", "41960\n"),
    ] {
        assert_eq!(both(&dir, source), Ran::new(0, stdout, ""), "{source}");
    }
    let ran = both(&dir, "main = gl.map \"float f(int i) {\\n  return missing;\\n}\" 1 []");
    assert_eq!((ran.status, ran.stderr.starts_with("gl: "), ran.stderr.ends_with("\ntrap[gl] at app.s23:2:8\n")), (Some(101), true, true), "{ran:?}");
    assert!(ran.stderr.contains("missing"), "{ran:?}");
}

#[test]
fn trusted_gpu_is_opt_in() {
    let dir=fresh_dir("gl-opt-in");
    let s=r#"main = gl.map "float f(int i) { return 2.0; }" 1 []"#;
    assert_eq!(both_mode(&dir,s,false),Ran::new(0,"Err(Custom(5))\n",""));
}
#[test]
fn wrong_calls() {
    let dir = fresh_dir("gl-wrong");
    let ran = both(&dir, "main = gl.map \"int f(int i) { return i; }\" 1 []");
    assert_eq!(ran, Ran::new(101, "", "gl: the code must define float, vec2, vec3 or vec4 f(int i)\ntrap[gl] at app.s23:2:8\n"));
    assert_eq!(both(&dir, "main = gl.map \"float f(int i) { return 1.0; }\" -1 []"), Ran::new(101, "", "trap[domain] at app.s23:2:8\n"));
    assert_eq!(both(&dir, "main = gl.map \"vec2 f(int i) { return vec2(1); }\" 524289 []"), Ran::new(101, "", "trap[limit] at app.s23:2:8\n"));
}

#[test]
fn only_programs_that_use_it_allow_the_fixed_runtime() {
    let dir = fresh_dir("gl-header");
    for (body, first) in [("len [1]", "#![forbid(unsafe_code)]"), ("gl.map \"float f(int i) { return 1.0; }\" 1 []", "#![deny(unsafe_code)]")] {
        fs::write(dir.join("app.s23"), format!("module app\nmain = {body}\n")).unwrap();
        let out = spl(&dir, &["--dialect", "spl23", "expand", "app.s23"]);
        assert_eq!(out.stdout.lines().next(), Some(first));
        assert_eq!(out.stdout.contains("unsafe {"), first.contains("deny"));
    }
}
