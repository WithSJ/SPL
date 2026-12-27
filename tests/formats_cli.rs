//! Selftest cases too slow for the interpreter of a debug build, compiled only.
//! The interpreter runs the other cases of these projects in run_cli.rs.
mod common;
use common::{spl, Ran};
use std::path::Path;

fn full(project: &str, cases: &[&str]) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/projects").join(project);
    let r = spl(&dir, &["--refine", "project", "test", "full.project"]);
    let passed: String = cases.iter().map(|c| format!("PASS {c}\n")).collect();
    assert_eq!(r, Ran::new(0, &format!("{passed}{n}/{n} cases passed\n", n = cases.len()), ""));
}

#[test]
fn zip_passwords() {
    full("zipkey-formats-selftest", &["aes192", "aes256", "aes128", "empty", "wrong", "damaged"]);
}

#[test]
fn office_files_over_64_kib() {
    full("big-formats-selftest", &["rows_read", "rows_again", "strings_read", "strings_again", "stores"]);
}
