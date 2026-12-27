//! Command line (SPEC.md section 8).

use crate::check::Checked;
use crate::lexer::MAX_SOURCE_BYTES;
use crate::paths::{Output, Root, TempDir};
use crate::{analyze, codegen, rustc, spl1d_check, spl2_project};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
usage: spl check   FILE.spl
       spl expand  FILE.spl [-o OUT.rs]
       spl compile FILE.spl [-o OUT.exe]
       spl fmt [--check] [FILE...]
       spl ask WORDS...
       spl run [--limit NAME=VALUE]... [ENTRY] [--input PATH] [--output PATH] [-- ARG...]
       spl --help | --version
";

/// Far more than the recursive phases need at the nesting limits of SPEC.md.
const STACK_BYTES: usize = 64 << 20;

/// Why a command did not succeed.
pub(crate) enum Failure {
    /// The program is not valid. Holds the whole diagnostic line.
    Rejected(String),
    /// Bad usage, or a path outside the policy.
    Refused(String),
    /// Input, output or `rustc` failed.
    Failed(String),
    /// Changes on stdout and any parse errors on stderr.
    Format(String, String),
}

/// Runs the compiler on a thread of its own, because the main thread's stack size
/// depends on the platform.
pub fn main(args: Vec<OsString>) -> ExitCode {
    // `--json` anywhere before `--`: problems as JSON lines on stderr.
    let end=args.iter().position(|a|a=="--").unwrap_or(args.len());
    let json=args[..end].iter().any(|a|a=="--json");
    let args:Vec<OsString>=if json{crate::json_errors::enable();args.into_iter().enumerate().filter(|(i,a)|*i>=end||a!="--json").map(|(_,a)|a).collect()}else{args};
    let thread = std::thread::Builder::new().stack_size(STACK_BYTES);
    let result = match thread.spawn(|| run(args)).map(|worker| worker.join()) {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => Err(Failure::Failed("internal error".to_owned())),
        Err(e) => Err(Failure::Failed(format!("cannot start a thread: {e}"))),
    };
    let (text, status, message) = match result {
        Ok(text) => (text, 0, String::new()),
        Err(Failure::Format(changes, errors)) => (changes, 1, errors),
        Err(Failure::Rejected(line)) => (String::new(), 1, line),
        Err(Failure::Refused(message)) => (String::new(), 2, format!("spl: {message}")),
        Err(Failure::Failed(message)) => (String::new(), 3, format!("spl: {message}")),
    };
    if !text.is_empty() {
        let mut out = io::stdout();
        if let Err(e) = out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
            let _ = writeln!(io::stderr(), "spl: cannot write to stdout: {e}");
            return ExitCode::from(3);
        }
    }
    if !message.is_empty() {
        let message=if json{crate::json_errors::lines(message.trim_end())}else{message};
        let _ = writeln!(io::stderr(), "{}", message.trim_end());
    }
    ExitCode::from(status)
}

/// Runs one command and returns the text for stdout.
/// SPL23: at most this many generic copies per project.
const MAX_GENERIC_COPIES:usize=64;
fn run(args: Vec<OsString>) -> Result<String, Failure> {
    if args.first().is_some_and(|s|s=="run") {
        return interpret(args.into_iter().skip(1));
    }
    let args: Result<Vec<String>, _> = args.into_iter().map(OsString::into_string).collect();
    let args = args.map_err(|_| Failure::Refused("arguments must be Unicode".to_owned()))?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    if let ["fmt", rest @ ..] = args.as_slice() {
        return crate::formatter::run(rest);
    }
    // `spl ask WORDS...`: one tested example for a task (docs/STABILITY_AND_ASK.md).
    if let ["ask", rest @ ..] = args.as_slice() {
        return Ok(crate::ask::run(rest));
    }
    // AI memory: `--ai-view` before any other argument adds trap cards to the
    // programs this command builds. Without it nothing changes.
    if let ["--ai-view",rest @ ..] = args.as_slice() {
        crate::ai_view::enable();
        return run(rest.iter().map(OsString::from).collect());
    }
    if let ["mem",rest @ ..] = args.as_slice() {
        return run_mem(rest);
    }
    if let ["--refine","project",rest @ ..] = args.as_slice() {
        return run_project_tool(rest,true);
    }
    if let ["--refine","--dialect","spl23",rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,true,true,true);
    }
    if let ["--refine","--dialect",d@("spl20"|"spl21"|"spl22"),rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,*d=="spl21",true,*d=="spl22",false);
    }
    if args.first()==Some(&"--refine"){
        return Err(Failure::Refused("--refine requires --dialect spl20, spl21, spl22 or spl23, or a project command".into()));
    }

    if let ["project", rest @ ..] = args.as_slice() {
        return run_project_tool(rest,false);
    }
    if let ["--dialect", "spl1d-r2", rest @ ..] = args.as_slice() {
        return run_r2(rest);
    }
    if let ["--dialect", "spl2", rest @ ..] = args.as_slice() {
        return run_spl2(rest);
    }
    if let ["--dialect", "spl3", rest @ ..] = args.as_slice() {
        return run_project(rest,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false);
    }
    if let ["--dialect", "spl4", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false);
    }
    if let ["--dialect", "spl5", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false);
    }
    if let ["--dialect", "spl6", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false);
    }
    if let ["--dialect", "spl7", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false);
    }
    if let ["--dialect", "spl8", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false,false);
    }
    if let ["--dialect", "spl9", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false,false);
    }
    if let ["--dialect", "spl10", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false,false);
    }
    if let ["--dialect", "spl11", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false,false);
    }

    if let ["--dialect", "spl14", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false,false);
    }

    if let ["--dialect", "spl15", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false,false);
    }

    if let ["--dialect", "spl16", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false,false);
    }

    if let ["--dialect", "spl17", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false,false);
    }

    if let ["--dialect", "spl18", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false,false);
    }

    if let ["--dialect", "spl19", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false,false);
    }

    if let ["--dialect", "spl20", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false,false);
    }

    if let ["--dialect", "spl23", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,true,true,true);
    }
    if let ["--dialect", "spl22", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,true,true,false);
    }
    if let ["--dialect", "spl21", rest @ ..] = args.as_slice() {
        return run_project(rest,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,false,false,false);
    }

    let (command, file, out) = match args[..] {
        ["--help"] => return Ok(USAGE.to_owned()),
        ["--version"] => return Ok(format!("spl {} (spl0)\n", env!("CARGO_PKG_VERSION"))),
        [command @ ("check" | "expand" | "compile"), file] => (command, file, None),
        [command @ ("expand" | "compile"), file, "-o", out] => (command, file, Some(out)),
        _ => return Err(Failure::Refused(format!("bad usage\n{USAGE}"))),
    };

    let extension = if command == "expand" { "rs" } else { "exe" };
    let root = Root::current().map_err(Failure::Failed)?;
    let source = root.source(file).map_err(Failure::Refused)?;
    let output = |out: &str| root.output(out, extension).map_err(Failure::Refused);
    let chosen = out.map(output).transpose()?;

    let checked = load(&source, file)?;
    let name = &checked.program().name.text;
    if command == "check" {
        return Ok(format!("ok: {name}\n"));
    }
    let rust = codegen::generate(&checked);
    match (command, chosen) {
        ("expand", None) => Ok(rust),
        ("expand", Some(out)) => write(&out, |temp| {
            let path = temp.path().join("program.rs");
            fs::write(&path, &rust).map_err(|e| format!("cannot write: {e}"))?;
            Ok(path)
        }),
        (_, chosen) => {
            let out = match chosen {
                Some(out) => out,
                None => output(&format!("build/{name}.exe"))?,
            };
            write(&out, |temp| rustc::compile(&rust, temp))
        }
    }
}

