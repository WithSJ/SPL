//! Tests the command line and the path policy (SPEC.md sections 8 and 9).

mod common;

use common::{Ran, fresh_dir, run, spl};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const GOOD: &str = "spl0 demo\nfn i64 main() {\n  print 1\n  return 0\n}\n";
const BAD: &str = "spl0 demo\nfn i64 main() {\n  return true\n}\n";

/// A new root that holds `good.spl` and `bad.spl`.
fn root(test: &str) -> PathBuf {
    let dir = fresh_dir(test);
    fs::write(dir.join("good.spl"), GOOD).unwrap();
    fs::write(dir.join("bad.spl"), BAD).unwrap();
    dir
}

fn names(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Asserts exit status 2, silence on stdout and a one-line reason.
fn refused(dir: &Path, args: &[&str]) {
    let ran = spl(dir, args);
    assert_eq!((ran.status, &ran.stdout[..]), (Some(2), ""), "{args:?}");
    assert!(ran.stderr.starts_with("spl: "), "{args:?}: {}", ran.stderr);
    assert_eq!(ran.stderr.lines().count(), 1, "{args:?}: {}", ran.stderr);
}

#[test]
fn check_accepts_or_explains() {
    let dir = root("cli-check");
    assert_eq!(spl(&dir, &["check", "good.spl"]), Ran::new(0, "ok: demo\n", ""));
    assert_eq!(spl(&dir, &["check", "./good.spl"]), Ran::new(0, "ok: demo\n", ""));

    let line = "bad.spl:3:10: error[type]: expected i64, found bool\n";
    for args in [
        &["check", "bad.spl"][..],
        &["expand", "bad.spl"],
        &["expand", "bad.spl", "-o", "bad.rs"],
        &["compile", "bad.spl"],
        &["compile", "bad.spl", "-o", "bad.exe"],
    ] {
        assert_eq!(spl(&dir, args), Ran::new(1, "", line), "{args:?}");
    }
    assert_eq!(names(&dir), ["bad.spl", "good.spl"]);
}

#[test]
fn unreadable_sources_are_rejected() {
    let dir = root("cli-unreadable");
    fs::write(dir.join("latin.spl"), b"spl0 t # \xe9").unwrap();
    fs::write(dir.join("large.spl"), " ".repeat((1 << 20) + 1)).unwrap();
    for (file, start) in [("latin.spl", "1:10: error[lex]: "), ("large.spl", "1:1: error[limit]: ")]
    {
        let ran = spl(&dir, &["check", file]);
        assert_eq!(ran.status, Some(1), "{file}");
        assert!(ran.stderr.starts_with(&format!("{file}:{start}")), "{}", ran.stderr);
    }
}

#[test]
fn bad_usage_is_refused_with_help() {
    let dir = root("cli-usage");
    let help = spl(&dir, &["--help"]);
    assert_eq!(help.status, Some(0));
    assert!(help.stdout.starts_with("usage: spl check"));
    let version = format!("spl {} (spl0)\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(spl(&dir, &["--version"]), Ran::new(0, &version, ""));

    for args in [
        &[][..],
        &["check"],
        &["start", "good.spl"],
        &["check", "good.spl", "good.spl"],
        &["check", "good.spl", "-o", "x.exe"],
        &["expand", "good.spl", "-o"],
        &["expand", "good.spl", "x.rs"],
        &["compile", "-o", "x.exe", "good.spl"],
        &["compile", "good.spl", "-o", "x.exe", "y.exe"],
    ] {
        let expected = format!("spl: bad usage\n{}", help.stdout);
        assert_eq!(spl(&dir, args), Ran::new(2, "", &expected), "{args:?}");
    }
}

#[test]
fn expand_is_deterministic_and_safe() {
    let dir = root("cli-expand");
    let shown = spl(&dir, &["expand", "good.spl"]);
    assert_eq!((shown.status, &shown.stderr[..]), (Some(0), ""));
    assert_eq!(spl(&dir, &["expand", "good.spl"]), shown);
    assert!(shown.stdout.contains("\n#![forbid(unsafe_code)]\n"));
    assert!(shown.stdout.is_ascii());

    let wrote = Ran::new(0, "wrote good.rs\n", "");
    assert_eq!(spl(&dir, &["expand", "good.spl", "-o", "good.rs"]), wrote);
    assert_eq!(fs::read_to_string(dir.join("good.rs")).unwrap(), shown.stdout);
    assert_eq!(names(&dir.join("build")), [""; 0]);
}

#[test]
fn sources_must_be_plain_files_in_the_root() {
    let base = fresh_dir("cli-sources");
    let dir = root("cli-sources/root");
    fs::write(base.join("outside.spl"), GOOD).unwrap();
    fs::write(dir.join("good.txt"), GOOD).unwrap();
    fs::create_dir(dir.join("folder.spl")).unwrap();

    let absolute = dir.join("good.spl");
    for file in [
        absolute.to_str().unwrap(),
        "",
        ".",
        "/good.spl",
        "//good.spl",
        "../outside.spl",
        "../root/good.spl",
        "folder.spl/../good.spl",
        "missing.spl",
        "missing/good.spl",
        "good",
        "good.txt",
        "good.spl/",
        "good.spl.",
        "good.spl ",
        "good.spl:stream",
        "C:good.spl",
        "folder.spl",
        "NUL.spl",
        "g*.spl",
    ] {
        refused(&dir, &["check", file]);
    }
}

#[test]
fn outputs_stay_in_the_root_and_never_overwrite_sources() {
    let base = fresh_dir("cli-outputs");
    let dir = root("cli-outputs/root");
    fs::write(dir.join("mine.rs"), "keep").unwrap();
    fs::create_dir_all(dir.join("build/folder.rs")).unwrap();

    let absolute = dir.join("new.rs");
    for out in [
        absolute.to_str().unwrap(),
        "",
        "../new.rs",
        "/new.rs",
        "missing/new.rs",
        "new",
        "new.exe",
        "good.spl",
        "good.spl/new.rs",
        "mine.rs",
        "build/../new.rs",
        "build/folder.rs",
        ".hidden.rs",
        "con.rs",
        "new.rs:stream",
    ] {
        refused(&dir, &["expand", "good.spl", "-o", out]);
    }
    refused(&dir, &["compile", "good.spl", "-o", "new.rs"]);
    assert_eq!(names(&base), ["root"]);
    assert_eq!(names(&dir), ["bad.spl", "build", "good.spl", "mine.rs"]);
    assert_eq!(fs::read_to_string(dir.join("mine.rs")).unwrap(), "keep");

    // Files in `build`, at any depth, may be replaced.
    fs::create_dir(dir.join("build/deep")).unwrap();
    for out in ["build/new.rs", "build/deep/new.rs"] {
        fs::write(dir.join(out), "old").unwrap();
        let ran = spl(&dir, &["expand", "good.spl", "-o", out]);
        assert_eq!(ran, Ran::new(0, &format!("wrote {out}\n"), ""));
        assert!(fs::read_to_string(dir.join(out)).unwrap().contains("fn f_main("));
    }
}

#[test]
fn a_program_named_like_a_device_needs_an_explicit_output() {
    let dir = root("cli-device");
    fs::write(dir.join("device.spl"), GOOD.replace("demo", "nul")).unwrap();
    refused(&dir, &["compile", "device.spl"]);
    let ran = spl(&dir, &["compile", "device.spl", "-o", "device.exe"]);
    assert_eq!(ran, Ran::new(0, "wrote device.exe\n", ""));
}

#[test]
fn links_are_refused() {
    let base = fresh_dir("cli-links");
    let dir = root("cli-links/root");
    fs::create_dir(base.join("outside")).unwrap();
    fs::write(base.join("outside/good.spl"), GOOD).unwrap();
    fs::create_dir(dir.join("inside")).unwrap();
    fs::write(dir.join("inside/good.spl"), GOOD).unwrap();

    // Junctions need no privilege on Windows, symbolic links may.
    if cfg!(windows) {
        for (link, target) in [("junction_in", "inside"), ("junction_out", "..\\outside")] {
            let mut mklink = Command::new("cmd");
            mklink.args(["/D", "/C", "mklink", "/J", link, target]).current_dir(&dir);
            assert_eq!(run(&mut mklink).status, Some(0), "cannot create {link}");
            assert!(dir.join(link).join("good.spl").is_file());
            refused(&dir, &["check", &format!("{link}/good.spl")]);
            refused(&dir, &["expand", "good.spl", "-o", &format!("{link}/new.rs")]);
        }
    }
    for (link, target) in [
        ("link_in.spl", "good.spl"),
        ("link_out.spl", "../outside/good.spl"),
        ("link_dangling.spl", "missing.spl"),
    ] {
        match symlink(Path::new(target), &dir.join(link)) {
            Ok(()) => refused(&dir, &["check", link]),
            Err(e) => eprintln!("skipped {link}: {e}"),
        }
    }
    assert_eq!(names(&dir.join("inside")), ["good.spl"]);
    assert_eq!(names(&base.join("outside")), ["good.spl"]);
}

#[cfg(windows)]
fn symlink(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(target, link)
}

#[cfg(unix)]
fn symlink(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[test]
fn a_build_directory_that_is_a_link_is_refused() {
    if !cfg!(windows) {
        return;
    }
    let base = fresh_dir("cli-build-link");
    let dir = root("cli-build-link/root");
    fs::create_dir(base.join("outside")).unwrap();
    let mut mklink = Command::new("cmd");
    mklink.args(["/D", "/C", "mklink", "/J", "build", "..\\outside"]).current_dir(&dir);
    assert_eq!(run(&mut mklink).status, Some(0));

    refused(&dir, &["compile", "good.spl"]);
    refused(&dir, &["compile", "good.spl", "-o", "new.exe"]);
    refused(&dir, &["expand", "good.spl", "-o", "new.rs"]);
    refused(&dir, &["expand", "good.spl", "-o", "build/new.rs"]);
    assert_eq!(names(&base.join("outside")), [""; 0]);
    assert_eq!(names(&dir), ["bad.spl", "build", "good.spl"]);
}

#[test]
fn a_missing_rustc_is_reported_and_leaves_nothing_behind() {
    let dir = root("cli-rustc");
    let mut command = Command::new(env!("CARGO_BIN_EXE_spl"));
    command.args(["compile", "good.spl"]).current_dir(&dir).env("PATH", "");
    let ran = run(&mut command);
    assert_eq!((ran.status, &ran.stdout[..]), (Some(3), ""));
    assert!(ran.stderr.starts_with("spl: cannot run rustc: "), "{}", ran.stderr);
    assert_eq!(names(&dir.join("build")), [""; 0]);
}

#[test]
fn compile_leaves_only_the_executable() {
    let dir = root("cli-compile");
    let ran = spl(&dir, &["compile", "good.spl"]);
    assert_eq!(ran, Ran::new(0, "wrote build/demo.exe\n", ""));
    assert_eq!(names(&dir.join("build")), ["demo.exe"]);
    assert_eq!(names(&dir), ["bad.spl", "build", "good.spl"]);
    assert_eq!(run(&mut Command::new(dir.join("build/demo.exe"))), Ran::new(0, "1\n", ""));
}
