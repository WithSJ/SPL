//! Refinement D: loops consume their old state, read-only matches and element
//! reads borrow, and text positions are found from the last one used. It must
//! change speed only, so plain SPL20 output is the reference.
mod common;
use common::{Ran,fresh_dir,run,spl};
use std::{fs,path::Path,process::Command};

fn expand(r:&Path,dialect:&str,file:&str)->String{
    let e=spl(r,&["--refine","--dialect",dialect,"expand",file]);
    assert_eq!(e.status,Some(0),"{e:?}");e.stdout
}
/// Generated line of `name`: the private variant where there is one.
fn function(rust:&str,name:&str)->String{
    [format!("fn c_f_m0_{name}("),format!("fn b_f_m0_{name}("),format!("pub fn f_m0_{name}(")].iter()
        .find_map(|start|rust.lines().find(|l|l.starts_with(start))).unwrap_or_else(||panic!("{name}")).to_owned()
}
fn build(r:&Path,flags:&[&str],file:&str,exe:&str){
    let out=format!("build/{exe}.exe");
    let c=spl(r,&[flags,&["compile",file,"-o",&out]].concat());assert_eq!(c.status,Some(0),"{c:?}");
}
fn call(r:&Path,exe:&str,case:&str)->Ran{run(Command::new(r.join(format!("build/{exe}.exe"))).args(["--",case]).current_dir(r))}
/// Each case is a text expression, picked by the program's first argument.
fn program(defs:&str,cases:&[&str])->String{
    let mut s=format!("module app\n{defs}");
    for (i,c) in cases.iter().enumerate(){s+=&format!("case{i} z = {c}\n")}
    let pick=(0..cases.len()).rev().fold("\"?\"".to_owned(),|rest,i|format!("if text.eq at args 0 \"{i}\" case{i} 0 {rest}"));
    s+&format!("main args = {pick}\n")
}