fn load(path: &Path, shown: &str) -> Result<Checked, Failure> {
    // One byte more than allowed is enough for the lexer to report the limit.
    let mut source = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_SOURCE_BYTES as u64 + 1).read_to_end(&mut source))
        .map_err(|e| Failure::Failed(format!("cannot read `{shown}`: {e}")))?;
    analyze(&source).map_err(|e| Failure::Rejected(format!("{shown}:{e}")))
}

/// Creates a file in a temporary directory, then moves it to `out`, so that a
/// failure never leaves a partial output.
fn write(
    out: &Output,
    create: impl FnOnce(&TempDir) -> Result<PathBuf, String>,
) -> Result<String, Failure> {
    let shown = out.display();
    let failed = |e| Failure::Failed(format!("cannot write `{shown}`: {e}"));
    let temp = TempDir::new().map_err(failed)?;
    let finished = create(&temp).map_err(Failure::Failed)?;
    out.put(&finished).map_err(failed)?;
    Ok(format!("wrote {shown}\n"))
}

/// Opt-in pure-kernel dialect. The default SPL0 path and messages stay unchanged.
const R2_USAGE: &str = "usage: spl --dialect spl1d-r2 check FILE.s1\n       spl --dialect spl1d-r2 expand FILE.s1 [-o OUT.rs]\n       spl --dialect spl1d-r2 compile FILE.s1 [-o OUT.exe]\n       spl --dialect spl1d-r2 --help | --version\n";

fn run_r2(args: &[&str]) -> Result<String, Failure> {
    use crate::{spl1d_check, spl1d_emit, spl1d_parse};
    let (command, file, out) = match args {
        ["--help"] => return Ok(R2_USAGE.to_owned()),
        ["--version"] => return Ok(format!("spl {} (spl1d-r2)\n", env!("CARGO_PKG_VERSION"))),
        [command @ ("check" | "expand" | "compile"), file] => (*command, *file, None),
        [command @ ("expand" | "compile"), file, "-o", out] => (*command, *file, Some(*out)),
        _ => return Err(Failure::Refused(format!("bad usage\n{R2_USAGE}"))),
    };
    let root = Root::current().map_err(Failure::Failed)?;
    let source_path = root.source_with_extension(file, "s1").map_err(Failure::Refused)?;
    let extension = if command == "expand" { "rs" } else { "exe" };
    let output = |out: &str| root.output(out, extension).map_err(Failure::Refused);
    let chosen = out.map(output).transpose()?;
    let mut bytes = Vec::new();
    File::open(&source_path)
        .and_then(|source| source.take(128 * 1024 + 1).read_to_end(&mut bytes))
        .map_err(|e| Failure::Failed(format!("cannot read `{file}`: {e}")))?;
    let source = std::str::from_utf8(&bytes).map_err(|_| Failure::Rejected("spl1d: 1:1: invalid UTF-8".to_owned()))?;
    let diagnostic = |e: spl1d_parse::Diagnostic| {
        Failure::Rejected(format!("spl1d: {}:{}: {}", e.span.line, e.span.col, e.message))
    };
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let module = spl1d_parse::parse(source).map_err(diagnostic)?;
    let checked = spl1d_check::check(&module).map_err(diagnostic)?;
    if command == "check" {
        return Ok(format!("{}\n", checked.signature_line().trim_end()));
    }
    if command == "compile" && !checked.has_main() {
        return Err(Failure::Rejected("spl1d: 1:1: compile requires zero-argument main".to_owned()));
    }
    let rust = spl1d_emit::emit(&checked);
    match (command, chosen) {
        ("expand", None) => Ok(rust),
        ("expand", Some(out)) => write(&out, |temp| {
            let path = temp.path().join("program.rs");
            fs::write(&path, &rust).map_err(|e| format!("cannot write: {e}"))?;
            Ok(path)
        }),
        (_, chosen) => {
            let name = source_path.file_stem().and_then(|s| s.to_str())
                .ok_or_else(|| Failure::Refused("source file has no valid stem".to_owned()))?;
            let out = match chosen {
                Some(out) => out,
                None => output(&format!("build/{name}.exe"))?,
            };
            write(&out, |temp| rustc::compile(&rust, temp))
        }
    }
}

const SPL2_USAGE: &str = "usage: spl --dialect spl2 check ENTRY.s2\n       spl --dialect spl2 deps ENTRY.s2\n       spl --dialect spl2 expand ENTRY.s2 [-o OUT.rs]\n       spl --dialect spl2 compile ENTRY.s2 [-o OUT.exe]\n       spl --dialect spl2 --help | --version\n";

