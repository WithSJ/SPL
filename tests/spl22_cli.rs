mod common;
use common::{fresh_dir,spl,run};
use std::{fs,path::Path,process::Command};
fn put(r:&Path,n:&str,s:&str){let p=r.join(n);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,s).unwrap()}
fn build(r:&Path,b:&str){put(r,"app.s22",&format!("module app\n{b}\n"));let c=spl(r,&["--dialect","spl22","compile","app.s22"]);assert_eq!(c.status,Some(0),"{c:?}")}
fn native(r:&Path)->common::Ran{run(Command::new(r.join("build/app.exe")).current_dir(r))}
#[test]fn order_replace_noop_and_immutable_reuse(){
 let r=fresh_dir("dict-order");
 build(&r,"seed = dict.set dict.empty 2 \"a\" 1\nshow d = text.concat text.join dict.keys d \"|\" text.join map dict.values d text.from_i64 it \"|\"\nreport d = text.join [show d show dict.set dict.set d \"日本\" 2 \"a\" 3 show dict.set_if_room dict.set d \"b\" 4 \"c\" 5] \";\"\nmain = report seed");
 let n=native(&r);assert_eq!(n.status,Some(0),"{n:?}");assert_eq!(n.stdout,"a1;a|日本3|2;a|b1|4\n");
 build(&r,"main = [dict.len dict.set_if_room dict.empty 0 \"x\" 1 opt.match dict.get dict.set dict.empty 1 \"\" 7 \"\" it 0]");
 assert_eq!(native(&r).stdout,"[0, 7]\n");
}
#[test]fn bound_and_eager_trap_precedence(){
 let r=fresh_dir("dict-traps");
 for (body,kind) in [
 ("main = dict.set dict.empty -1 \"x\" 1","limit"),
 ("main = dict.set dict.empty 65537 \"x\" 1","limit"),
 ("main = dict.set dict.set dict.empty 1 \"a\" 1 \"b\" 2","limit"),
 ("main = dict.set_if_room dict.set dict.empty 1 \"a\" 1 \"b\" / 1 0","div-by-zero"),
 ("main = fold [0] dict.set dict.empty 1 \"a\" 9 dict.set acc \"b\" / 1 it","div-by-zero") ]{
 build(&r,body);let n=native(&r);assert_eq!(n.status,Some(101),"{body}: {n:?}");assert!(n.stderr.contains(&format!("trap[{kind}] at app.s22:")), "{n:?}");
 }
 build(&r,"base = fold vec.range 0 65536 dict.empty 65536 dict.set acc text.from_i64 it it\nmain = opt.match dict.get dict.set base \"0\" 7 \"0\" it -1");
 assert_eq!(native(&r).stdout,"7\n");
}
#[test]fn typed_modules_and_copy_record_escape(){
 let r=fresh_dir("dict-modules");
 put(&r,"lib.s22","module store\nrecord P label text n i64\nexport record P\nexport start -> dict P\nexport update dict P text i64 -> dict P\nexport read dict P text -> opt P\nexport name P -> text\nstart = dict.set dict.empty 2 \"alpha\" P.new \"original\" 1\nupdate d key n = dict.set d key P.new key n\nread d key = dict.get d key\nname p = P.label p\n");
 put(&r,"app.s22","module app\nimport s lib.s22\nshow d = text.join map dict.values d s.name it \"|\"\nreport d = text.join [show d show s.update d \"alpha\" 2 opt.match s.read d \"alpha\" s.name it \"missing\"] \";\"\nmain = report s.start\n");
 put(&r,"expected.txt","original;alpha;original\n");
 put(&r,"spl.project","spl-project 1\ndialect spl22\nentry app.s22\noutput build/app.exe\ntest sample\nstdout expected.txt\nend\n");
 assert_eq!(spl(&r,&["project","check"]).status,Some(0));
 let t=spl(&r,&["--refine","project","test"]);assert_eq!(t.status,Some(0),"{t:?}");
 let a=spl(&r,&["--dialect","spl22","expand","app.s22"]);let b=spl(&r,&["--refine","--dialect","spl22","expand","app.s22"]);assert_eq!(a,b);
}
#[test]fn flat_type_and_mode_gates(){
 let r=fresh_dir("dict-invalid");
 for body in [
 "main = dict.len dict.empty 1",
 "main = dict.set dict.empty 1 5 7",
 "main = dict.set dict.empty 1 \"a\" [1]",
 "main = dict.set dict.empty 1 \"a\" opt.some 1",
 "main = [dict.set dict.empty 1 \"a\" 1]",
 "main = res.ok dict.set dict.empty 1 \"a\" 1",
 "export f dict dict i64 -> i64\nf d = 1\nmain = 0",
 "export f dict [i64] -> i64\nf d = 1\nmain = 0",
 "record P x dict i64\nmain = 0"
 ]{put(&r,"bad.s22",&format!("module app\n{body}\n"));let c=spl(&r,&["--dialect","spl22","check","bad.s22"]);assert_eq!(c.status,Some(1),"{body}: {c:?}");}
 put(&r,"old.s20","module app\nmain = dict.set dict.empty 1 \"a\" 1\n");
 assert_eq!(spl(&r,&["--dialect","spl20","check","old.s20"]).status,Some(1));
 put(&r,"oldlib.s20","module lib\nexport x -> i64\nx = 42\n");
 put(&r,"old.s20","module app\nimport dict oldlib.s20\nmain = dict.x\n");
 assert_eq!(spl(&r,&["--dialect","spl20","check","old.s20"]).status,Some(0));
 put(&r,"lib.s22","module lib\nexport x -> i64\nx = 42\n");
 put(&r,"bad.s22","module app\nimport dict lib.s22\nmain = dict.x\n");
 assert_eq!(spl(&r,&["--dialect","spl22","check","bad.s22"]).status,Some(1));
}
#[test]fn other_flat_value_types_and_direct_state(){
 let r=fresh_dir("dict-flat");
 build(&r,"bools = dict.values dict.set dict.empty 1 \"b\" true\nfloats = dict.values dict.set dict.empty 1 \"f\" float.from_i64 2\ntexts = loop.while 2 dict.empty 2 < dict.len acc 2 dict.set acc text.from_i64 dict.len acc \"x\"\nmain = [at bools 0 float.eq at floats 0 float.from_i64 2 == dict.len texts 2]");
 let n=native(&r);assert_eq!(n.stdout,"[true, true, true]\n");
 let a=spl(&r,&["--dialect","spl22","expand","app.s22"]);assert_eq!(a.status,Some(0));assert!(!a.stdout.contains("unsafe{"));
}


#[test]fn direct_state_reads_old_dictionary_before_move(){
 let r=fresh_dir("dict-old-state");
 build(&r,"main = opt.match dict.get fold [1 2 3] dict.empty 1 dict.set acc \"x\" + opt.match dict.get acc \"x\" it 0 it \"x\" it -1");
 assert_eq!(native(&r).stdout,"6\n");
}
