//! Strict, versioned parser for SPL local project manifests.
//!
//! The parser is pure: it validates the text and shape of paths but never
//! touches the filesystem.
//!
//! ```text
//! spl-project 1
//! dialect spl11
//! entry src/main.s11
//! output build/app.exe
//!
//! test greets
//!   input tests/greets.in
//!   arg literal text, spaces and # preserved
//!   stdout tests/greets.out
//!   stderr tests/greets.err
//!   exit 0
//! end
//! ```
//!
//! The dialect is `spl11`, `spl14`, `spl15`, `spl16`, `spl17`, `spl18`,
//! `spl19`, `spl20`, `spl21` or `spl22`, and the entry must carry the matching `.s11`,
//! `.s14`, `.s15`, `.s16`, `.s17`, `.s18`, `.s19`, `.s20`, `.s21` or `.s22` extension.
//! `spl21` adds only that pair: the grammar and every limit are unchanged.

use std::fmt;

const MAX_SOURCE_BYTES: usize = 65_536;
const MAX_CASES: usize = 32;
const MAX_NAME_BYTES: usize = 48;
const MAX_PATH_BYTES: usize = 512;
const MAX_ARGS: usize = 64;
const MAX_ARG_BYTES: usize = 4_096;
const MAX_TOTAL_ARG_BYTES: usize = 65_536;

const HEADER: &str = "spl-project";
const VERSION: &str = "1";

struct Dialect {
    name: &'static str,
    extension: &'static str,
}

static DIALECTS: [Dialect; 11] = [
    Dialect {
        name: "spl11",
        extension: ".s11",
    },
    Dialect {
        name: "spl14",
        extension: ".s14",
    },
    Dialect {
        name: "spl15",
        extension: ".s15",
    },
    Dialect {
        name: "spl16",
        extension: ".s16",
    },
    Dialect {
        name: "spl17",
        extension: ".s17",
    },
    Dialect {
        name: "spl18",
        extension: ".s18",
    },
    Dialect {
        name: "spl19",
        extension: ".s19",
    },
    Dialect {
        name: "spl20",
        extension: ".s20",
    },
    Dialect {
        name: "spl21",
        extension: ".s21",
    },
    Dialect { name: "spl22", extension: ".s22" },
    Dialect { name: "spl23", extension: ".s23" },
];

