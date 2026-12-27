//! Local SPL12 native test runner. The manifest contains only fixed fixture
//! paths and argv, never commands. The caller builds the checked SPL entry in
//! this project before invoking run_cases; no shell or arbitrary test scripts.
use crate::{paths::Root,spl12_manifest::Case};
use std::fs::{self,File};
use std::io::{self,Read};
use std::path::Path;
use std::process::{Child,Command,ExitStatus,Stdio};
use std::sync::atomic::{AtomicBool,AtomicUsize,Ordering};
use std::sync::mpsc::{self,Sender,TryRecvError};
use std::sync::OnceLock;
use std::thread::{self,JoinHandle};
use std::time::{Duration,Instant};

const INPUT_LIMIT:usize=1_048_576;
const STDOUT_LIMIT:usize=INPUT_LIMIT+1; // host content plus trailing LF
const STDERR_LIMIT:usize=INPUT_LIMIT;
const EXPECTED_TOTAL_LIMIT:usize=16*INPUT_LIMIT;
const CASE_LIMIT:usize=32;
const TEST_TIMEOUT:Duration=Duration::from_secs(30);
/// Cases are independent processes; a few at a time keep the machine usable.
const WORKERS:usize=4;

pub struct PreparedCase {
    name:String,
    input:Option<String>,
    args:Vec<String>,
    stdout:Vec<u8>,
    stderr:Vec<u8>,
    exit:u8,
}

/// Validate every path, input and byte expectation before any build or run.
/// Only expected bytes are retained, bounded across the entire manifest. The
/// host also independently revalidates and caps any input when executing.
pub fn prepare_cases(root:&Root,cases:&[Case])->Result<Vec<PreparedCase>,String>{prepare_cases_limited(root,cases,INPUT_LIMIT)}
/// Like [`prepare_cases`], with the project's data limit (SPL23 `limit data`).
pub fn prepare_cases_limited(root:&Root,cases:&[Case],data:usize)->Result<Vec<PreparedCase>,String>{
    if cases.len()>CASE_LIMIT{return Err("too many test cases (limit 32)".into())}
    let mut prepared=Vec::with_capacity(cases.len());
    let mut expected_total=0usize;
    for c in cases{
        let error=|message:String|format!("case {}: {message}",c.name);
        validate_args(&c.args).map_err(error)?;
        if let Some(input)=&c.input{
            // Any bytes: SPL23 `main args bytes` reads raw input. Text programs
            // still reject invalid UTF-8 in the host when the case runs.
            fixture_bytes(root,input,data,"input").map_err(error)?;
        }
        let stdout=fixture_bytes(root,&c.stdout,data+1,"stdout").map_err(error)?;
        let stderr=match &c.stderr{
            Some(path)=>fixture_bytes(root,path,STDERR_LIMIT.max(data),"stderr").map_err(error)?,
            None=>Vec::new(),
        };
        expected_total=expected_total.checked_add(stdout.len()).and_then(|n|n.checked_add(stderr.len()))
            .filter(|n|*n<=EXPECTED_TOTAL_LIMIT.max(16*data))
            .ok_or_else(||error("aggregate expected output exceeds 16 MiB".into()))?;
        prepared.push(PreparedCase{name:c.name.clone(),input:c.input.clone(),args:c.args.clone(),stdout,stderr,exit:c.exit});
    }
    Ok(prepared)
}

fn validate_args(args:&[String])->Result<(),String>{
    if args.len()>64{return Err("too many arguments (limit 64)".into())}
    let mut bytes=0usize;
    for arg in args{
        if arg.contains('\0'){return Err("argument contains NUL".into())}
        if arg.len()>4096{return Err("argument exceeds 4096 UTF-8 bytes".into())}
        bytes+=arg.len(); // bounded by count and per-argument limits
        if bytes>65_536{return Err("arguments exceed 65536 UTF-8 bytes".into())}
    }
    Ok(())
}

fn fixture_bytes(root:&Root,path:&str,limit:usize,kind:&str)->Result<Vec<u8>,String>{
    let path=root.fixture(path).map_err(|e|format!("{kind} fixture: {e}"))?;
    let file=File::open(path).map_err(|e|format!("cannot open {kind} fixture: {}",e.kind()))?;
    let metadata=file.metadata().map_err(|e|format!("cannot inspect {kind} fixture: {}",e.kind()))?;
    if !metadata.is_file(){return Err(format!("{kind} fixture is not a regular file"))}
    match capped_read(file,limit){
        Ok(bytes)=>Ok(bytes),
        Err(CaptureFault::Overflow)=>Err(format!("{kind} fixture exceeds {limit} bytes")),
        Err(CaptureFault::Read(kind_err))=>Err(format!("cannot read {kind} fixture: {kind_err}")),
    }
}

