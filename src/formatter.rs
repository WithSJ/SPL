//! Whitespace-only formatting of parsed SPL modules.

use crate::cli::{Failure, read_manifest};
use crate::paths::{Root, replace};
use crate::spl1d_parse::{self, Diagnostic, Span};
use crate::{spl2_iface, spl2_project, spm};
use std::collections::BTreeSet;
use std::path::Path;

const USAGE: &str = "usage: spl fmt [--check] [FILE...]\n";

pub(crate) fn run(args: &[&str]) -> Result<String, Failure> {
    if args == ["--help"] {
        return Ok(USAGE.into());
    }
    let check = args.first() == Some(&"--check");
    let files = if check { &args[1..] } else { args };
    if files.iter().any(|s| s.starts_with('-')) {
        return Err(Failure::Refused(USAGE.into()));
    }
    let root = Root::current().map_err(Failure::Failed)?;
    let project = files.is_empty();
    let entry = if project {
        let entry = read_manifest(&root, "spl.project")?.entry;
        root.fixture(&entry).map_err(Failure::Refused)?;
        Some(entry)
    } else {
        None
    };

    let mut seen = BTreeSet::new();
    let mut changes = String::new();
    let mut errors = String::new();
    for file in files.iter().copied().chain(entry.as_deref()) {
        let ext = Path::new(file).extension().and_then(|e| e.to_str()).unwrap_or("");
        let version = ext.strip_prefix('s').and_then(|n| n.parse::<u8>().ok())
            .filter(|n| (2..=23).contains(n) && ext == format!("s{n}"))
            .ok_or_else(|| Failure::Refused(format!("expected a .s2 to .s23 file: {file}")))?;
        let path = root.source_with_extension(file, ext).map_err(Failure::Refused)?;
        if !seen.insert(path) {
            continue;
        }
        let sources = match spl2_project::format_sources(&root, file, version) {
            Ok(sources) => sources,
            Err(e) => {
                errors.push_str(&e.show().replacen("spl2:", &format!("spl{version}:"), 1));
                errors.push('\n');
                continue;
            }
        };
        for (name, formatted) in edits(sources, version, project)? {
            if check {
                changes.push_str(&format!("would change {name}\n"));
            } else {
                replace(Path::new(&name), formatted.as_bytes())
                    .map_err(|e| Failure::Failed(format!("cannot write {name}: {e}")))?;
            }
        }
    }
    if changes.is_empty() && errors.is_empty() {
        Ok(String::new())
    } else {
        Err(Failure::Format(changes, errors))
    }
}

type Sources = Vec<(String, String)>;

fn edits(sources: Sources, version: u8, project: bool) -> Result<Sources, Failure> {
    let mut total: usize = sources.iter().map(|(_, s)| s.len()).sum();
    let mut pending = Vec::new();
    for (index, (name, source)) in sources.into_iter().enumerate() {
        if !project && index != 0 {
            break;
        }
        if project && Path::new(&name).starts_with(spm::PKG_DIR) {
            continue;
        }
        let formatted = format_source(&source, version).ok_or_else(|| {
            Failure::Failed(format!("internal error: formatting changed tokens in {name}"))
        })?;
        total = total - source.len() + formatted.len();
        if formatted.len() > spl2_project::MAX_MODULE_BYTES {
            return Err(Failure::Rejected(format!("{name}: formatted module too large")));
        }
        if formatted != source {
            pending.push((name, formatted));
        }
    }
    if total > spl2_project::MAX_PROJECT_BYTES {
        return Err(Failure::Rejected("formatted project too large".into()));
    }
    Ok(pending)
}

#[derive(PartialEq)]
enum Kind { Header, Code, Text, Comment }

fn tokens(line: &str, version: u8) -> Result<Vec<(Kind, &str)>, Diagnostic> {
    let line = line.trim_end();
    let mut out = Vec::new();
    let span = Span { line: 1, col: 1 };
    let (head, tail) = line.split_at(line.find('#').unwrap_or(line.len()));
    let mut words = head.split_whitespace();
    let first = words.next();
    let record = version >= 3 && (first == Some("record")
        || (first == Some("export") && words.next() == Some("record")));
    let comment = if record || matches!(first, Some("module" | "import")) {
        // These declarations use whole words, including the import path.
        out.extend(head.split_whitespace().map(|s| (Kind::Header, s)));
        tail
    } else if first == Some("export") {
        let header = spl2_iface::lex(line, span, true)?;
        out.extend(header.into_iter().map(|t| (Kind::Header, t.text)));
        tail
    } else {
        let mut body = line;
        if version == 21 && first == Some("pub")
            && let Some(eq) = head.find('=')
            && head[..eq].contains("->")
        {
            let header = spl2_iface::lex(&line[..eq], span, true)?;
            out.extend(header.into_iter().map(|t| (Kind::Header, t.text)));
            body = &line[eq..];
        }
        let (code, comment) = spl1d_parse::lex(body, 1, true, version >= 5, version == 23)?;
        for t in code {
            let kind = if t.literal.is_some() { Kind::Text } else { Kind::Code };
            out.push((kind, t.text));
        }
        comment
    };
    if !comment.is_empty() {
        out.push((Kind::Comment, comment));
    }
    Ok(out)
}

fn format_source(source: &str, version: u8) -> Option<String> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut out = String::with_capacity(source.len());
    let mut blank = false;
    for line in source.lines() {
        let before = tokens(line, version).ok()?;
        if before.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if blank {
            out.push('\n');
            blank = false;
        }
        let start = out.len();
        let mut space = false;
        // SPL23: an indented line continues the definition above; keep it
        // indented by two spaces so that it stays a continuation.
        let continued = version == 23 && line.starts_with([' ', '\t']) && before[0].0 == Kind::Code;
        if continued {
            out.push_str("  ");
        }
        // Before `=`, SPL23 writes a function parameter as NAME/N.
        let mut head = version == 23 && before[0].0 == Kind::Code && !continued;
        for &(_, text) in &before {
            head = head && text != "=";
            let slash = head && text == "/";
            if space && !slash && !matches!(text, "]" | "}") {
                out.push(' ');
            }
            out.push_str(text);
            space = !slash && !matches!(text, "[" | "{");
        }
        if tokens(&out[start..], version).ok()? != before {
            return None;
        }
        out.push('\n');
    }
    Some(out)
}
