//! SPL23 records with list fields: `record Img w i64 h i64 px [i64]`.
mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn exec(r:&Path,b:&str)->common::Ran{
    let _=fs::remove_file(r.join("build/app.exe"));
    put(r,"app.s23",&format!("module app\n{b}\n"));
    let c=spl(r,&["--dialect","spl23","compile","app.s23"]);assert_eq!(c.status,Some(0),"{b}: {c:?}");
    run(Command::new(r.join("build/app.exe")).current_dir(r))
}
fn out(r:&Path,b:&str)->String{let n=exec(r,b);assert_eq!(n.status,Some(0),"{b}: {n:?}");n.stdout}
#[test]fn fields_new_get_with(){
    let r=fresh_dir("rl23-basic");
    assert_eq!(out(&r,"record Img w i64 h i64 px [i64]\nmain = Img.new 2 1 [7 9]"),"app.Img { w: 2, h: 1, px: [7, 9] }\n");
    assert_eq!(out(&r,"record Img w i64 h i64 px [i64]\nmain = let m Img.new 2 1 [7 9] [Img.w m sum Img.px m len Img.px Img.with_px m [1 2 3]]"),"[2, 16, 3]\n");
    assert_eq!(out(&r,"record P ok [bool] n i64\nmain = P.ok P.new [true false] 3"),"[true, false]\n");
    assert_eq!(out(&r,"record P xs [f64]\nmain = res.match float.sum P.xs P.new [1.5 2.5] float.to_text it \"bad\""),"4\n");
}
#[test]fn text_lists_and_records_in_lists(){
    let r=fresh_dir("rl23-text");
    assert_eq!(out(&r,"record Doc title text tags [text]\nmain = map [Doc.new \"a\" [\"x\" \"y\"] Doc.new \"b\" []] len Doc.tags it"),"[2, 0]\n");
    assert_eq!(out(&r,"record Doc title text tags [text]\nadd d t = Doc.with_tags d vec.push Doc.tags d t\nmain = Doc.tags add Doc.new \"a\" [\"x\"] \"y\""),"[\"x\", \"y\"]\n");
}
#[test]fn across_modules(){
    let r=fresh_dir("rl23-modules");
    put(&r,"lib/img.s23","module img\nrecord Img w i64 px [i64]\nexport record Img\nexport make i64 -> Img\nexport total Img -> i64\nmake w = Img.new w vec.repeat 1 w\ntotal m = sum Img.px m\n");
    assert_eq!(out(&r,"import i lib/img.s23\nmain = i.total i.make 5"),"5\n");
}
#[test]fn older_dialects_are_unchanged(){
    let r=fresh_dir("rl23-gates");
    put(&r,"old.s22","module app\nrecord P xs [i64]\nmain = 1\n");
    assert_eq!(spl(&r,&["--dialect","spl22","check","old.s22"]).status,Some(1));
}
