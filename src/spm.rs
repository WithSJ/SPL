//! SPM, the SPL package manager (see SPM.md).
//!
//! SPM is deliberately small and offline. A registry is an ordinary local
//! directory `REGISTRY/NAME/VERSION/` holding an `spl.package` manifest and
//! plain SPL source files. `spm install` copies the exact versions a project
//! requires (and what they require) into `pkg/NAME/` under the project root
//! and records a SHA-256 for every copied file in `spl.lock`. Sources then
//! import packages with ordinary root-relative paths such as
//! `import v pkg/vec3/vec3.s20`. Nothing is downloaded, built or run.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::paths::metadata_is_link;

pub const VERSION: &str = "0.1.0";
pub const DEPS_FILE: &str = "spl.deps";
pub const LOCK_FILE: &str = "spl.lock";
pub const PKG_DIR: &str = "pkg";
const MANIFEST: &str = "spl.package";
const MAX_TEXT: u64 = 256 * 1024;
const MAX_PACKAGES: usize = 64;
const MAX_FILES: usize = 32;

const USAGE: &str = "usage: spm [--registry DIR] COMMAND
commands:
  index                one line per package: the entry point for an AI
  doc NAME[/MODULE][.FN]  a library's modules, a module's API, or one function
  guide                how an AI should use SPM, in a few lines
  search [WORD]        list registry packages (newest version of each)
  info NAME [VERSION]  show a package's manifest and exported signatures
  add NAME [VERSION]   require a package in spl.deps (newest if no version)
  install              copy required packages into pkg/ and write spl.lock
  update NAME...       install, accepting new registry contents of NAME
  verify               check pkg/ files against spl.lock
  list                 list installed packages from spl.lock
  --version            print the SPM version";

/// A failure with its exit status: 1 rejected input, 2 usage, 3 I/O.
#[derive(Debug)]
pub struct Fail(pub u8, pub String);

type R<T> = Result<T, Fail>;

fn rejected<T>(message: impl Into<String>) -> R<T> {
    Err(Fail(1, message.into()))
}

fn io_fail(what: &str, path: &Path, e: std::io::Error) -> Fail {
    Fail(3, format!("cannot {what} `{}`: {e}", path.display()))
}

pub fn main(args: Vec<OsString>) -> ExitCode {
    let mut out = String::new();
    match run(args, &mut out) {
        Ok(()) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(Fail(status, message)) => {
            print!("{out}");
            eprintln!("spm: {message}");
            ExitCode::from(status)
        }
    }
}

/// Runs one command in the current directory, appending normal output to `out`.
pub fn run(args: Vec<OsString>, out: &mut String) -> R<()> {
    let mut words = Vec::new();
    for arg in args {
        match arg.into_string() {
            Ok(word) => words.push(word),
            Err(_) => return Err(Fail(2, "arguments must be UTF-8".into())),
        }
    }
    let mut registry_flag = None;
    if words.first().map(String::as_str) == Some("--registry") {
        if words.len() < 2 {
            return Err(Fail(2, USAGE.into()));
        }
        registry_flag = Some(PathBuf::from(words[1].clone()));
        words.drain(..2);
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--version"] => {
            let _ = writeln!(out, "spm {VERSION}");
            Ok(())
        }
        ["index"] => index(&registry(registry_flag)?, out),
        ["doc", target] => doc(&registry(registry_flag)?, target, out),
        ["guide"] => {
            out.push_str(GUIDE);
            Ok(())
        }
        ["search"] => search(&registry(registry_flag)?, "", out),
        ["search", word] => search(&registry(registry_flag)?, word, out),
        ["info", name] => info(&registry(registry_flag)?, name, None, out),
        ["info", name, version] => info(&registry(registry_flag)?, name, Some(version), out),
        ["add", name] => add(registry_flag, name, None, out),
        ["add", name, version] => add(registry_flag, name, Some(version), out),
        ["install"] => install(registry_flag, &[], out),
        ["update", names @ ..] if !names.is_empty() => install(registry_flag, names, out),
        ["verify"] => verify(out),
        ["list"] => list(out),
        _ => Err(Fail(2, USAGE.into())),
    }
}

// ---------------------------------------------------------------- versions

/// `MAJOR.MINOR.PATCH`, compared numerically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let parts: Vec<&str> = text.split('.').collect();
        if parts.len() != 3 {
            return None;
        }
        let mut n = [0u32; 3];
        for (slot, part) in n.iter_mut().zip(&parts) {
            if part.is_empty() || part.len() > 6 || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            if part.len() > 1 && part.starts_with('0') {
                return None;
            }
            *slot = part.parse().ok()?;
        }
        Some(Version(n[0], n[1], n[2]))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Lower-case ASCII letter, then lower-case letters, digits or `_`; at most 32.
pub fn valid_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && bytes[0].is_ascii_lowercase()
        && bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// A plain source file name such as `vec3.s20`.
