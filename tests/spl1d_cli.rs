//! Host entrypoint and path-policy coverage for the opt-in R2 dialect.
mod common;
use common::{fresh_dir, run, spl};
use std::{fs, process::Command};

#[test]
fn both_dialects_are_explicit() {
    let dir = fresh_dir("r2-cli-version");
    let old = spl(&dir, &["--version"]);
    assert_eq!(old.status, Some(0));
    assert!(old.stdout.contains("(spl0)"));
    let new = spl(&dir, &["--dialect", "spl1d-r2", "--version"]);
    assert_eq!(new.status, Some(0));
    assert!(new.stdout.contains("(spl1d-r2)"));
    assert_eq!(spl(&dir, &["--dialect", "invalid", "--version"]).status, Some(2));
}

#[test]
fn check_and_expand_library_without_main() {
    let dir = fresh_dir("r2-cli-library");
    fs::write(dir.join("library.s1"), "f x = + x 1\n").unwrap();
    let c = spl(&dir, &["--dialect", "spl1d-r2", "check", "library.s1"]);
    assert_eq!(c.status, Some(0));
    assert_eq!(c.stdout, "f: (i64) -> i64\n");
    let a = spl(&dir, &["--dialect", "spl1d-r2", "expand", "library.s1"]);
    let b = spl(&dir, &["--dialect", "spl1d-r2", "expand", "library.s1"]);
    assert_eq!(a.status, Some(0));
    assert_eq!(a.stdout, b.stdout);
    assert!(a.stdout.contains("#![forbid(unsafe_code)]"));
    assert!(!a.stdout.contains("fn main("));
    let rejected = spl(&dir, &["--dialect", "spl1d-r2", "compile", "library.s1"]);
    assert_eq!(rejected.status, Some(1));
    assert!(rejected.stderr.contains("requires zero-argument main"));
}

#[test]
fn native_compile_uses_default_output_and_keeps_input() {
    let dir = fresh_dir("r2-cli-native");
    let text = "main = fold [1 2 3] {0 true} {+ get acc 0 it and get acc 1 > it 0}\n";
    fs::write(dir.join("demo.s1"), text).unwrap();
    let c = spl(&dir, &["--dialect", "spl1d-r2", "compile", "demo.s1"]);
    assert_eq!(c.status, Some(0), "{}", c.stderr);
    assert_eq!(c.stdout, "wrote build/demo.exe\n");
    assert_eq!(fs::read_to_string(dir.join("demo.s1")).unwrap(), text);
    let n = run(&mut Command::new(dir.join("build/demo.exe")));
    assert_eq!(n.status, Some(0));
    assert_eq!(n.stdout, "(6, true)\n");
}

#[test]
fn r2_source_and_output_paths_keep_legacy_policy() {
    let dir = fresh_dir("r2-cli-paths");
    fs::write(dir.join("a.s1"), "main = 1\n").unwrap();
    fs::write(dir.join("a.spl"), "main = 1\n").unwrap();
    assert_eq!(spl(&dir, &["check", "a.s1"]).status, Some(2));
    assert_eq!(spl(&dir, &["--dialect", "spl1d-r2", "check", "a.spl"]).status, Some(2));
    assert_eq!(spl(&dir, &["--dialect", "spl1d-r2", "expand", "a.s1", "-o", "../outside.rs"]).status, Some(2));
    assert_eq!(spl(&dir, &["--dialect", "spl1d-r2", "compile", "a.s1", "-o", "a.s1"]).status, Some(2));
}

#[test]
fn r2_bom_and_source_limit() {
    let dir = fresh_dir("r2-cli-input");
    fs::write(dir.join("bom.s1"), "\u{feff}main = true\n").unwrap();
    let c = spl(&dir, &["--dialect", "spl1d-r2", "check", "bom.s1"]);
    assert_eq!(c.status, Some(0));
    assert_eq!(c.stdout, "main: () -> bool\n");
    fs::write(dir.join("large.s1"), "x".repeat(128*1024+1)).unwrap();
    let c = spl(&dir, &["--dialect", "spl1d-r2", "check", "large.s1"]);
    assert_eq!(c.status, Some(1));
    assert!(c.stderr.contains("source too large"));
}
