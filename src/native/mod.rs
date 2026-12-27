//! The native backend: SPL's own machine code, linked with the runtime that
//! is built into `spl` (src/native_rt.rs) by the system linker. No Rust
//! toolchain is needed to build a native program.
//!
//! Only verified SIR reaches this backend (see [`crate::sir::build`]), so every
//! check the program needs is either in the SIR or covered by a proof that the
//! verifier accepted. This first version emits x86-64 for Linux (ELF) and
//! Windows (COFF), the two systems SPL supports.

pub mod codegen;
pub mod obj;
pub mod x64;

use crate::paths::TempDir;
use std::path::PathBuf;
use std::process::Command;

/// The runtime library and the system libraries it needs, for the target `spl` was built for.
const RUNTIME: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libsplrt.a"));
const RUNTIME_LIBS: &str = include_str!(concat!(env!("OUT_DIR"), "/splrt.libs"));

/// Why the native backend refuses on other processors.
pub const X64_ONLY: &str = "backend native: this first version makes x86-64 code for Linux and Windows only";

/// Builds `sir` into an executable inside `temp`.
pub fn compile(sir: &crate::sir::Module, files: &[(usize, String)], limits: crate::spl23_limits::Limits, temp: &TempDir) -> Result<PathBuf, String> {
    if !(cfg!(target_arch = "x86_64") && (cfg!(target_os = "linux") || cfg!(windows))) {
        return Err(X64_ONLY.into());
    }
    let windows = cfg!(windows);
    let settings = codegen::Settings { list: limits.list, depth: limits.depth, data: limits.data, windows };
    let code = codegen::generate(sir, files, settings);
    let object = obj::Object { code: &code.code, relocs: &code.relocs, rodata: &code.rodata, data: &code.data, exports: &code.exports };
    let (bytes, name) = if windows { (obj::coff(&object), "program.obj") } else { (obj::elf(&object), "program.o") };
    let dir = temp.path();
    let (obj_path, lib_path, exe) = (dir.join(name), dir.join("libsplrt.a"), dir.join("program.exe"));
    std::fs::write(&obj_path, bytes).map_err(|e| format!("cannot write the object file: {e}"))?;
    std::fs::write(&lib_path, RUNTIME).map_err(|e| format!("cannot write the runtime: {e}"))?;
    // The linker is started directly, without a shell; every argument is ours.
    let linker = if windows { "gcc" } else { "cc" };
    let mut command = Command::new(linker);
    command.arg("-o").arg(&exe).arg(&obj_path).arg(&lib_path);
    command.args(RUNTIME_LIBS.split_whitespace());
    command.args(["-s", "-Wl,--gc-sections"]);
    if !windows { command.arg("-Wl,-z,noexecstack"); }
    let output = command.output().map_err(|e| format!("cannot run the linker {linker}: {e}"))?;
    if !output.status.success() {
        return Err(format!("the linker {linker} failed with {}\n{}", output.status, String::from_utf8_lossy(&output.stderr)));
    }
    Ok(exe)
}
