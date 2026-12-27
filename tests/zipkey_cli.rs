//! ZIP entries with 192 and 256 bit AES keys, compiled only. The interpreter
//! runs the other cases of the project in run_cli.rs.
mod common;
use common::{spl, Ran};
use std::path::Path;

#[test]
fn longer_aes_keys() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/projects/zipkey-formats-selftest");
    let r = spl(&dir, &["--refine", "project", "test", "full.project"]);
    assert_eq!(r, Ran::new(0, "PASS aes192\nPASS aes256\n2/2 cases passed\n", ""));
}