const SPL3_USAGE: &str = "usage: spl --dialect spl3 check ENTRY.s3\n       spl --dialect spl3 deps ENTRY.s3\n       spl --dialect spl3 expand ENTRY.s3 [-o OUT.rs]\n       spl --dialect spl3 compile ENTRY.s3 [-o OUT.exe]\n       spl --dialect spl3 --help | --version\n";

const SPL4_USAGE: &str = "usage: spl --dialect spl4 check ENTRY.s4\n       spl --dialect spl4 deps ENTRY.s4\n       spl --dialect spl4 expand ENTRY.s4 [-o OUT.rs]\n       spl --dialect spl4 compile ENTRY.s4 [-o OUT.exe]\n       spl --dialect spl4 --help | --version\n";

const SPL5_USAGE: &str = "usage: spl --dialect spl5 check ENTRY.s5\n       spl --dialect spl5 deps ENTRY.s5\n       spl --dialect spl5 expand ENTRY.s5 [-o OUT.rs]\n       spl --dialect spl5 compile ENTRY.s5 [-o OUT.exe]\n       spl --dialect spl5 --help | --version\n";

const SPL6_USAGE: &str = "usage: spl --dialect spl6 check ENTRY.s6\n       spl --dialect spl6 deps ENTRY.s6\n       spl --dialect spl6 expand ENTRY.s6 [-o OUT.rs]\n       spl --dialect spl6 compile ENTRY.s6 [-o OUT.exe]\n       spl --dialect spl6 --help | --version\n";

const SPL7_USAGE: &str = "usage: spl --dialect spl7 check ENTRY.s7\n       spl --dialect spl7 deps ENTRY.s7\n       spl --dialect spl7 expand ENTRY.s7 [-o OUT.rs]\n       spl --dialect spl7 compile ENTRY.s7 [-o OUT.exe]\n       spl --dialect spl7 --help | --version\n";

const SPL8_USAGE: &str = "usage: spl --dialect spl8 check ENTRY.s8\n       spl --dialect spl8 deps ENTRY.s8\n       spl --dialect spl8 expand ENTRY.s8 [-o OUT.rs]\n       spl --dialect spl8 compile ENTRY.s8 [-o OUT.exe]\n       spl --dialect spl8 --help | --version\n";

const SPL9_USAGE: &str = "usage: spl --dialect spl9 check ENTRY.s9\n       spl --dialect spl9 deps ENTRY.s9\n       spl --dialect spl9 expand ENTRY.s9 [-o OUT.rs]\n       spl --dialect spl9 compile ENTRY.s9 [-o OUT.exe]\n       spl --dialect spl9 --help | --version\n";

const SPL10_USAGE: &str = "usage: spl --dialect spl10 check ENTRY.s10\n       spl --dialect spl10 deps ENTRY.s10\n       spl --dialect spl10 expand ENTRY.s10 [-o OUT.rs]\n       spl --dialect spl10 compile ENTRY.s10 [-o OUT.exe]\n       spl --dialect spl10 --help | --version\n";

const SPL11_USAGE: &str = "usage: spl --dialect spl11 check ENTRY.s11\n       spl --dialect spl11 deps ENTRY.s11\n       spl --dialect spl11 expand ENTRY.s11 [-o OUT.rs]\n       spl --dialect spl11 compile ENTRY.s11 [-o OUT.exe]\n       spl --dialect spl11 --help | --version\n";

const SPL14_USAGE:&str="usage: spl --dialect spl14 check|deps|expand|compile ENTRY.s14 [-o OUT.exe|OUT.rs]\n       spl --dialect spl14 --version | --help\n";

const SPL15_USAGE:&str="usage: spl --dialect spl15 check|deps|expand|compile ENTRY.s15 [-o OUT.exe|OUT.rs]\n       spl --dialect spl15 --version | --help\n";

const SPL16_USAGE:&str="usage: spl --dialect spl16 check|deps|expand|compile ENTRY.s16 [-o OUT.exe|OUT.rs]\n       spl --dialect spl16 --version | --help\n";

const SPL17_USAGE:&str="usage: spl --dialect spl17 check|deps|expand|compile ENTRY.s17 [-o OUT.exe|OUT.rs]\n       spl --dialect spl17 --version | --help\n";

const SPL18_USAGE:&str="usage: spl --dialect spl18 check|deps|expand|compile ENTRY.s18 [-o OUT.exe|OUT.rs]\n       spl --dialect spl18 --version | --help\n";

const SPL19_USAGE:&str="usage: spl --dialect spl19 check|deps|expand|compile ENTRY.s19 [-o OUT.exe|OUT.rs]\n       spl --dialect spl19 --version | --help\n";

const SPL20_USAGE:&str="usage: spl --dialect spl20 check|deps|expand|compile ENTRY.s20 [-o OUT.exe|OUT.rs]\n       spl --dialect spl20 --version | --help\n";

const SPL21_USAGE:&str="usage: spl --dialect spl21 check|deps|expand|compile ENTRY.s21 [-o OUT.exe|OUT.rs]\n       spl --dialect spl21 --version | --help\n";

const SPL23_USAGE:&str="usage: spl [--ai-view] [--refine] --dialect spl23 [--limit data|list|loop|depth=N]... check|deps|expand|compile ENTRY.s23 [-o OUT.exe|OUT.rs]\n       spl [--refine] --dialect spl23 map ENTRY.s23\n       spl --dialect spl23 --version | --help\n";

const SPL22_USAGE:&str="usage: spl [--refine] --dialect spl22 check|deps|expand|compile ENTRY.s22 [-o OUT.exe|OUT.rs]\n       spl --dialect spl22 --version | --help\n";

