//! SIR parity: `spl run --sir` must give exactly the output, trap and exit
//! status of `spl run` and of the compiled program, on hand-written programs
//! and on random programs from fixed seeds.
mod common;
use common::{Ran,fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};

fn write(dir:&Path,source:&str){fs::write(dir.join("main.s23"),format!("module app\n{source}\n")).unwrap()}
fn interpret(dir:&Path,sir:bool)->Ran{
    let mut c=Command::new(env!("CARGO_BIN_EXE_spl"));
    c.current_dir(dir).env("PATH","").arg("run");
    if sir{c.arg("--sir");}
    run(c.arg("main.s23"))
}

/// The native backend makes x86-64 code; elsewhere it says so and nothing runs.
const NATIVE:bool=cfg!(target_arch="x86_64")&&(cfg!(target_os="linux")||cfg!(windows));

/// Builds `main.s23` with the native backend and runs it; `None` where it cannot build yet.
fn native(dir:&Path)->Option<Ran>{
    let _=fs::remove_dir_all(dir.join("build"));
    fs::write(dir.join("spl.project"),"spl-project 1\ndialect spl23\nentry main.s23\nbackend native\noutput build/native.exe\n").unwrap();
    let built=spl(dir,&["project","build"]);
    if !NATIVE{
        assert_eq!(built,Ran::new(3,"","spl: backend native: this first version makes x86-64 code for Linux and Windows only\n"));
        return None
    }
    assert_eq!(built.status,Some(0),"{built:?}");
    Some(run(Command::new(dir.join("build/native.exe")).current_dir(dir)))
}

/// The interpreter, SIR, the Rust backend and the native backend agree on `source`.
fn agree(dir:&Path,source:&str)->Ran{
    write(dir,source);
    let sir=interpret(dir,true);
    assert_eq!(sir,interpret(dir,false),"interpreter and SIR differ on\n{source}");
    let built=spl(dir,&["--dialect","spl23","compile","main.s23"]);
    assert_eq!(built.status,Some(0),"{source}\n{built:?}");
    let rust=run(Command::new(dir.join("build/app.exe")).current_dir(dir));
    assert_eq!(sir,rust,"Rust backend and SIR differ on\n{source}");
    if let Some(n)=native(dir){assert_eq!(sir,n,"native backend and SIR differ on\n{source}");}
    sir
}

#[test]
fn values_loops_and_traps(){
    let dir=fresh_dir("sir-values");
    let cases:&[(&str,&str)]=&[
        ("main = + 20 22","42\n"),
        ("main = map vec.range 0 5 * it it","[0, 1, 4, 9, 16]\n"),
        ("xs = [7 8 9]\nmain = map vec.range 0 len xs at xs it","[7, 8, 9]\n"),
        ("main = keep vec.range 0 10 == % it 3 0","[0, 3, 6, 9]\n"),
        ("main = fold [1 2 3 4] 0 + acc * it it","30\n"),
        ("main = [all [1 2] > it 0 any [1 2] > it 5 and true not false or false == 1 1]","[true, false, true, true]\n"),
        ("main = [min -3 5 max 4 9 / -9 2 % -9 2 sum [1 2 3] len [true false]]","[-3, 9, -4, -1, 6, 2]\n"),
        ("f n = if <= n 1 1 * n f - n 1\nmain = f 20","2432902008176640000\n"),
        ("main = let xs map [1 2 3] * it 10 fold xs 0 + acc at xs 0","30\n"),
        ("main = + 9223372036854775807 1",""),
        ("main = % -9223372036854775808 -1",""),
        ("main = / 1 0",""),
        ("main = at [1 2] 2",""),
        ("main = at [1 2] -1",""),
        ("main = sum [9223372036854775807 1]",""),
        ("main = sum map [3 0 1] / 6 it",""),
        ("main = len vec.range -9223372036854775808 9223372036854775807",""),
        ("f n = if <= n 0 0 + 1 f - n 1\nmain = f 100000",""),
        ("main = and false == / 1 0 0","false\n"),
        ("main = or true == / 1 0 0","true\n"),
        ("main = if true 1 / 1 0","1\n"),
        ("main = keep [true false true] it","[true, true]\n"),
        ("main = map vec.range 0 3 > it 1","[false, false, true]\n"),
        ("f n = if <= n 0 0 + 1 f - n 1\nmain = f 9999","9999\n"),
        ("main = [fold [] 5 + acc it len keep [1 2] false sum map vec.range 3 1 it]","[5, 0, 0]\n"),
        // Inlined helpers keep their own trap positions.
        ("h x = / 10 x\nmain = h 0",""),
        ("h xs i = at xs i\nmain = sum map [0 1 5] h [7 8] it",""),
        ("h x = fold vec.range 0 x 0 + acc % it 7\nmain = [h 10 h 100 / -9223372036854775807 7 % -9223372036854775808 3 / 9223372036854775807 -2]","[24, 295, -1317624576693539401, -2, -4611686018427387903]\n"),
    ];
    for (source,stdout) in cases{
        let ran=agree(&dir,source);
        assert_eq!(ran.stdout,*stdout,"{source}");
        assert_eq!(ran.status,Some(if stdout.is_empty(){101}else{0}),"{source}");
    }
}

