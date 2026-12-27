//! Path policy (SPEC.md section 9): the tool reads and writes only inside the
//! current directory and never through a link.
//!
//! The checks run once, before a path is used. They catch mistakes and existing
//! links, not another process that changes the directory at the same time.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf, is_separator};

/// Holds default outputs and temporary files. Its files may be replaced.
const BUILD_DIR: &str = "build";

/// The canonical current directory.
pub struct Root(PathBuf);

/// A place where an output file may be put.
#[derive(Debug)]
pub struct Output(PathBuf);

impl Root {
    pub fn current() -> Result<Root, String> {
        match fs::canonicalize(".") {
            Ok(path) => Ok(Root(path)),
            Err(e) => Err(format!("cannot resolve the current directory: {e}")),
        }
    }

    /// Accepts an existing `.spl` file.
    pub fn source(&self, arg: &str) -> Result<PathBuf, String> {
        self.source_with_extension(arg, "spl")
    }

    /// Accepts an existing source file for an explicit dialect.
    pub fn source_with_extension(&self, arg: &str, extension: &str) -> Result<PathBuf, String> {
        let path = self.resolve(arg, extension)?;
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() && self.contains(&path) => Ok(path),
            Ok(_) => Err(format!("`{arg}` is not a regular file")),
            Err(e) => Err(format!("cannot open `{arg}`: {e}")),
        }
    }

    /// Strict existing fixture path for the local project tool.
    pub fn fixture(&self, arg: &str) -> Result<PathBuf, String> {
        let path = self.confined(arg)?;
        self.exact_name(&path)?;
        Ok(path)
    }

    /// The same for a file this tool made, whose directory may be spelled `Build`.
    pub fn confined(&self, arg: &str) -> Result<PathBuf, String> {
        if arg.len()>512 || arg.split('/').any(|name| !is_plain_name(name)) {
            return Err(format!("invalid plain fixture path: {}",arg.escape_debug()));
        }
        let mut path=PathBuf::new();
        for name in arg.split('/') {
            path.push(name);
            let meta=fs::symlink_metadata(&path).map_err(|e|format!("cannot inspect fixture `{arg}`: {e}"))?;
            if metadata_is_link(&meta) { return Err(format!("fixture `{arg}` leads through a link/reparse point")); }
        }
        let meta=fs::metadata(&path).map_err(|e|format!("cannot inspect fixture `{arg}`: {e}"))?;
        if !meta.is_file() || !self.contains(&path) { return Err(format!("fixture `{arg}` is not a confined regular file")); }
        Ok(path)
    }

    /// Accepts an existing source file named by another source file. Such a path
    /// must mean the same on every system, whatever this one tolerates.
    pub fn imported_source(&self, arg: &str, extension: &str) -> Result<PathBuf, String> {
        if arg.contains('\\') {
            return Err(format!("`{arg}` must use `/` between directories"));
        }
        let path = self.source_with_extension(arg, extension)?;
        self.exact_name(&path)?;
        Ok(path)
    }

    /// Windows and macOS find `lib/a.s20` as `Lib/A.s20` too; Linux does not.
    fn exact_name(&self, path: &Path) -> Result<(), String> {
        let found = fs::canonicalize(path).ok();
        match found.as_deref().and_then(|found| found.strip_prefix(&self.0).ok()) {
            Some(found) if found != path => {
                let names = |path: &Path| -> Vec<_> {
                    path.iter().map(|name| name.to_string_lossy().into_owned()).collect()
                };
                Err(format!(
                    "`{}` is named `{}`; use the exact name, other systems tell them apart",
                    names(path).join("/"),
                    names(found).join("/")
                ))
            }
            _ => Ok(()),
        }
    }

    /// Accepts a new file with the given extension in an existing directory, or
    /// any regular file in the build directory.
    pub fn output(&self, arg: &str, extension: &str) -> Result<Output, String> {
        let path = self.resolve(arg, extension)?;
        // Every output is prepared in the build directory first.
        if is_link(Path::new(BUILD_DIR)) {
            return Err(format!("`{BUILD_DIR}` is a link"));
        }
        let parent = parent(&path);
        if parent != Path::new(BUILD_DIR) && !(parent.is_dir() && self.contains(parent)) {
            return Err(format!("the directory of `{arg}` does not exist"));
        }
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Output(path)),
            Err(e) => Err(format!("cannot use `{arg}`: {e}")),
            Ok(meta) if meta.is_file() && is_in_build_dir(parent) => Ok(Output(path)),
            Ok(_) => Err(format!(
                "`{arg}` already exists; only files in `{BUILD_DIR}` are replaced"
            )),
        }
    }

    fn contains(&self, path: &Path) -> bool {
        fs::canonicalize(path).is_ok_and(|path| path.starts_with(&self.0))
    }

    /// Turns an argument into a relative path of plain names, none of them a link.
    fn resolve(&self, arg: &str, extension: &str) -> Result<PathBuf, String> {
        let mut path = PathBuf::new();
        for name in arg.split(is_separator).filter(|name| *name != ".") {
            if !is_plain_name(name) {
                return Err(format!(
                    "`{}` is not a plain relative path",
                    arg.escape_debug()
                ));
            }
            path.push(name);
            if is_link(&path) {
                return Err(format!("`{arg}` leads through a link"));
            }
        }
        if path.extension().is_none_or(|found| found != extension) {
            return Err(format!("`{arg}` must end in `.{extension}`"));
        }
        Ok(path)
    }
}