fn run_spl2(args: &[&str]) -> Result<String, Failure> {run_project(args,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false,false)}
fn run_project(args:&[&str],records_enabled:bool,adt_enabled:bool,text_enabled:bool,vec_enabled:bool,control_enabled:bool,optimized_enabled:bool,scoped_enabled:bool,borrowed_enabled:bool,host_enabled:bool,native_text_enabled:bool,vector_payload_enabled:bool,text_fields_enabled:bool,fused_count_enabled:bool,borrowed_calls_enabled:bool,float_enabled:bool,float_vec_enabled:bool,compact_enabled:bool,refined:bool,dict_enabled:bool,spl23:bool)->Result<String,Failure>{
    use crate::{spl1d_check, spl1d_emit, spl2_project};
    let (usage,dialect,version)=if spl23{(SPL23_USAGE,"spl23","spl23 let bindings")}else if dict_enabled{(SPL22_USAGE,"spl22","spl22 bounded ordered dictionaries")}else if compact_enabled{(SPL21_USAGE,"spl21","spl21 compact structural prototype")}else if float_vec_enabled{(SPL20_USAGE,"spl20","spl20 finite f64 vectors")}else if float_enabled{(SPL19_USAGE,"spl19","spl19 finite checked f64")}else if borrowed_calls_enabled{(SPL18_USAGE,"spl18","spl18 borrowed text calls")}else if fused_count_enabled{(SPL17_USAGE,"spl17","spl17 fused split count")}else if text_fields_enabled{(SPL16_USAGE,"spl16","spl16 text record fields")}else if vector_payload_enabled{(SPL15_USAGE,"spl15","spl15 recoverable vectors")}else if native_text_enabled{(SPL14_USAGE,"spl14","spl14 native text")}else if host_enabled{(SPL11_USAGE,"spl11","spl11 explicit host transform")}else if borrowed_enabled{(SPL10_USAGE,"spl10","spl10 borrowed iteration")}else if scoped_enabled{(SPL9_USAGE,"spl9","spl9 lexical scopes")}else if optimized_enabled{(SPL8_USAGE,"spl8","spl8 state ownership optimization")}else if control_enabled{(SPL7_USAGE,"spl7","spl7 bounded control")}else if vec_enabled{(SPL6_USAGE,"spl6","spl6 flat vectors")}else if text_enabled{(SPL5_USAGE,"spl5","spl5 UTF-8 text")}else if adt_enabled{(SPL4_USAGE,"spl4","spl4 structured errors")}else if records_enabled{(SPL3_USAGE,"spl3","spl3 records")}else{(SPL2_USAGE,"spl2","spl2 modules")};
    // SPL23: `--limit NAME=VALUE` before the command raises a cap (src/spl23_limits.rs).
    let mut limits=crate::spl23_limits::Limits::default();
    let mut args=args;
    while let ["--limit",setting,rest @ ..]=args{
        if !spl23{return Err(Failure::Refused(format!("--limit requires --dialect spl23\n{usage}")))}
        limits.set(setting).map_err(Failure::Refused)?;
        args=rest;
    }
    let (command, file, out)=match args {
        ["--help"]=>return Ok(usage.to_owned()),
        ["--version"]=>return Ok(if refined{format!("spl {} ({version}; refinement A+C+B)\n",env!("CARGO_PKG_VERSION"))}else{format!("spl {} ({version})\n",env!("CARGO_PKG_VERSION"))}),
        [command @ ("check"|"deps"|"expand"|"compile"), file]=>(*command,*file,None),
        ["map", file] if dict_enabled||refined=>("map",*file,None),
        [command @ ("expand"|"compile"), file,"-o",out]=>(*command,*file,Some(*out)),
        _=>return Err(Failure::Refused(format!("bad usage\n{usage}"))),
    };
    let root=Root::current().map_err(Failure::Failed)?;
    let shown=|e:spl2_project::ProjectError|Failure::Rejected(if spl23{e.show().replacen("spl2:","spl23:",1)}else if dict_enabled{e.show().replacen("spl2:","spl22:",1)}else if compact_enabled{e.show().replacen("spl2:","spl21:",1)}else if float_vec_enabled{e.show().replacen("spl2:","spl20:",1)}else if float_enabled{e.show().replacen("spl2:","spl19:",1)}else if borrowed_calls_enabled{e.show().replacen("spl2:","spl18:",1)}else if fused_count_enabled{e.show().replacen("spl2:","spl17:",1)}else if text_fields_enabled{e.show().replacen("spl2:","spl16:",1)}else if vector_payload_enabled{e.show().replacen("spl2:","spl15:",1)}else if native_text_enabled{e.show().replacen("spl2:","spl14:",1)}else if host_enabled{e.show().replacen("spl2:","spl11:",1)}else if borrowed_enabled{e.show().replacen("spl2:","spl10:",1)}else if scoped_enabled{e.show().replacen("spl2:","spl9:",1)}else if optimized_enabled{e.show().replacen("spl2:","spl8:",1)}else if control_enabled{e.show().replacen("spl2:","spl7:",1)}else if vec_enabled{e.show().replacen("spl2:","spl6:",1)}else if text_enabled{e.show().replacen("spl2:","spl5:",1)}else if adt_enabled{e.show().replacen("spl2:","spl4:",1)}else if records_enabled{e.show().replacen("spl2:","spl3:",1)}else{e.show()});
    let mut project=if float_vec_enabled{load_current(&root,file,dialect)}else if float_enabled{spl2_project::load_float(&root,file)}else if borrowed_calls_enabled{spl2_project::load_borrowed_calls(&root,file)}else if fused_count_enabled{spl2_project::load_fused_count(&root,file)}else if text_fields_enabled{spl2_project::load_text_fields(&root,file)}else if vector_payload_enabled{spl2_project::load_vector_payload(&root,file)}else if native_text_enabled{spl2_project::load_native_text(&root,file)}else if host_enabled{spl2_project::load_host(&root,file)}else if borrowed_enabled{spl2_project::load_borrowed(&root,file)}else if scoped_enabled{spl2_project::load_scoped(&root,file)}else if optimized_enabled{spl2_project::load_optimized(&root,file)}else if control_enabled{spl2_project::load_control(&root,file)}else if vec_enabled{spl2_project::load_vec(&root,file)}else if text_enabled{spl2_project::load_text(&root,file)}else if adt_enabled{spl2_project::load_adt(&root,file)}else if records_enabled{spl2_project::load_records(&root,file)}else{spl2_project::load(&root,file)}.map_err(shown)?;
    if command=="deps" {
        return Ok(project.source_map.iter().map(|(_,file)|format!("{file}\n")).collect());
    }
    let mut checked=if float_vec_enabled{check_current(&mut project,dialect)}else if float_enabled{spl1d_check::check_with_project_float(&project.ast,&project.signatures,&project.record_ops,&project.records,&project.adt_ops,&project.text_ops,&project.vec_ops,&project.control_ops,&project.float_ops)}else if text_fields_enabled{spl1d_check::check_with_project_text_fields(&project.ast,&project.signatures,&project.record_ops,&project.records,&project.adt_ops,&project.text_ops,&project.vec_ops,&project.control_ops)}else if vector_payload_enabled{spl1d_check::check_with_project_vector_payload(&project.ast,&project.signatures,&project.record_ops,&project.records,&project.adt_ops,&project.text_ops,&project.vec_ops,&project.control_ops)}else if host_enabled{spl1d_check::check_with_project_host(&project.ast,&project.signatures,&project.record_ops,&project.records,&project.adt_ops,&project.text_ops,&project.vec_ops,&project.control_ops)}else if control_enabled{spl1d_check::check_with_project_control(&project.ast,&project.signatures,&project.record_ops,&project.records,&project.adt_ops,&project.text_ops,&project.vec_ops,&project.control_ops)}else if vec_enabled{spl1d_check::check_with_project_vec(&project.ast,&project.signatures,&project.record_ops,&project.records,&project.adt_ops,&project.text_ops,&project.vec_ops)}else if text_enabled{spl1d_check::check_with_project_text(&project.ast,&project.signatures,&project.record_ops,&project.records,&project.adt_ops,&project.text_ops)}else if adt_enabled{spl1d_check::check_with_project_adt(&project.ast,&project.signatures,&project.record_ops,&project.records,&project.adt_ops)}else if records_enabled{spl1d_check::check_with_project(&project.ast,&project.signatures,&project.record_ops,&project.records)}else{spl1d_check::check_with_signatures(&project.ast,&project.signatures)}
        .map_err(|e|shown(project.diagnostic(e)))?;
    if command=="check" {
        // SPL23: name each loop step that copies its whole state (benchmark 3, 1).
        let line=format!("{}\n",project.signature_line(&checked));
        if checked.spl23{
            let probe=&mut checked;
            for f in &mut probe.funcs{
                crate::spl8_opt::inline_field_lets(&mut f.body);
                let mut next=crate::spl8_opt::max_local(&f.body).max(f.params.iter().map(|p|p.id).max().unwrap_or(0))+1;
                crate::spl8_opt::hoist_lens(&mut f.body,&mut next);
            }
            let _=spl1d_emit::take_copy_notes();
            let _=spl1d_emit::emit_project_moves(probe,&project.source_map);
            for note in spl1d_emit::take_copy_notes(){
                if crate::json_errors::enabled(){eprintln!("{}",crate::json_errors::line(&format!("spl23: warning: {note}"),"warning"))}else{eprintln!("spl23: warning: {note}")}
            }
        }
        return Ok(line)
    }
    if command=="map" { return Ok(crate::ai_view::schema_map(&checked,&project.display_names,&project.param_names,&project.source_map,&project.root_name)) }
    if command=="compile" && !checked.runs(){
        return Err(Failure::Rejected(format!("{dialect}: {file}:1:1: {}",if spl23{"compile requires root main, or init, view and update, or init, ask and reply"}else if host_enabled{"compile requires root main"}else{"compile requires zero-argument root main"})))
    }
    checked.allows=project.allows.clone();checked.identity=project.identity;
    if checked.spl23{for f in &mut checked.funcs{
        crate::spl8_opt::inline_field_lets(&mut f.body);
        let mut next=crate::spl8_opt::max_local(&f.body).max(f.params.iter().map(|p|p.id).max().unwrap_or(0))+1;
        crate::spl8_opt::hoist_lens(&mut f.body,&mut next);
    }}
    let rust=if dict_enabled||refined{spl1d_emit::emit_project_moves(&checked,&project.source_map)}else if borrowed_calls_enabled{spl1d_emit::emit_project_borrowed_calls(&checked,&project.source_map)}else if fused_count_enabled{spl1d_emit::emit_project_fused_count(&checked,&project.source_map)}else if host_enabled{spl1d_emit::emit_project_host(&checked,&project.source_map)}else if borrowed_enabled{spl1d_emit::emit_project_borrowed(&checked,&project.source_map)}else if optimized_enabled{spl1d_emit::emit_project_optimized(&checked,&project.source_map)}else{spl1d_emit::emit_project(&checked,&project.source_map)};
    let rust=if crate::ai_view::enabled()&&(dict_enabled||refined){crate::ai_view::instrument(&rust,&checked,&project.display_names,&project.param_names)}else{rust};
    let rust=if spl23{limits.apply(rust)}else{rust};
    let extension=if command=="expand"{"rs"}else{"exe"};
    let output=|out:&str|root.output(out,extension).map_err(Failure::Refused);
    let chosen=out.map(output).transpose()?;
    match (command,chosen){
        ("expand",None)=>Ok(rust),
        ("expand",Some(out))=>write(&out,|temp|{
            let path=temp.path().join("program.rs");
            fs::write(&path,&rust).map_err(|e|format!("cannot write: {e}"))?;Ok(path)
        }),
        (_,chosen)=>{
            let out=match chosen{Some(out)=>out,None=>output(&format!("build/{}.exe",project.root_name))?};
            write(&out,|temp|if spl23{rustc::compile_cached(&rust,temp)}else{rustc::compile(&rust,temp)})
        }
    }
}


