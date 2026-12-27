// SPL23 job programs: the loop around `init`, `ask` and `reply`.
//
// The SPL functions stay pure. `ask` returns one command as a list of texts,
// this fixed runtime carries it out, and `reply` gets a status and an answer.
// Nothing but `print`, `error`, `sleep`, `time` and `exit` works unless the
// operator allowed it on the command line:
//
//   [--allow read=DIR] [--allow write=DIR] [--allow run=PROGRAM]
//   [--allow net=HOST:PORT] [--allow listen=HOST:PORT] ... [--input REPLIES] [-- ARG...]
//
// With --input nothing is carried out: the commands are printed and the
// replies come from the file, so tests have no side effects.
//
// Like the --input and --output rules, the directory checks use paths, not
// handles: they are no sandbox against a process changing the tree meanwhile.

pub const OK: i64 = 0;
pub const DENIED: i64 = 1;
pub const INVALID: i64 = 2;
pub const MISSING: i64 = 3;
pub const EXISTS: i64 = 4;
pub const TIMEOUT: i64 = 5;
pub const FAILED: i64 = 6;
pub const TOO_LARGE: i64 = 7;
pub const NOT_TEXT: i64 = 8;

pub trait Program {
    fn ask(&self) -> Vec<String>;
    fn reply(&mut self, status: i64, answer: Vec<String>);
}

type Answer = Result<Vec<String>, (i64, String)>;

#[derive(Default)]
pub struct Allow {
    read: Vec<PathBuf>,
    write: Vec<PathBuf>,
    run: Vec<String>,
    net: Vec<String>,
    listen: Vec<String>,
}

fn no<T>(status: i64, message: impl Into<String>) -> Result<T, (i64, String)> {
    Err((status, message.into()))
}

fn io(error: std::io::Error) -> (i64, String) {
    use std::io::ErrorKind::*;
    let status = match error.kind() {
        NotFound => MISSING,
        AlreadyExists => EXISTS,
        TimedOut | WouldBlock => TIMEOUT,
        _ => FAILED,
    };
    (status, error.kind().to_string())
}

/// Takes the `--allow` options out of the arguments before `--`.
pub fn options(args: impl Iterator<Item = OsString>) -> Result<(Allow, Vec<OsString>), String> {
    let (mut allow, mut rest, mut args) = (Allow::default(), Vec::new(), args);
    while let Some(arg) = args.next() {
        if arg == "--" {
            rest.push(arg);
            rest.extend(args);
            break;
        }
        if arg != "--allow" {
            rest.push(arg);
            continue;
        }
        let value = args.next().and_then(|v| v.into_string().ok()).ok_or("--allow requires KIND=VALUE")?;
        let (kind, value) = value.split_once('=').filter(|(_, v)| !v.is_empty()).ok_or("--allow requires KIND=VALUE")?;
        let folder = || {
            std::fs::canonicalize(value).ok().filter(|p| p.is_dir()).ok_or_else(|| format!("--allow {kind}: `{value}` is not a directory"))
        };
        match kind {
            "read" => allow.read.push(folder()?),
            "write" => allow.write.push(folder()?),
            "run" => allow.run.push(value.to_owned()),
            "net" => allow.net.push(value.to_ascii_lowercase()),
            "listen" => allow.listen.push(value.to_ascii_lowercase()),
            _ => return Err(format!("--allow {kind}: expected read, write, run, net or listen")),
        }
    }
    Ok((allow, rest))
}

