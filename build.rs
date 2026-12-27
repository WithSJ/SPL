//! Builds the native backend's runtime (src/native_rt.rs) into a static
//! library for the target `spl` is built for, and records the system
//! libraries it needs. `spl` embeds both, so building a native SPL program
//! later needs only a linker, not Rust.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=src/native_rt.rs");
    println!("cargo:rerun-if-changed=src/spl11_host_runtime.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let target = std::env::var("TARGET").expect("TARGET");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let lib = out.join("libsplrt.a");
    let built = Command::new(rustc)
        .args(["--edition=2024", "--crate-type=staticlib", "--crate-name=splrt", "-Copt-level=2", "-Cpanic=abort", "-Cdebuginfo=0"])
        .arg(format!("--target={target}"))
        .arg("--print=native-static-libs")
        .arg("-o").arg(&lib)
        .arg("src/native_rt.rs")
        .output()
        .expect("cannot run rustc for the native runtime");
    let notes = String::from_utf8_lossy(&built.stderr);
    if !built.status.success() {
        panic!("the native runtime did not build:\n{notes}");
    }
    // rustc prints `note: native-static-libs: -lgcc_s -lutil ...`.
    let libs = notes.lines().find_map(|l| l.split_once("native-static-libs:").map(|(_, r)| r.trim().to_owned())).unwrap_or_default();
    std::fs::write(out.join("splrt.libs"), libs).expect("cannot write the runtime's library list");
}