fn load_current(root:&Root,file:&str,dialect:&str)->Result<spl2_project::Project,spl2_project::ProjectError>{
    match dialect{
        "spl20"=>spl2_project::load_float_vec(root,file),
        "spl21"=>spl2_project::load_compact(root,file),
        "spl22"=>spl2_project::load_dict(root,file),
        "spl23"=>spl2_project::load_spl23(root,file),
        _=>unreachable!("current dialect"),
    }
}

fn check_current(project:&mut spl2_project::Project,dialect:&str)->Result<spl1d_check::CheckedModule,crate::spl1d_parse::Diagnostic>{
    let check_dict=|p:&spl2_project::Project|spl1d_check::check_with_project_dict(
        &p.ast,&p.signatures,&p.record_ops,&p.records,&p.adt_ops,&p.text_ops,
        &p.vec_ops,&p.control_ops,&p.float_ops,&p.dict_ops);
    if dialect=="spl23"{
        // Generic functions: give a call that uses a function at a second type
        // its own copy, then check again. On failure report the first error.
        project.expand_fn_args()?;
        let mut first=None;let mut reordered=false;
        for copies in 1..=MAX_GENERIC_COPIES+1{
            match check_dict(project){
                Ok(_)=>{first=None;break}
                Err(e)=>{
                    let at=e.span;
                    if first.is_none(){first=Some(e)}
                    if copies>MAX_GENERIC_COPIES{break}
                    if !project.specialize(at,copies){
                        // A clash found at a definition: settle callees first once, then retry.
                        if reordered{break}
                        reordered=true;project.callees_first();
                    }
                }
            }
        }
        if let Some(e)=first{return Err(e)}
        project.settle_copies();
    }
    if matches!(dialect,"spl22"|"spl23"){
        check_dict(project)
    }else{
        spl1d_check::check_with_project_float_vec(&project.ast,&project.signatures,
            &project.record_ops,&project.records,&project.adt_ops,&project.text_ops,
            &project.vec_ops,&project.control_ops,&project.float_ops)
    }
}