/// The access a job program gets (docs/PERMISSIONS_AND_JSON_ERRORS.md). With
/// no `allow` lines it is what `--allow` gave, as before. With them, `--allow`
/// may only narrow them; without `--allow` the user is asked once, at a
/// terminal, and a yes is saved in `.spl/grants` for this exact program.
pub fn granted(given: Allow, flags: bool, declared: &[(String, String)], identity: u64) -> Result<Allow, String> {
    if declared.is_empty() {
        return Ok(given);
    }
    let folder = |kind: &str, value: &str| {
        std::fs::canonicalize(value).ok().filter(|p| p.is_dir()).ok_or_else(|| format!("allow {kind} {value}: `{value}` is not a directory"))
    };
    let mut wanted = Allow::default();
    for (kind, value) in declared {
        match kind.as_str() {
            "read" => wanted.read.push(folder(kind, value)?),
            "write" => wanted.write.push(folder(kind, value)?),
            "run" => wanted.run.push(value.clone()),
            "listen" => wanted.listen.push(value.to_ascii_lowercase()),
            _ => wanted.net.push(value.to_ascii_lowercase()),
        }
    }
    if flags {
        let inside = |p: &PathBuf, roots: &[PathBuf]| roots.iter().any(|r| p.starts_with(r));
        let outside = given.read.iter().find(|p| !inside(p, &wanted.read)).map(|p| format!("read={}", p.display()))
            .or_else(|| given.write.iter().find(|p| !inside(p, &wanted.write)).map(|p| format!("write={}", p.display())))
            .or_else(|| given.run.iter().find(|r| !wanted.run.contains(r)).map(|r| format!("run={r}")))
            .or_else(|| given.net.iter().find(|n| !wanted.net.contains(n)).map(|n| format!("net={n}")))
            .or_else(|| given.listen.iter().find(|n| !wanted.listen.contains(n)).map(|n| format!("listen={n}")));
        return match outside {
            Some(o) => Err(format!("--allow {o} is more than the program's allow lines")),
            None => Ok(given),
        };
    }
    let key = format!("{identity:016x}");
    let grants = Path::new(".spl").join("grants");
    if std::fs::read_to_string(&grants).is_ok_and(|t| t.lines().any(|l| l == key)) {
        return Ok(wanted);
    }
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        let _ = writeln!(std::io::stderr(), "job: no access granted; run once at a terminal to answer, or pass --allow");
        return Ok(Allow::default());
    }
    let mut ask = String::from("This program asks to:\n");
    for (kind, value) in declared {
        ask.push_str(&format!("  {kind} {value}\n"));
    }
    ask.push_str("Allow? [y/N] ");
    let _ = std::io::stderr().write_all(ask.as_bytes());
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    if !matches!(answer.trim(), "y" | "Y" | "yes") {
        return Ok(Allow::default());
    }
    std::fs::create_dir_all(".spl").map_err(|e| format!("cannot save the grant: {e}"))?;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&grants).map_err(|e| format!("cannot save the grant: {e}"))?;
    writeln!(file, "{key}").map_err(|e| format!("cannot save the grant: {e}"))?;
    Ok(wanted)
}

/// Whether `--allow` appears before `--`.
pub fn has_flags(args: &[OsString]) -> bool {
    args.iter().take_while(|a| *a != "--").any(|a| a == "--allow")
}

/// Runs to `exit` and returns the exit code.
pub fn run(program: &mut dyn Program, allow: &Allow, replies: Option<String>, limit: usize) -> Result<i32, String> {
    let mut script = replies.as_deref().map(|t| t.lines().enumerate());
    loop {
        let command = program.ask();
        let words: Vec<&str> = command.iter().map(String::as_str).collect();
        check(&words)?;
        if let Some(script) = &mut script {
            say(&escape(&command), false)?;
            if matches!(words[..], [] | ["exit", _]) && script.next().is_some() {
                return Err("replies are left over after the end".into());
            }
        }
        let answer = match words[..] {
            [] => return Ok(0),
            ["exit", code] => return Ok(code.parse().expect("checked")),
            ["print" | "error", _] if script.is_some() => Ok(vec![]),
            _ => match &mut script {
                Some(script) => {
                    let (n, line) = script.next().ok_or_else(|| format!("no reply left for `{}`", words[0]))?;
                    let mut fields = line.split('\t').map(unescape).collect::<Option<Vec<_>>>().ok_or_else(|| format!("reply line {}: bad escape", n + 1))?;
                    let status = fields.remove(0).parse::<i64>().map_err(|_| format!("reply line {}: expected a status number", n + 1))?;
                    program.reply(status, fields);
                    continue;
                }
                None => perform(&words, allow, limit),
            },
        };
        match answer {
            Ok(answer) => program.reply(OK, answer),
            Err((status, message)) => program.reply(status, vec![message]),
        }
    }
}