impl Dialect {
    fn check_entry(&self, entry: &str, line: usize) -> Result<(), ManifestError> {
        if entry.ends_with(self.extension) {
            return Ok(());
        }
        fail(
            line,
            format!(
                "'entry' must name a {} file for dialect '{}'",
                self.extension, self.name
            ),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Validated dialect name: `spl11`, `spl14`, `spl15`, `spl16`, `spl17`,
    /// `spl18`, `spl19`, `spl20`, `spl21` or `spl22`, matching `entry`'s extension.
    pub dialect: String,
    pub entry: String,
    pub output: String,
    /// SPL23 only: `limit NAME VALUE` lines as `NAME=VALUE`, in order.
    pub limits: Vec<String>,
    /// SPL23 only: `backend rust` (the default) or `backend native`.
    pub backend: String,
    pub cases: Vec<Case>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    /// Fixture fed to standard input, if any.
    pub input: Option<String>,
    pub args: Vec<String>,
    /// Fixture holding the expected standard output.
    pub stdout: String,
    /// Fixture holding the expected standard error; `None` means empty.
    pub stderr: Option<String>,
    pub exit: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError {
    /// One-based source line.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ManifestError {}

fn fail<T>(line: usize, message: impl Into<String>) -> Result<T, ManifestError> {
    Err(ManifestError {
        line,
        message: message.into(),
    })
}

pub fn parse(source: &str) -> Result<Manifest, ManifestError> {
    if source.len() > MAX_SOURCE_BYTES {
        return fail(1, format!("manifest exceeds {MAX_SOURCE_BYTES} bytes"));
    }
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);

    let mut header_seen = false;
    let mut meta = Metadata::default();
    let mut cases: Vec<Case> = Vec::new();
    let mut open: Option<OpenCase> = None;
    let mut last_line = 1;

    for (index, raw) in body.split_inclusive('\n').enumerate() {
        let line = index + 1;
        last_line = line;

        let raw = match raw.strip_suffix('\n') {
            Some(terminated) => terminated.strip_suffix('\r').unwrap_or(terminated),
            None => raw,
        };
        if raw.contains('\r') {
            return fail(line, "bare carriage return is not allowed");
        }
        if raw.contains('\0') {
            return fail(line, "NUL character is not allowed");
        }

        // `arg` needs its trailing whitespace, so keep the untrimmed tail too.
        let indented = raw.trim_start_matches(is_blank);
        let text = indented.trim_end_matches(is_blank);
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let (key, rest) = text.split_at(text.find(is_blank).unwrap_or(text.len()));

        if !header_seen {
            if key != HEADER {
                return fail(line, format!("expected header '{HEADER} {VERSION}'"));
            }
            if single_value(key, rest, line)? != VERSION {
                return fail(
                    line,
                    format!("unsupported project version; expected '{HEADER} {VERSION}'"),
                );
            }
            header_seen = true;
            continue;
        }

        match open.take() {
            Some(case) if key == "end" => {
                if !rest.is_empty() {
                    return fail(line, "'end' takes no value");
                }
                cases.push(case.finish(line)?);
            }
            Some(mut case) => {
                case.field(key, rest, indented, line)?;
                open = Some(case);
            }
            None if key == "test" => {
                meta.require_complete(line)?;
                let name = single_value(key, rest, line)?;
                check_name(name, line)?;
                if cases.iter().any(|case| case.name == name) {
                    return fail(line, format!("duplicate test name '{name}'"));
                }
                if cases.len() == MAX_CASES {
                    return fail(line, format!("more than {MAX_CASES} tests"));
                }
                open = Some(OpenCase::new(name, line));
            }
            None => meta.field(key, rest, !cases.is_empty(), line)?,
        }
    }

    if !header_seen {
        return fail(last_line, format!("missing header '{HEADER} {VERSION}'"));
    }
    if let Some(case) = open {
        return fail(
            case.line,
            format!("test '{}' is missing its 'end'", case.name),
        );
    }
    meta.finish(cases, last_line)
}

#[derive(Default)]
struct Metadata {
    dialect: Option<&'static Dialect>,
    /// Path and its source line, so a later `dialect` can report a mismatch.
    entry: Option<(String, usize)>,
    output: Option<String>,
    limits: Vec<(String, usize)>,
    backend: Option<(String, usize)>,
}

impl Metadata {
    fn field(
        &mut self,
        key: &str,
        rest: &str,
        after_tests: bool,
        line: usize,
    ) -> Result<(), ManifestError> {
        if key == "limit" {
            if after_tests {
                return fail(line, "'limit' must appear before all tests");
            }
            let mut words = rest.split_whitespace();
            let (Some(name), Some(value), None) = (words.next(), words.next(), words.next()) else {
                return fail(line, "'limit' expects a name and a value, e.g. limit data 67108864");
            };
            let setting = format!("{name}={value}");
            crate::spl23_limits::Limits::default().set(&setting).map_err(|m| ManifestError { line, message: m })?;
            if self.limits.iter().any(|(s, _)| s.split('=').next() == Some(name)) {
                return fail(line, format!("duplicate 'limit {name}'"));
            }
            self.limits.push((setting, line));
            return Ok(());
        }
        if key == "backend" {
            if after_tests {
                return fail(line, "'backend' must appear before all tests");
            }
            if self.backend.is_some() {
                return fail(line, "duplicate 'backend'");
            }
            let value = single_value(key, rest, line)?;
            if !matches!(value, "rust" | "native") {
                return fail(line, "'backend' must be rust or native");
            }
            self.backend = Some((value.to_owned(), line));
            return Ok(());
        }
        let duplicate = match key {
            "dialect" => self.dialect.is_some(),
            "entry" => self.entry.is_some(),
            "output" => self.output.is_some(),
            HEADER => return fail(line, format!("duplicate '{HEADER}' header")),
            // A stray `end` (often written after a manifest with no tests)
            // closes nothing and changes nothing, so it is accepted.
            "end" if rest.is_empty() => return Ok(()),
            "input" | "arg" | "stdout" | "stderr" | "exit" | "end" => {
                return fail(line, format!("'{key}' is only allowed inside a test"));
            }
            _ => return unknown_key(key, line),
        };
        if duplicate {
            return fail(line, format!("duplicate '{key}'"));
        }
        if after_tests {
            return fail(line, format!("'{key}' must appear before all tests"));
        }

        let value = single_value(key, rest, line)?;
        match key {
            "dialect" => {
                let Some(dialect) = DIALECTS.iter().find(|known| known.name == value) else {
                    return fail(
                        line,
                        "unsupported dialect; expected 'spl11', 'spl14', 'spl15', 'spl16', 'spl17', 'spl18', 'spl19', 'spl20', 'spl21' or 'spl22'",
                    );
                };
                if let Some((entry, entry_line)) = &self.entry {
                    dialect.check_entry(entry, *entry_line)?;
                }
                self.dialect = Some(dialect);
            }
            "entry" => {
                check_path(key, value, line)?;
                if let Some(dialect) = self.dialect {
                    dialect.check_entry(value, line)?;
                } else if !DIALECTS
                    .iter()
                    .any(|known| value.ends_with(known.extension))
                {
                    return fail(
                        line,
                        "'entry' must name a .s11, .s14, .s15, .s16, .s17, .s18, .s19, .s20, .s21 or .s22 file",
                    );
                }
                self.entry = Some((value.to_owned(), line));
            }
            _ => {
                check_path(key, value, line)?;
                let valid = value
                    .strip_prefix("build/")
                    .is_some_and(|file| !file.contains('/') && file.ends_with(".exe"));
                if !valid {
                    return fail(line, "'output' must have the form build/<filename>.exe");
                }
                self.output = Some(value.to_owned());
            }
        }
        Ok(())
    }

    fn require_complete(&self, line: usize) -> Result<(), ManifestError> {
        let missing = if self.dialect.is_none() {
            "dialect"
        } else if self.entry.is_none() {
            "entry"
        } else if self.output.is_none() {
            "output"
        } else {
            return Ok(());
        };
        fail(line, format!("missing required '{missing}'"))
    }

    fn finish(self, cases: Vec<Case>, line: usize) -> Result<Manifest, ManifestError> {
        self.require_complete(line)?;
        if let (Some(dialect), Some((_, limit_line))) = (self.dialect, self.limits.first()) {
            if dialect.name != "spl23" {
                return fail(*limit_line, "'limit' requires dialect spl23");
            }
        }
        if let (Some(dialect), Some((_, backend_line))) = (self.dialect, &self.backend) {
            if dialect.name != "spl23" {
                return fail(*backend_line, "'backend' requires dialect spl23");
            }
        }
        let backend = self.backend.map_or_else(|| "rust".to_owned(), |(b, _)| b);
        let limits = self.limits.into_iter().map(|(s, _)| s).collect();
        match (self.dialect, self.entry, self.output) {
            (Some(dialect), Some((entry, _)), Some(output)) => Ok(Manifest {
                dialect: dialect.name.to_owned(),
                entry,
                output,
                limits,
                backend,
                cases,
            }),
            _ => fail(line, "incomplete project metadata"),
        }
    }
}

struct OpenCase {
    line: usize,
    name: String,
    input: Option<String>,
    args: Vec<String>,
    arg_bytes: usize,
    stdout: Option<String>,
    stderr: Option<String>,
    exit: Option<u8>,
}

impl OpenCase {
    fn new(name: &str, line: usize) -> Self {
        Self {
            line,
            name: name.to_owned(),
            input: None,
            args: Vec::new(),
            arg_bytes: 0,
            stdout: None,
            stderr: None,
            exit: None,
        }
    }

    fn field(
        &mut self,
        key: &str,
        rest: &str,
        indented: &str,
        line: usize,
    ) -> Result<(), ManifestError> {
        let slot = match key {
            "arg" => return self.arg(indented, line),
            "exit" => {
                if self.exit.is_some() {
                    return fail(line, "duplicate 'exit'");
                }
                self.exit = Some(parse_exit(single_value(key, rest, line)?, line)?);
                return Ok(());
            }
            "input" => &mut self.input,
            "stdout" => &mut self.stdout,
            "stderr" => &mut self.stderr,
            "test" => return fail(line, "tests cannot be nested; expected 'end' first"),
            "dialect" | "entry" | "output" | "backend" | HEADER => {
                return fail(line, format!("'{key}' is not allowed inside a test"));
            }
            _ => return unknown_key(key, line),
        };
        if slot.is_some() {
            return fail(line, format!("duplicate '{key}'"));
        }
        let value = single_value(key, rest, line)?;
        check_path(key, value, line)?;
        *slot = Some(value.to_owned());
        Ok(())
    }

    /// Everything after `arg` and one space is literal, trailing blanks included.
    fn arg(&mut self, indented: &str, line: usize) -> Result<(), ManifestError> {
        let literal = if indented == "arg" {
            ""
        } else {
            match indented.strip_prefix("arg ") {
                Some(literal) => literal,
                None => return fail(line, "'arg' must be followed by one ASCII space"),
            }
        };
        if self.args.len() == MAX_ARGS {
            return fail(line, format!("more than {MAX_ARGS} args in one test"));
        }
        if literal.len() > MAX_ARG_BYTES {
            return fail(line, format!("arg exceeds {MAX_ARG_BYTES} bytes"));
        }
        // The source size limit already implies this bound; it is enforced
        // here so the guarantee does not depend on that limit.
        self.arg_bytes += literal.len();
        if self.arg_bytes > MAX_TOTAL_ARG_BYTES {
            return fail(
                line,
                format!("combined args exceed {MAX_TOTAL_ARG_BYTES} bytes"),
            );
        }
        self.args.push(literal.to_owned());
        Ok(())
    }

    fn finish(self, line: usize) -> Result<Case, ManifestError> {
        let Some(stdout) = self.stdout else {
            return fail(
                line,
                format!("test '{}' is missing required 'stdout'", self.name),
            );
        };
        Ok(Case {
            name: self.name,
            input: self.input,
            args: self.args,
            stdout,
            stderr: self.stderr,
            exit: self.exit.unwrap_or(0),
        })
    }
}

fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

fn unknown_key<T>(key: &str, line: usize) -> Result<T, ManifestError> {
    let shown: String = key.chars().take(MAX_NAME_BYTES).collect();
    fail(line, format!("unknown key {shown:?}"))
}

/// `rest` is the outer-trimmed text after the key: one space, then one word.
fn single_value<'a>(key: &str, rest: &'a str, line: usize) -> Result<&'a str, ManifestError> {
    if rest.is_empty() {
        return fail(line, format!("'{key}' requires a value"));
    }
    match rest.strip_prefix(' ') {
        Some(value) if !value.contains(is_blank) => Ok(value),
        _ => fail(
            line,
            format!("'{key}' requires exactly one space and one value without whitespace"),
        ),
    }
}

fn check_name(name: &str, line: usize) -> Result<(), ManifestError> {
    if name.len() > MAX_NAME_BYTES {
        return fail(line, format!("test name exceeds {MAX_NAME_BYTES} bytes"));
    }
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return fail(
            line,
            "test name may only contain ASCII letters, digits, '_' and '-'",
        );
    }
    Ok(())
}