fn valid_file(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    valid_name(stem)
        && ext.len() == 3
        && ext.starts_with('s')
        && ext[1..].bytes().all(|b| b.is_ascii_digit())
}

// --------------------------------------------------------------- manifests

/// Parsed line-oriented text: a header line, then `key value` lines.
fn parse_lines<'a>(text: &'a str, header: &str, what: &str) -> R<Vec<(usize, &'a str, &'a str)>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = Vec::new();
    let mut saw_header = false;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim_end_matches('\r');
        let number = index + 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if !saw_header {
            if line != header {
                return rejected(format!("{what}:{number}: expected `{header}`"));
            }
            saw_header = true;
            continue;
        }
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        lines.push((number, key, value));
    }
    if !saw_header {
        return rejected(format!("{what}: expected `{header}`"));
    }
    Ok(lines)
}

fn read_text(path: &Path) -> R<String> {
    let meta = fs::symlink_metadata(path).map_err(|e| io_fail("read", path, e))?;
    if !meta.is_file() {
        return Err(Fail(3, format!("`{}` is not a regular file", path.display())));
    }
    if meta.len() > MAX_TEXT {
        return rejected(format!("`{}` is larger than {MAX_TEXT} bytes", path.display()));
    }
    let bytes = fs::read(path).map_err(|e| io_fail("read", path, e))?;
    String::from_utf8(bytes).map_err(|_| Fail(1, format!("`{}` is not UTF-8", path.display())))
}

/// Writes a text file that `read_text` accepts again.
fn write_text(path: &Path, text: &str) -> R<()> {
    check_size(path, text)?;
    replace(path, text.as_bytes())
}

fn check_size(path: &Path, text: &str) -> R<()> {
    if text.len() as u64 > MAX_TEXT {
        return rejected(format!("`{}` would be larger than {MAX_TEXT} bytes", path.display()));
    }
    Ok(())
}

fn replace(path: &Path, bytes: &[u8]) -> R<()> {
    crate::paths::replace(path, bytes).map_err(|e| io_fail("write", path, e))
}

/// Like `exists`, for a project file: no directory on the way may be a link or,
/// where the system ignores case, have another spelling. Imports need the exact one.
fn installed(path: &Path) -> R<bool> {
    let mut step = PathBuf::new();
    for name in path {
        step.push(name);
        if !exists(&step)? {
            return Ok(false);
        }
        let found = fs::canonicalize(&step).map_err(|e| io_fail("inspect", &step, e))?;
        if let Some(found) = found.file_name().filter(|found| *found != name) {
            return rejected(format!("`{}` is named `{}`; rename it", step.display(), found.to_string_lossy()));
        }
    }
    Ok(true)
}

fn exists(path: &Path) -> R<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if metadata_is_link(&meta) => {
            rejected(format!("`{}` is a link", path.display()))
        }
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(io_fail("inspect", path, e)),
    }
}

/// One package version in a registry.
#[derive(Clone, Debug)]
pub struct Package {
    pub name: String,
    pub version: Version,
    pub dialect: String,
    pub summary: String,
    pub files: Vec<String>,
    pub requires: Vec<(String, Version)>,
    pub dir: PathBuf,
}

fn parse_require(value: &str, at: &str) -> R<(String, Version)> {
    let mut parts = value.split(' ');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(name), Some(version), None) if valid_name(name) => match Version::parse(version) {
            Some(v) => Ok((name.to_owned(), v)),
            None => rejected(format!("{at}: invalid version `{version}`")),
        },
        _ => rejected(format!("{at}: expected `require NAME MAJOR.MINOR.PATCH`")),
    }
}

fn load_package(registry: &Path, name: &str, version: Version) -> R<Package> {
    let dir = registry.join(name).join(version.to_string());
    let path = dir.join(MANIFEST);
    if !exists(&path)? {
        return rejected(format!("package {name} {version} is not in the registry"));
    }
    let what = format!("{name}/{version}/{MANIFEST}");
    let package = parse_package(&read_text(&path)?, &what, name, version, &dir)?;
    for file in &package.files {
        if !exists(&dir.join(file))? {
            return rejected(format!("{what}: missing file `{file}`"));
        }
    }
    Ok(package)
}