/// Rust's Windows Command serializer uses the Microsoft CRT quoting rules.
/// Measure the transport in UTF-16 code units, not UTF-8 bytes.
#[cfg(windows)]
fn windows_arg_units(arg:&str)->usize{
    let quoted=arg.is_empty()||arg.contains(' ')||arg.contains('\t');
    let mut n=if quoted{2}else{0};
    let mut slashes=0;
    for c in arg.chars(){
        if c=='\\'{slashes+=1;continue}
        if c=='"'{n+=2*slashes+2}else{n+=slashes+c.len_utf16()}
        slashes=0;
    }
    n+if quoted{2*slashes}else{slashes}
}

/// The test command has already reserved its own future executable path.
/// Fail before compiling if a case cannot fit the Windows command line.
pub fn preflight_cases(root:&Root,executable:&str,cases:&[PreparedCase])->Result<(),String>{
    #[cfg(windows)]{
        use std::os::windows::ffi::OsStrExt;
        const LIMIT:usize=32767;
        let path=root.confined(executable)?;
        let path=fs::canonicalize(path).map_err(|e|format!("cannot resolve reserved executable: {}",e.kind()))?;
        // The executable token is always quoted; include terminal NUL.
        let base=path.as_os_str().encode_wide().count()+3;
        for c in cases{
            let mut units=base+1+windows_arg_units("--");
            if let Some(input)=&c.input{units+=1+windows_arg_units("--input")+1+windows_arg_units(input);}
            units+=c.args.iter().map(|arg|1+windows_arg_units(arg)).sum::<usize>();
            if units>LIMIT{return Err(format!("case {}: Windows command line requires {units} UTF-16 units including NUL (limit {LIMIT})",c.name));}
        }
    }
    #[cfg(not(windows))]
    let _=(root,executable,cases);
    Ok(())
}

/// Run only the executable just compiled for this project. The manifest cannot
/// supply a different executable or shell. Expected output comparisons are
/// binary exact, and mismatches disclose sizes/offsets but not fixture content.
pub fn run_cases(root:&Root,executable:&str,cases:&[PreparedCase])->Result<String,String>{
    let path=root.confined(executable)?;
    let executable=fs::canonicalize(path).map_err(|e|format!("cannot resolve built executable: {}",e.kind()))?;
    run_all(&executable,&[],cases)
}

pub(crate) fn interpret_cases(entry:&str,limits:&[String],cases:&[PreparedCase])->Result<String,String>{
    let spl=std::env::current_exe().map_err(|e|format!("cannot resolve spl: {}",e.kind()))?;
    let mut words=vec!["run"];
    for l in limits{words.extend(["--limit",l])}
    words.push(entry);
    run_all(&spl,&words,cases)
}

/// Like [`interpret_cases`], with words such as `--sir` right after `run`.
pub(crate) fn interpret_with(entry:&str,words:&[String],cases:&[PreparedCase])->Result<String,String>{
    let spl=std::env::current_exe().map_err(|e|format!("cannot resolve spl: {}",e.kind()))?;
    let mut all=vec!["run"];
    all.extend(words.iter().map(String::as_str));
    all.push(entry);
    run_all(&spl,&all,cases)
}