fn number(text: &str, most: u64) -> Option<u64> {
    text.parse().ok().filter(|n| *n <= most && text.bytes().all(|b| b.is_ascii_digit()))
}

/// A command that no operator setting could make right is a mistake in the program.
fn check(words: &[&str]) -> Result<(), String> {
    let good = match words {
        [] | ["time"] => true,
        ["print" | "error" | "read" | "read_hex" | "list", _] => true,
        ["append" | "write" | "write_hex" | "replace" | "replace_hex", _, _] => true,
        ["exit", code] => number(code, 125).is_some(),
        ["sleep", ms] => number(ms, 3_600_000).is_some(),
        ["run", seconds, _, ..] => number(seconds, 86_400).is_some(),
        ["http", seconds, _, _, _, headers @ ..] => number(seconds, 3_600).is_some() && headers.len() % 2 == 0,
        ["dns", _] => true,
        ["tcp" | "udp", seconds, _, _] => number(seconds, 3_600).is_some(),
        ["accept", seconds, _] => number(seconds, 3_600).is_some(),
        ["respond", status, _, headers @ ..] => number(status, 999).is_some_and(|n| n >= 100) && headers.len() % 2 == 0,
        _ => false,
    };
    if good { Ok(()) } else { Err(format!("`ask` returned an unknown or incomplete command: {}", escape(words))) }
}

fn escape<T: AsRef<str>>(words: &[T]) -> String {
    let one = |w: &T| w.as_ref().replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r");
    words.iter().map(one).collect::<Vec<_>>().join("\t")
}

fn unescape(text: &str) -> Option<String> {
    let (mut out, mut chars) = (String::new(), text.chars());
    while let Some(c) = chars.next() {
        out.push(if c != '\\' { c } else {
            match chars.next()? { '\\' => '\\', 't' => '\t', 'n' => '\n', 'r' => '\r', _ => return None }
        });
    }
    Some(out)
}

fn say(text: &str, error: bool) -> Result<(), String> {
    let line = format!("{text}\n");
    let put = |out: &mut dyn Write| out.write_all(line.as_bytes()).and_then(|()| out.flush());
    if error { put(&mut std::io::stderr()) } else { put(&mut std::io::stdout()) }.map_err(|e| format!("cannot write: {}", e.kind()))
}

fn perform(words: &[&str], allow: &Allow, limit: usize) -> Answer {
    let printed = |error| move |text: &str| say(text, error).map(|()| vec![]).map_err(|e| (FAILED, e));
    match words {
        ["print", text] => printed(false)(text),
        ["error", text] => printed(true)(text),
        ["sleep", ms] => {
            std::thread::sleep(Duration::from_millis(number(ms, u64::MAX).expect("checked")));
            Ok(vec![])
        }
        ["time"] => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_| (FAILED, "clock before 1970".to_owned()))?;
            Ok(vec![now.as_millis().to_string()])
        }
        ["read", path] => String::from_utf8(read(path, allow, limit)?).map(|t| vec![t]).map_err(|_| (NOT_TEXT, "not valid UTF-8".into())),
        ["read_hex", path] => {
            // Two digits a byte must fit the limit as well.
            let bytes = read(path, allow, limit / 2)?;
            let mut out = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                for digit in [b >> 4, b & 15] { out.push(char::from_digit(digit.into(), 16).expect("hex digit")) }
            }
            Ok(vec![out])
        }
        ["list", path] => list(path, allow),
        ["append", path, text] => {
            let path = inside(path, &allow.write)?;
            store(std::fs::OpenOptions::new().append(true).create(true).open(path), text.as_bytes())
        }
        ["write", path, text] => create(&inside(path, &allow.write)?, text.as_bytes()),
        ["write_hex", path, text] => create(&inside(path, &allow.write)?, &unhex(text)?),
        ["replace", path, text] => replace(&inside(path, &allow.write)?, text.as_bytes()),
        ["replace_hex", path, text] => replace(&inside(path, &allow.write)?, &unhex(text)?),
        ["run", seconds, program, args @ ..] => execute(seconds, program, args, allow, limit),
        ["http", seconds, method, url, body, headers @ ..] => http(seconds, method, url, body, headers, allow, limit),
        ["dns", host] => dns(host, allow),
        ["tcp", seconds, target, data] => tcp(seconds, target, &unhex(data)?, allow, limit),
        ["udp", seconds, target, data] => udp(seconds, target, &unhex(data)?, allow, limit),
        ["accept", seconds, target] => accept(seconds, target, allow, limit),
        ["respond", status, body, headers @ ..] => respond(status, body, headers),
        _ => no(INVALID, "unknown command"),
    }
}