fn parse_package(text: &str, what: &str, name: &str, version: Version, dir: &Path) -> R<Package> {
    let mut package = Package {
        name: String::new(),
        version,
        dialect: String::new(),
        summary: String::new(),
        files: Vec::new(),
        requires: Vec::new(),
        dir: dir.to_owned(),
    };
    let mut seen_version = false;
    for (number, key, value) in parse_lines(text, "spl-package 1", what)? {
        let at = format!("{what}:{number}");
        match key {
            "name" if package.name.is_empty() => package.name = value.to_owned(),
            "version" if !seen_version => {
                seen_version = true;
                if Version::parse(value) != Some(version) {
                    return rejected(format!("{at}: version does not match its directory"));
                }
            }
            "dialect" if package.dialect.is_empty() => package.dialect = value.to_owned(),
            "summary" if package.summary.is_empty() => package.summary = value.to_owned(),
            "file" => {
                if !valid_file(value) || package.files.iter().any(|f| f == value) {
                    return rejected(format!("{at}: invalid or repeated file `{value}`"));
                }
                package.files.push(value.to_owned());
            }
            "require" => package.requires.push(parse_require(value, &at)?),
            _ => return rejected(format!("{at}: unexpected `{key}`")),
        }
    }
    if package.name != name {
        return rejected(format!("{what}: name must be `{name}`"));
    }
    if !seen_version {
        return rejected(format!("{what}: missing version"));
    }
    if !matches!(package.dialect.as_str(), "spl20" | "spl21" | "spl22" | "spl23") {
        return rejected(format!("{what}: dialect must be spl20, spl21, spl22 or spl23"));
    }
    if package.files.is_empty() || package.files.len() > MAX_FILES {
        return rejected(format!("{what}: needs 1 to {MAX_FILES} files"));
    }
    for file in &package.files {
        let ext = &file[file.len() - 3..];
        if ext != format!("s{}", &package.dialect[3..]) {
            return rejected(format!("{what}: `{file}` does not match dialect {}", package.dialect));
        }
    }
    Ok(package)
}

/// All versions of a package, oldest first.
fn versions(registry: &Path, name: &str) -> R<Vec<Version>> {
    let dir = registry.join(name);
    let mut found = Vec::new();
    if !exists(&dir)? {
        return Ok(found);
    }
    let entries = fs::read_dir(&dir).map_err(|e| io_fail("list", &dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| io_fail("list", &dir, e))?;
        if let Some(v) = entry.file_name().to_str().and_then(Version::parse) {
            found.push(v);
        }
    }
    found.sort();
    Ok(found)
}

/// Dialect of the project in the current directory, if there is one.
fn project_dialect() -> R<Option<String>> {
    let path = Path::new("spl.project");
    if !exists(path)? {
        return Ok(None);
    }
    let text = read_text(path)?;
    Ok(text.lines().find_map(|l| l.trim_end().strip_prefix("dialect ").map(str::to_owned)))
}

/// Whether a project of dialect `project` can import a package of dialect `package`.
fn usable(project: &str, package: &str) -> bool {
    project == package || (project == "spl23" && matches!(package, "spl20" | "spl22"))
}

/// Newest version that the current project can import; outside a project, the newest.
fn newest(registry: &Path, name: &str) -> R<Version> {
    let all = versions(registry, name)?;
    let Some(last) = all.last() else {
        return rejected(format!("package {name} is not in the registry"));
    };
    let Some(project) = project_dialect()? else { return Ok(*last) };
    for v in all.iter().rev() {
        if usable(&project, &load_package(registry, name, *v)?.dialect) {
            return Ok(*v);
        }
    }
    rejected(format!("package {name} has no version for a {project} project"))
}

fn names(registry: &Path) -> R<Vec<String>> {
    let entries = fs::read_dir(registry).map_err(|e| io_fail("list", registry, e))?;
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| io_fail("list", registry, e))?;
        if let Some(name) = entry.file_name().to_str() {
            if valid_name(name) {
                found.push(name.to_owned());
            }
        }
    }
    found.sort();
    Ok(found)
}

// ---------------------------------------------------------------- project

/// The project's `spl.deps`.
#[derive(Debug, Default)]
pub struct Deps {
    pub registry: Option<PathBuf>,
    pub requires: Vec<(String, Version)>,
}

fn read_deps() -> R<Option<Deps>> {
    let path = Path::new(DEPS_FILE);
    if !exists(path)? {
        return Ok(None);
    }
    let text = read_text(path)?;
    let mut deps = Deps::default();
    for (number, key, value) in parse_lines(&text, "spm-deps 1", DEPS_FILE)? {
        let at = format!("{DEPS_FILE}:{number}");
        match key {
            "registry" if deps.registry.is_none() && !value.is_empty() => {
                deps.registry = Some(PathBuf::from(value))
            }
            "require" => {
                let req = parse_require(value, &at)?;
                if deps.requires.iter().any(|(n, _)| *n == req.0) {
                    return rejected(format!("{at}: {} is required twice", req.0));
                }
                deps.requires.push(req);
            }
            _ => return rejected(format!("{at}: unexpected `{key}`")),
        }
    }
    Ok(Some(deps))
}

fn registry_from(flag: Option<PathBuf>, deps: Option<&Deps>) -> R<PathBuf> {
    let chosen = flag
        .or_else(|| deps.and_then(|d| d.registry.clone()))
        .or_else(|| std::env::var_os("SPM_REGISTRY").map(PathBuf::from));
    match chosen {
        Some(path) if path.is_dir() => Ok(path),
        Some(path) => Err(Fail(3, format!("registry `{}` is not a directory", path.display()))),
        None => Err(Fail(
            2,
            "no registry: pass --registry DIR, add `registry DIR` to spl.deps or set SPM_REGISTRY"
                .into(),
        )),
    }
}