fn run_all(executable:&Path,prefix:&[&str],cases:&[PreparedCase])->Result<String,String>{
    let cwd=std::env::current_dir().map_err(|e|format!("cannot resolve project directory: {}",e.kind()))?;
    let results:Vec<OnceLock<Result<Vec<String>,String>>>=cases.iter().map(|_|OnceLock::new()).collect();
    let next=AtomicUsize::new(0);
    let stop=AtomicBool::new(false);
    let workers=thread::available_parallelism().map_or(1,|n|n.get()).min(WORKERS).min(cases.len());
    let work=||while !stop.load(Ordering::Relaxed){
        let i=next.fetch_add(1,Ordering::Relaxed);
        let Some(case)=cases.get(i) else{break};
        let result=run_case(case,executable,prefix,&cwd);
        if result.is_err(){stop.store(true,Ordering::Relaxed)}
        let _=results[i].set(result);
    };
    thread::scope(|scope|{
        // This thread works too, so a helper that cannot start is no failure.
        for _ in 1..workers{let _=thread::Builder::new().spawn_scoped(scope,work);}
        work();
    });
    // Report in manifest order, up to the first case that could not be run.
    let mut report=String::new();
    let mut passed=0usize;
    for (c,result) in cases.iter().zip(results){
        match result.into_inner(){
            Some(Ok(diffs)) if diffs.is_empty()=>{
                report.push_str(&format!("PASS {}\n",c.name));
                passed+=1;
            }
            Some(Ok(diffs))=>report.push_str(&format!("FAIL {}: {}\n",c.name,diffs.join("; "))),
            Some(Err(e))=>return Err(format!("{report}ERROR {}: {e}",c.name)),
            // Cases are taken in order, so an earlier one has an error.
            None=>return Err(format!("{report}ERROR {}: not run",c.name)),
        }
    }
    report.push_str(&format!("{passed}/{} cases passed\n",cases.len()));
    if passed==cases.len(){Ok(report)}else{Err(report)}
}

/// What differs from the expected result.
fn run_case(c:&PreparedCase,executable:&Path,prefix:&[&str],cwd:&Path)->Result<Vec<String>,String>{
    let mut command=Command::new(executable);
    command.current_dir(cwd).args(prefix);
    if let Some(input)=&c.input{command.arg("--input").arg(input);}
    command.arg("--").args(&c.args);
    let captured=run_command(command,TEST_TIMEOUT,STDOUT_LIMIT.max(c.stdout.len()+1),STDERR_LIMIT.max(c.stderr.len()+1))?;
    let mut diffs=Vec::new();
    if captured.status.code()!=Some(i32::from(c.exit)){
        let actual=captured.status.code().map(|n|n.to_string()).unwrap_or_else(||"no exit code".into());
        diffs.push(format!("exit expected {}, actual {actual}",c.exit));
    }
    if let Some(diff)=difference("stdout",&c.stdout,&captured.stdout){diffs.push(diff)}
    if let Some(diff)=difference("stderr",&c.stderr,&captured.stderr){diffs.push(diff)}
    Ok(diffs)
}

fn difference(label:&str,expected:&[u8],actual:&[u8])->Option<String>{
    if expected==actual{return None}
    let first=expected.iter().zip(actual).position(|(a,b)|a!=b).unwrap_or(expected.len().min(actual.len()));
    Some(format!("{label} differs at byte {first} (expected {} bytes, actual {} bytes)",expected.len(),actual.len()))
}

#[derive(Debug)]
enum CaptureFault{Overflow,Read(io::ErrorKind)}
/// Read only up to the accepted size, then probe one byte to distinguish exact
/// boundary from overflow. Never retain an oversized buffer or partial result.
fn capped_read(mut reader:impl Read,limit:usize)->Result<Vec<u8>,CaptureFault>{
    let mut bytes=Vec::new();
    let mut chunk=[0u8;8192];
    loop{
        let want=(limit-bytes.len()).saturating_add(1).min(chunk.len());
        match reader.read(&mut chunk[..want]){
            Ok(0)=>return Ok(bytes),
            Ok(n)=>{
                if n>limit-bytes.len(){return Err(CaptureFault::Overflow)}
                bytes.extend_from_slice(&chunk[..n]);
            }
            Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
            Err(e)=>return Err(CaptureFault::Read(e.kind())),
        }
    }
}

#[derive(Clone,Copy)]
enum Stream{Out,Err}
impl Stream{
    fn label(self)->&'static str{match self{Self::Out=>"stdout",Self::Err=>"stderr"}}
}
type CaptureMessage=(Stream,Result<Vec<u8>,CaptureFault>);
fn reader_thread(pipe:impl Read+Send+'static,stream:Stream,limit:usize,sender:Sender<CaptureMessage>)->io::Result<JoinHandle<()>>{
    thread::Builder::new().name(format!("spl12-{}",stream.label())).spawn(move||{
        let result=capped_read(pipe,limit);
        let _=sender.send((stream,result));
    })
}
struct Captured{status:ExitStatus,stdout:Vec<u8>,stderr:Vec<u8>}

