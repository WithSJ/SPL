// SPL11 host runtime: a fixed, trusted template appended to generated programs.
//
// The generated `main` calls `spl_host_input` once, evaluates the pure SPL entry
// point, then calls `spl_host_finish` once. Nothing here is callable from SPL
// source, and there is no network, subprocess or general filesystem interface.
//
// Command line: [--input PATH] [--output PATH] [-- ARG...]
//
// Exit status: 2 for invalid usage, arguments or paths (syntax, links, wrong
// kind of file, outside the working directory); 3 for missing files, other I/O
// errors, invalid UTF-8, oversized data and output that already exists.
//
// Limitations:
// - The current working directory is a root trusted by the operator. This is not
//   a sandbox against another process changing that tree at the same time: checks
//   use paths, not directory handles, so a parent directory can be swapped
//   between its check and the open. Only the creation of the final output name
//   is atomic (`create_new`).
// - An input that is a hard link to a file outside the root is not detected.
// - A write that fails after the output was created can leave a partial new
//   file. It is reported with status 3 and is not removed.
// - Limits cover arguments, input and rendered output. There is no quota on the
//   memory or time used by the whole process.

const SPL_HOST_MAX_ARGS: usize = 64;
const SPL_HOST_MAX_ARG_BYTES: usize = 4096;
const SPL_HOST_MAX_ARGS_TOTAL: usize = 65_536;
const SPL_HOST_MAX_PATH_BYTES: usize = 512;
const SPL_HOST_MAX_DATA_BYTES: usize = 1_048_576;
/// The limit in force. Compiled programs have it built in; `spl run` sets it.
pub static SPL_HOST_DATA_LIMIT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(SPL_HOST_MAX_DATA_BYTES);
fn spl_host_data_limit() -> usize {
    SPL_HOST_DATA_LIMIT.load(std::sync::atomic::Ordering::Relaxed)
}