fn unhex(text: &str) -> Result<Vec<u8>, (i64, String)> {
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    text.as_bytes().chunks(2).map(|p| match p { [a, b] => Some(digit(*a)? << 4 | digit(*b)?), _ => None })
        .collect::<Option<_>>().ok_or((INVALID, "not hexadecimal".into()))
}

/// The real path if it lies in an allowed directory. The parent must exist.
fn inside(path: &str, allowed: &[PathBuf]) -> Result<PathBuf, (i64, String)> {
    if allowed.is_empty() { return no(DENIED, "not allowed") }
    let given = Path::new(path);
    let mut plain = !path.is_empty() && !path.contains('\0');
    for part in given.components() {
        match part {
            Component::ParentDir => plain = false,
            // Names that Windows would read as a device, a stream or another name.
            Component::Normal(name) if cfg!(windows) => {
                let name = name.to_string_lossy();
                plain &= !name.contains(':') && !name.ends_with(['.', ' ']) && !spl_host_is_device(&name);
            }
            _ => {}
        }
    }
    if !plain { return no(INVALID, "path is not plain") }
    let real = match std::fs::symlink_metadata(given) {
        Ok(_) => std::fs::canonicalize(given).map_err(io)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let name = given.file_name().ok_or((INVALID, "path is not plain".to_owned()))?;
            let parent = given.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
            std::fs::canonicalize(parent).map_err(io)?.join(name)
        }
        Err(e) => return Err(io(e)),
    };
    if allowed.iter().any(|dir| real.starts_with(dir)) { Ok(real) } else { no(DENIED, "not allowed") }
}

fn read(path: &str, allow: &Allow, limit: usize) -> Result<Vec<u8>, (i64, String)> {
    let path = inside(path, &allow.read)?;
    if path.is_dir() { return no(INVALID, "is a directory") }
    let mut out = Vec::new();
    std::fs::File::open(path).map_err(io)?.take(limit as u64 + 1).read_to_end(&mut out).map_err(io)?;
    if out.len() > limit { return no(TOO_LARGE, "too large") }
    Ok(out)
}

/// Names in order of their characters; directories end with "/".
fn list(path: &str, allow: &Allow) -> Answer {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(inside(path, &allow.read)?).map_err(io)? {
        let entry = entry.map_err(io)?;
        let name = entry.file_name().into_string().map_err(|_| (NOT_TEXT, "a name is not valid Unicode".to_owned()))?;
        names.push(if entry.path().is_dir() { name + "/" } else { name });
    }
    names.sort();
    Ok(names)
}

/// The data is on the disk before the program hears of it.
fn store(file: std::io::Result<std::fs::File>, data: &[u8]) -> Answer {
    let mut file = file.map_err(io)?;
    file.write_all(data).and_then(|()| file.sync_all()).map_err(io)?;
    Ok(vec![])
}

fn create(path: &Path, data: &[u8]) -> Answer {
    store(std::fs::OpenOptions::new().write(true).create_new(true).open(path), data)
}

/// Writes a new file beside the old one, then renames: readers see the old or the new content.
fn replace(path: &Path, data: &[u8]) -> Answer {
    if path.is_dir() { return no(INVALID, "is a directory") }
    let mut name = path.file_name().expect("plain path").to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let fresh = path.with_file_name(name);
    let done = create(&fresh, data).and_then(|_| std::fs::rename(&fresh, path).map_err(io));
    if let Err(e) = done {
        if e.0 != EXISTS { let _ = std::fs::remove_file(&fresh); }
        return Err(e);
    }
    Ok(vec![])
}