pub(crate) fn read_manifest(root:&Root,manifest_file:&str)->Result<crate::spl12_manifest::Manifest,Failure>{
    use crate::spl12_manifest;
    if !manifest_file.ends_with(".project") {return Err(Failure::Refused("manifest must end in .project".into()));}
    let path=root.fixture(manifest_file).map_err(Failure::Refused)?;
    let mut bytes=Vec::new();
    File::open(path).and_then(|f|f.take(65537).read_to_end(&mut bytes)).map_err(|e|Failure::Failed(format!("cannot read manifest: {e}")))?;
    let source=std::str::from_utf8(&bytes).map_err(|_|Failure::Rejected(format!("{manifest_file}:1: invalid UTF-8")))?;
    spl12_manifest::parse(source).map_err(|e|Failure::Rejected(format!("{manifest_file}:{}: {}",e.line,e.message)))
}

fn interpreted_entry(root:&Root,file:&str)->Result<(spl2_project::Project,spl1d_check::CheckedModule),Failure>{
    let dialect=match Path::new(file).extension().and_then(|x|x.to_str()){
        Some("s20")=>"spl20",Some("s21")=>"spl21",Some("s22")=>"spl22",Some("s23")=>"spl23",
        _=>return Err(Failure::Refused("interpreter requires a .s20, .s21, .s22 or .s23 entry".into())),
    };
    let shown=|e:spl2_project::ProjectError|Failure::Rejected(e.show().replacen("spl2:",&format!("{dialect}:"),1));
    let mut project=load_current(root,file,dialect).map_err(shown)?;
    let mut checked=check_current(&mut project,dialect).map_err(|e|shown(project.diagnostic(e)))?;
    checked.allows=project.allows.clone();checked.identity=project.identity;
    if !checked.runs(){
        return Err(Failure::Rejected(format!("{dialect}: {file}:1:1: run requires root main{}",if dialect=="spl23"{", or init, view and update, or init, ask and reply"}else{""})))
    }
    Ok((project,checked))
}

fn interpret(args:impl Iterator<Item=OsString>)->Result<String,Failure>{
    let root=Root::current().map_err(Failure::Failed)?;
    crate::spm::check_before_build().map_err(Failure::Rejected)?;
    let mut args=args.peekable();
    // `spl run --sir`: the same program through SPL's own intermediate language.
    let sir=args.next_if(|a|a=="--sir").is_some();
    let mut limits=crate::spl23_limits::Limits::default();
    let mut set=Vec::new();
    while args.next_if(|a|a=="--limit").is_some(){
        set.push(args.next().and_then(|a|a.into_string().ok()).ok_or_else(||Failure::Refused("--limit requires NAME=VALUE".into()))?);
    }
    let file=if args.peek().is_some_and(|s|!s.as_encoded_bytes().starts_with(b"-")){
        args.next().unwrap().into_string().map_err(|_|Failure::Refused("entry must be Unicode".into()))?
    }else{
        let manifest=read_manifest(&root,"spl.project")?;
        set.splice(0..0,manifest.limits);
        manifest.entry
    };
    if !set.is_empty()&&!file.ends_with(".s23"){return Err(Failure::Refused("--limit requires dialect spl23".into()))}
    if !file.ends_with(".s23"){limits=crate::spl23_limits::Limits::before_spl23()}
    for l in &set{limits.set(l).map_err(Failure::Refused)?}
    let (project,checked)=interpreted_entry(&root,&file)?;
    let extra=crate::interp::extra_stack(&checked,limits);
    let args:Vec<OsString>=args.collect();
    if sir{
        if !checked.spl23||!checked.has_main(){return Err(Failure::Refused("--sir runs an SPL23 program with main".into()))}
        let module=crate::sir::build(&checked).map_err(|e|Failure::Rejected(format!("spl23: {file}: {e}")))?;
        let sir_limits=crate::sir::eval::Limits{list:limits.list as usize,depth:limits.depth as u64};
        let thread=std::thread::Builder::new().stack_size(STACK_BYTES+extra*4)
            .spawn(move||crate::sir::run_main(&module,&project.source_map,sir_limits,args.into_iter()));
        return match thread.map(|t|t.join()){
            Ok(Ok(()))=>Ok(String::new()),
            Ok(Err(_))=>Err(Failure::Failed("internal error".into())),
            Err(e)=>Err(Failure::Failed(format!("cannot start a thread: {e}"))),
        }
    }
    let program=move||match checked.window(){
        Some(functions)=>crate::interp::run_window(checked,project.source_map,functions,limits,args),
        None if checked.job().is_some()=>crate::interp::run_job(&checked,&project.source_map,checked.job().unwrap(),limits,args),
        None=>crate::interp::run(&checked,&project.source_map,limits,args.into_iter()),
    };
    if extra==0{program();return Ok(String::new())}
    // Recursion: the depth limit must be reached before the end of the stack.
    let thread=std::thread::Builder::new().stack_size(STACK_BYTES+extra).spawn(program);
    match thread.map(|t|t.join()){
        Ok(Ok(()))=>Ok(String::new()),
        Ok(Err(_))=>Err(Failure::Failed("internal error".into())),
        Err(e)=>Err(Failure::Failed(format!("cannot start a thread: {e}"))),
    }
}

