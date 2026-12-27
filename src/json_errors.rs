//! `--json`: each compiler problem as one short JSON line with its place, the
//! error and, where known, a fix (docs/PERMISSIONS_AND_JSON_ERRORS.md, part 2).
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);
pub fn enable() { ON.store(true, Ordering::Relaxed) }
pub fn enabled() -> bool { ON.load(Ordering::Relaxed) }

fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A known fix for an error message, as a short example or instruction.
pub fn fix(error: &str) -> Option<String> {
    if let Some(start) = error.find("as in `") {
        let rest = &error[start + 7..];
        return rest.find('`').map(|end| rest[..end].to_owned());
    }
    if let Some(i) = error.find(" operands (") {
        let rest = &error[i + 11..];
        let name = error.trim_start_matches('`').split('`').next().unwrap_or("");
        return rest.find(')').map(|end| format!("{name} {}", &rest[..end]));
    }
    let table: [(&str, &str); 9] = [
        ("empty `[]`", "vec.repeat 0 0"),
        ("unexpected trailing token", "operators are prefix with fixed arity: - a b"),
        ("text.of and text.fmt show only", "show each value with text.of, a list with text.join map xs text.of it \",\""),
        ("invalid character literal", "'a'"),
        ("expected compatible types", "give both sides the same type"),
        ("unknown expression", "check the name; spl ask WORDS finds built-ins"),
        ("missing module declaration", "module app"),
        ("compile requires root main", "main args input = ..."),
        ("integer outside i64", "use a value between -9223372036854775808 and 9223372036854775807"),
    ];
    table.iter().find(|(k, _)| error.contains(k)).map(|(_, f)| (*f).to_owned())
}

/// One diagnostic line `DIALECT: FILE:LINE:COL: message` (or any other text)
/// as JSON. `kind` is "error" or "warning".
pub fn line(text: &str, kind: &str) -> String {
    let text = text.trim();
    let body = text.split_once(": ").map_or(text, |(head, rest)| if head.contains(' ') { text } else { rest });
    let body = body.strip_prefix("warning: ").unwrap_or(body);
    let mut parts = body.splitn(4, ':');
    let place = (parts.next(), parts.next(), parts.next(), parts.next());
    let (file, line, col, message) = match place {
        (Some(f), Some(l), Some(c), Some(m)) if l.parse::<u32>().is_ok() && c.parse::<u32>().is_ok() => (Some(f), l, c, m.trim()),
        _ => (None, "", "", body),
    };
    let mut out = String::from("{");
    if let Some(f) = file {
        out.push_str(&format!("\"file\":{},\"line\":{line},\"col\":{col},", quote(f)));
    }
    out.push_str(&format!("\"{kind}\":{}", quote(message)));
    if let Some(f) = fix(message) {
        out.push_str(&format!(",\"fix\":{}", quote(&f)));
    }
    out.push('}');
    out
}

/// A whole message: one JSON line per diagnostic line, or the message as one
/// error when it is not a list of diagnostics (such as the usage).
pub fn lines(message: &str) -> String {
    let placed = |l: &str| line(l, "error").starts_with("{\"file\"");
    if message.lines().all(placed) {
        message.lines().map(|l| line(l, "error")).collect::<Vec<_>>().join("\n")
    } else {
        line(&message.replace('\n', " "), "error")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_errors_and_fixes() {
        assert_eq!(line("spl23: app.s23:2:8: `fold` takes 3 operands (LIST SEED BODY, as in `fold xs 0 + acc it`), but the definition ends after 2", "error"),
            r#"{"file":"app.s23","line":2,"col":8,"error":"`fold` takes 3 operands (LIST SEED BODY, as in `fold xs 0 + acc it`), but the definition ends after 2","fix":"fold xs 0 + acc it"}"#);
        assert_eq!(line("spl: bad usage", "error"), r#"{"error":"bad usage"}"#);
        assert!(line("spl23: warning: a.s23:3:4: this loop step copies", "warning").starts_with(r#"{"file":"a.s23","line":3,"col":4,"warning":"#));
        assert_eq!(fix("`map` takes 2 operands (LIST BODY), but").as_deref(), Some("map LIST BODY"));
    }
}