fn seconds_of(text: &str) -> Duration { Duration::from_secs(number(text, u64::MAX).expect("checked").max(1)) }

fn execute(seconds: &str, program: &str, args: &[&str], allow: &Allow, limit: usize) -> Answer {
    if !allow.run.iter().any(|p| p == program) { return no(DENIED, "not allowed") }
    let end = Instant::now() + seconds_of(seconds);
    let mut child = std::process::Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(io)?;
    fn gather(pipe: Option<impl Read + Send + 'static>, limit: usize) -> Receiver<Option<Vec<u8>>> {
        let (send, receive) = channel();
        std::thread::spawn(move || {
            let (mut pipe, mut out) = (pipe.expect("piped"), Vec::new());
            let whole = (&mut pipe).take(limit as u64 + 1).read_to_end(&mut out).is_ok() && out.len() <= limit;
            // Keep reading so that the program can end.
            let _ = std::io::copy(&mut pipe, &mut std::io::sink());
            let _ = send.send(whole.then_some(out));
        });
        receive
    }
    let (out, err) = (gather(child.stdout.take(), limit), gather(child.stderr.take(), limit));
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            other => {
                let _ = child.kill();
                let _ = child.wait();
                return match other { Err(e) => Err(io(e)), _ => no(TIMEOUT, "time is over") };
            }
        }
    };
    // A process it started may hold the pipes open after it ended.
    let text = |from: Receiver<Option<Vec<u8>>>| match from.recv_timeout(end.saturating_duration_since(Instant::now()).max(Duration::from_secs(1))) {
        Ok(Some(bytes)) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Ok(None) => no(TOO_LARGE, "output is too large"),
        Err(_) => no(TIMEOUT, "output did not end"),
    };
    Ok(vec![status.code().unwrap_or(-1).to_string(), text(out)?, text(err)?])
}

fn http(seconds: &str, method: &str, url: &str, body: &str, headers: &[&str], allow: &Allow, limit: usize) -> Answer {
    let Some(rest) = url.strip_prefix("http://") else { return no(INVALID, "only http:// addresses") };
    let (place, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let path = path.split('#').next().unwrap_or("");
    let path = if path.starts_with('/') { path.to_owned() } else { format!("/{path}") };
    let token = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.!~*'+^`|%&$#".contains(&b));
    let plain = |t: &str| !t.contains(|c: char| c.is_control() && c != '\t');
    if place.contains('@') || !url.bytes().all(|b| b.is_ascii_graphic()) || !token(method) { return no(INVALID, "bad address or method") }
    let own = ["host", "content-length", "connection", "transfer-encoding"];
    if !headers.chunks(2).all(|h| token(h[0]) && plain(h[1]) && !own.contains(&h[0].to_ascii_lowercase().as_str())) { return no(INVALID, "bad header") }
    let port = place.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok());
    let target = if port { place.to_ascii_lowercase() } else { format!("{}:80", place.to_ascii_lowercase()) };
    if !allow.net.contains(&target) { return no(DENIED, "not allowed") }
    let end = Instant::now() + seconds_of(seconds);
    let left = || Some(end.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)));
    let mut stream = None;
    for address in target.to_socket_addrs().map_err(io)? {
        match TcpStream::connect_timeout(&address, left().expect("time")) { Ok(s) => { stream = Some(Ok(s)); break } Err(e) => stream = Some(Err(e)) }
    }
    let mut stream = stream.ok_or((MISSING, "no address".to_owned()))?.map_err(io)?;
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {place}\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    for h in headers.chunks(2) { request += &format!("{}: {}\r\n", h[0], h[1]) }
    stream.set_write_timeout(left()).map_err(io)?;
    stream.write_all((request + "\r\n" + body).as_bytes()).map_err(io)?;
    let (mut raw, mut buffer) = (Vec::new(), [0; 16384]);
    loop {
        if Instant::now() >= end { return no(TIMEOUT, "time is over") }
        // Some servers keep the connection open in spite of `close`.
        if let Some(found) = response(&raw, method, false)? { return found_text(found, limit) }
        stream.set_read_timeout(left()).map_err(io)?;
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buffer[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(io(e)),
        }
        if raw.len() > limit + 65_536 { return no(TOO_LARGE, "answer is too large") }
    }
    match response(&raw, method, true)? { Some(found) => found_text(found, limit), None => no(FAILED, "answer is cut off") }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        for digit in [b >> 4, b & 15] { out.push(char::from_digit(digit.into(), 16).expect("hex digit")) }
    }
    out
}

