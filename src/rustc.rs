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
    build(rust, temp, exe)
}

/// SPL23: like [`compile`], but an unchanged program built by the same rustc
/// is copied from `build/.spl-cache` instead of being built again.
pub fn compile_cached(rust: &str, temp: &TempDir) -> Result<PathBuf, String> {
    let exe = temp.path().join("program.exe");
    let key = cache_key(rust);
    if let Some(key) = &key
        && cached(rust, key, &exe)
    {
        return Ok(exe);
    }
    let exe = build(rust, temp, exe)?;
    if let Some(key) = &key {
        store(rust, key, &exe);
    }
    Ok(exe)
}

/// Where finished builds are kept, inside the build folder of the project.
const CACHE_DIR: &str = "build/.spl-cache";
/// Builds kept; the oldest go first.
const CACHE_ENTRIES: usize = 16;
/// The flags below and the target are part of what makes an executable.
const FLAGS: [&str; 3] = ["-Copt-level=2", "-Cpanic=abort", "-Cstrip=symbols"];

/// The rustc version, flags and source, hashed; None when rustc cannot say
/// its version, so nothing is cached.
fn cache_key(rust: &str) -> Option<String> {
    use std::hash::{Hash, Hasher};
    let version = Command::new("rustc").arg("-vV").stderr(Stdio::null()).output().ok()?;
    if !version.status.success() {
        return None;
    }
    let mut hasher = std::hash::DefaultHasher::new();
    (version.stdout, FLAGS, cfg!(windows), rust).hash(&mut hasher);
    Some(format!("{:016x}", hasher.finish()))
}

/// Copies a cached build to `exe` when its stored source is exactly `rust`.
fn cached(rust: &str, key: &str, exe: &std::path::Path) -> bool {
    let dir = std::path::Path::new(CACHE_DIR);
    let same = std::fs::read(dir.join(format!("{key}.rs"))).is_ok_and(|s| s == rust.as_bytes());
    same && std::fs::copy(dir.join(format!("{key}.exe")), exe).is_ok()
}

/// Keeps a finished build. Any failure only means it is not cached.
fn store(rust: &str, key: &str, exe: &std::path::Path) {
    let dir = std::path::Path::new(CACHE_DIR);
    if std::fs::create_dir_all(dir).is_err() || std::fs::symlink_metadata(dir).map(|m| !m.is_dir()).unwrap_or(true) {
        return;
    }
    let part = dir.join(format!("{key}.part"));
    if std::fs::copy(exe, &part).is_err() || std::fs::rename(&part, dir.join(format!("{key}.exe"))).is_err() {
        let _ = std::fs::remove_file(&part);
        return;
    }
    let _ = std::fs::write(dir.join(format!("{key}.rs")), rust);
    // Keep the newest builds only.
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut builds: Vec<(std::time::SystemTime, std::path::PathBuf)> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "exe"))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .collect();
    builds.sort();
    let extra = builds.len().saturating_sub(CACHE_ENTRIES);
    for (_, path) in builds.into_iter().take(extra) {
        let _ = std::fs::remove_file(path.with_extension("rs"));
        let _ = std::fs::remove_file(path);
    }
}

fn build(rust: &str, temp: &TempDir, exe: PathBuf) -> Result<PathBuf, String> {
    let temp_dir = std::env::current_dir()
        .map(|dir| dir.join(temp.path()))
        .map_err(|e| format!("cannot resolve the current directory: {e}"))?;

    let mut command = Command::new("rustc");
    command.args(["--edition=2024", "--crate-name=spl_program", "--crate-type=bin"]);
    // Generated code reports failures as values and never relies on unwinding.
    command.args(FLAGS);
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
