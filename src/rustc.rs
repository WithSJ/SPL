//! Builds a native executable from generated Rust.

use crate::paths::TempDir;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Compiles `rust` into an executable inside `temp`.
///
/// `rustc` is started directly, without a shell. The source goes through stdin and
/// no argument comes from the SPL program or the command line.
pub fn compile(rust: &str, temp: &TempDir) -> Result<PathBuf, String> {
    let exe = temp.path().join("program.exe");
    let temp_dir = std::env::current_dir()
        .map(|dir| dir.join(temp.path()))
        .map_err(|e| format!("cannot resolve the current directory: {e}"))?;

    let mut command = Command::new("rustc");
    command.args(["--edition=2024", "--crate-name=spl_program", "--crate-type=bin"]);
    // Generated code reports failures as values and never relies on unwinding.
    command.args(["-Copt-level=2", "-Cpanic=abort", "-Cstrip=symbols"]);
    if cfg!(windows) {
        command.arg("--target=x86_64-pc-windows-gnu");
    }
    command.arg("-o").arg(&exe).arg("-");
    // Keep the linker's temporary files inside the project as well.
    for name in ["TMP", "TEMP", "TMPDIR"] {
        command.env(name, &temp_dir);
    }
    command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());

    let mut child = command.spawn().map_err(|e| format!("cannot run rustc: {e}"))?;
    // `rustc` reads all of stdin before it reports anything. If it stops early, its
    // exit status explains why, so a write error needs no message of its own.
    let sent = child.stdin.take().map(|mut stdin| stdin.write_all(rust.as_bytes()));
    let output = child.wait_with_output().map_err(|e| format!("cannot run rustc: {e}"))?;
    if !output.status.success() || !matches!(sent, Some(Ok(()))) {
        let details = String::from_utf8_lossy(&output.stderr);
        return Err(format!("rustc failed with {}\n{details}", output.status));
    }
    Ok(exe)
}