/// `HOST:PORT` in lower case, if it is one that `--allow net` (or `allow net`) gave.
fn allowed_target(target: &str, allow: &Allow) -> Result<String, (i64, String)> {
    let target = target.to_ascii_lowercase();
    if target.rsplit_once(':').is_none_or(|(h, p)| h.is_empty() || p.parse::<u16>().is_err()) { return no(INVALID, "expected HOST:PORT") }
    if !allow.net.contains(&target) { return no(DENIED, "not allowed") }
    Ok(target)
}

/// The addresses of a host that some allowed `HOST:PORT` names.
fn dns(host: &str, allow: &Allow) -> Answer {
    let host = host.to_ascii_lowercase();
    if !allow.net.iter().any(|t| t.rsplit_once(':').is_some_and(|(h, _)| h == host)) { return no(DENIED, "not allowed") }
    let mut out: Vec<String> = Vec::new();
    for a in (host.as_str(), 0).to_socket_addrs().map_err(io)? {
        let ip = a.ip().to_string();
        if !out.contains(&ip) { out.push(ip) }
    }
    if out.is_empty() { no(MISSING, "no address") } else { Ok(out) }
}

/// Sends `data` over TCP, closes the sending side, and returns all that comes
/// back until the other side closes, as hex.
fn tcp(seconds: &str, target: &str, data: &[u8], allow: &Allow, limit: usize) -> Answer {
    let target = allowed_target(target, allow)?;
    let end = Instant::now() + seconds_of(seconds);
    let left = || Some(end.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)));
    let mut stream = None;
    for address in target.to_socket_addrs().map_err(io)? {
        match TcpStream::connect_timeout(&address, left().expect("time")) { Ok(s) => { stream = Some(Ok(s)); break } Err(e) => stream = Some(Err(e)) }
    }
    let mut stream = stream.ok_or((MISSING, "no address".to_owned()))?.map_err(io)?;
    stream.set_write_timeout(left()).map_err(io)?;
    stream.write_all(data).map_err(io)?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let (mut raw, mut buffer) = (Vec::new(), [0; 16384]);
    loop {
        if Instant::now() >= end { return no(TIMEOUT, "time is over") }
        stream.set_read_timeout(left()).map_err(io)?;
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buffer[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(io(e)),
        }
        if raw.len() * 2 > limit { return no(TOO_LARGE, "answer is too large") }
    }
    Ok(vec![hex(&raw)])
}

/// Sends one UDP datagram and returns the first one that comes back, as hex.
fn udp(seconds: &str, target: &str, data: &[u8], allow: &Allow, limit: usize) -> Answer {
    let target = allowed_target(target, allow)?;
    let address = target.to_socket_addrs().map_err(io)?.next().ok_or((MISSING, "no address".to_owned()))?;
    let local = if address.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    let socket = std::net::UdpSocket::bind(local).map_err(io)?;
    socket.connect(address).map_err(io)?;
    socket.set_read_timeout(Some(seconds_of(seconds).max(Duration::from_millis(1)))).map_err(io)?;
    socket.send(data).map_err(io)?;
    let mut buffer = vec![0; 65_536];
    let n = socket.recv(&mut buffer).map_err(io)?;
    if n * 2 > limit { return no(TOO_LARGE, "answer is too large") }
    Ok(vec![hex(&buffer[..n])])
}

struct Found { status: String, headers: Vec<String>, body: Vec<u8> }

/// The listening sockets, and the connection whose request waits for `respond`.
#[derive(Default)]
struct Server { listeners: Vec<(String, TcpListener)>, open: Option<TcpStream> }
thread_local! { static SERVER: std::cell::RefCell<Server> = std::cell::RefCell::default(); }