/// Replaces a file in one step: after a failure it is either old or new. The
/// file keeps its permissions; no other file is touched.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut serial = 0;
    let (temporary, mut file) = loop {
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(format!(".spm-{}-{serial}", std::process::id()));
        let temporary = path.with_file_name(name);
        match fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(file) => break (temporary, file),
            Err(e) if e.kind() == ErrorKind::AlreadyExists && serial < 100 => serial += 1,
            Err(e) => return Err(e),
        }
    };
    let kept = match fs::metadata(path) {
        Ok(old) => fs::set_permissions(&temporary, old.permissions()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    };
    let written = kept.and_then(|()| file.write_all(bytes));
    drop(file);
    written.and_then(|()| fs::rename(&temporary, path)).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

impl Output {
    /// Moves a finished temporary file into place. A link that appeared at the
    /// destination in the meantime is replaced, not followed.
    pub fn put(&self, finished: &Path) -> io::Result<()> {
        fs::rename(finished, &self.0)
    }

    /// The path with `/` as the separator on every host.
    pub fn display(&self) -> String {
        let names: Vec<_> = self.0.iter().map(|name| name.to_string_lossy()).collect();
        names.join("/")
    }
}

/// A private directory below the build directory, removed when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    /// Creates the build directory as well if needed. [`Root::output`] has already
    /// refused a build directory that is a link.
    pub fn new() -> io::Result<TempDir> {
        let build = Path::new(BUILD_DIR);
        match fs::create_dir(build) {
            Err(e) if !build.is_dir() => return Err(e),
            _ => {}
        }
        let mut serial = 0;
        loop {
            let path = build.join(format!(".tmp-{}-{serial}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(TempDir(path)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => serial += 1,
                Err(e) => return Err(e),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Symbolic links and, on Windows, junctions.
fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| metadata_is_link(&meta))
}

pub fn metadata_is_link(meta:&fs::Metadata)->bool {
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        meta.is_symlink() || (meta.file_attributes() & 0x400 != 0)
    }
    #[cfg(not(windows))] { meta.is_symlink() }
}

fn is_in_build_dir(dir: &Path) -> bool {
    match (fs::canonicalize(dir), fs::canonicalize(BUILD_DIR)) {
        (Ok(dir), Ok(build)) => dir.starts_with(build),
        _ => false,
    }
}

fn parent(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if parent != Path::new("") => parent,
        _ => Path::new("."),
    }
}

/// Rules out `..`, drives, streams, hidden files and Windows device names.
fn is_plain_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let device = match stem.strip_prefix("COM").or(stem.strip_prefix("LPT")) {
        Some(port) => port.len() == 1 && port.starts_with(|c: char| c.is_ascii_digit()),
        None => matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL"),
    };
    let is_word = |c: char| c == '_' || c.is_ascii_alphanumeric();
    name.starts_with(is_word)
        && !name.ends_with('.')
        && name.chars().all(|c| is_word(c) || matches!(c, '-' | '.'))
        && !device
}

#[cfg(test)]
mod tests {
    use super::is_plain_name;

    #[test]
    fn plain_names() {
        for name in ["a.spl", "a-b_1.rs", "_x", "7", "com", "com10.spl", "console.rs"] {
            assert!(is_plain_name(name), "{name}");
        }
        for name in [
            "", ".", "..", ".git", "a.", "a ", " a", "a b", "a:b", "C:", "a*", "a?", "é", "a\0",
            "-a", "a/b", "a\\b", "~x", "nul", "NUL.rs", "Con.spl", "aux.x.y", "com1", "LPT9.exe",
        ] {
            assert!(!is_plain_name(name), "{name}");
        }
    }
}