fn registry(flag: Option<PathBuf>) -> R<PathBuf> {
    let deps = read_deps()?;
    registry_from(flag, deps.as_ref())
}

/// Every package the project needs, in a stable order (dependencies first).
pub fn resolve(registry: &Path, roots: &[(String, Version)]) -> R<Vec<Package>> {
    let mut chosen: BTreeMap<String, Package> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    // Depth-first with an explicit stack; `true` marks "children done".
    let mut stack: Vec<(String, Version, bool, String)> = roots
        .iter()
        .rev()
        .map(|(n, v)| (n.clone(), *v, false, DEPS_FILE.to_owned()))
        .collect();
    let mut visiting: Vec<String> = Vec::new();
    while let Some((name, version, done, by)) = stack.pop() {
        if done {
            visiting.retain(|n| *n != name);
            if !order.contains(&name) {
                order.push(name);
            }
            continue;
        }
        if let Some(existing) = chosen.get(&name) {
            if existing.version != version {
                return rejected(format!(
                    "{by} requires {name} {version}, but {name} {} is already required",
                    existing.version
                ));
            }
            if visiting.contains(&name) {
                return rejected(format!("dependency cycle through {name}"));
            }
            continue;
        }
        let package = load_package(registry, &name, version)?;
        visiting.push(name.clone());
        stack.push((name.clone(), version, true, by));
        for (dep, dv) in package.requires.iter().rev() {
            stack.push((dep.clone(), *dv, false, format!("{name} {version}")));
        }
        chosen.insert(name, package);
        if chosen.len() > MAX_PACKAGES {
            return rejected(format!("more than {MAX_PACKAGES} packages"));
        }
    }
    Ok(order.into_iter().map(|n| chosen.remove(&n).unwrap()).collect())
}

/// Are `a` and `b` one insertion, deletion, change or swap of neighbours apart?
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    match long.len() - short.len() {
        0 => {
            let diff: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
            diff.len() == 1 || diff.len() == 2 && diff[1] == diff[0] + 1 && a[diff[0]] == b[diff[1]] && a[diff[1]] == b[diff[0]]
        }
        1 => (0..long.len()).any(|i| long[..i] == short[..i] && long[i + 1..] == short[i..]),
        _ => false,
    }
}

/// Before a build: the installed packages still match `spl.lock`. A project
/// without `spl.lock` has nothing to check.
pub fn check_before_build() -> Result<(), String> {
    match read_lock() {
        Ok(None) => Ok(()),
        Ok(Some(lock)) => match drift(&lock) {
            Ok(p) if p.is_empty() => Ok(()),
            Ok(p) => Err(format!("installed packages differ from {LOCK_FILE}: {}; restore them with spm install", p.join(", "))),
            Err(Fail(_, m)) => Err(m),
        },
        Err(Fail(_, m)) => Err(m),
    }
}

// ------------------------------------------------------------------- lock