/// Waits for one HTTP/1.1 request on an allowed `HOST:PORT` and returns
/// `[method target body name value ...]`, header names in lower case. The
/// connection stays open until `respond`.
fn accept(seconds: &str, target: &str, allow: &Allow, limit: usize) -> Answer {
    let target = target.to_ascii_lowercase();
    if target.rsplit_once(':').is_none_or(|(h, p)| h.is_empty() || p.parse::<u16>().is_err()) { return no(INVALID, "expected HOST:PORT") }
    if !allow.listen.contains(&target) { return no(DENIED, "not allowed") }
    let end = Instant::now() + seconds_of(seconds);
    SERVER.with(|server| {
        let mut server = server.borrow_mut();
        if server.open.is_some() { return no(INVALID, "answer the open request with respond first") }
        if !server.listeners.iter().any(|(t, _)| *t == target) {
            let listener = TcpListener::bind(target.as_str()).map_err(io)?;
            listener.set_nonblocking(true).map_err(io)?;
            server.listeners.push((target.clone(), listener));
        }
        let listener = &server.listeners.iter().find(|(t, _)| *t == target).expect("bound").1;
        // std has no accept with a time limit: poll, quickly at first.
        let mut nap = Duration::from_micros(20);
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() >= end { return no(TIMEOUT, "time is over") }
                    std::thread::sleep(nap);
                    nap = (nap * 2).min(Duration::from_millis(5));
                }
                Err(e) => return Err(io(e)),
            }
        };
        stream.set_nonblocking(false).map_err(io)?;
        let left = || Some(end.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)));
        let (mut raw, mut buffer) = (Vec::new(), [0; 16384]);
        let found = loop {
            match request(&raw, limit) {
                Ok(Some(found)) => break Ok(found),
                Ok(None) => {}
                Err(e) => break Err(e),
            }
            if Instant::now() >= end { break no(TIMEOUT, "the request did not end") }
            stream.set_read_timeout(left()).map_err(io)?;
            match stream.read(&mut buffer) {
                Ok(0) => break no(FAILED, "the request is cut off"),
                Ok(n) => raw.extend_from_slice(&buffer[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => break no(TIMEOUT, "the request did not end"),
                Err(e) => break Err(io(e)),
            }
        };
        match found {
            Ok(found) => { server.open = Some(stream); Ok(found) }
            Err((status, message)) => {
                // The client learns why; the program gets the same status.
                let code = if status == TOO_LARGE { "413 Content Too Large" } else { "400 Bad Request" };
                let _ = stream.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
                Err((status, message))
            }
        }
    })
}

/// The request in `raw`, or None if more has to come.
fn request(raw: &[u8], limit: usize) -> Answer2 {
    let bad = |m: &str| (FAILED, format!("bad request: {m}"));
    let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        return if raw.len() > 65_536 { Err(bad("the head is too long")) } else { Ok(None) };
    };
    let head = std::str::from_utf8(&raw[..at]).map_err(|_| bad("the head is not UTF-8"))?;
    let mut lines = head.split("\r\n");
    let first: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
    let [method, target, version] = first[..] else { return Err(bad("the first line")) };
    if !version.starts_with("HTTP/1.") || method.is_empty() || !target.starts_with('/') { return Err(bad("the first line")) }
    let mut out = vec![method.to_owned(), target.to_owned(), String::new()];
    let mut size = 0usize;
    for line in lines {
        let (name, value) = line.split_once(':').ok_or_else(|| bad("a header"))?;
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim().to_owned());
        if name == "transfer-encoding" { return Err(bad("chunked bodies are not read")) }
        if name == "content-length" { size = value.parse().map_err(|_| bad("content-length"))? }
        out.extend([name, value]);
    }
    if size > limit { return Err((TOO_LARGE, "the request body is too large".to_owned())) }
    let Some(body) = raw.get(at + 4..at + 4 + size) else { return Ok(None) };
    out[2] = String::from_utf8(body.to_vec()).map_err(|_| (NOT_TEXT, "the request body is not valid UTF-8".to_owned()))?;
    Ok(Some(out))
}
type Answer2 = Result<Option<Vec<String>>, (i64, String)>;