fn parse_exit(value: &str, line: usize) -> Result<u8, ManifestError> {
    // `u8::from_str` alone would also accept a leading '+' and leading zeros.
    let canonical =
        value.bytes().all(|b| b.is_ascii_digit()) && (value == "0" || !value.starts_with('0'));
    match value.parse::<u8>() {
        Ok(code) if canonical => Ok(code),
        _ => fail(line, "'exit' must be a decimal integer from 0 to 255"),
    }
}

fn check_path(key: &str, path: &str, line: usize) -> Result<(), ManifestError> {
    match path_problem(path) {
        Some(problem) => fail(line, format!("invalid '{key}' path: {problem}")),
        None => Ok(()),
    }
}

/// The character set excludes ':' and '\\', which rules out drive prefixes,
/// alternate data streams and UNC paths; empty components rule out a leading
/// '/'; the dot rules cover '.' and '..'.
fn path_problem(path: &str) -> Option<&'static str> {
    if path.len() > MAX_PATH_BYTES {
        return Some("longer than 512 characters");
    }
    if !path
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/'))
    {
        return Some("only ASCII letters, digits, '_', '.', '-' and '/' are allowed");
    }
    for component in path.split('/') {
        if component.is_empty() {
            return Some("must be relative without empty components");
        }
        if component.starts_with('.') || component.ends_with('.') {
            return Some("components must not start or end with '.'");
        }
        if is_device_name(component) {
            return Some("reserved Windows device name");
        }
    }
    None
}

