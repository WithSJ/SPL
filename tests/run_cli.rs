//! Interpreter parity with the native host and checked Rust backend.
mod common;
use common::{Ran,fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};

fn interpret(dir:&Path,args:&[&str])->Ran{
    run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(dir).env("PATH","").args(args))
}

#[test]
fn example_projects(){
    let projects=Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/projects");
    let mut count=0;
    for entry in fs::read_dir(projects).unwrap(){
        let dir=entry.unwrap().path();
        if !dir.join("spl.project").is_file(){continue}
        let mut manifests=vec!["spl.project".to_owned()];
        if dir.join("tests").is_dir(){
            for entry in fs::read_dir(dir.join("tests")).unwrap(){
                let name=entry.unwrap().file_name().into_string().unwrap();
                if name.ends_with(".project"){manifests.push(format!("tests/{name}"))}
            }
        }
        for file in manifests{
            let source=fs::read_to_string(dir.join(&file)).unwrap();
            let m=spl::spl12_manifest::parse(&source).unwrap();
            if !matches!(m.dialect.as_str(),"spl20"|"spl21"|"spl22"|"spl23")||m.cases.is_empty(){continue}
            let mut args=vec!["project","test","--interpret"];
            if file!="spl.project"{args.push(&file)}
            let result=interpret(&dir,&args);
            let mut report=String::new();
            for case in &m.cases{report+=&format!("PASS {}\n",case.name)}
            let n=m.cases.len();
            report+=&format!("{n}/{n} cases passed\n");
            assert_eq!(result,Ran::new(0,&report,""),"{dir:?}/{file}");
            count+=1;
        }
    }
    assert!(count>=14);
}

fn build(dir:&Path,source:&str){
    fs::write(dir.join("main.s23"),format!("module app\n{source}\n")).unwrap();
    let r=spl(dir,&["--dialect","spl23","compile","main.s23"]);
    assert_eq!(r.status,Some(0),"{source}\n{r:?}");
}

fn native(dir:&Path,args:&[&str])->Ran{
    run(Command::new(dir.join("build/app.exe")).current_dir(dir).args(args))
}

fn compare(dir:&Path,args:&[&str],status:i32)->Ran{
    let expected=native(dir,args);
    let actual=interpret(dir,&[&["run","main.s23"],args].concat());
    assert_eq!(actual,expected,"{dir:?} {args:?}");
    assert_eq!(actual.status,Some(status),"{args:?} {actual:?}");
    actual
}