/// One locked file: project-relative path and SHA-256.
#[derive(Clone, Debug, PartialEq)]
pub struct LockedFile {
    pub path: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LockedPackage {
    pub name: String,
    pub version: Version,
    pub files: Vec<LockedFile>,
}

fn read_lock() -> R<Option<Vec<LockedPackage>>> {
    let path = Path::new(LOCK_FILE);
    if !exists(path)? {
        return Ok(None);
    }
    let text = read_text(path)?;
    let mut packages: Vec<LockedPackage> = Vec::new();
    for (number, key, value) in parse_lines(&text, "spm-lock 1", LOCK_FILE)? {
        let at = format!("{LOCK_FILE}:{number}");
        match key {
            "package" => {
                let (name, version) = parse_require(value, &at)?;
                packages.push(LockedPackage { name, version, files: Vec::new() });
            }
            "file" => {
                let Some(last) = packages.last_mut() else {
                    return rejected(format!("{at}: `file` before `package`"));
                };
                let (path, hash) = value.split_once(' ').unwrap_or((value, ""));
                let prefix = format!("{PKG_DIR}/{}/", last.name);
                let ok_path = path.strip_prefix(&prefix).is_some_and(|f| f == MANIFEST || valid_file(f));
                let ok_hash = hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
                if !ok_path || !ok_hash {
                    return rejected(format!("{at}: expected `file {prefix}FILE SHA256`"));
                }
                last.files.push(LockedFile { path: path.to_owned(), sha256: hash.to_owned() });
            }
            _ => return rejected(format!("{at}: unexpected `{key}`")),
        }
    }
    Ok(Some(packages))
}

fn render_lock(packages: &[LockedPackage]) -> String {
    let mut text = String::from("spm-lock 1\n# Written by spm install. Do not edit.\n");
    for p in packages {
        let _ = writeln!(text, "package {} {}", p.name, p.version);
        for f in &p.files {
            let _ = writeln!(text, "file {} {}", f.path, f.sha256);
        }
    }
    text
}

/// Hash of a project file, or None when it is missing.
fn file_hash(path: &Path) -> R<Option<String>> {
    if !installed(path)? {
        return Ok(None);
    }
    let meta = fs::symlink_metadata(path).map_err(|e| io_fail("inspect", path, e))?;
    if !meta.is_file() {
        return rejected(format!("`{}` is not a regular file", path.display()));
    }
    let bytes = fs::read(path).map_err(|e| io_fail("read", path, e))?;
    Ok(Some(sha256_hex(&bytes)))
}

/// Problems with installed files compared to the lock.
fn drift(lock: &[LockedPackage]) -> R<Vec<String>> {
    let mut problems = Vec::new();
    for p in lock {
        for f in &p.files {
            match file_hash(Path::new(&f.path))? {
                None => problems.push(format!("missing {}", f.path)),
                Some(h) if h != f.sha256 => problems.push(format!("changed {}", f.path)),
                Some(_) => {}
            }
        }
    }
    Ok(problems)
}

// ------------------------------------------------------------- AI docs

/// Printed by `spm guide`: the whole protocol an AI needs, kept tiny.
pub const GUIDE: &str = "SPM: SPL libraries for AI. Load only what the task needs:
1. spm index            one line per package
2. spm doc NAME         its functions: name params -> result: description; a library lists its modules
3. spm doc NAME/MODULE  the functions of one module
4. spm doc NAME.FN or NAME/MODULE.FN  one function with its source line
Use: spm add NAME; spm install; then import ALIAS as doc shows and call ALIAS.FN.
";

/// One exported item of a package source, from `#:` doc lines before `export`.
#[derive(Debug, PartialEq)]
pub struct ApiItem {
    pub name: String,
    /// The export line without `export `, e.g. `dot V V -> i64` or `record V`.
    pub sig: String,
    pub doc: String,
    /// The definition line `NAME params = body`, if any.
    pub source: String,
}

/// Package description and exported items of one SPL source.
pub fn api(text: &str) -> (String, Vec<ApiItem>) {
    let mut package_doc = String::new();
    let mut pending: Vec<&str> = Vec::new();
    let mut items: Vec<ApiItem> = Vec::new();
    let mut seen_code = false;
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if let Some(doc) = line.strip_prefix("#:") {
            // The first doc line before any code describes the package.
            if !seen_code && package_doc.is_empty() {
                package_doc = doc.trim().to_owned();
            } else {
                pending.push(doc.trim());
            }
            continue;
        }
        if line.starts_with("module ") || line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        seen_code = true;
        if let Some(sig) = line.strip_prefix("export ") {
            let name = sig.strip_prefix("record ").unwrap_or(sig);
            let name = name.split(' ').next().unwrap_or("").to_owned();
            items.push(ApiItem { name, sig: sig.to_owned(), doc: pending.join(" "), source: String::new() });
        } else if let Some((head, _)) = line.split_once(" = ") {
            let name = head.split(' ').next().unwrap_or("");
            if let Some(item) = items.iter_mut().find(|i| i.name == name && !i.sig.starts_with("record ")) {
                item.source = line.to_owned();
            }
        }
        pending.clear();
    }
    (package_doc, items)
}

/// One source file of a package: `png` for `png.s20`.
struct Module {
    name: String,
    file: String,
    doc: String,
    items: Vec<ApiItem>,
}

fn modules(p: &Package) -> R<Vec<Module>> {
    let mut found = Vec::new();
    for file in &p.files {
        let (doc, items) = api(&read_text(&p.dir.join(file))?);
        let name = file.split('.').next().unwrap_or(file).to_owned();
        found.push(Module { name, file: file.clone(), doc, items });
    }
    Ok(found)
}

/// A library with several modules is described by its manifest summary, a
/// single-module package by the `#:` line of its source.
fn describe<'a>(p: &'a Package, modules: &'a [Module]) -> &'a str {
    match modules {
        [only] if !only.doc.is_empty() => &only.doc,
        _ => &p.summary,
    }
}

fn index(registry: &Path, out: &mut String) -> R<()> {
    out.push_str("# SPL packages. spm doc NAME: functions. spm doc NAME.FN: one function.\n");
    for name in names(registry)? {
        let Ok(version) = newest(registry, &name) else { continue };
        let p = load_package(registry, &name, version)?;
        let _ = writeln!(out, "{name}: {}", describe(&p, &modules(&p)?));
    }
    Ok(())
}

/// The library that has a module called `name`, for `spm doc MODULE`.
fn library_of(registry: &Path, name: &str) -> R<Option<String>> {
    for library in names(registry)? {
        let Ok(version) = newest(registry, &library) else { continue };
        let p = load_package(registry, &library, version)?;
        if p.files.iter().any(|f| f.split('.').next() == Some(name)) {
            return Ok(Some(library));
        }
    }
    Ok(None)
}

