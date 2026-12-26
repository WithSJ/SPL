//! SPL10 borrowed owned-sequence iteration: native parity with SPL9, early
//! exit, exact traps, and owned results wherever an item escapes.
mod common;
use common::{fresh_dir,run,spl,Ran};
use std::{fs,path::Path,process::Command};

/// Writes `body` below a one-line module header, so body line N is file line N+1.
fn put(root:&Path,dialect:&str,body:&str)->String{
    let file=format!("main.{}",dialect.replace("spl","s"));
    fs::write(root.join(&file),format!("module app\n{body}\n")).unwrap();
    file
}
fn expand(root:&Path,dialect:&str,body:&str)->String{
    let file=put(root,dialect,body);
    let c=spl(root,&["--dialect",dialect,"expand",&file]);
    assert_eq!(c.status,Some(0),"{dialect}: {body}\n{}",c.stderr);
    c.stdout
}
fn native(root:&Path,dialect:&str,body:&str)->Ran{
    let file=put(root,dialect,body);let out=format!("build/{dialect}.exe");
    let c=spl(root,&["--dialect",dialect,"compile",&file,"-o",&out]);
    assert_eq!(c.status,Some(0),"{dialect}: {body}\n{}",c.stderr);
    run(&mut Command::new(root.join(out)))
}
/// Both backends must succeed with exactly the expected output.
fn parity(root:&Path,body:&str,want:&str){
    let want=Ran::new(0,want,"");
    assert_eq!(native(root,"spl9",body),want,"spl9: {body}");
    assert_eq!(native(root,"spl10",body),want,"spl10: {body}");
}
/// `body` is one line with a single `/`, which is the expected trap site.
fn div_trap(root:&Path,body:&str){
    assert_eq!(body.matches('/').count(),1,"ambiguous trap site: {body}");
    let col=body[..body.find('/').unwrap()].chars().count()+1;
    let want=Ran::new(101,"",&format!("trap[div-by-zero] at main.s10:2:{col}\n"));
    let old=native(root,"spl9",body);let new=native(root,"spl10",body);
    assert_eq!(new,want,"spl10: {body}");
    assert_eq!(Ran{stderr:old.stderr.replace(".s9:",".s10:"),..old},new,"parity: {body}");
}
fn clones_every_item(rust:&str)->bool{
    rust.split_whitespace().collect::<String>().contains(".iter().cloned()")
}

