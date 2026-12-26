mod common;
use common::{fresh_dir,spl};
use std::fs;
#[test]fn inline_unknown_type_original_column(){
 let r=fresh_dir("compact-origin");
 for (line,word) in [("pub f very_long_parameter_name invalidType -> int = 0","invalidType"),("pub f x opt [MissingType] -> int = 0","MissingType"),("pub f x int -> UnknownRet = x","UnknownRet")]{
 let source=format!("module app\n{line}\nmain = 0\n");fs::write(r.join("bad.s21"),source).unwrap();
 let c=spl(&r,&["--dialect","spl21","check","bad.s21"]);assert_eq!(c.status,Some(1),"{c:?}");
 let col=line.find(word).unwrap()+1;assert!(c.stderr.contains(&format!("bad.s21:2:{col}:")),"{line}: expected col{col}: {c:?}");
 }
}
#[test]fn inline_single_char_type_before_padded_delimiter_column(){
 let r=fresh_dir("compact-origin-delimiter");
 for (line,col) in [
  ("pub f x [P    ] -> int = 0",10),
  ("pub f x opt [P   ] -> int = 0",14),
  ("pub f x res [  P  ] -> int = 0",16),
  ("pub f x int -> res [ P  ] = 0",22),
  ("pub f x {int P   } -> int = 0",14),
 ]{
 assert_eq!(line.find('P'),Some(col-1),"{line}");
 let source=format!("module app\n{line}\nmain = 0\n");fs::write(r.join("bad.s21"),source).unwrap();
 let c=spl(&r,&["--dialect","spl21","check","bad.s21"]);assert_eq!(c.status,Some(1),"{c:?}");
 assert!(c.stderr.contains(&format!("bad.s21:2:{col}:")),"{line}: expected col{col}: {c:?}");
 }
}
