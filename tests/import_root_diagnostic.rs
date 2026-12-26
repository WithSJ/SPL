//! Unresolved project imports explain that paths start at the project root.
mod common;
use common::{Ran, fresh_dir, spl};
use std::{fs, path::Path};

const NOTE: &str = "; import paths are relative to the project root (current working directory), not the importing file";

fn put(root: &Path, name: &str, source: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, source).unwrap();
}
fn main_importing(path: &str) -> String {
    format!("module app\nimport h {path}\nmain = h.twice 21\n")
}
fn check(dir: &Path, dialect: &str, entry: &str) -> Ran {
    spl(dir, &["--dialect", dialect, "check", entry])
}
fn accepted(ran: &Ran) {
    assert_eq!(ran.status, Some(0), "{ran:?}");
    assert!(ran.stdout.contains("app.main"), "{ran:?}");
    assert_eq!(ran.stderr, "");
}
/// The OS wording between `prefix` and the note is host-specific.
fn rejected_with_note(ran: &Ran, prefix: &str) {
    assert_eq!(ran.status, Some(1), "{ran:?}");
    assert_eq!(ran.stdout, "");
    assert!(ran.stderr.starts_with(prefix), "{ran:?}");
    assert!(ran.stderr.ends_with(&format!("{NOTE}\n")), "{ran:?}");
    assert_eq!(ran.stderr.matches(NOTE).count(), 1, "{ran:?}");
}
fn rejected_without_note(ran: &Ran, prefix: &str) {
    assert_eq!(ran.status, Some(1), "{ran:?}");
    assert!(ran.stderr.starts_with(prefix), "{ran:?}");
    assert!(!ran.stderr.contains("import paths are relative"), "{ran:?}");
}

#[test]
fn canonical_import_root() {
    let root = fresh_dir("import-root-s20");
    put(&root, "src/helper.s20", "module helper\nexport twice i64 -> i64\ntwice x = * x 2\n");

    put(&root, "src/main.s20", &main_importing("helper.s20"));
    rejected_with_note(
        &check(&root, "spl20", "src/main.s20"),
        "spl20: src/main.s20:2:1: import `h`: helper.s20:1:1: cannot open `helper.s20`: ",
    );
    // The same source is valid when `src` is itself the project root.
    let from_src = check(&root.join("src"), "spl20", "main.s20");
    accepted(&from_src);

    put(&root, "src/main.s20", &main_importing("src/helper.s20"));
    let from_root = check(&root, "spl20", "src/main.s20");
    accepted(&from_root);
    assert_eq!(from_root, from_src);

    put(&root, "src/main.s20", &main_importing("../helper.s20"));
    rejected_with_note(
        &check(&root, "spl20", "src/main.s20"),
        "spl20: src/main.s20:2:1: import `h`: ../helper.s20:1:1: `../helper.s20` is not a plain relative path;",
    );
}

#[test]
fn compact_import_root() {
    let root = fresh_dir("import-root-s21");
    put(&root, "src/helper.s21", "module helper\npub twice x int -> int = * x 2\n");

    put(&root, "src/main.s21", &main_importing("helper"));
    rejected_with_note(
        &check(&root, "spl21", "src/main.s21"),
        "spl21: src/main.s21:2:1: import `h`: helper.s21:1:1: cannot open `helper.s21`: ",
    );
    let from_src = check(&root.join("src"), "spl21", "main.s21");
    accepted(&from_src);

    put(&root, "src/main.s21", &main_importing("src/helper"));
    let from_root = check(&root, "spl21", "src/main.s21");
    accepted(&from_root);
    assert_eq!(from_root, from_src);

    put(&root, "src/main.s21", &main_importing("../helper"));
    rejected_with_note(
        &check(&root, "spl21", "src/main.s21"),
        "spl21: src/main.s21:2:1: `../helper` is not a plain relative import path;",
    );
}

#[test]
fn nested_chain_has_one_note() {
    let root = fresh_dir("import-root-nested");
    put(&root, "src/main.s20", "module app\nimport m src/mid.s20\nmain = 1\n");
    put(&root, "src/mid.s20", "module mid\n\nimport h helper.s20\nf x = x\n");
    rejected_with_note(
        &check(&root, "spl20", "src/main.s20"),
        "spl20: src/main.s20:2:1: import `m`: src/mid.s20:3:1: import `h`: helper.s20:1:1: cannot open `helper.s20`: ",
    );
}

#[test]
fn other_failures_have_no_note() {
    let root = fresh_dir("import-root-other");
    rejected_without_note(
        &check(&root, "spl20", "missing.s20"),
        "spl20: missing.s20:1:1: cannot open `missing.s20`: ",
    );
    put(&root, "main.s20", &main_importing("bad.s20"));
    put(&root, "bad.s20", "twice x = * x 2\n");
    rejected_without_note(
        &check(&root, "spl20", "main.s20"),
        "spl20: main.s20:2:1: import `h`: bad.s20:1:1: first declaration must be `module NAME`",
    );
}