#[test]
fn read_only_predicates_exit_early_without_cloning_items(){
    let root=fresh_dir("spl10-claude-early-exit");
    // The final item would divide by zero if its predicate were evaluated.
    for (body,want) in [
        (r#"main = vec.find_index ["abc" "a" ""] == 1 / 1 text.len it"#,"Some(1)\n"),
        (r#"main = any ["abc" "a" ""] == 1 / 1 text.len it"#,"true\n"),
        ("record Item n i64 on bool\nmain = vec.find_index [Item.new 3 true Item.new 1 false Item.new 0 true] == 1 / 1 Item.n it","Some(1)\n"),
    ]{
        parity(&root,body,want);
        assert!(clones_every_item(&expand(&root,"spl9",body)),"spl9 baseline changed: {body}");
        let new=expand(&root,"spl10",body);
        assert!(!clones_every_item(&new),"eager item clone: {body}");
        // Nothing escapes here, so a clone moved into the predicate is also wrong.
        assert!(!new.contains(".clone()"),"clone in read-only predicate: {body}");
    }
    parity(&root,r#"main = vec.find ["abc" "a" ""] == 1 / 1 text.len it"#,"Some(\"a\")\n");
    // Reaching the bad item before a match must still trap.
    div_trap(&root,r#"main = vec.find_index ["abc" "" "a"] == 1 / 1 text.len it"#);
    div_trap(&root,r#"main = any ["abc" "" "a"] == 1 / 1 text.len it"#);
}

#[test]
fn escaping_text_and_record_items_become_independent_values(){
    let root=fresh_dir("spl10-claude-escape");
    parity(&root,r#"main = map ["a\nb" "é" ""] it"#,"[\"a\\nb\", \"é\", \"\"]\n");
    // The source sequence stays usable after its items have been copied out.
    parity(&root,"twice xs = vec.concat map xs it xs\nmain = twice [\"a\" \"b\"]","[\"a\", \"b\", \"a\", \"b\"]\n");
    // Escapes through a call argument and through a growing accumulator.
    parity(&root,"mark s = text.concat s \"!\"\nmain = map [\"a\" \"b\"] mark it","[\"a!\", \"b!\"]\n");
    parity(&root,r#"main = fold ["a" "b"] ["z"] vec.push acc it"#,"[\"z\", \"a\", \"b\"]\n");
    parity(&root,"record Item n i64 on bool\nmain = map [Item.new 1 true Item.new 2 false] it",
        "[app.Item { n: 1, on: true }, app.Item { n: 2, on: false }]\n");
    // Updating a copied record must not change the borrowed original.
    parity(&root,"record Item n i64 on bool\nboth xs = vec.concat map xs Item.with_n it + Item.n it 10 xs\nmain = both [Item.new 1 true]",
        "[app.Item { n: 11, on: true }, app.Item { n: 1, on: true }]\n");
}

#[test]
fn nested_iterators_resolve_it_to_the_correct_item(){
    let root=fresh_dir("spl10-claude-nested");
    // Outer text item seeds the fold; the inner item is an i64.
    parity(&root,r#"main = map ["ab" "c"] fold [1 2] it text.concat acc text.from_i64 it"#,"[\"ab12\", \"c12\"]\n");
    // Outer item before and after an inner keep (split input, join separator).
    parity(&root,r#"main = map ["a,b,c" "b,b"] text.join keep text.split it "," not text.eq it "b" it"#,"[\"aa,b,cc\", \"\"]\n");
    // Inner any inside an outer keep; the outer item is what gets selected.
    parity(&root,r#"main = keep ["x,y" "a,b" "b,c"] any text.split it "," text.eq it "b""#,"[\"a,b\", \"b,c\"]\n");
    // Inner keep inside an outer fold, with the outer item as the separator.
    parity(&root,r#"main = fold ["bab" "b"] "" text.concat acc text.join keep text.split it "" text.eq it "b" it"#,"bbabbb\n");
    // Some binds the found inner item; None still sees the outer item.
    parity(&root,r#"main = map ["ab" "cd"] opt.match vec.find text.split it "" text.eq it "b" it it"#,"[\"b\", \"cd\"]\n");
}

#[test]
fn keep_and_find_return_exact_selected_values(){
    let root=fresh_dir("spl10-claude-selected");
    parity(&root,r#"main = keep ["ab" "b" "bc"] text.starts it "b""#,"[\"b\", \"bc\"]\n");
    parity(&root,r#"main = keep ["ab"] text.eq it "z""#,"[]\n");
    parity(&root,r#"main = vec.find ["ab" "b" "bc"] text.starts it "b""#,"Some(\"b\")\n");
    parity(&root,r#"main = vec.find ["ab"] text.eq it "z""#,"None\n");
    let items="record Item n i64 on bool\nitems = [Item.new 1 false Item.new 3 true Item.new 5 true]\n";
    parity(&root,&format!("{items}main = keep items Item.on it"),
        "[app.Item { n: 3, on: true }, app.Item { n: 5, on: true }]\n");
    parity(&root,&format!("{items}main = vec.find items > Item.n it 1"),"Some(app.Item { n: 3, on: true })\n");
}

#[test]
fn text_accumulator_stays_optimized_and_trap_sites_are_exact(){
    let root=fresh_dir("spl10-claude-state");
    let direct=r#"main = fold ["a" "b"] "" text.concat acc it"#;
    parity(&root,direct,"ab\n");
    assert!(clones_every_item(&expand(&root,"spl9",direct)),"spl9 baseline changed");
    // Items are borrowed and the state is moved, so neither needs a clone.
    let new=expand(&root,"spl10",direct);
    assert!(!clones_every_item(&new)&&!new.contains(".clone()"),"direct text fold clones");
    // A suffix may read the old state before that state is moved.
    parity(&root,r#"main = fold ["a" "b"] "" text.concat acc text.concat acc it"#,"aab\n");
    // The stop item skips its own body and everything after it.
    parity(&root,r#"main = vec.fold_until ["a" "stop" ""] "" text.eq it "stop" text.concat acc text.from_i64 / 1 text.len it"#,"1\n");
    div_trap(&root,r#"main = fold ["a" ""] "x" text.concat acc text.from_i64 / 1 text.len it"#);
    div_trap(&root,r#"main = map ["a" ""] text.from_i64 / 1 text.len it"#);
    div_trap(&root,r#"main = sum map ["a" ""] / 1 text.len it"#);
}