fn write_items(items: &[ApiItem], out: &mut String) {
    for item in items {
        if item.doc.is_empty() {
            let _ = writeln!(out, "{}", item.sig);
        } else {
            let _ = writeln!(out, "{}: {}", item.sig, item.doc);
        }
    }
}

fn doc(registry: &Path, target: &str, out: &mut String) -> R<()> {
    let (path, function) = match target.split_once('.') {
        Some((n, f)) => (n, Some(f)),
        None => (target, None),
    };
    let (mut name, mut module) = match path.split_once('/') {
        Some((n, m)) => (n.to_owned(), Some(m.to_owned())),
        None => (path.to_owned(), None),
    };
    if !valid_name(&name) {
        return rejected(format!("invalid package name `{name}`"));
    }
    if module.is_none() && !exists(&registry.join(&name))? {
        if let Some(library) = library_of(registry, &name)? {
            module = Some(std::mem::replace(&mut name, library));
        }
    }
    let p = load_package(registry, &name, newest(registry, &name)?)?;
    let mut all = modules(&p)?;
    let title = describe(&p, &all).to_owned();
    let single = all.len() == 1;
    let mut shown = name.clone();
    if let Some(m) = &module {
        all.retain(|x| x.name == *m);
        if all.is_empty() {
            return rejected(format!("{name} has no module `{m}`; run spm doc {name}"));
        }
        shown = format!("{name}/{m}");
    }
    if let Some(f) = function {
        let Some(item) = all.iter().flat_map(|m| &m.items).find(|i| i.name == f) else {
            return rejected(format!("{shown} has no exported `{f}`; run spm doc {shown}"));
        };
        let _ = writeln!(out, "{shown}.{}", item.sig);
        if !item.doc.is_empty() {
            let _ = writeln!(out, "{}", item.doc);
        }
        if !item.source.is_empty() {
            let _ = writeln!(out, "{}", item.source);
        }
        return Ok(());
    }
    if module.is_none() {
        let _ = writeln!(out, "{} {}: {title}", p.name, p.version);
        if !single {
            // Library level: one line per module, functions one level down.
            let _ = writeln!(out, "import ALIAS pkg/{name}/MODULE.s{}", &p.dialect[3..]);
            let _ = writeln!(out, "modules, see spm doc {name}/MODULE:");
            for m in &all {
                let _ = writeln!(out, "{}: {}", m.name, m.doc);
            }
            return Ok(());
        }
    } else {
        let _ = writeln!(out, "{shown} {}: {}", p.version, all[0].doc);
    }
    let _ = writeln!(out, "import ALIAS pkg/{name}/{}", all[0].file);
    if single && !p.requires.is_empty() {
        let deps: Vec<&str> = p.requires.iter().map(|(n, _)| n.as_str()).collect();
        let _ = writeln!(out, "needs {}", deps.join(" "));
    }
    write_items(&all[0].items, out);
    Ok(())
}

// --------------------------------------------------------------- commands

fn summary_line(p: &Package) -> String {
    format!("{} {} {}  {}", p.name, p.version, p.dialect, p.summary)
}

fn search(registry: &Path, word: &str, out: &mut String) -> R<()> {
    for name in names(registry)? {
        let Ok(version) = newest(registry, &name) else { continue };
        let p = load_package(registry, &name, version)?;
        if word.is_empty() || p.name.contains(word) || p.summary.contains(word) {
            let _ = writeln!(out, "{}", summary_line(&p));
        }
    }
    Ok(())
}

fn info(registry: &Path, name: &str, version: Option<&str>, out: &mut String) -> R<()> {
    if !valid_name(name) {
        return rejected(format!("invalid package name `{name}`"));
    }
    let version = match version {
        Some(v) => Version::parse(v).ok_or_else(|| Fail(1, format!("invalid version `{v}`")))?,
        None => newest(registry, name)?,
    };
    let p = load_package(registry, name, version)?;
    let _ = writeln!(out, "{}", summary_line(&p));
    for (dep, v) in &p.requires {
        let _ = writeln!(out, "require {dep} {v}");
    }
    for file in &p.files {
        let _ = writeln!(out, "import {}/{}/{}", PKG_DIR, p.name, file);
        let text = read_text(&p.dir.join(file))?;
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.starts_with("export ") || line.starts_with("import ") {
                let _ = writeln!(out, "  {line}");
            }
        }
    }
    Ok(())
}