#[test]
fn unsupported_features_are_named(){
    let dir=fresh_dir("sir-unsupported");
    write(&dir,"main = res.match text.parse_i64 \"7\" it 0");
    let r=interpret(&dir,true);
    assert_eq!(r.status,Some(1));
    assert!(r.stderr.contains("SIR does not support opt and res yet"),"{r:?}");
}

/// Runs `main.s23` on every backend with `args`, which may name `in.txt`.
fn agree_with(dir:&Path,source:&str,args:&[&str])->Ran{
    write(dir,source);
    // An `--output` file is part of the result: each run starts without it.
    let with=|c:&mut Command|{
        let _=fs::remove_file(dir.join("out.bin"));
        c.current_dir(dir).args(args);
        let mut r=run(c);
        if let Ok(b)=fs::read(dir.join("out.bin")){r.stdout+=&format!("<out.bin {b:?}>")}
        r
    };
    let mut i=Command::new(env!("CARGO_BIN_EXE_spl"));i.env("PATH","").args(["run","main.s23"]);
    let mut si=Command::new(env!("CARGO_BIN_EXE_spl"));si.env("PATH","").args(["run","--sir","main.s23"]);
    let (interp,sir)=(with(&mut i),with(&mut si));
    assert_eq!(sir,interp,"interpreter and SIR differ on\n{source}");
    let built=spl(dir,&["--dialect","spl23","compile","main.s23"]);
    assert_eq!(built.status,Some(0),"{built:?}");
    assert_eq!(with(&mut Command::new(dir.join("build/app.exe"))),sir,"Rust backend and SIR differ on\n{source}");
    if native(dir).is_some(){assert_eq!(with(&mut Command::new(dir.join("build/native.exe"))),sir,"native backend and SIR differ on\n{source}");}
    sir
}

#[test]
fn text_arguments_and_input(){
    let dir=fresh_dir("sir-text");
    fs::write(dir.join("in.txt"),"a b\nc\n\nd é f\n").unwrap();
    let cases:&[(&str,&[&str],&str)]=&[
        ("main = \"hi\"",&[],"hi\n"),
        ("main = text.concat \"a\" text.from_i64 -42",&[],"a-42\n"),
        ("main = [\"x\" text.trim_ascii \"  y \\t\" text.from_bool true \"q\\\"\"]",&[],"[\"x\", \"y\", \"true\", \"q\\\"\"]\n"),
        ("main = [text.len \"aé💡\" text.bytes \"aé💡\" if text.eq \"a\" \"a\" 1 0 if text.contains \"abc\" \"b\" 1 0 if text.starts \"abc\" \"a\" 1 0 if text.ends \"abc\" \"x\" 1 0]",&[],"[3, 7, 1, 1, 1, 0]\n"),
        ("main args = text.join args \",\"",&["--","p","q é"],"p,q é\n"),
        ("main args = len args",&["--bad"],""),
        ("main args input = text.join map text.split input \"\\n\" text.from_i64 len text.split it \" \" \";\"",&["--input","in.txt"],"2;1;1;3;1\n"),
        ("main args input = text.join keep text.split input \"\" not text.is_blank_ascii it \"+\"",&["--input","in.txt"],"a+b+c+d+é+f\n"),
        ("main args bytes = sum bytes",&["--input","in.txt"],"996\n"),
        ("main args bytes = map vec.range 0 4 + at bytes it 1",&["--input","in.txt","--output","out.bin"],"<out.bin [98, 33, 99, 11]>"),
        ("main = len text.split text.join map vec.range 0 1048577 \"x\" \",\" \",\"",&[],""),
        ("count t = len text.split t \",\"\nmain = text.split text.from_i64 count \"a,b,c\" \"\"",&[],"[\"3\"]\n"),
    ];
    for (source,args,stdout) in cases{
        let _=fs::remove_file(dir.join("out.bin"));
        let ran=agree_with(&dir,source,args);
        assert_eq!(ran.stdout,*stdout,"{source}");
    }
}