/// Windows reserves these stems whatever extension follows.
fn is_device_name(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or(component);
    let stem = stem.to_ascii_uppercase();
    match stem.as_bytes() {
        b"CON" | b"PRN" | b"AUX" | b"NUL" => true,
        [b'C', b'O', b'M', digit] | [b'L', b'P', b'T', digit] => (b'1'..=b'9').contains(digit),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const META: &str = "spl-project 1\ndialect spl11\nentry src/main.s11\noutput build/app.exe\n";

    /// Parses `body` placed after the metadata; its first line is line 5.
    fn with_meta(body: &str) -> Result<Manifest, ManifestError> {
        parse(&format!("{META}{body}"))
    }

    #[track_caller]
    fn assert_error(result: Result<Manifest, ManifestError>, line: usize, fragment: &str) {
        let error = result.expect_err("manifest should be rejected");
        assert_eq!(error.line, line, "{error}");
        assert!(error.message.contains(fragment), "{error}");
    }

    #[test]
    fn parses_full_manifest() {
        let manifest = with_meta(
            "\n# comment\ntest one\n  input t/one.in\n  arg a\n  stdout t/one.out\n  \
             stderr t/one.err\n  exit 255\nend\ntest two\nstdout two\nend\n",
        )
        .unwrap();
        assert_eq!(manifest.dialect, "spl11");
        assert_eq!(manifest.entry, "src/main.s11");
        assert_eq!(manifest.output, "build/app.exe");
        assert_eq!(
            manifest.cases,
            vec![
                Case {
                    name: "one".into(),
                    input: Some("t/one.in".into()),
                    args: vec!["a".into()],
                    stdout: "t/one.out".into(),
                    stderr: Some("t/one.err".into()),
                    exit: 255,
                },
                Case {
                    name: "two".into(),
                    input: None,
                    args: vec![],
                    stdout: "two".into(),
                    stderr: None,
                    exit: 0,
                },
            ]
        );
    }

    #[test]
    fn backend_line() {
        let head = "spl-project 1\ndialect spl23\nentry src/main.s23\noutput build/app.exe\n";
        assert_eq!(parse(head).unwrap().backend, "rust");
        assert_eq!(parse(&format!("{head}backend native\n")).unwrap().backend, "native");
        assert_eq!(parse(&format!("{head}backend rust\n")).unwrap().backend, "rust");
        assert_error(parse(&format!("{head}backend c\n")), 5, "must be rust or native");
        assert_error(parse(&format!("{head}backend rust\nbackend native\n")), 6, "duplicate 'backend'");
        assert_error(parse(&format!("{head}test t\nstdout o\nend\nbackend native\n")), 8, "before all tests");
        assert_error(parse(&format!("{head}test t\nbackend native\nend\n")), 6, "not allowed inside a test");
        assert_error(with_meta("backend native\n"), 5, "requires dialect spl23");
    }

    #[test]
    fn accepts_bom_crlf_comments_and_outer_whitespace() {
        let source = format!(
            "\u{feff}# first\n\n{META}\ttest t \n arg x \n stdout o\t\n end "
        )
        .replace('\n', "\r\n");
        let manifest = parse(&source).unwrap();
        assert_eq!(manifest.cases[0].args, ["x "]);
        assert_eq!(manifest.cases[0].stdout, "o");
        assert!(parse(&format!("\u{feff}\u{feff}{META}")).is_err());
    }

    #[test]
    fn args_are_literal() {
        let manifest = with_meta(
            "test t\narg\narg \narg   two  \n  arg # \"q\" \\n\narg a\tb\t\narg é\nstdout o\nend\n",
        )
        .unwrap();
        assert_eq!(
            manifest.cases[0].args,
            ["", "", "  two  ", "# \"q\" \\n", "a\tb\t", "é"]
        );
        assert_error(with_meta("test t\narg\tx\n"), 6, "one ASCII space");
        assert_error(with_meta("test t\nargx\n"), 6, "unknown key");
    }

    #[test]
    fn enforces_arg_limits() {
        let args = |count: usize| format!("test t\n{}stdout o\nend\n", "arg x\n".repeat(count));
        assert_eq!(with_meta(&args(64)).unwrap().cases[0].args.len(), 64);
        assert_error(with_meta(&args(65)), 70, "more than 64 args");

        let sized = |size: usize| format!("test t\narg {}\nstdout o\nend\n", "x".repeat(size));
        assert!(with_meta(&sized(4096)).is_ok());
        assert_error(with_meta(&sized(4097)), 6, "exceeds 4096");
    }

    #[test]
    fn enforces_source_limit() {
        let padded = |size: usize| format!("{META}#{}", "x".repeat(size - META.len() - 1));
        assert!(parse(&padded(65_536)).is_ok());
        assert_error(parse(&padded(65_537)), 1, "exceeds 65536");
    }

    #[test]
    fn requires_exact_header() {
        assert_error(parse(""), 1, "missing header");
        assert_error(parse("# only\n\n"), 2, "missing header");
        assert_error(parse("#\ndialect spl11\n"), 2, "expected header");
        assert_error(parse("spl-project 2\n"), 1, "unsupported project version");
        assert_error(parse("spl-project  1\n"), 1, "exactly one space");
        assert_error(parse("spl-project\n"), 1, "requires a value");
        assert_error(with_meta("spl-project 1\n"), 5, "duplicate");
    }

    #[test]
    fn requires_metadata_once_and_before_tests() {
        assert_error(parse("spl-project 1\n"), 1, "missing required 'dialect'");
        assert_error(
            parse("spl-project 1\ndialect spl11\ntest t\n"),
            3,
            "missing required 'entry'",
        );
        assert_error(
            parse("spl-project 1\ndialect spl11\nentry a.s11\n"),
            3,
            "missing required 'output'",
        );
        assert_error(parse("spl-project 1\ndialect spl10\n"), 2, "dialect");
        for field in ["dialect spl11", "entry a.s11", "output build/a.exe"] {
            assert_error(with_meta(field), 5, "duplicate");
            assert_error(
                with_meta(&format!("test t\n{field}\n")),
                6,
                "not allowed inside a test",
            );
        }
    }

    #[test]
    fn accepts_each_dialect_in_any_metadata_order() {
        for (dialect, entry) in [
            ("spl11", "src/main.s11"),
            ("spl14", "src/main.s14"),
            ("spl15", "src/main.s15"),
            ("spl16", "src/main.s16"),
            ("spl17", "src/main.s17"),
            ("spl18", "src/main.s18"),
            ("spl19", "src/main.s19"),
            ("spl20", "src/main.s20"),
            ("spl21", "src/main.s21"),
            ("spl22", "src/main.s22"),
        ] {
            let d = format!("dialect {dialect}\n");
            let e = format!("entry {entry}\n");
            let o = "output build/app.exe\n".to_owned();
            for order in [
                [&d, &e, &o],
                [&d, &o, &e],
                [&e, &d, &o],
                [&e, &o, &d],
                [&o, &d, &e],
                [&o, &e, &d],
            ] {
                let metadata: String = order.into_iter().map(String::as_str).collect();
                let source = format!("spl-project 1\n{metadata}test t\nstdout o\nend\n");
                let manifest = parse(&source).unwrap();
                assert_eq!(manifest.dialect, dialect);
                assert_eq!(manifest.entry, entry);
                assert_eq!(manifest.output, "build/app.exe");
                assert_eq!(manifest.cases.len(), 1);
            }
        }
    }

    #[test]
    fn rejects_dialect_and_extension_mismatch() {
        for (dialect, entry, expected) in [
            ("spl11", "a.s14", ".s11 file for dialect 'spl11'"),
            ("spl14", "a.s11", ".s14 file for dialect 'spl14'"),
            ("spl14", "a.s14.s11", ".s14 file for dialect 'spl14'"),
            ("spl11", "a.s15", ".s11 file for dialect 'spl11'"),
            ("spl14", "a.s15", ".s14 file for dialect 'spl14'"),
            ("spl15", "a.s11", ".s15 file for dialect 'spl15'"),
            ("spl15", "a.s14", ".s15 file for dialect 'spl15'"),
            ("spl11", "a.s16", ".s11 file for dialect 'spl11'"),
            ("spl14", "a.s16", ".s14 file for dialect 'spl14'"),
            ("spl15", "a.s16", ".s15 file for dialect 'spl15'"),
            ("spl16", "a.s11", ".s16 file for dialect 'spl16'"),
            ("spl16", "a.s14", ".s16 file for dialect 'spl16'"),
            ("spl16", "a.s15", ".s16 file for dialect 'spl16'"),
            ("spl11", "a.s17", ".s11 file for dialect 'spl11'"),
            ("spl14", "a.s17", ".s14 file for dialect 'spl14'"),
            ("spl15", "a.s17", ".s15 file for dialect 'spl15'"),
            ("spl16", "a.s17", ".s16 file for dialect 'spl16'"),
            ("spl17", "a.s11", ".s17 file for dialect 'spl17'"),
            ("spl17", "a.s14", ".s17 file for dialect 'spl17'"),
            ("spl17", "a.s15", ".s17 file for dialect 'spl17'"),
            ("spl17", "a.s16", ".s17 file for dialect 'spl17'"),
            ("spl11", "a.s18", ".s11 file for dialect 'spl11'"),
            ("spl14", "a.s18", ".s14 file for dialect 'spl14'"),
            ("spl15", "a.s18", ".s15 file for dialect 'spl15'"),
            ("spl16", "a.s18", ".s16 file for dialect 'spl16'"),
            ("spl17", "a.s18", ".s17 file for dialect 'spl17'"),
            ("spl18", "a.s11", ".s18 file for dialect 'spl18'"),
            ("spl18", "a.s14", ".s18 file for dialect 'spl18'"),
            ("spl18", "a.s15", ".s18 file for dialect 'spl18'"),
            ("spl18", "a.s16", ".s18 file for dialect 'spl18'"),
            ("spl18", "a.s17", ".s18 file for dialect 'spl18'"),
            ("spl11", "a.s19", ".s11 file for dialect 'spl11'"),
            ("spl14", "a.s19", ".s14 file for dialect 'spl14'"),
            ("spl15", "a.s19", ".s15 file for dialect 'spl15'"),
            ("spl16", "a.s19", ".s16 file for dialect 'spl16'"),
            ("spl17", "a.s19", ".s17 file for dialect 'spl17'"),
            ("spl18", "a.s19", ".s18 file for dialect 'spl18'"),
            ("spl19", "a.s11", ".s19 file for dialect 'spl19'"),
            ("spl19", "a.s14", ".s19 file for dialect 'spl19'"),
            ("spl19", "a.s15", ".s19 file for dialect 'spl19'"),
            ("spl19", "a.s16", ".s19 file for dialect 'spl19'"),
            ("spl19", "a.s17", ".s19 file for dialect 'spl19'"),
            ("spl19", "a.s18", ".s19 file for dialect 'spl19'"),
            ("spl19", "a.s19.s18", ".s19 file for dialect 'spl19'"),
            ("spl11", "a.s20", ".s11 file for dialect 'spl11'"),
            ("spl18", "a.s20", ".s18 file for dialect 'spl18'"),
            ("spl19", "a.s20", ".s19 file for dialect 'spl19'"),
            ("spl20", "a.s11", ".s20 file for dialect 'spl20'"),
            ("spl20", "a.s18", ".s20 file for dialect 'spl20'"),
            ("spl20", "a.s19", ".s20 file for dialect 'spl20'"),
            ("spl20", "a.s20.s19", ".s20 file for dialect 'spl20'"),
            ("spl11", "a.s21", ".s11 file for dialect 'spl11'"),
            ("spl20", "a.s21", ".s20 file for dialect 'spl20'"),
            ("spl21", "a.s11", ".s21 file for dialect 'spl21'"),
            ("spl21", "a.s20", ".s21 file for dialect 'spl21'"),
            ("spl21", "a.s21.s20", ".s21 file for dialect 'spl21'"),
        ] {
            // The error always points at the entry line.
            let source = format!("spl-project 1\ndialect {dialect}\nentry {entry}\n");
            assert_error(parse(&source), 3, expected);
            let source = format!("spl-project 1\nentry {entry}\ndialect {dialect}\n");
            assert_error(parse(&source), 2, expected);
        }
    }

    #[test]
    fn rejects_unknown_and_repeated_dialects() {
        for dialect in [
            "spl12", "spl13", "spl24", "SPL23", "SPL14", "SPL16", "SPL17", "SPL18", "SPL19", "SPL20",
            "SPL21", "spl", "s14", "s19", "s20", "s21", "spl140", "spl170", "spl180", "spl190",
            "spl200", "spl210",
        ] {
            let source = format!("spl-project 1\ndialect {dialect}\n");
            assert_error(parse(&source), 2, "unsupported dialect");
        }
        for second in ["spl11", "spl14"] {
            let source = format!("spl-project 1\ndialect spl14\ndialect {second}\n");
            assert_error(parse(&source), 3, "duplicate 'dialect'");
        }
        assert_error(
            parse("spl-project 1\nentry a.s14\noutput build/a.exe\n"),
            3,
            "missing required 'dialect'",
        );
    }

    #[test]
    fn restricts_entry_and_output() {
        for entry in ["main.spl", "main.S11", ".s11", "../a.s11", "nul.s11"] {
            let source = format!("spl-project 1\nentry {entry}\n");
            assert_error(parse(&source), 2, "'entry'");
        }
        for output in [
            "app.exe",
            "build/a/b.exe",
            "build/app",
            "build/.exe",
            "Build/a.exe",
            "build/con.exe",
        ] {
            let source = format!("spl-project 1\noutput {output}\n");
            assert_error(parse(&source), 2, "'output'");
        }
    }

    #[test]
    fn rejects_unsafe_paths() {
        for path in [
            "/a", "a/", "a//b", ".", "..", "a/../b", "./a", ".a", "a.", "a./b", "C:/a", "a:b",
            "a\\b", "é", "a*", "CON", "prn.txt", "x/Aux", "nul.a.b", "com1", "LPT9.out",
        ] {
            assert!(path_problem(path).is_some(), "{path}");
        }
        for path in [
            "a", "a/b-c_d.txt", "a..b", "com0", "com10", "lpt", "console", "x.con", "-a",
        ] {
            assert_eq!(path_problem(path), None, "{path}");
        }
        assert_eq!(path_problem(&"a".repeat(512)), None);
        assert!(path_problem(&"a".repeat(513)).is_some());
        assert_error(with_meta("test t\nstdout ../o\n"), 6, "invalid 'stdout' path");
    }

    #[test]
    fn enforces_test_names_and_count() {
        let named = |name: &str| format!("test {name}\nstdout o\nend\n");
        assert!(with_meta(&named(&"n".repeat(48))).is_ok());
        assert_error(with_meta(&named(&"n".repeat(49))), 5, "exceeds 48");
        assert_error(with_meta(&named("a/b")), 5, "test name");
        assert_error(with_meta(&named("é")), 5, "test name");
        assert_error(with_meta(&named("a b")), 5, "exactly one space");
        assert_error(with_meta(&named("a").repeat(2)), 8, "duplicate test name");

        let many = |count: usize| (0..count).map(|i| named(&format!("t{i}"))).collect::<String>();
        assert_eq!(with_meta(&many(32)).unwrap().cases.len(), 32);
        assert_error(with_meta(&many(33)), 101, "more than 32 tests");
    }

    #[test]
    fn enforces_test_structure() {
        assert_error(with_meta("test a\ntest b\n"), 6, "nested");
        assert_error(with_meta("test a\nend\n"), 6, "missing required 'stdout'");
        assert_error(with_meta("test a\nstdout o\n\n"), 5, "missing its 'end'");
        assert_error(with_meta("test a\nstdout o\nend x\n"), 7, "takes no value");
        assert!(with_meta("end\n").unwrap().cases.is_empty());
        assert_error(with_meta("end x\n"), 5, "only allowed inside a test");
        assert_error(with_meta("arg x\n"), 5, "only allowed inside a test");
        for field in ["input i", "stdout o", "stderr e", "exit 0"] {
            let body = format!("test a\n{field}\n{field}\n");
            assert_error(with_meta(&body), 7, "duplicate");
        }
    }

    #[test]
    fn validates_exit() {
        for value in ["256", "-1", "+1", "01", "00", "0x1", "a"] {
            let body = format!("test a\nexit {value}\n");
            assert_error(with_meta(&body), 6, "0 to 255");
        }
        assert_error(with_meta("test a\nexit\n"), 6, "requires a value");
    }

    #[test]
    fn rejects_text_outside_schema() {
        assert_error(with_meta("hello big world\n"), 5, "unknown key");
        assert_error(with_meta("Test a\n"), 5, "unknown key");
        assert_error(with_meta("test a\nwat 1\n"), 6, "unknown key");
        assert_error(with_meta("test a\nstdout  o\n"), 6, "exactly one space");
        assert_error(with_meta("test a\nstdout\to\n"), 6, "exactly one space");
        assert_error(with_meta("test a\nstdout o # no\n"), 6, "exactly one space");
        assert_error(with_meta("# a\rtest b\n"), 5, "carriage return");
        assert_error(with_meta("test a\narg x\0\n"), 6, "NUL");
    }
}
