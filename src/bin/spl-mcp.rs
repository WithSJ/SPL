//! spl-mcp: SPL's AI memory tools for any AI agent, over the Model Context
//! Protocol (MCP) on stdin and stdout.
//!
//! Tools: spl_check, spl_map, spl_build, spl_run and spl_ask. Each one runs the
//! `spl` program that sits next to this one, in the folder the server was
//! started in, so every rule of `spl` (confined paths, size limits) still holds.
//! Programs can only be run from `build/` under that folder.
//!
//! Start: `spl-mcp` in a project folder. No network, no other files touched.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

const PROTOCOL: &str = "2025-06-18";
/// Most bytes of program output returned to the AI per stream.
const OUTPUT_BYTES: usize = 8192;

fn main() {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match json::parse(&line) {
            Ok(message) => handle(&message),
            Err(_) => Some(error_reply(&json::Value::Null, -32700, "parse error")),
        };
        if let Some(reply) = reply {
            if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
                break;
            }
        }
    }
}

fn handle(message: &json::Value) -> Option<String> {
    let id = message.get("id")?.clone();
    let method = message.get("method").and_then(json::Value::as_str).unwrap_or("");
    let params = message.get("params").cloned().unwrap_or(json::Value::Null);
    let result = match method {
        "initialize" => {
            let version = params.get("protocolVersion").and_then(json::Value::as_str).unwrap_or(PROTOCOL);
            format!(
                r#"{{"protocolVersion":{},"capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"spl-mcp","version":{}}},"instructions":{}}}"#,
                json::quote(version),
                json::quote(env!("CARGO_PKG_VERSION")),
                json::quote("SPL tools. Write SPL23 (.s23), then spl_check, spl_build (with ai_view true), spl_run. When a run traps, the trap card shows the active calls; spl_ask shows the calls of one function with arguments and results. spl_map lists a program's records and functions.")
            )
        }
        "ping" => "{}".to_owned(),
        "tools/list" => TOOLS.replace('\n', ""),
        "tools/call" => {
            let name = params.get("name").and_then(json::Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json::Value::Null);
            let (text, failed) = match call(name, &args) {
                Ok(text) => (text, false),
                Err(text) => (text, true),
            };
            format!(r#"{{"content":[{{"type":"text","text":{}}}],"isError":{failed}}}"#, json::quote(&text))
        }
        _ => return Some(error_reply(&id, -32601, "method not found")),
    };
    Some(format!(r#"{{"jsonrpc":"2.0","id":{},"result":{result}}}"#, id))
}

fn error_reply(id: &json::Value, code: i64, message: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":{code},"message":{}}}}}"#, json::quote(message))
}

const TOOLS: &str = r#"{"tools":[
{"name":"spl_check","description":"Type-check an SPL23 file; prints each function's type or the first error.","inputSchema":{"type":"object","properties":{"file":{"type":"string","description":"Entry file relative to the project folder, e.g. src/main.s23"}},"required":["file"]}},
{"name":"spl_map","description":"Compact map of an SPL23 program: records with fields, functions with parameter names, types and source lines.","inputSchema":{"type":"object","properties":{"file":{"type":"string"}},"required":["file"]}},
{"name":"spl_build","description":"Compile an SPL23 file to build/NAME.exe. With ai_view (default true) a trap also prints the active calls with short argument views, and spl_ask works.","inputSchema":{"type":"object","properties":{"file":{"type":"string"},"name":{"type":"string","description":"Executable name in build/, default app"},"ai_view":{"type":"boolean"}},"required":["file"]}},
{"name":"spl_run","description":"Run build/NAME.exe with arguments; returns exit status, stdout and stderr (each cut at 8 KiB).","inputSchema":{"type":"object","properties":{"name":{"type":"string"},"args":{"type":"array","items":{"type":"string"},"description":"Exactly as on the command line, e.g. [\"--input\",\"data.txt\",\"--\",\"5\"]"}}}},
{"name":"spl_ask","description":"Run build/NAME.exe (built with ai_view) and show the first calls of one function with their arguments and results, then how the run ended.","inputSchema":{"type":"object","properties":{"name":{"type":"string"},"function":{"type":"string","description":"module.name, e.g. app.index"},"limit":{"type":"integer","minimum":1,"maximum":1000},"args":{"type":"array","items":{"type":"string"},"description":"Program arguments, as for spl_run"}},"required":["function"]}}
]}"#;

fn call(name: &str, args: &json::Value) -> Result<String, String> {
    let text = |key: &str| args.get(key).and_then(json::Value::as_str).map(str::to_owned);
    let list = |key: &str| -> Result<Vec<String>, String> {
        match args.get(key) {
            None | Some(json::Value::Null) => Ok(Vec::new()),
            Some(json::Value::Array(xs)) => xs.iter().map(|x| x.as_str().map(str::to_owned).ok_or_else(|| format!("{key} must be strings"))).collect(),
            Some(_) => Err(format!("{key} must be a list of strings")),
        }
    };
    let exe = |n: Option<String>| -> Result<String, String> {
        let n = n.unwrap_or_else(|| "app".into());
        if n.is_empty() || !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err("name may use only letters, digits, _ and -".into());
        }
        Ok(format!("build/{n}.exe"))
    };
    match name {
        "spl_check" | "spl_map" => {
            let file = text("file").ok_or("file is required")?;
            let verb = if name == "spl_check" { "check" } else { "map" };
            spl(&["--refine", "--dialect", "spl23", verb, &file])
        }
        "spl_build" => {
            let file = text("file").ok_or("file is required")?;
            let out = exe(text("name"))?;
            let _ = std::fs::remove_file(&out);
            let view = !matches!(args.get("ai_view"), Some(json::Value::Bool(false)));
            let mut words = Vec::new();
            if view {
                words.push("--ai-view");
            }
            words.extend(["--refine", "--dialect", "spl23", "compile", &file, "-o", &out]);
            spl(&words)
        }
        "spl_run" => {
            let out = exe(text("name"))?;
            let ran = Command::new(&out).args(list("args")?).stdin(Stdio::null()).output().map_err(|e| format!("cannot run {out}: {e}"))?;
            Ok(format!(
                "exit {}\nstdout:\n{}\nstderr:\n{}",
                ran.status.code().map_or("(signal)".to_owned(), |c| c.to_string()),
                cut(&ran.stdout),
                cut(&ran.stderr)
            ))
        }
        "spl_ask" => {
            let out = exe(text("name"))?;
            let function = text("function").ok_or("function is required")?;
            let limit = match args.get("limit") {
                Some(json::Value::Number(n)) => format!("{n}"),
                _ => "5".into(),
            };
            let program = list("args")?;
            let mut words = vec!["mem".to_owned(), "ask".into(), out, "--fn".into(), function, "--limit".into(), limit, "--".into()];
            words.extend(program);
            spl(&words.iter().map(String::as_str).collect::<Vec<_>>())
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

fn cut(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    if text.len() <= OUTPUT_BYTES {
        return text.into_owned();
    }
    let mut end = OUTPUT_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n.. ({} more bytes)", &text[..end], text.len() - end)
}

/// The `spl` executable beside this one.
fn spl_path() -> PathBuf {
    let name = if cfg!(windows) { "spl.exe" } else { "spl" };
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).unwrap_or_else(|| PathBuf::from(name))
}

fn spl(args: &[&str]) -> Result<String, String> {
    let ran = Command::new(spl_path()).args(args).stdin(Stdio::null()).output().map_err(|e| format!("cannot run spl: {e}"))?;
    let text = format!("{}{}", cut(&ran.stdout), cut(&ran.stderr));
    if ran.status.success() { Ok(text) } else { Err(text) }
}

/// A small JSON reader and string quoting, enough for MCP messages.
mod json {
    use std::fmt;

    #[derive(Clone, Debug, PartialEq)]
    pub enum Value {
        Null,
        Bool(bool),
        Number(f64),
        Text(String),
        Array(Vec<Value>),
        Object(Vec<(String, Value)>),
    }

    impl Value {
        pub fn get(&self, key: &str) -> Option<&Value> {
            match self {
                Value::Object(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
                _ => None,
            }
        }
        pub fn as_str(&self) -> Option<&str> {
            match self {
                Value::Text(s) => Some(s),
                _ => None,
            }
        }
    }

    /// Writes the value back as JSON (used to echo request ids).
    impl fmt::Display for Value {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Value::Null => f.write_str("null"),
                Value::Bool(b) => write!(f, "{b}"),
                Value::Number(n) => write!(f, "{n}"),
                Value::Text(s) => f.write_str(&quote(s)),
                Value::Array(xs) => {
                    f.write_str("[")?;
                    for (i, x) in xs.iter().enumerate() {
                        if i > 0 {
                            f.write_str(",")?;
                        }
                        write!(f, "{x}")?;
                    }
                    f.write_str("]")
                }
                Value::Object(fields) => {
                    f.write_str("{")?;
                    for (i, (k, v)) in fields.iter().enumerate() {
                        if i > 0 {
                            f.write_str(",")?;
                        }
                        write!(f, "{}:{v}", quote(k))?;
                    }
                    f.write_str("}")
                }
            }
        }
    }

    pub fn quote(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    pub fn parse(s: &str) -> Result<Value, ()> {
        let mut p = Parser { b: s.as_bytes(), i: 0, depth: 0 };
        let v = p.value()?;
        p.ws();
        if p.i == p.b.len() { Ok(v) } else { Err(()) }
    }

    struct Parser<'a> {
        b: &'a [u8],
        i: usize,
        depth: usize,
    }

    impl Parser<'_> {
        fn ws(&mut self) {
            while matches!(self.b.get(self.i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                self.i += 1;
            }
        }
        fn eat(&mut self, c: u8) -> Result<(), ()> {
            self.ws();
            if self.b.get(self.i) == Some(&c) {
                self.i += 1;
                Ok(())
            } else {
                Err(())
            }
        }
        fn value(&mut self) -> Result<Value, ()> {
            self.ws();
            self.depth += 1;
            if self.depth > 64 {
                return Err(());
            }
            let v = match self.b.get(self.i).ok_or(())? {
                b'{' => {
                    self.i += 1;
                    let mut fields = Vec::new();
                    self.ws();
                    if self.b.get(self.i) == Some(&b'}') {
                        self.i += 1;
                    } else {
                        loop {
                            self.ws();
                            let k = self.text()?;
                            self.eat(b':')?;
                            fields.push((k, self.value()?));
                            self.ws();
                            match self.b.get(self.i) {
                                Some(b',') => self.i += 1,
                                Some(b'}') => {
                                    self.i += 1;
                                    break;
                                }
                                _ => return Err(()),
                            }
                        }
                    }
                    Value::Object(fields)
                }
                b'[' => {
                    self.i += 1;
                    let mut xs = Vec::new();
                    self.ws();
                    if self.b.get(self.i) == Some(&b']') {
                        self.i += 1;
                    } else {
                        loop {
                            xs.push(self.value()?);
                            self.ws();
                            match self.b.get(self.i) {
                                Some(b',') => self.i += 1,
                                Some(b']') => {
                                    self.i += 1;
                                    break;
                                }
                                _ => return Err(()),
                            }
                        }
                    }
                    Value::Array(xs)
                }
                b'"' => Value::Text(self.text()?),
                b't' => self.word("true", Value::Bool(true))?,
                b'f' => self.word("false", Value::Bool(false))?,
                b'n' => self.word("null", Value::Null)?,
                _ => {
                    let start = self.i;
                    while matches!(self.b.get(self.i), Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
                        self.i += 1;
                    }
                    let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| ())?;
                    Value::Number(s.parse().map_err(|_| ())?)
                }
            };
            self.depth -= 1;
            Ok(v)
        }
        fn word(&mut self, w: &str, v: Value) -> Result<Value, ()> {
            if self.b[self.i..].starts_with(w.as_bytes()) {
                self.i += w.len();
                Ok(v)
            } else {
                Err(())
            }
        }
        fn hex4(&mut self) -> Result<u32, ()> {
            let h = self.b.get(self.i..self.i + 4).ok_or(())?;
            self.i += 4;
            u32::from_str_radix(std::str::from_utf8(h).map_err(|_| ())?, 16).map_err(|_| ())
        }
        fn text(&mut self) -> Result<String, ()> {
            if self.b.get(self.i) != Some(&b'"') {
                return Err(());
            }
            self.i += 1;
            let mut out = Vec::new();
            loop {
                match *self.b.get(self.i).ok_or(())? {
                    b'"' => {
                        self.i += 1;
                        return String::from_utf8(out).map_err(|_| ());
                    }
                    b'\\' => {
                        self.i += 1;
                        let c = *self.b.get(self.i).ok_or(())?;
                        self.i += 1;
                        let ch = match c {
                            b'"' => '"',
                            b'\\' => '\\',
                            b'/' => '/',
                            b'b' => '\u{8}',
                            b'f' => '\u{c}',
                            b'n' => '\n',
                            b'r' => '\r',
                            b't' => '\t',
                            b'u' => {
                                let mut code = self.hex4()?;
                                if (0xD800..0xDC00).contains(&code) && self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                    self.i += 2;
                                    let low = self.hex4()?;
                                    code = 0x10000 + ((code - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF);
                                }
                                char::from_u32(code).unwrap_or('\u{FFFD}')
                            }
                            _ => return Err(()),
                        };
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    }
                    c => {
                        out.push(c);
                        self.i += 1;
                    }
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn reads_and_writes_messages() {
            let v = parse(r#"{"jsonrpc":"2.0","id":7,"params":{"arguments":{"args":["a\"b","\u00e9"]},"x":[true,null,-1.5e2]}}"#).unwrap();
            assert_eq!(v.get("id").unwrap().to_string(), "7");
            let args = v.get("params").unwrap().get("arguments").unwrap().get("args").unwrap();
            assert_eq!(args, &Value::Array(vec![Value::Text("a\"b".into()), Value::Text("é".into())]));
            assert_eq!(quote("a\nb\"\u{1}"), r#""a\nb\"\u0001""#);
            assert!(parse("{\"a\":}").is_err());
            assert!(parse(&"[".repeat(100)).is_err());
        }
    }
}