/// A small, fixed random generator (xorshift), so every seed gives the same program.
struct Gen{state:u64,names:u32}
impl Gen{
    fn new(seed:u64)->Self{Gen{state:seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)|1,names:0}}
    fn next(&mut self,n:u64)->u64{
        self.state^=self.state<<13;self.state^=self.state>>7;self.state^=self.state<<17;
        self.state%n
    }
    fn int(&mut self,depth:u32,item:bool,acc:bool)->String{
        let leaf=depth==0||self.next(4)==0;
        if leaf{
            return match self.next(if item{9}else{7}){
                0=>"9223372036854775807".into(),1=>"-9223372036854775808".into(),
                2|3|4=>format!("{}",self.next(7) as i64-2),
                5=>"0".into(),6=>format!("{}",self.next(1000)),
                7=>"it".into(),_=>if acc{"acc".into()}else{"it".into()},
            }
        }
        let d=depth-1;
        match self.next(13){
            0=>format!("+ {} {}",self.int(d,item,acc),self.int(d,item,acc)),
            1=>format!("- {} {}",self.int(d,item,acc),self.int(d,item,acc)),
            2=>format!("* {} {}",self.int(d,item,acc),self.int(d,item,acc)),
            3=>format!("/ {} {}",self.int(d,item,acc),self.int(d,item,acc)),
            4=>format!("% {} {}",self.int(d,item,acc),self.int(d,item,acc)),
            5=>format!("min {} {}",self.int(d,item,acc),self.int(d,item,acc)),
            6=>format!("if {} {} {}",self.cond(d,item,acc),self.int(d,item,acc),self.int(d,item,acc)),
            7=>format!("at {} {}",self.list(d),self.int(d,item,acc)),
            8=>format!("len {}",self.list(d)),
            9=>format!("sum {}",self.list(d)),
            10=>format!("fold {} {} {}",self.list(d),self.int(d,item,acc),self.int(d,true,true)),
            11=>if self.next(2)==0{format!("f {}",self.int(d,item,acc))}else{format!("g {} {}",self.int(d,item,acc),self.int(d,item,acc))},
            _=>format!("max {} {}",self.int(d,item,acc),self.int(d,item,acc)),
        }
    }
    fn cond(&mut self,depth:u32,item:bool,acc:bool)->String{
        let d=depth.saturating_sub(1);
        match self.next(6){
            0=>format!("< {} {}",self.int(d,item,acc),self.int(d,item,acc)),
            1=>format!("== {} {}",self.int(d,item,acc),self.int(d,item,acc)),
            2=>format!("and {} {}",self.cond(d,item,acc),self.cond(d,item,acc)),
            3=>format!("or {} {}",self.cond(d,item,acc),self.cond(d,item,acc)),
            4=>format!("not {}",self.cond(d,item,acc)),
            _=>format!(">= {} {}",self.int(d,item,acc),self.int(d,item,acc)),
        }
    }
    fn list(&mut self,depth:u32)->String{
        let d=depth.saturating_sub(1);
        match if depth==0{0}else{self.next(5)}{
            0=>{let n=1+self.next(3);format!("[{}]",(0..n).map(|_|format!("{}",self.next(9) as i64-3)).collect::<Vec<_>>().join(" "))}
            1=>format!("vec.range {} {}",self.next(4) as i64-1,self.next(8)),
            2=>format!("map {} {}",self.list(d),self.int(d,true,false)),
            3=>format!("keep {} {}",self.list(d),self.cond(d,true,false)),
            _=>{self.names+=1;let n=self.names;format!("let xs{n} [4 5 6] map vec.range 0 len xs{n} at xs{n} it")}
        }
    }
    /// A program: a recursive helper `f` and a `main` of type i64 or [i64].
    fn program(&mut self)->String{
        // f is recursive; g is small, so SIR inlines it.
        let f="f n = if <= n 0 7 + 1 f - n 3\ng a b = + / a -7 % fold [1 2] b + acc * it a 1000000007";
        let main=if self.next(3)==0{self.list(4)}else{self.int(4,false,false)};
        format!("{f}\nmain = {main}")
    }
}