fn add(flag: Option<PathBuf>, name: &str, version: Option<&str>, out: &mut String) -> R<()> {
    if !valid_name(name) {
        return rejected(format!("invalid package name `{name}`"));
    }
    let deps = read_deps()?;
    let registry = registry_from(flag.clone(), deps.as_ref())?;
    let version = match version {
        Some(v) => Version::parse(v).ok_or_else(|| Fail(1, format!("invalid version `{v}`")))?,
        None => newest(&registry, name)?,
    };
    load_package(&registry, name, version)?;
    // A name one letter away from another package may be a fake.
    for other in names(&registry)? {
        if other != name && one_edit(&other, name) {
            let _ = writeln!(out, "note: `{name}` is one letter away from `{other}`; make sure `{name}` is the package you mean");
        }
    }
    let path = Path::new(DEPS_FILE);
    let mut text = match &deps {
        Some(d) => {
            if let Some((_, v)) = d.requires.iter().find(|(n, _)| n == name) {
                return rejected(format!("{DEPS_FILE} already requires {name} {v}"));
            }
            read_text(path)?
        }
        None => {
            let mut t = String::from("spm-deps 1\n");
            if let Some(r) = &flag {
                let _ = writeln!(t, "registry {}", r.display());
            }
            t
        }
    };
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let _ = writeln!(text, "require {name} {version}");
    write_text(path, &text)?;
    let _ = writeln!(out, "added {name} {version}; run spm install");
    Ok(())
}

fn install(flag: Option<PathBuf>, accept: &[&str], out: &mut String) -> R<()> {
    let Some(deps) = read_deps()? else {
        return rejected(format!("no {DEPS_FILE} here; run spm add NAME first"));
    };
    let registry = registry_from(flag, Some(&deps))?;
    let wanted = resolve(&registry, &deps.requires)?;
    let old = read_lock()?.unwrap_or_default();

    // Build the new lock from registry contents, before writing anything.
    let mut lock = Vec::new();
    let mut copies: Vec<(PathBuf, PathBuf)> = Vec::new();
    for p in &wanted {
        let mut files = Vec::new();
        let mut names: Vec<&str> = vec![MANIFEST];
        names.extend(p.files.iter().map(String::as_str));
        for file in names {
            let from = p.dir.join(file);
            let bytes = fs::read(&from).map_err(|e| io_fail("read", &from, e))?;
            let to = format!("{PKG_DIR}/{}/{file}", p.name);
            files.push(LockedFile { path: to.clone(), sha256: sha256_hex(&bytes) });
            copies.push((from, PathBuf::from(to)));
        }
        lock.push(LockedPackage { name: p.name.clone(), version: p.version, files });
    }
    let text = render_lock(&lock);
    check_size(Path::new(LOCK_FILE), &text)?;

    // A locked version is pinned: if the registry now holds other contents
    // for it, someone changed a published package (docs/SPM_SECURITY.md).
    for p in &lock {
        let Some(was) = old.iter().find(|o| o.name == p.name && o.version == p.version) else { continue };
        // A file the old lock leaves out is not a change: the lock may have been cut.
        let changed = was.files.iter().any(|f| p.files.iter().find(|n| n.path == f.path).is_none_or(|n| n.sha256 != f.sha256));
        if changed && !accept.contains(&p.name.as_str()) {
            return rejected(format!(
                "the registry copy of {} {} differs from {LOCK_FILE}; it may have been changed. Check it, then run spm update {}",
                p.name, p.version, p.name
            ));
        }
    }

    // Refuse to touch files that were edited by hand. A file that already holds
    // the new contents is fine: an earlier install may have stopped half-way.
    let new_files: BTreeMap<&str, &str> =
        lock.iter().flat_map(|p| &p.files).map(|f| (f.path.as_str(), f.sha256.as_str())).collect();
    let mut edited = Vec::new();
    for f in old.iter().flat_map(|p| &p.files) {
        let found = file_hash(Path::new(&f.path))?;
        if found.is_some_and(|h| h != f.sha256 && new_files.get(f.path.as_str()) != Some(&h.as_str())) {
            edited.push(format!("changed {}", f.path));
        }
    }
    if !edited.is_empty() {
        return rejected(format!(
            "installed files differ from {LOCK_FILE}; restore or remove them first: {}",
            edited.join(", ")
        ));
    }

    // A file that exists but is not in the old lock is someone else's: keep it,
    // unless it is exactly the file to install (say, spl.lock was lost).
    let old_paths: Vec<&str> =
        old.iter().flat_map(|p| p.files.iter().map(|f| f.path.as_str())).collect();
    let mut adopted = Vec::new();
    for (&path, &hash) in &new_files {
        if old_paths.contains(&path) || !installed(Path::new(path))? {
            continue;
        }
        if file_hash(Path::new(path))?.as_deref() != Some(hash) {
            return rejected(format!("`{path}` exists and is not managed by spm"));
        }
        adopted.push(path);
    }
    if exists(Path::new(PKG_DIR))? && !Path::new(PKG_DIR).is_dir() {
        return rejected(format!("`{PKG_DIR}` is not a directory"));
    }

    let mut changed = 0;
    for (from, to) in &copies {
        let bytes = fs::read(from).map_err(|e| io_fail("read", from, e))?;
        if file_hash(to)? == Some(sha256_hex(&bytes)) {
            continue;
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| io_fail("create", parent, e))?;
        }
        replace(to, &bytes)?;
        changed += 1;
    }

    // Remove files of packages that are no longer needed (they match the old lock).
    let new_paths: Vec<String> =
        lock.iter().flat_map(|p| p.files.iter().map(|f| f.path.clone())).collect();
    for p in &old {
        let mut removed_any = false;
        for f in &p.files {
            if !new_paths.contains(&f.path) && installed(Path::new(&f.path))? {
                fs::remove_file(&f.path).map_err(|e| io_fail("remove", Path::new(&f.path), e))?;
                removed_any = true;
                changed += 1;
            }
        }
        if removed_any {
            let dir = Path::new(PKG_DIR).join(&p.name);
            let _ = fs::remove_dir(&dir); // Only succeeds when empty.
        }
    }

    if read_lock()?.as_deref() != Some(lock.as_slice()) {
        write_text(Path::new(LOCK_FILE), &text)?;
    }
    for path in adopted {
        let _ = writeln!(out, "now managed: {path} (it was already there, unchanged)");
    }
    for p in &lock {
        let _ = writeln!(out, "{} {}", p.name, p.version);
    }
    let _ = writeln!(out, "installed {} packages, {} files changed", lock.len(), changed);
    Ok(())
}