pub struct SplHostInput {
    pub args: Vec<String>,
    pub input: Option<String>,
    // SPL23 raw input: one element per byte, 0 to 255.
    pub bytes: Option<Vec<i64>>,
    // Validated relative path. `spl_host_finish` validates it again.
    pub output: Option<std::path::PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SplHostError {
    pub status: i32,
    pub message: String,
}

// A parsed command line. Paths are lists of validated plain components.
#[derive(Debug, PartialEq, Eq)]
struct SplHostPlan {
    args: Vec<String>,
    input: Option<Vec<String>>,
    output: Option<Vec<String>>,
}

pub fn spl_host_input(main_arity: usize, output_text: bool) -> SplHostInput {
    spl_host_input_mode(main_arity, usize::from(output_text), false)
}

// `output_mode`: 0 no --output, 1 text, 2 raw bytes (SPL23 `[i64]` result).
pub fn spl_host_input_mode(main_arity: usize, output_mode: usize, input_bytes: bool) -> SplHostInput {
    spl_host_input_args(main_arity, output_mode != 0, input_bytes, std::env::args_os().skip(1))
}

pub fn spl_host_input_args(
    main_arity: usize, output_text: bool, input_bytes: bool,
    raw: impl Iterator<Item = std::ffi::OsString>,
) -> SplHostInput {
    match spl_host_prepare(main_arity, output_text, input_bytes, raw) {
        Ok(host) => host,
        Err(error) => spl_host_fail(error),
    }
}

// Writes each element as one byte. Any element outside 0..=255 is a host failure
// and nothing is created.
pub fn spl_host_finish_bytes(values: &[i64], output: std::path::PathBuf) {
    let mut bytes = Vec::with_capacity(values.len());
    for &v in values {
        match u8::try_from(v) {
            Ok(b) => bytes.push(b),
            Err(_) => spl_host_fail(spl_host_failure("output byte outside 0..255")),
        }
    }
    if let Err(error) = spl_host_deliver_bytes(&bytes, &output) {
        spl_host_fail(error)
    }
}

pub fn spl_host_finish(value: String, output: Option<std::path::PathBuf>) {
    if let Err(error) = spl_host_deliver(&value, output.as_deref()) {
        spl_host_fail(error)
    }
}

pub fn spl_host_fail(error: SplHostError) -> ! {
    // `eprintln!` would panic if stderr were unusable and hide the exit status.
    let _ = std::io::Write::write_fmt(
        &mut std::io::stderr(),
        format_args!("host: {}\n", error.message),
    );
    std::process::exit(error.status)
}

pub fn spl_host_invalid(message: impl Into<String>) -> SplHostError {
    SplHostError { status: 2, message: message.into() }
}

fn spl_host_failure(message: impl Into<String>) -> SplHostError {
    SplHostError { status: 3, message: message.into() }
}

fn spl_host_io(action: &str, error: std::io::Error) -> SplHostError {
    spl_host_failure(format!("{action}: {}", error.kind()))
}

fn spl_host_prepare(
    main_arity: usize, output_text: bool, input_bytes: bool,
    raw: impl Iterator<Item = std::ffi::OsString>,
) -> Result<SplHostInput, SplHostError> {
    let plan = spl_host_parse(raw, main_arity, output_text)?;
    // Report an unusable output before running the program, without creating it.
    if let Some(parts) = &plan.output {
        spl_host_output_target(parts)?;
    }
    let raw = match &plan.input {
        Some(parts) => Some(spl_host_read_input(parts)?),
        None => None,
    };
    let (input, bytes) = match raw {
        Some(raw) if input_bytes => (None, Some(raw.into_iter().map(i64::from).collect())),
        Some(raw) => (
            Some(String::from_utf8(raw).map_err(|_| spl_host_failure("input is not valid UTF-8"))?),
            None,
        ),
        None => (None, None),
    };
    let output = plan.output.map(|parts| parts.iter().collect::<std::path::PathBuf>());
    Ok(SplHostInput { args: plan.args, input, bytes, output })
}

fn spl_host_parse(
    mut raw: impl Iterator<Item = std::ffi::OsString>,
    main_arity: usize,
    output_text: bool,
) -> Result<SplHostPlan, SplHostError> {
    if main_arity > 2 {
        return Err(spl_host_invalid("unsupported main arity"));
    }
    let mut input = None;
    let mut output = None;
    let mut args = Vec::new();
    while let Some(token) = raw.next() {
        let token = spl_host_utf8(token)?;
        match token.as_str() {
            "--" => {
                args = spl_host_payload(&mut raw)?;
                break;
            }
            "--input" => spl_host_path_flag("--input", &mut input, raw.next())?,
            "--output" => spl_host_path_flag("--output", &mut output, raw.next())?,
            other if other.starts_with('-') => return Err(spl_host_invalid("unknown option")),
            _ => return Err(spl_host_invalid("program arguments must follow `--`")),
        }
    }
    if main_arity == 0 && !args.is_empty() {
        return Err(spl_host_invalid("this program takes no arguments"));
    }
    if main_arity == 2 && input.is_none() {
        return Err(spl_host_invalid("this program requires --input PATH"));
    }
    if main_arity != 2 && input.is_some() {
        return Err(spl_host_invalid("this program does not accept --input"));
    }
    if !output_text && output.is_some() {
        return Err(spl_host_invalid("--output requires a program that returns text"));
    }
    Ok(SplHostPlan { args, input, output })
}

fn spl_host_utf8(token: std::ffi::OsString) -> Result<String, SplHostError> {
    token.into_string().map_err(|_| spl_host_invalid("argument is not valid Unicode"))
}

fn spl_host_path_flag(
    flag: &str,
    slot: &mut Option<Vec<String>>,
    value: Option<std::ffi::OsString>,
) -> Result<(), SplHostError> {
    if slot.is_some() {
        return Err(spl_host_invalid(format!("{flag} given more than once")));
    }
    let value = match value {
        Some(value) => spl_host_utf8(value)?,
        None => return Err(spl_host_invalid(format!("{flag} requires a path"))),
    };
    // Another runtime token here means that the path was left out.
    if matches!(value.as_str(), "--" | "--input" | "--output") {
        return Err(spl_host_invalid(format!("{flag} requires a path")));
    }
    *slot = Some(spl_host_path_parts(&value)?);
    Ok(())
}

fn spl_host_payload(
    raw: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<Vec<String>, SplHostError> {
    let mut args = Vec::new();
    let mut total = 0usize;
    for arg in raw {
        if args.len() == SPL_HOST_MAX_ARGS {
            return Err(spl_host_invalid("too many program arguments (limit 64)"));
        }
        let arg = spl_host_utf8(arg)?;
        if arg.len() > SPL_HOST_MAX_ARG_BYTES {
            return Err(spl_host_invalid("program argument is too long (limit 4096 bytes)"));
        }
        // Cannot overflow: at most 64 arguments of at most 4096 bytes.
        total += arg.len();
        if total > SPL_HOST_MAX_ARGS_TOTAL {
            return Err(spl_host_invalid("program arguments are too long (limit 65536 bytes)"));
        }
        args.push(arg);
    }
    Ok(args)
}

// Splits a relative path into plain components. Both separators are accepted on
// every platform. The character set excludes drives, alternate data streams,
// short names and spaces; the dot and empty-component rules exclude absolute,
// UNC, current-directory and parent paths.
pub fn spl_host_path_parts(path: &str) -> Result<Vec<String>, SplHostError> {
    if path.len() > SPL_HOST_MAX_PATH_BYTES {
        return Err(spl_host_invalid("path is too long (limit 512 bytes)"));
    }
    let mut parts = Vec::new();
    for part in path.split(|c: char| c == '/' || c == '\\') {
        let plain = !part.is_empty()
            && !part.starts_with('.')
            && !part.ends_with('.')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
        if !plain {
            return Err(spl_host_invalid("path must be relative with plain ASCII components"));
        }
        if spl_host_is_device(part) {
            return Err(spl_host_invalid("path uses a reserved device name"));
        }
        parts.push(part.to_owned());
    }
    Ok(parts)
}

// Windows reserves these names with any extension, so only the text before the
// first dot matters.
pub fn spl_host_is_device(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    match stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT")) {
        Some(number) => number.len() == 1 && matches!(number.as_bytes()[0], b'1'..=b'9'),
        None => false,
    }
}

fn spl_host_is_link(metadata: &std::fs::Metadata) -> bool {
    // Every reparse point counts on Windows, including junctions and mounts.
    #[cfg(windows)]
    let reparse = std::os::windows::fs::MetadataExt::file_attributes(metadata) & 0x400 != 0;
    #[cfg(not(windows))]
    let reparse = false;
    reparse || metadata.file_type().is_symlink()
}

fn spl_host_root() -> Result<std::path::PathBuf, SplHostError> {
    std::env::current_dir()
        .and_then(std::fs::canonicalize)
        .map_err(|e| spl_host_io("cannot resolve the working directory", e))
}

fn spl_host_confined(
    root: &std::path::Path,
    path: &std::path::Path,
) -> Result<std::path::PathBuf, SplHostError> {
    let canonical =
        std::fs::canonicalize(path).map_err(|e| spl_host_io("cannot resolve path", e))?;
    if canonical.starts_with(root) {
        Ok(canonical)
    } else {
        Err(spl_host_invalid("path is outside the working directory"))
    }
}

// Requires every component to be a real directory and returns the canonical path.
fn spl_host_directory(
    root: &std::path::Path,
    parts: &[String],
) -> Result<std::path::PathBuf, SplHostError> {
    let mut current = root.to_path_buf();
    for part in parts {
        current.push(part);
        let metadata = std::fs::symlink_metadata(&current)
            .map_err(|e| spl_host_io("cannot inspect directory", e))?;
        if spl_host_is_link(&metadata) {
            return Err(spl_host_invalid("path contains a link or reparse point"));
        }
        if !metadata.is_dir() {
            return Err(spl_host_invalid("path component is not a directory"));
        }
    }
    spl_host_confined(root, &current)
}

fn spl_host_split_last(parts: &[String]) -> Result<(&String, &[String]), SplHostError> {
    parts.split_last().ok_or_else(|| spl_host_invalid("path is empty"))
}

fn spl_host_read_input(parts: &[String]) -> Result<Vec<u8>, SplHostError> {
    let (name, directories) = spl_host_split_last(parts)?;
    let root = spl_host_root()?;
    let path = spl_host_directory(&root, directories)?.join(name);
    let metadata =
        std::fs::symlink_metadata(&path).map_err(|e| spl_host_io("cannot inspect input", e))?;
    if spl_host_is_link(&metadata) {
        return Err(spl_host_invalid("input is a link or reparse point"));
    }
    if !metadata.is_file() {
        return Err(spl_host_invalid("input is not a regular file"));
    }
    let path = spl_host_confined(&root, &path)?;
    let file = std::fs::File::open(path).map_err(|e| spl_host_io("cannot open input", e))?;
    // Check the opened file too, in case the name changed after the check above.
    let opened = file.metadata().map_err(|e| spl_host_io("cannot inspect input", e))?;
    if !opened.is_file() {
        return Err(spl_host_invalid("input is not a regular file"));
    }
    spl_host_read_bytes(file)
}

#[cfg(test)]
fn spl_host_read_text(reader: impl std::io::Read) -> Result<String, SplHostError> {
    String::from_utf8(spl_host_read_bytes(reader)?).map_err(|_| spl_host_failure("input is not valid UTF-8"))
}

// Reads one byte past the limit so that oversized data is rejected, never cut.
fn spl_host_read_bytes(reader: impl std::io::Read) -> Result<Vec<u8>, SplHostError> {
    let mut bytes = Vec::new();
    let mut limited = std::io::Read::take(reader, spl_host_data_limit() as u64 + 1);
    std::io::Read::read_to_end(&mut limited, &mut bytes)
        .map_err(|e| spl_host_io("cannot read input", e))?;
    if bytes.len() > spl_host_data_limit() {
        return Err(spl_host_failure(format!("input is too large (limit {} bytes)", spl_host_data_limit())));
    }
    Ok(bytes)
}

// Checks the parent directory and that nothing, not even a dangling link, has the
// output name. Creates nothing.
pub fn spl_host_output_target(parts: &[String]) -> Result<std::path::PathBuf, SplHostError> {
    let (name, directories) = spl_host_split_last(parts)?;
    let root = spl_host_root()?;
    let path = spl_host_directory(&root, directories)?.join(name);
    match std::fs::symlink_metadata(&path) {
        Ok(_) => Err(spl_host_failure("output already exists")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(path),
        Err(e) => Err(spl_host_io("cannot inspect output", e)),
    }
}

fn spl_host_deliver(value: &str, output: Option<&std::path::Path>) -> Result<(), SplHostError> {
    spl_host_check_output_size(value)?;
    let Some(output) = output else {
        return spl_host_print(value);
    };
    let text = output.to_str().ok_or_else(|| spl_host_invalid("path is not valid Unicode"))?;
    let path = spl_host_output_target(&spl_host_path_parts(text)?)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| spl_host_io("cannot create output", e))?;
    std::io::Write::write_all(&mut file, value.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| spl_host_io("cannot write output", e))
}

fn spl_host_deliver_bytes(value: &[u8], output: &std::path::Path) -> Result<(), SplHostError> {
    if value.len() > spl_host_data_limit() {
        return Err(spl_host_failure(format!("output is too large (limit {} bytes)", spl_host_data_limit())));
    }
    let text = output.to_str().ok_or_else(|| spl_host_invalid("path is not valid Unicode"))?;
    let path = spl_host_output_target(&spl_host_path_parts(text)?)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| spl_host_io("cannot create output", e))?;
    std::io::Write::write_all(&mut file, value)
        .and_then(|()| file.sync_all())
        .map_err(|e| spl_host_io("cannot write output", e))
}