#[test]
fn random_programs_agree(){
    let dir=fresh_dir("sir-random");
    let (mut traps,mut values)=(0,0);
    for seed in 0..300{
        let source=Gen::new(seed).program();
        write(&dir,&source);
        let checked=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&dir).args(["--refine","--dialect","spl23","check","main.s23"]));
        assert_eq!(checked.status,Some(0),"seed {seed} does not check:\n{source}\n{checked:?}");
        let sir=interpret(&dir,true);
        assert_eq!(sir,interpret(&dir,false),"seed {seed}:\n{source}");
        if let Some(n)=native(&dir){assert_eq!(sir,n,"native backend, seed {seed}:\n{source}");}
        if sir.status==Some(101){traps+=1}else{values+=1}
    }
    // Both outcomes must be common for the comparison to mean much.
    assert!(traps>=30&&values>=30,"{traps} traps, {values} values");
}

#[test]
fn project_backends(){
    let dir=fresh_dir("sir-backends");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/main.s23"),"module app\nxs = [7 8 9]\nmain = map vec.range 0 len xs * 2 at xs it\n").unwrap();
    fs::write(dir.join("out.txt"),"[14, 16, 18]\n").unwrap();
    let manifest=|backend:&str|fs::write(dir.join("spl.project"),format!("spl-project 1\ndialect spl23\nentry src/main.s23\n{backend}output build/app.exe\ntest one\nstdout out.txt\nend\n")).unwrap();
    let pass="PASS one\n1/1 cases passed\n";
    let native_part=if NATIVE{pass.to_owned()}else{"not run: backend native: this first version makes x86-64 code for Linux and Windows only\n".to_owned()};
    let both=format!("backend rust:\n{pass}backend native:\n{native_part}SIR reference:\n{pass}");
    let both=both.as_str();
    manifest("");
    assert_eq!(spl(&dir,&["project","test","--backends"]),Ran::new(0,both,""));
    manifest("backend native\n");
    // A native project builds and tests with the native backend.
    assert_eq!(spl(&dir,&["project","test","--backends"]),Ran::new(0,both,""));
    if NATIVE{
        assert_eq!(spl(&dir,&["project","test"]),Ran::new(0,pass,""));
        assert_eq!(spl(&dir,&["project","build"]),Ran::new(0,"wrote build/app.exe\n",""));
        assert_eq!(run(Command::new(dir.join("build/app.exe")).current_dir(&dir)),Ran::new(0,"[14, 16, 18]\n",""));
    }
    // A program that SIR cannot express yet: the Rust backend runs, SIR says why not.
    fs::write(dir.join("src/main.s23"),"module app\nmain = res.match text.parse_i64 \"7\" \"[14, 16, 18]\" \"\"\n").unwrap();
    manifest("");
    let r=spl(&dir,&["project","test","--backends"]);
    let not_yet="not run: SIR does not support opt and res yet\n";
    assert_eq!(r,Ran::new(0,&format!("backend rust:\nPASS one\n1/1 cases passed\nbackend native:\n{not_yet}SIR reference:\n{not_yet}"),""));
}