/// Answers the open request and closes its connection.
fn respond(status: &str, body: &str, headers: &[&str]) -> Answer {
    let token = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.!~*'+^`|%&$#".contains(&b));
    let plain = |t: &str| !t.contains(|c: char| c.is_control() && c != '\t');
    let own = ["content-length", "connection", "transfer-encoding"];
    if !headers.chunks(2).all(|h| token(h[0]) && plain(h[1]) && !own.contains(&h[0].to_ascii_lowercase().as_str())) { return no(INVALID, "bad header") }
    let reason = match status {
        "200" => "OK", "201" => "Created", "204" => "No Content", "301" => "Moved Permanently", "302" => "Found", "304" => "Not Modified",
        "400" => "Bad Request", "401" => "Unauthorized", "403" => "Forbidden", "404" => "Not Found", "405" => "Method Not Allowed",
        "500" => "Internal Server Error", "503" => "Service Unavailable", _ => "Status",
    };
    let Some(mut stream) = SERVER.with(|s| s.borrow_mut().open.take()) else { return no(INVALID, "no open request; accept one first") };
    let mut head = format!("HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
    for h in headers.chunks(2) { head += &format!("{}: {}\r\n", h[0], h[1]) }
    stream.set_write_timeout(Some(Duration::from_secs(30))).map_err(io)?;
    stream.write_all((head + "\r\n" + body).as_bytes()).map_err(io)?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    Ok(vec![])
}

fn found_text(found: Found, limit: usize) -> Answer {
    if found.body.len() > limit { return no(TOO_LARGE, "answer is too large") }
    let body = String::from_utf8(found.body).map_err(|_| (NOT_TEXT, "answer is not valid UTF-8".to_owned()))?;
    Ok([vec![found.status, body], found.headers].concat())
}

/// The whole response, or None if more has to come. Header names in lower case.
fn response(raw: &[u8], method: &str, ended: bool) -> Result<Option<Found>, (i64, String)> {
    let bad = || (FAILED, "answer is not HTTP".to_owned());
    let mut raw = raw;
    loop {
        let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
            return if raw.len() > 65_536 { Err(bad()) } else { Ok(None) };
        };
        let head = String::from_utf8_lossy(&raw[..at]);
        let mut lines = head.split("\r\n");
        let first = lines.next().unwrap_or("");
        let status = first.split(' ').nth(1).filter(|s| first.starts_with("HTTP/1.") && s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit())).ok_or_else(bad)?.to_owned();
        let mut headers = Vec::new();
        for line in lines {
            let (name, value) = line.split_once(':').ok_or_else(bad)?;
            headers.extend([name.to_ascii_lowercase(), value.trim().to_owned()]);
        }
        let body = &raw[at + 4..];
        // 100 and the other interim answers come before the real one.
        if status.starts_with('1') { raw = body; continue }
        let find = |name: &str| headers.chunks(2).find(|h| h[0] == name).map(|h| h[1].clone());
        let body = if method == "HEAD" || status == "204" || status == "304" {
            Some(vec![])
        } else if find("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
            chunks(body).ok_or_else(bad)?
        } else if let Some(size) = find("content-length") {
            body.get(..size.parse::<usize>().map_err(|_| bad())?).map(<[u8]>::to_vec)
        } else {
            ended.then(|| body.to_vec())
        };
        return Ok(body.map(|body| Found { status, headers, body }));
    }
}

/// None: damaged. Some(None): more has to come.
fn chunks(mut raw: &[u8]) -> Option<Option<Vec<u8>>> {
    let mut out = Vec::new();
    loop {
        let Some(at) = raw.windows(2).position(|w| w == b"\r\n") else { return (raw.len() < 1000).then_some(None) };
        let line = std::str::from_utf8(&raw[..at]).ok()?;
        let size = line.split(';').next()?.trim();
        if size.is_empty() || size.len() > 8 || !size.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
        let size = usize::from_str_radix(size, 16).ok()?;
        raw = &raw[at + 2..];
        if size == 0 { return Some(Some(out)) }
        if raw.len() < size + 2 { return Some(None) }
        out.extend_from_slice(&raw[..size]);
        if &raw[size..size + 2] != b"\r\n" { return None }
        raw = &raw[size + 2..];
    }
}