const DEFS:&str=r#"record Row id i64 label text ok bool
record Tag id i64 label text
nums xs = text.join map xs text.from_i64 it ","
show r = text.concat text.concat text.from_i64 Row.id r Row.label r text.from_bool Row.ok r
rows rs = text.join map rs show it "|"
grow xs x = vec.push vec.push xs x + x len xs
place xs i x = if < i len xs put xs i x vec.push xs x
tag r s = Row.with_label r text.concat Row.label r s
twice xs x = grow grow xs x x
as_tag r = Tag.new Row.id r text.concat Row.label r "t"
as_row t = Row.new Tag.id t Tag.label t true
"#;
const CASES:&[&str]=&[
    // Chains, helper calls and branches over one vector state.
    r#"nums fold vec.range 0 6 [] vec.concat vec.push acc it [it len acc]"#,
    r#"nums fold vec.range 0 5 [9 9] put put vec.push acc it 0 + at acc 0 it 1 len acc"#,
    r#"nums fold vec.range 0 5 [] twice acc it"#,
    r#"nums fold [1 0 7 1] [] place acc it * it 10"#,
    r#"nums fold vec.range 0 4 [1] vec.concat acc acc"#,
    r#"nums fold vec.range 0 5 [3] opt.match vec.find acc > it 3 vec.push acc it vec.push acc 8"#,
    r#"nums loop.while 9 [1] < len acc 7 if == % len acc 2 0 vec.push acc at acc 0 vec.push put acc 0 5 len acc"#,
    r#"nums vec.fold_until vec.range 0 9 [] > len acc 4 res.match try.at acc 2 vec.push acc it vec.push acc 1"#,
    // Text: appended pieces may read the text itself.
    r#"fold ["a" "é" "c"] "" text.concat text.concat acc it "\n""#,
    r#"fold ["a" "é" "c"] "x" text.concat text.concat acc text.from_i64 text.len acc text.concat it acc"#,
    r#"fold ["a" "b"] "" text.concat it acc"#,
    // Records and vectors of records.
    r#"show fold vec.range 0 4 Row.new 0 "r" true Row.with_ok Row.with_id tag acc text.from_i64 Row.id acc + Row.id acc it < it 2"#,
    r#"show fold vec.range 0 3 Row.new 0 "r" true Row.new + Row.id acc 1 text.concat Row.label acc Row.label acc not Row.ok acc"#,
    r#"rows fold vec.range 0 3 [] vec.concat acc [Row.new it "k" true tag Row.new len acc "m" false "!"]"#,
    r#"nums map vec.range 0 3 Row.id at [Row.new 4 "a" true Row.new 5 "b" true Row.new 6 "c" true] it"#,
    // Another record type with the same field positions is not the same state.
    r#"show fold vec.range 0 3 Row.new 7 "r" false as_row as_tag acc"#,
    // Long literals.
    r#"nums fold vec.range 0 2 [] vec.concat acc [1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 it]"#,
    // Borrowed matches: the payload is used twice and escapes once.
    r#"nums fold vec.range 0 3 [] vec.concat acc res.match vec.slice [7 8 9] it 1 it [0]"#,
    // Text positions forwards, backwards, outside and with wide scalars.
    r#"nums walk "aé☃𝄞z""#,
    r#"text.join map vec.range -2 7 res.match text.slice "aé☃𝄞z" it 2 it text.from_i64 error.code it "/""#,
    r#"scan "aé☃,b""#,
    r#"nums map ["1" "x"] res.match if text.eq it "x" res.err error.invalid_text text.parse_i64 it it error.code it"#,
    // The first trap stays the same, with its position.
    r#"nums fold vec.range 0 3 [1] put vec.push acc / 1 it 9 / 1 - it 1"#,
    r#"nums fold vec.range 0 3 [1] vec.concat put acc it 2 [/ 1 - it 1]"#,
    r#"nums fold vec.range 0 3 [1] vec.push put vec.push acc 1 + 4 it 0 / 1 0"#,
    r#"nums fold vec.range 0 20 [1] vec.concat acc acc"#,
    r#"nums fold vec.range 0 2 vec.repeat 0 65535 vec.push vec.push acc 1 / 1 0"#,
];
/// Some results by hand, so that the reference itself is checked.
const KNOWN:&[(usize,&str)]=&[(1,"19,6,0,1,2,3,4"),(9,"x1ax4éx1ax10cx1ax4éx1ax"),(18,"-3,97,233,9731,119070,122,-3,-3,122,119070,9731,233,97,-3,122,233,-3,9731"),(20,"3"),(15,"7rttttrue")];
const TEXT_DEFS:&str=r#"walk s = map vec.concat vec.range -1 7 vec.concat [4 3 2 1 0] [9 4 1 5 2] res.match text.at s it it - 0 error.code it
scan s = text.from_i64 loop.while 99 0 and < acc text.len s not res.match text.slice s acc 1 text.eq it "," false + acc 1
"#;

#[test] fn results_and_traps_match_the_plain_compiler(){
    let r=fresh_dir("refine-d");
    fs::write(r.join("app.s20"),program(&format!("{DEFS}{TEXT_DEFS}"),CASES)).unwrap();
    build(&r,&["--dialect","spl20"],"app.s20","plain");build(&r,&["--refine","--dialect","spl20"],"app.s20","refined");
    let mut traps=0;
    for (i,case) in CASES.iter().enumerate(){
        let id=i.to_string();let (a,b)=(call(&r,"plain",&id),call(&r,"refined",&id));
        assert_eq!(a,b,"{case}");
        if let Some((_,want))=KNOWN.iter().find(|(k,_)|*k==i){assert_eq!(b.stdout.trim_end(),*want,"{case}")}
        if b.status==Some(101){traps+=1}else{assert_eq!(b.status,Some(0),"{case}: {b:?}")}
    }
    assert_eq!(traps,5);
}
#[test] fn loops_do_not_copy_their_state(){
    let r=fresh_dir("refine-d-code");
    let src=r#"module app