#[test]
fn eager_and_lazy_operations(){
    let dir=fresh_dir("operations");
    build(&dir,r#"record Row n i64 label text x f64
first xs = at xs 0
grow xs n = vec.push xs + len xs n
ints = [min -3 5 max 4 9 / -9 2 % -9 2 get {1 false 3} 2 sum map [1 2 3] * it it]
bools = [and true not false or true == / 1 0 0 == true true != 1 2 <= 1 2 >= 3 3 all [0 1] if == it 0 false == / 1 0 0 any [0 1] == it 0]
vecs = let xs [1 2 3] vec.concat keep put xs 1 8 > it 1 vec.concat xs vec.repeat 9 2
loops = fold vec.range 0 6 [] if == it 3 acc grow acc it
stop = vec.fold_until [2 4 0] 10 == it 0 + acc it
nested = map [[1 2] [4]] loop.while 2 0 < acc len it + acc 1
finds = [opt.match vec.find [4 6 0] == / 12 it 2 it 0 opt.match vec.find_index [4 6] > it 4 it -1 opt.match opt.none + it 2 7 opt.match opt.some 4 it / 1 0]
results = [res.match try.at vecs 1 it 0 res.match vec.slice ints 2 2 sum it 0 res.match try.add 9223372036854775807 1 it error.code it res.match try.div 2 0 it error.code it res.match try.rem -9223372036854775808 -1 it error.code it res.match try.sub 4 2 it 0 res.match try.mul 5 2 it 0 res.match if false res.ok 0 res.err error.custom 101 it error.code it]
unicode = let s "aé💡" [text.len s text.bytes s res.match text.at s 2 it 0 res.match text.slice s 1 2 text.len it 0 text.cmp s "z" res.match text.parse_i64 "-21" it 0 res.match text.parse_i64 "+1" it error.code it res.match text.from_bytes [255] 0 error.code it]
strings = [text.trim_ascii " \tq\n" text.join text.split "a||c" "|" ":" text.join text.split "é💡" "" "-" text.from_code 9731 text.from_codes text.codes "✓" res.match text.from_bytes text.to_bytes "é" it "?" text.from_bool and text.starts "abc" "a" and text.ends "abc" "c" and text.contains "abc" "b" text.is_blank_ascii " \t" first ["ok"]]
floats = [+. 1.0 2.0 -. 1.0 2.0 *. 1.5 2.0 /. -1.0 2.0 float.pow 2.0 3.0 float.floor 1.2 float.ceil -1.2 float.round -1.5 float.abs -0.2 float.min 3.0 4.0 float.max 3.0 4.0 float.sqrt 4.0 float.neg float.from_i64 3 res.match float.parse "+.2e1" it 0.0 res.match float.sum [1.0 2.5] it 0.0]
bits = [bit.and 15 3 bit.or 1 4 bit.xor 7 3 bit.not 4 bit.shl 1 63 bit.shr -4 1 bit.ushr -1 1 float.int -1.9]
cmp = [==. 0.0 -0.0 !=. 1.0 2.0 <=. 1.0 2.0 <. -1.0 1.0 >. 3.0 1.0 >=. 3.0 3.0]
recover = [res.match float.parse "NaN" 0 error.code it res.match float.parse "1e999" 0 error.code it res.match float.div 1.0 -0.0 0 error.code it res.match float.mul 1.0e300 1.0e300 0 error.code it res.match float.add 1.0 2.0 float.int it 0 res.match float.sub 3.0 1.0 float.int it 0 res.match float.to_i64 1.0e40 it error.code it]
rows = fold [1 2] Row.new 0 "" 1.0 Row.with_label Row.with_n acc + it Row.n acc text.concat Row.label acc "é"
dict = fold ["b" "a" "c" "b"] dict.empty 2 dict.set_if_room acc it + 1 opt.match dict.get acc it it 0
show xs = text.join map xs text.from_i64 it ","
yes xs = text.join map xs text.from_bool it ","
main = text.join [show ints yes bools show vecs show loops text.from_i64 stop show nested show finds show results show unicode text.join strings "|" text.join map floats float.to_text it "|" show bits yes cmp show recover Row.label rows text.from_i64 Row.n rows text.join dict.keys dict "|" show dict.values dict text.from_bool dict.has dict "c" text.from_i64 dict.len dict text.from_i64 first [1] float.to_text -0.0] "\n""#);
    compare(&dir,&[],0);
}

#[test]
fn function_arguments_and_list_fields(){
    let dir=fresh_dir("lists");
    build(&dir,r#"record Bag name text xs [i64] ws [text] fs [f64] bs [bool]
twice f/1 x = f f x
inc x = + x 1
pick cmp/2 a b = if cmp a b a b
less a b = < a b
fill n = Bag.new "p" [n 2] ["a" "b"] [1.5 2.0] [true false]
grow bag = fold [1 2 3] bag Bag.with_xs acc vec.push Bag.xs acc twice inc it
main = Bag.with_ws grow fill pick less 9 4 put Bag.ws fill 0 1 "é""#);
    let ran=compare(&dir,&[],0);
    assert_eq!(ran.stdout,"app.Bag { name: \"p\", xs: [4, 2, 3, 4, 5], ws: [\"a\", \"é\"], fs: [1.5, 2.0], bs: [true, false] }\n");
}

#[test]
fn traps_and_operand_order(){
    let dir=fresh_dir("traps");
    fs::write(dir.join("lib.s23"),"module lib\nexport bad i64 -> i64\nbad n = / n 0\n").unwrap();
    let cases=[
        ("+ 9223372036854775807 1","overflow"),
        ("% -9223372036854775808 -1","overflow"),
        ("sum [9223372036854775807 1]","overflow"),
        ("sum map [9223372036854775807 1 0] if == it 0 / 1 0 it","div-by-zero"),
        ("lib.bad 2","div-by-zero"),
        ("at [1] -1","index"),
        ("sum put [1] 2 / 1 0","div-by-zero"),
        ("sum put [1] 2 0","index"),
        ("let x at [2] 9 / 1 0","index"),
        ("loop.while -1 / 1 0 false acc","div-by-zero"),
        ("loop.while 0 2 true / 1 0","limit"),
        ("loop.while 1000001 0 false acc","limit"),
        ("len vec.range -9223372036854775808 9223372036854775807","limit"),
        ("len vec.repeat 7 -1","limit"),
        ("len vec.push vec.range 0 1048576 1","limit"),
        ("len vec.concat vec.range 0 1048576 [2]","limit"),
        ("len text.split text.join vec.repeat \"x\" 1048576 \",\" \"\"","limit"),
        ("dict.len dict.set dict.empty 0 \"x\" 2","limit"),
        ("dict.len dict.set_if_room dict.empty 0 \"x\" / 2 0","div-by-zero"),
        ("float.int /. 2.0 -0.0","div-by-zero"),
        ("float.int float.pow -1.0 0.5","overflow"),
        ("float.int float.sqrt -1.0","domain"),
        ("float.int 1.0e100","overflow"),
        ("bit.shl 1 64","domain"),
        ("text.len text.from_codes [0 55296]","domain"),
        ("error.code error.custom 99","domain"),
    ];
    let mut src="import lib lib.s23\n".to_owned();
    let mut select="0".to_owned();
    for (i,(expr,_)) in cases.iter().enumerate(){
        src+=&format!("case{i} = {expr}\n");
        select=format!("if text.eq at args 0 \"{i}\" case{i} {select}");
    }
    build(&dir,&format!("{src}main args = {select}"));
    for (i,(_,kind)) in cases.iter().enumerate(){
        let out=compare(&dir,&["--",&i.to_string()],101);
        assert!(out.stderr.starts_with(&format!("trap[{kind}] at ")),"{out:?}");
    }
}

#[test]
fn debug_and_display(){
    for (i,source) in [
        "main = -0.0",
        "main = {true 2 false}",
        "main = opt.some [[1 2] []]",
        "main = if true res.err error.custom 120 res.ok 1",
        "record Row label text n f64\nmain = dict.set dict.set dict.empty 2 \"b\" Row.new \"a\\n\" -0.0 \"a\" Row.new \"b\" 1.0",
        "main = dict.values dict.set dict.empty 2 \"x\" [[1] [2]]",
    ].iter().enumerate(){
        let dir=fresh_dir(&format!("display{i}"));
        build(&dir,source);
        compare(&dir,&[],0);
        compare(&dir,&["--output","out"],2);
        compare(&dir,&["--","extra"],2);
    }
}

#[test]
fn host_text_and_manifest(){
    let dir=fresh_dir("text");
    build(&dir,r#"main args input = text.concat input text.join args "|""#);
    fs::write(dir.join("spl.project"),"spl-project 1\ndialect spl23\nentry main.s23\noutput build/app.exe\ntest one\ninput in\nstdout expected\nend\n").unwrap();
    fs::write(dir.join("in"),"\u{feff}é\0").unwrap();
    fs::write(dir.join("bad"),[255]).unwrap();
    fs::write(dir.join("big"),vec![65;1_048_577]).unwrap();
    let args=["--input","in","--","","--input","a b"];
    let ok=compare(&dir,&args,0);
    assert_eq!(interpret(&dir,&[&["run"],&args[..]].concat()),ok);
    for flags in [&[][..],&["--input"],&["--input","../in"],&["--input","NUL"],&["--unknown"],
        &["--input","in","--input","in"],&["--input","in","arg"],&["--input","in","--",&"a".repeat(4097)]]{
        compare(&dir,flags,2);
    }
    for path in ["bad","big","missing"]{compare(&dir,&["--input",path],3);}
    let output=["--input","in","--output","out"];
    assert_eq!(native(&dir,&output),Ran::new(0,"",""));
    let bytes=fs::read(dir.join("out")).unwrap();
    fs::rename(dir.join("out"),dir.join("expected")).unwrap();
    assert_eq!(interpret(&dir,&[&["run"],&output[..]].concat()),Ran::new(0,"",""));
    compare(&dir,&output,3);
    assert_eq!(fs::read(dir.join("out")).unwrap(),bytes);
    // The file has no trailing LF, so both runners must report the same mismatch.
    let report=spl(&dir,&["project","test"]);
    assert_eq!(report.status,Some(3));
    assert!(report.stderr.contains("FAIL one: stdout differs"));
    assert_eq!(interpret(&dir,&["project","test","--interpret"]),report);
}

#[test]
fn binary_input_and_output(){
    let dir=fresh_dir("binary");
    build(&dir,"main args bytes = if == len args 0 map bytes bit.xor it 255 [256]");
    fs::write(dir.join("data"),[0,128,255]).unwrap();
    compare(&dir,&["--input","data"],0);
    compare(&dir,&["--input","data","--output","out","--","bad"],3);
    assert!(!dir.join("out").exists());
    let args=["--input","data","--output","out"];
    assert_eq!(native(&dir,&args),Ran::new(0,"",""));
    fs::rename(dir.join("out"),dir.join("expected")).unwrap();
    assert_eq!(interpret(&dir,&[&["run","main.s23"],&args[..]].concat()),Ran::new(0,"",""));
    assert_eq!(fs::read(dir.join("out")).unwrap(),fs::read(dir.join("expected")).unwrap());
    fs::write(dir.join("data"),vec![0;1_048_576]).unwrap();
    compare(&dir,&["--input","data"],3);
}

#[test]
fn large_accumulators_and_deep_calls(){
    let dir=fresh_dir("large");
    fs::write(dir.join("main.s23"),"module app\nmain = [len fold vec.range 0 65536 [] vec.push acc it len loop.while 65536 [] < len acc 65536 vec.push acc len acc dict.len fold vec.range 0 40000 dict.empty 40000 dict.set acc text.from_i64 it it]\n").unwrap();
    assert_eq!(interpret(&dir,&["run","main.s23"]),Ran::new(0,"[65536, 65536, 40000]\n",""));
    let mut source=String::from("module app\nmain = f0 0\n");
    for i in 0..126{source+=&format!("f{i} x = {}f{} x\n","+ 1 ".repeat(46),i+1)}
    fs::write(dir.join("main.s20"),source+"f126 x = x\n").unwrap();
    assert_eq!(interpret(&dir,&["run","main.s20"]),Ran::new(0,"5796\n",""));
}

#[test]
fn recursion_and_raised_limits(){
    let dir=fresh_dir("limits");
    // The state moves through recursive calls, whichever branch comes first.
    build(&dir,"even xs n = if > n 0 odd vec.push xs n - n 1 xs\nodd xs n = if > n 0 even vec.push xs * n 2 - n 1 xs\nmain = sum fold vec.range 0 9 [0] even acc 900");
    assert_eq!(compare(&dir,&[],0).stdout,"5471550\n");
    let native=|flags:&[&str]|{
        let _=fs::remove_file(dir.join("build/app.exe"));
        let out=spl(&dir,&[&["--dialect","spl23"],flags,&["compile","app.s23"]].concat());
        assert_eq!(out.status,Some(0),"{out:?}");
        run(Command::new(dir.join("build/app.exe")).current_dir(&dir))
    };
    let interpreted=|flags:&[&str]|interpret(&dir,&[&["run"],flags,&["app.s23"]].concat());
    // Consuming calls, parallel lists and calls deep inside an expression count too.
    let mut nested="down - n 1".to_owned();
    for i in 0..20{nested=match i%4{0=>format!("let a{i} n max a{i} {nested}"),1=>format!("fold [1] 0 + acc {nested}"),2=>format!("at [{nested}] 0"),_=>format!("sum map [1] {nested}")}}
    for (source,flag,small,large) in [
        ("grow xs n = if > n 0 grow vec.push xs n - n 1 xs\nmain = len fold vec.range 0 2 [0] grow acc 10001","depth=20000","trap[limit] at app.s23:2:13\n","20003\n"),
        ("down n = if == n 0 0 down - n 1\nhalf n = if == n 0 sum map vec.range 9990 9998 down it half - n 1\nmain = half 5","depth=20000","trap[limit] at app.s23:2:10\n","0\n"),
        (&format!("down n = if == n 0 7 {nested}\nmain = > down 20000 6"),"depth=30000","trap[limit] at app.s23:2:10\n","true\n"),
        ("main = len vec.range 0 1100000","list=1100000","trap[limit] at app.s23:2:12\n","1100000\n"),
        ("main = loop.while 1000001 0 < acc 1000001 + acc 1","loop=1000001","trap[limit] at app.s23:2:8\n","1000001\n"),
        ("main = text.len text.concat text.join vec.repeat text.join vec.repeat \"0123456789\" 40000 \"\" 3 \"\" \"\"","data=1048576","","1200000\n"),
    ]{
        fs::write(dir.join("app.s23"),format!("module app\n{source}\n")).unwrap();
        if !small.is_empty(){
            let ran=native(&[]);
            assert_eq!(ran,Ran::new(101,"",small),"{source}");
            assert_eq!(interpreted(&[]),ran,"{source}");
        }
        let ran=native(&["--limit",flag]);
        assert_eq!(ran,Ran::new(0,large,""),"{source}");
        assert_eq!(interpreted(&["--limit",flag]),ran,"{source}");
    }
    // The first call counts as well, of `main` and of the functions of a window.
    for (last,status) in [(9999,0),(10000,101)]{
        for (source,args) in [
            (format!("main args = if == len args {last} len args main vec.push args \"\""),&[][..]),
            (format!("init = 0\nview s = text.concat \"timer tick 60000\\nlabel \" text.from_i64 s\nupdate s id v = if == s {last} s update + s 1 id v"),&["--input","events.txt"][..]),
        ]{
            fs::write(dir.join("events.txt"),"tick\n").unwrap();
            fs::write(dir.join("app.s23"),format!("module app\n{source}\n")).unwrap();
            assert_eq!(spl(&dir,&["--dialect","spl23","compile","app.s23"]).status,Some(0),"{source}");
            let ran=run(Command::new(dir.join("build/app.exe")).args(args).current_dir(&dir));
            assert_eq!(ran.status,Some(status),"{source}: {ran:?}");
            assert_eq!(interpret(&dir,&[&["run","app.s23"],args].concat()),ran,"{source}");
        }
    }
    // The limits of a project hold for its tests and for a plain `spl run`.
    let line="0123456789abcde\n".repeat(70000);
    fs::write(dir.join("big.txt"),&line).unwrap();
    fs::write(dir.join("size.txt"),"1120000\n").unwrap();
    fs::write(dir.join("app.s23"),"module app\nmain args input = text.concat text.from_i64 text.len input \"\"\n").unwrap();
    let project="spl-project 1\ndialect spl23\nentry app.s23\noutput build/app.exe\nLIMITtest big\ninput big.txt\nstdout size.txt\nend\n";
    fs::write(dir.join("spl.project"),project.replace("LIMIT","limit data 2000000\n")).unwrap();
    assert_eq!(interpret(&dir,&["project","test","--interpret"]),Ran::new(0,"PASS big\n1/1 cases passed\n",""));
    assert_eq!(interpret(&dir,&["run","--input","big.txt"]),Ran::new(0,"1120000\n",""));
    let refused=interpret(&dir,&["run","app.s23","--input","big.txt"]);
    assert_eq!((refused.status,refused.stderr.as_str()),(Some(3),"host: input is too large (limit 1048576 bytes)\n"));
    fs::write(dir.join("old.s22"),"module old\nmain = 1\n").unwrap();
    assert_eq!(interpret(&dir,&["run","--limit","list=70000","old.s22"]).status,Some(2));
}