fn verify(out: &mut String) -> R<()> {
    let Some(lock) = read_lock()? else {
        return rejected(format!("no {LOCK_FILE} here; run spm install"));
    };
    if let Some(deps) = read_deps()? {
        for (name, version) in &deps.requires {
            if !lock.iter().any(|p| p.name == *name && p.version == *version) {
                return rejected(format!("{LOCK_FILE} does not lock {name} {version}; run spm install"));
            }
        }
    }
    let problems = drift(&lock)?;
    if !problems.is_empty() {
        return rejected(problems.join("\n"));
    }
    // The manifests are unchanged, so they say what a complete lock holds.
    for p in &lock {
        let dir = Path::new(PKG_DIR).join(&p.name);
        let listed = |file: &str| p.files.iter().any(|f| f.path == format!("{PKG_DIR}/{}/{file}", p.name));
        let incomplete = |what: String| rejected(format!("{LOCK_FILE} does not lock {what}; run spm install"));
        if !listed(MANIFEST) {
            return incomplete(format!("{PKG_DIR}/{}/{MANIFEST}", p.name));
        }
        let what = format!("{PKG_DIR}/{}/{MANIFEST}", p.name);
        let package = parse_package(&read_text(&dir.join(MANIFEST))?, &what, &p.name, p.version, &dir)?;
        if let Some(file) = package.files.iter().find(|f| !listed(f)) {
            return incomplete(format!("{PKG_DIR}/{}/{file}", p.name));
        }
        for (name, version) in &package.requires {
            if !lock.iter().any(|q| q.name == *name && q.version == *version) {
                return incomplete(format!("{name} {version}, which {} requires", p.name));
            }
        }
    }
    let files: usize = lock.iter().map(|p| p.files.len()).sum();
    let _ = writeln!(out, "ok: {} packages, {files} files match {LOCK_FILE}", lock.len());
    Ok(())
}

fn list(out: &mut String) -> R<()> {
    let Some(lock) = read_lock()? else {
        return rejected(format!("no {LOCK_FILE} here; run spm install"));
    };
    for p in &lock {
        let _ = writeln!(out, "{} {}", p.name, p.version);
    }
    Ok(())
}

// ----------------------------------------------------------------- SHA-256

/// SHA-256 (FIPS 180-4) as lower-case hex.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(value);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn api_reads_doc_lines() {
        let src = "module m\n#: Package line.\n#: adds one\nexport inc i64 -> i64\nrecord P x i64\nexport record P\nexport bare -> i64\n# plain comment\ninc x = + x 1\nbare = 2\nhelper = 3\n";
        let (doc, items) = api(src);
        assert_eq!(doc, "Package line.");
        assert_eq!(items.len(), 3);
        assert_eq!((items[0].sig.as_str(), items[0].doc.as_str(), items[0].source.as_str()), ("inc i64 -> i64", "adds one", "inc x = + x 1"));
        assert_eq!((items[1].name.as_str(), items[1].doc.as_str()), ("P", ""));
        assert_eq!((items[2].sig.as_str(), items[2].source.as_str()), ("bare -> i64", "bare = 2"));
    }

    #[test]
    fn versions_and_names() {
        assert_eq!(Version::parse("1.2.3"), Some(Version(1, 2, 3)));
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("01.2.3").is_none());
        assert!(Version::parse("1.2.x").is_none());
        assert!(Version::parse("0.10.0") > Version::parse("0.9.9"));
        assert!(valid_name("vec3") && valid_name("text_x"));
        assert!(!valid_name("Vec3") && !valid_name("3d") && !valid_name("a-b") && !valid_name(""));
        assert!(valid_file("vec3.s20") && !valid_file("vec3.rs") && !valid_file("../x.s20"));
    }
}