/// Kill/reap only this owned child. If kill raced with normal exit, an already
/// observed exit still counts as cleanup; report a real cleanup failure rather
/// than claiming success or blocking forever waiting for a live child.
fn stop_child(child:&mut Child)->Result<(),String>{
    if let Ok(Some(_))=child.try_wait(){return Ok(())}
    match child.kill(){
        Ok(())=>child.wait().map(|_|()).map_err(|e|format!("cannot reap child: {}",e.kind())),
        Err(e)=>match child.try_wait(){
            Ok(Some(_))=>Ok(()),
            _=>Err(format!("cannot stop child: {}",e.kind())),
        }
    }
}
fn abort_child(child:&mut Child,readers:Vec<JoinHandle<()>>,reason:String)->String{
    match stop_child(child){
        Ok(())=>{
            // SPL-generated code cannot spawn its own process or inherit the
            // pipe into descendants. With that scope, killing/reaping closes
            // the pipe endpoints and both bounded readers finish.
            for reader in readers{let _=reader.join();}
            format!("{reason}; child stopped and reaped")
        }
        Err(error)=>{
            // Do not join blocking pipe readers if the OS failed to terminate
            // our child. This is an explicit infrastructure failure.
            drop(readers);
            format!("{reason}; cleanup failed: {error}")
        }
    }
}
fn run_command(mut command:Command,timeout:Duration,out_limit:usize,err_limit:usize)->Result<Captured,String>{
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // The runner is not an interactive terminal; own generated tests should
    // not open a separate console window on Windows.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command,0x08000000);
    let started=Instant::now();
    let mut child=command.spawn().map_err(|e|format!("cannot launch generated executable: {}",e.kind()))?;
    let pipes=match (child.stdout.take(),child.stderr.take()){
        (Some(out),Some(err))=>(out,err),
        _=>return Err(abort_child(&mut child,Vec::new(),"cannot acquire child output pipes".into())),
    };
    let (sender,receiver)=mpsc::channel::<CaptureMessage>();
    let out=match reader_thread(pipes.0,Stream::Out,out_limit,sender.clone()){
        Ok(thread)=>thread,
        Err(e)=>return Err(abort_child(&mut child,Vec::new(),format!("cannot start stdout reader: {}",e.kind()))),
    };
    let err=match reader_thread(pipes.1,Stream::Err,err_limit,sender.clone()){
        Ok(thread)=>thread,
        Err(e)=>return Err(abort_child(&mut child,vec![out],format!("cannot start stderr reader: {}",e.kind()))),
    };
    drop(sender);
    let readers=vec![out,err];
    let mut stdout=None;
    let mut stderr=None;
    let mut status=None;
    let result='poll: loop{
        loop{
            match receiver.try_recv(){
                Ok((stream,Ok(bytes)))=>{
                    match stream{Stream::Out=>stdout=Some(bytes),Stream::Err=>stderr=Some(bytes)}
                }
                Ok((stream,Err(CaptureFault::Overflow)))=>{
                    let limit=match stream{Stream::Out=>out_limit,Stream::Err=>err_limit};
                    break 'poll Err(format!("{} exceeded {limit} bytes",stream.label()))
                }
                Ok((stream,Err(CaptureFault::Read(kind))))=>{
                    break 'poll Err(format!("cannot read child {}: {kind}",stream.label()))
                }
                Err(TryRecvError::Empty)=>break,
                Err(TryRecvError::Disconnected)=>{
                    if stdout.is_none()||stderr.is_none(){break 'poll Err("child output reader ended without a result".into())}
                    break
                }
            }
        }
        if status.is_none(){
            match child.try_wait(){
                Ok(s)=>status=s,
                Err(e)=>break Err(format!("cannot query child exit: {}",e.kind())),
            }
        }
        if status.is_some()&&stdout.is_some()&&stderr.is_some(){break Ok(())}
        let elapsed=started.elapsed();
        if elapsed>=timeout{break Err(format!("test timed out after {} ms",timeout.as_millis()))}
        thread::sleep(Duration::from_millis(5).min(timeout-elapsed));
    };
    if let Err(reason)=result{return Err(abort_child(&mut child,readers,reason))}
    for reader in readers{
        if reader.join().is_err(){return Err("child output reader panicked after capture".into())}
    }
    // try_wait has already observed/reaped the child; wait returns that status.
    let status=child.wait().map_err(|e|format!("cannot reap completed child: {}",e.kind()))?;
    Ok(Captured{status,stdout:stdout.expect("completed stdout"),stderr:stderr.expect("completed stderr")})
}