const PROJECT_TOOL_USAGE:&str="usage: spl project check|deps|build|test [MANIFEST.project]\n       spl project test --interpret [MANIFEST.project]\n       spl project test --backends | --backend rust|native|sir [MANIFEST.project]\n       spl project --help | --version\n";
fn run_project_tool(args:&[&str],refined:bool)->Result<String,Failure>{
    use crate::spl12_runner;
    let (command,manifest_file)=match args{
        ["--help"]=>return Ok(PROJECT_TOOL_USAGE.into()),
        ["--version"]=>return Ok("SPL project tool 1 (spl11/spl14/spl15/spl16/spl17/spl18/spl19/spl20/spl21/spl22/spl23)\n".into()),
        ["test","--interpret"]=>("interpret","spl.project"),
        ["test","--interpret",m]=>("interpret",*m),
        ["test","--backends"]=>("backends","spl.project"),
        ["test","--backends",m]=>("backends",*m),
        ["test","--backend",b@("rust"|"native"|"sir")]=>(match *b{"rust"=>"test-rust","native"=>"test-native",_=>"test-sir"},"spl.project"),
        ["test","--backend",b@("rust"|"native"|"sir"),m]=>(match *b{"rust"=>"test-rust","native"=>"test-native",_=>"test-sir"},*m),
        [c@("check"|"deps"|"build"|"test")] => (*c,"spl.project"),
        [c@("check"|"deps"|"build"|"test"),m] => (*c,*m),
        _=>return Err(Failure::Refused(PROJECT_TOOL_USAGE.into())),
    };
    let root=Root::current().map_err(Failure::Failed)?;
    let manifest=read_manifest(&root,manifest_file)?;
    // A changed package in pkg/ stops the work (docs/SPM_SECURITY.md).
    if command!="deps"{crate::spm::check_before_build().map_err(Failure::Rejected)?}
    if refined&&!matches!(manifest.dialect.as_str(),"spl20"|"spl21"|"spl22"|"spl23"){return Err(Failure::Refused("--refine project requires dialect spl20, spl21, spl22 or spl23".into()));}
    root.fixture(&manifest.entry).map_err(Failure::Refused)?;
    // The generated build area must never double as test inputs/expected fixtures.
    for case in &manifest.cases {
        for p in case.input.iter().chain(std::iter::once(&case.stdout)).chain(case.stderr.iter()){
            if p.split('/').next().is_some_and(|x|x.eq_ignore_ascii_case("build")){
                return Err(Failure::Refused("test fixtures cannot reside in the generated build area".into()));
            }
        }
    }
    let invoke=|words:Vec<&str>|{let mut args=Vec::new();if refined{args.push(OsString::from("--refine"));}
        // `--limit` goes right after `--dialect spl23`, before the command.
        let mut words=words.into_iter();
        for w in words.by_ref().take(2){args.push(OsString::from(w));}
        for l in &manifest.limits{args.push(OsString::from("--limit"));args.push(OsString::from(l));}
        args.extend(words.map(OsString::from));run(args)};
    let mut data_limit=crate::spl23_limits::Limits::default();
    for l in &manifest.limits{data_limit.set(l).map_err(Failure::Refused)?;}
    // Validate confined fixture paths and sizes before any build. Check/deps also
    // validate manifest declarations rather than merely the source entry.
    let prepared=spl12_runner::prepare_cases_limited(&root,&manifest.cases,data_limit.data as usize).map_err(Failure::Refused)?;
    let output_path=root.output(&manifest.output,"exe").map_err(Failure::Refused)?;
    drop(output_path);
    match command{
        "check"|"deps"=>invoke(vec!["--dialect",&manifest.dialect,command,&manifest.entry]),
        "build"=>{
            // Unlike legacy direct compile, this project command never replaces an
            // existing target. Trusted-root policy; not concurrent race proof.
            match fs::symlink_metadata(&manifest.output){
                Ok(_)=>return Err(Failure::Refused("project output already exists; choose a fresh output name".into())),
                Err(e) if e.kind()==io::ErrorKind::NotFound=>{},
                Err(e)=>return Err(Failure::Failed(format!("cannot inspect project output: {e}"))),
            }
            if manifest.backend=="native"{return native_build(&root,&manifest,&manifest.output)}
            invoke(vec!["--dialect",&manifest.dialect,"compile",&manifest.entry,"-o",&manifest.output])
        },
        // The program on SIR, the reference both backends must agree with.
        "test-sir"=>{
            if manifest.cases.is_empty(){return Err(Failure::Refused("project test requires at least one case".into()));}
            if manifest.dialect!="spl23"{return Err(Failure::Refused("backend native requires dialect spl23".into()))}
            let (_,checked)=interpreted_entry(&root,&manifest.entry)?;
            crate::sir::build(&checked).map_err(|e|Failure::Rejected(format!("spl23: {}: {e}",manifest.entry)))?;
            let mut words=vec!["--sir".to_owned()];words.extend(manifest.limits.iter().flat_map(|l|["--limit".to_owned(),l.clone()]));
            spl12_runner::interpret_with(&manifest.entry,&words,&prepared).map_err(Failure::Failed)
        }
        "test" if manifest.backend=="native"=>run_project_tool(&[&["test","--backend","native"],&args[1..]].concat(),refined),
        "backends"=>{
            if manifest.cases.is_empty(){return Err(Failure::Refused("project test requires at least one case".into()));}
            if manifest.dialect!="spl23"{return Err(Failure::Refused("--backends requires dialect spl23".into()))}
            // The Rust backend: the same build and run as `project test`.
            let rust=run_project_tool(&[&["test","--backend","rust"],&args[2..]].concat(),refined);
            let (rust_ok,rust_report)=match rust{Ok(r)=>(true,r),Err(Failure::Rejected(r)|Failure::Failed(r)|Failure::Refused(r)|Failure::Format(r,_))=>(false,r)};
            // The native backend, then SIR, the reference it is built from.
            let other=|b:&str|match run_project_tool(&[&["test","--backend",b],&args[2..]].concat(),refined){
                Ok(r)=>(true,r),
                // A program SIR cannot express yet is reported, not failed.
                Err(Failure::Rejected(r)) if r.contains("SIR does not support")=>(true,format!("not run: {}\n",r.split(": ").last().unwrap_or(&r))),
                Err(Failure::Failed(r)) if r.contains(crate::native::X64_ONLY)=>(true,format!("not run: {}\n",crate::native::X64_ONLY)),
                Err(Failure::Rejected(r)|Failure::Failed(r)|Failure::Refused(r)|Failure::Format(r,_))=>(false,r),
            };
            let ((native_ok,native_report),(sir_ok,sir_report))=(other("native"),other("sir"));
            let end=|r:&str|if r.ends_with('\n'){""}else{"\n"};
            let report=format!("backend rust:\n{rust_report}{}backend native:\n{native_report}{}SIR reference:\n{sir_report}",end(&rust_report),end(&native_report));
            if rust_ok&&native_ok&&sir_ok{Ok(report)}else{Err(Failure::Failed(report.trim_end().to_owned()))}
        },
        "test"|"test-rust"|"test-native"|"interpret"=>{
            if manifest.cases.is_empty(){return Err(Failure::Refused("project test requires at least one case".into()));}
            if command=="interpret"{
                interpreted_entry(&root,&manifest.entry)?;
                return spl12_runner::interpret_cases(&manifest.entry,&manifest.limits,&prepared).map_err(Failure::Failed);
            }
            // Reserve a fresh compiler-owned name, never overwrite the declared
            // application executable or another existing file. RAII disposes
            // only our generated test artifact, not a caller-supplied path.
            fs::create_dir("build").or_else(|e| if e.kind()==io::ErrorKind::AlreadyExists{Ok(())}else{Err(e)})
                .map_err(|e|Failure::Failed(format!("cannot create build: {e}")))?;
            let mut serial=0u32;
            let temp=loop{
                let path=format!("build/spl-test-{}-{serial}.exe",std::process::id());
                match fs::OpenOptions::new().write(true).create_new(true).open(&path){
                    Ok(file)=>{drop(file);break ProjectTestExe(path);}
                    Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>{serial=serial.checked_add(1).ok_or_else(||Failure::Failed("no test output name".into()))?;},
                    Err(e)=>return Err(Failure::Failed(format!("cannot reserve test output: {e}"))),
                }
            };
            spl12_runner::preflight_cases(&root,&temp.0,&prepared).map_err(Failure::Refused)?;
            if command=="test-native"{native_build(&root,&manifest,&temp.0)?;}
            else{invoke(vec!["--dialect",&manifest.dialect,"compile",&manifest.entry,"-o",&temp.0])?;}
            let report=spl12_runner::run_cases(&root,&temp.0,&prepared).map_err(Failure::Failed)?;
            Ok(report)
        },
        _=>unreachable!(),
    }
}