fn spl_host_check_output_size(value: &str) -> Result<(), SplHostError> {
    if value.len() > spl_host_data_limit() {
        return Err(spl_host_failure(format!("output is too large (limit {} bytes)", spl_host_data_limit())));
    }
    Ok(())
}

fn spl_host_print(value: &str) -> Result<(), SplHostError> {
    let stdout = std::io::stdout();
    // The standard library ignores writes to a missing Windows stdout handle.
    #[cfg(windows)]
    if std::os::windows::io::AsRawHandle::as_raw_handle(&stdout).is_null() {
        return Err(spl_host_failure("standard output is not available"));
    }
    spl_host_write_line(&mut stdout.lock(), value)
        .map_err(|e| spl_host_io("cannot write standard output", e))
}

fn spl_host_write_line(writer: &mut impl std::io::Write, value: &str) -> std::io::Result<()> {
    writer.write_all(value.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()
}

// These tests are pure: they touch no files, processes or environment.
#[cfg(test)]
mod spl_host_tests {
    use super::*;

    fn parse(tokens: &[&str], arity: usize, text: bool) -> Result<SplHostPlan, SplHostError> {
        spl_host_parse(tokens.iter().map(std::ffi::OsString::from), arity, text)
    }

    fn assert_invalid(tokens: &[&str], arity: usize, text: bool) {
        match parse(tokens, arity, text) {
            Err(error) => assert_eq!(error.status, 2, "{tokens:?}"),
            Ok(plan) => panic!("accepted {tokens:?} as {plan:?}"),
        }
    }

    fn payload(args: &[String]) -> Result<SplHostPlan, SplHostError> {
        let mut tokens = vec!["--"];
        tokens.extend(args.iter().map(String::as_str));
        parse(&tokens, 1, false)
    }

    #[test]
    fn accepts_plain_relative_paths() {
        assert_eq!(spl_host_path_parts("a.txt").unwrap(), ["a.txt"]);
        assert_eq!(spl_host_path_parts("in/sub\\a-b_1.tar.gz").unwrap(), ["in", "sub", "a-b_1.tar.gz"]);
        for path in ["console", "com10.txt", "COM0", "lpt", "nul_1", "a..b"] {
            assert!(spl_host_path_parts(path).is_ok(), "{path}");
        }
        assert!(spl_host_path_parts(&"a".repeat(512)).is_ok());
    }

    #[test]
    fn rejects_unsafe_paths() {
        let paths = [
            "", ".", "..", "../a", "a/../b", "./a", "a/.", ".hidden", "a.", "a./b", "a//b", "a/",
            "/a", "\\a", "\\\\server\\share\\a", "\\\\?\\C:\\a", "C:\\a", "C:a", "a:stream",
            "a b", " a", "a ", "a\0", "a\n", "a*", "a?", "a~1", "\u{e9}", "COM\u{b9}",
        ];
        for path in paths {
            assert_eq!(spl_host_path_parts(path).unwrap_err().status, 2, "{path:?}");
        }
        assert_eq!(spl_host_path_parts(&"a".repeat(513)).unwrap_err().status, 2);
    }

    #[test]
    fn rejects_device_names() {
        for path in ["CON", "prn", "Aux.txt", "nul.tar.gz", "com1", "COM9.log", "lpt1", "dir/LPT9.x", "nul/a"] {
            assert_eq!(spl_host_path_parts(path).unwrap_err().status, 2, "{path}");
        }
    }

    #[test]
    fn parses_flags_and_literal_payload() {
        let plan = parse(&["--output", "o.txt", "--input", "d/i.txt", "--", "--input", "--", "", "x"], 2, true).unwrap();
        assert_eq!(plan.input.unwrap(), ["d", "i.txt"]);
        assert_eq!(plan.output.unwrap(), ["o.txt"]);
        assert_eq!(plan.args, ["--input", "--", "", "x"]);
    }

    #[test]
    fn rejects_bad_flags() {
        assert_invalid(&["x"], 1, true);
        assert_invalid(&["-x"], 1, true);
        assert_invalid(&["--help"], 1, true);
        assert_invalid(&["--output=o"], 1, true);
        assert_invalid(&["--output"], 1, true);
        assert_invalid(&["--output", "--", "x"], 1, true);
        assert_invalid(&["--input", "--output", "o"], 2, true);
        assert_invalid(&["--output", "a", "--output", "b"], 1, true);
        assert_invalid(&["--input", "a", "--input", "a"], 2, true);
        assert_invalid(&["--input", "a", "b"], 2, true);
        assert_invalid(&["--input", "../a"], 2, true);
    }

    #[test]
    fn enforces_arity_and_output_type() {
        for arity in [0, 1] {
            assert!(parse(&[], arity, false).is_ok());
            assert!(parse(&["--"], arity, false).is_ok());
            assert!(parse(&["--output", "o"], arity, true).is_ok());
            assert_invalid(&["--input", "i"], arity, true);
        }
        assert_invalid(&["--", "x"], 0, true);
        assert!(parse(&["--", "x"], 1, false).is_ok());
        assert_invalid(&[], 2, true);
        assert_invalid(&["--", "--input", "i"], 2, true);
        assert!(parse(&["--input", "i"], 2, false).is_ok());
        assert_invalid(&["--output", "o"], 1, false);
        assert_invalid(&[], 3, true);
    }

    #[test]
    fn enforces_payload_limits() {
        assert_eq!(payload(&vec![String::new(); 64]).unwrap().args.len(), 64);
        assert_eq!(payload(&vec![String::new(); 65]).unwrap_err().status, 2);
        // Limits count UTF-8 bytes, not characters.
        assert!(payload(&["\u{e9}".repeat(2048)]).is_ok());
        assert_eq!(payload(&["\u{e9}".repeat(2049)]).unwrap_err().status, 2);
        let mut full = vec!["a".repeat(4096); 16];
        assert!(payload(&full).is_ok());
        full.push("a".to_owned());
        assert_eq!(payload(&full).unwrap_err().status, 2);
    }

    #[test]
    fn reads_strict_bounded_text() {
        assert_eq!(spl_host_read_text(&b"\xef\xbb\xbfa\0\r\n"[..]).unwrap(), "\u{feff}a\0\r\n");
        assert_eq!(spl_host_read_text(&b"\xff"[..]).unwrap_err().status, 3);
        let mut data = vec![b'a'; SPL_HOST_MAX_DATA_BYTES];
        assert_eq!(spl_host_read_text(&data[..]).unwrap().len(), SPL_HOST_MAX_DATA_BYTES);
        data.push(b'a');
        assert_eq!(spl_host_read_text(&data[..]).unwrap_err().status, 3);
    }

    #[test]
    fn bounds_and_writes_output() {
        let mut value = "a".repeat(SPL_HOST_MAX_DATA_BYTES);
        assert!(spl_host_check_output_size(&value).is_ok());
        value.push('a');
        assert_eq!(spl_host_check_output_size(&value).unwrap_err().status, 3);

        let mut written = Vec::new();
        spl_host_write_line(&mut written, "a\u{e9}\n").unwrap();
        assert_eq!(written, "a\u{e9}\n\n".as_bytes());
        let mut full: &mut [u8] = &mut [0; 1];
        assert!(spl_host_write_line(&mut full, "ab").is_err());
    }
}