#[cfg(test)]
mod tests{
    use super::*;
    use std::io::Write;

    #[test]
    fn capture_is_binary_exact_and_enforces_limit(){
        let data=b"a\0b\r\n\xff";
        assert_eq!(capped_read(&data[..],data.len()).unwrap(),data);
        assert!(matches!(capped_read(&data[..],data.len()-1),Err(CaptureFault::Overflow)));
        assert!(matches!(capped_read(&data[..],0),Err(CaptureFault::Overflow)));
        assert_eq!(capped_read(&b""[..],0).unwrap(),b"");
    }

    #[test]
    fn mismatch_reports_offsets_and_sizes_not_contents(){
        assert!(difference("stdout",b"x",b"x").is_none());
        assert_eq!(difference("stdout",b"secret1",b"secret2").unwrap(),"stdout differs at byte 6 (expected 7 bytes, actual 7 bytes)");
        assert_eq!(difference("stderr",b"",b"hello").unwrap(),"stderr differs at byte 0 (expected 0 bytes, actual 5 bytes)");
    }

    #[test]
    fn argv_bounds_defensively_checked(){
        assert!(validate_args(&vec!["a".repeat(4096);16]).is_ok());
        assert!(validate_args(&vec!["a".repeat(4096);17]).is_err());
        assert!(validate_args(&vec![String::new();64]).is_ok());
        assert!(validate_args(&vec![String::new();65]).is_err());
        assert!(validate_args(&["\0".into()]).is_err());
    }

    // The test process itself provides controlled child modes. No external
    // shell, unknown executable, or descendant process is involved.
    #[test]
    fn child_fixture(){
        let Ok(mode)=std::env::var("SPL12_INTERNAL_CHILD_MODE")else{return};
        match mode.as_str(){
            "both"=>{
                let out=vec![b'x';128*1024];let err=vec![b'y';128*1024];
                std::io::stdout().write_all(&out).unwrap();
                std::io::stderr().write_all(&err).unwrap();
                std::process::exit(27)
            }
            "stdout-over"=>{
                std::io::stdout().write_all(&vec![b's';65536]).ok();
                std::thread::sleep(Duration::from_secs(10));
                std::process::exit(28)
            }
            "stderr-over"=>{
                std::io::stderr().write_all(&vec![b'e';65536]).ok();
                std::thread::sleep(Duration::from_secs(10));
                std::process::exit(29)
            }
            "sleep"=>{std::thread::sleep(Duration::from_secs(10));std::process::exit(30)}
            _=>panic!("unknown internal fixture"),
        }
    }
    fn fixture(mode:&str)->Command{
        let mut command=Command::new(std::env::current_exe().unwrap());
        command.args(["--exact","spl12_runner::tests::child_fixture","--nocapture"]).env("SPL12_INTERNAL_CHILD_MODE",mode);
        command
    }
    #[test]
    fn real_child_drains_two_large_pipes_and_keeps_exit(){
        let r=run_command(fixture("both"),Duration::from_secs(5),256*1024,256*1024).unwrap();
        assert_eq!(r.status.code(),Some(27));
        // Harness may write its own short prefix, but all 128KiB fixture bytes
        // must be preserved, proving neither pipe blocks the other's reader.
        assert!(r.stdout.ends_with(&vec![b'x';128*1024]));
        assert!(r.stderr.ends_with(&vec![b'y';128*1024]));
    }
    #[test]
    fn real_child_timeout_and_both_overflows_are_reaped(){
        let t=Instant::now();
        let timeout=run_command(fixture("sleep"),Duration::from_millis(350),65536,65536).err().unwrap();
        assert!(timeout.contains("timed out")&&timeout.contains("child stopped and reaped"),"{timeout}");
        assert!(t.elapsed()<Duration::from_secs(5));
        for (mode,label) in [("stdout-over","stdout"),("stderr-over","stderr")]{
            let t=Instant::now();
            let error=run_command(fixture(mode),Duration::from_secs(5),8192,8192).err().unwrap();
            assert!(error.contains(&format!("{label} exceeded 8192 bytes"))&&error.contains("child stopped and reaped"),"{error}");
            assert!(t.elapsed()<Duration::from_secs(5));
        }
    }
}
