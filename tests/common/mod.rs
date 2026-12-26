//! Helpers for the integration tests. All files go below `build/test`.

#![allow(dead_code)] // Each test crate uses its own subset.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A finished process.
#[derive(Debug, PartialEq)]
pub struct Ran {
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    pub fn new(status: i32, stdout: &str, stderr: &str) -> Ran {
        Ran {
            status: Some(status),
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
        }
    }
}

pub fn run(command: &mut Command) -> Ran {
    let output = command.output().unwrap();
    Ran {
        status: output.status.code(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

/// An empty directory that belongs to one test.
pub fn fresh_dir(name: &str) -> PathBuf {
    use std::sync::OnceLock;
    static ROOT:OnceLock<PathBuf>=OnceLock::new();
    let root=ROOT.get_or_init(||{
        let base=Path::new(env!("CARGO_MANIFEST_DIR")).join("build/test");
        fs::create_dir_all(&base).unwrap();
        // Isolate each test executable while retaining intentional relative
        // relationships such as fixture/root and fixture/outside.
        for n in 0usize.. {
            let dir=base.join(format!("run-{}-{n}",std::process::id()));
            match fs::create_dir(&dir){
                Ok(())=>return dir,
                Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,
                Err(e)=>panic!("cannot create test fixture root: {e}"),
            }
        }
        unreachable!()
    });
    let dir=root.join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs the compiler with `dir` as its root.
pub fn spl(dir: &Path, args: &[&str]) -> Ran {
    run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(dir).args(args))
}

/// Compiles a program to a native executable and returns its path.
pub fn compile(test: &str, source: &str) -> PathBuf {
    let dir = fresh_dir(test);
    fs::write(dir.join("main.spl"), source).unwrap();
    let ran = spl(&dir, &["compile", "main.spl", "-o", "main.exe"]);
    assert_eq!(ran, Ran::new(0, "wrote main.exe\n", ""), "in {}", dir.display());
    dir.join("main.exe")
}

pub fn compile_and_run(test: &str, source: &str) -> Ran {
    run(&mut Command::new(compile(test, source)))
}