/// `backend native`: verified SIR to SPL's own machine code, linked with the built-in runtime.
fn native_build(root:&Root,manifest:&crate::spl12_manifest::Manifest,out:&str)->Result<String,Failure>{
    if manifest.dialect!="spl23"{return Err(Failure::Refused("backend native requires dialect spl23".into()))}
    let (project,checked)=interpreted_entry(root,&manifest.entry)?;
    let sir=crate::sir::build(&checked).map_err(|e|Failure::Rejected(format!("spl23: {}: {e}",manifest.entry)))?;
    let mut limits=crate::spl23_limits::Limits::default();
    for l in &manifest.limits{limits.set(l).map_err(Failure::Refused)?;}
    let output=root.output(out,"exe").map_err(Failure::Refused)?;
    write(&output,|temp|crate::native::compile(&sir,&project.source_map,limits,temp))
}

struct ProjectTestExe(String);
impl Drop for ProjectTestExe {fn drop(&mut self){let _=fs::remove_file(&self.0);}}

const MEM_USAGE:&str="usage: spl mem ask PROGRAM.exe --fn MODULE.NAME [--limit N] [-- PROGRAM ARGUMENTS...]\n       (PROGRAM.exe must be built with spl --ai-view)\n";
/// `spl mem ask`: runs a program built with `--ai-view` and shows the first
/// calls of one function with their arguments and results, then how the run
/// ended. SPL runs are deterministic, so asking again gives the same answer.
fn run_mem(args:&[&str])->Result<String,Failure>{
    let (exe,rest)=match args{
        ["--help"]=>return Ok(MEM_USAGE.into()),
        ["ask",exe,rest @ ..]=>(*exe,rest),
        _=>return Err(Failure::Refused(MEM_USAGE.into())),
    };
    let (mut watch,mut limit,mut program)=(None,5usize,Vec::new());
    let mut i=0;
    while i<rest.len(){
        match rest[i]{
            "--fn" if i+1<rest.len()=>{watch=Some(rest[i+1]);i+=2}
            "--limit" if i+1<rest.len()=>{limit=rest[i+1].parse().ok().filter(|n|(1..=1000).contains(n)).ok_or_else(||Failure::Refused("--limit must be 1 to 1000".into()))?;i+=2}
            "--"=>{program=rest[i+1..].to_vec();break}
            _=>return Err(Failure::Refused(MEM_USAGE.into())),
        }
    }
    let watch=watch.ok_or_else(||Failure::Refused(MEM_USAGE.into()))?;
    let root=Root::current().map_err(Failure::Failed)?;
    let path=root.fixture(exe).map_err(Failure::Refused)?;
    let ran=std::process::Command::new(&path).args(&program).env("SPL_VIEW_WATCH",watch).env("SPL_VIEW_LIMIT",limit.to_string())
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).output()
        .map_err(|e|Failure::Failed(format!("cannot run {exe}: {e}")))?;
    let stderr=String::from_utf8_lossy(&ran.stderr);
    let mut out=String::new();let mut found=false;
    for line in stderr.lines(){
        if let Some(view)=line.strip_prefix("spl-view "){out.push_str(view);out.push('\n');found=true}
        else{out.push_str(line);out.push('\n')}
    }
    if !found{return Err(Failure::Rejected(format!("spl mem: {exe} printed no views; build it with spl --ai-view")))}
    out.push_str(&match ran.status.code(){Some(c)=>format!("exit {c}\n"),None=>"exit (stopped by a signal)\n".into()});
    Ok(out)
}