record Row id i64 label text
export pairs i64 -> [i64]
export lines [text] -> text
export helper i64 -> [i64]
export counts [text] -> dict i64
export label i64 -> Row
export record Row
step xs x = vec.push xs x
pairs n = fold vec.range 0 n [] vec.concat acc [it it]
lines xs = fold xs "" text.concat text.concat acc it "\n"
helper n = fold vec.range 0 n [] step acc it
counts xs = fold xs dict.empty 9 let old opt.match dict.get acc it it 0 dict.set acc it + old 1
label n = fold vec.range 0 n Row.new 0 "" Row.with_label Row.with_id acc it text.concat Row.label acc "x"
"#;
    fs::write(r.join("app.s23"),src).unwrap();
    let rust=expand(&r,"spl23","app.s23");
    for name in ["pairs","lines","helper","counts","label","step"]{
        let f=function(&rust,name);
        for copy in [".to_vec()",".clone()","with_capacity"]{assert!(!f.contains(copy),"{name}: {copy}: {f}")}
    }
    assert!(function(&rust,"helper").contains("c_f_m0_step(v_"));
    // Consuming variants are private and exist only where a loop uses them.
    assert_eq!(rust.matches("fn c_f_").count(),1);assert!(!rust.contains("pub fn c_f_"));
}
#[test] fn reads_borrow_and_text_positions_are_remembered(){
    let r=fresh_dir("refine-d-reads");
    let src=r#"module app
record Row id i64 label text
export ids [Row] -> i64
export near res [i64] i64 -> i64
export codes text -> i64
export once text -> i64
export record Row
ids xs = sum map vec.range 0 len xs Row.id at xs it
near w n = sum map vec.range 0 n res.match w at it 0 0
codes s = sum map vec.range 0 text.len s res.match text.at s it it 0
once s = res.match text.at s 0 it 0
"#;
    fs::write(r.join("app.s20"),src).unwrap();
    let rust=expand(&r,"spl20","app.s20");
    for name in ["ids","near"]{let f=function(&rust,name);assert!(!f.contains(".clone()")&&!f.contains(".to_vec()"),"{f}")}
    let codes=function(&rust,"codes");
    assert!(codes.contains("SplCursor::new()")&&!codes.contains(".nth("),"{codes}");
    // Outside a loop there is nothing to remember.
    assert!(!function(&rust,"once").contains("SplCursor"));
    let plain=spl(&r,&["--dialect","spl20","expand","app.s20"]);assert!(!plain.stdout.contains("SplCursor"));
    // The text of a program does not decide what its code needs.
    fs::write(r.join("text.s20"),"module app\nmain = \"SplCursor::new()\"\n").unwrap();
    assert!(!expand(&r,"spl20","text.s20").contains("struct SplCursor"));
}
#[test] fn nested_lists_borrow_their_rows(){
    let r=fresh_dir("refine-d-nested");
    let src=r#"module app
cell g x y = at at g y x
grid w h = map vec.range 0 h map vec.range 0 w * it 10
total n = let g grid n n sum map vec.range 0 n cell g it it
width g y = len at g y
mark g x y = put g y put at g y x 1
diagonal n = fold vec.range 0 n grid n n self.mark acc it it
main args = let n res.match text.parse_i64 at args 0 it 0 let g diagonal 3 text.join [text.from_i64 total 4 text.from_i64 width g 1 text.join map g text.join map it text.from_i64 it "," "/" text.from_i64 cell g n at at g 0 9] ";"
"#;
    fs::write(r.join("app.s23"),src).unwrap();
    let rust=expand(&r,"spl23","app.s23");
    for name in ["cell","width"]{let f=function(&rust,name);assert!(!f.contains(".clone()")&&!f.contains(".to_vec()"),"{f}")}
    build(&r,&["--dialect","spl23"],"app.s23","app");
    // The inner index traps first: `at at g 0 9` is the second argument.
    let trap=call(&r,"app","1");assert_eq!(trap.status,Some(101),"{trap:?}");assert!(trap.stderr.starts_with("trap[index] at app.s23:8:"),"{trap:?}");
    fs::write(r.join("app.s23"),src.replace("at at g 0 9","1")).unwrap();
    build(&r,&["--dialect","spl23"],"app.s23","app");
    let ok=call(&r,"app","1");assert_eq!((ok.status,ok.stdout.trim_end()),(Some(0),"60;3;1,10,20/0,1,20/0,10,1;1"),"{ok:?}");
}
