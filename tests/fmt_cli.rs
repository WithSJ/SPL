mod common;

use common::{Ran, fresh_dir, spl};
use spl::{spl12_manifest, spm};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn put(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap()
}

#[test]
fn whitespace_comments_and_literal_spellings() {
    let dir = fresh_dir("whitespace");
    let input = concat!(
        "\u{feff} \r\n\r\n\t#:  docs\t #  1  \r\n  module\t demo#here \r\n",
        " record  Pair  x i64   b bool \t\r\n",
        " export  pair [ i64 ]-> { i64  bool }# sig\r\n",
        "\t\r\n\r\n  \r\n  #  \" # [   ] = \t\r\n",
        "pair  v={ at v  0   <=   2 len v  }\r\n",
        "msg=text.concat\"  #  \\\"\\\\\\n\\r\\t 雪  \"\"#\"#  tail   #\t\r\n",
        "grid=[ [ 007 -0 ][ ]  ] \t\r\n",
        "pick  cmp / 2  a b=if cmp a b/ a 2 b\r\n",
        "main=let x -0.50E+03 +. x 1.00\r\n\r\n \t\r\n",
    );
    let expected = concat!(
        "#:  docs\t #  1\nmodule demo #here\nrecord Pair x i64 b bool\n",
        "export pair [i64] -> {i64 bool} # sig\n\n#  \" # [   ] =\n",
        "pair v = {at v 0 <= 2 len v}\n",
        "msg = text.concat \"  #  \\\"\\\\\\n\\r\\t 雪  \" \"#\" #  tail   #\n",
        "grid = [[007 -0] []]\npick cmp/2 a b = if cmp a b / a 2 b\nmain = let x -0.50E+03 +. x 1.00\n",
    );
    put(&dir, "app.s23", input);
    for _ in 0..2 {
        assert_eq!(spl(&dir, &["fmt", "app.s23"]), Ran::new(0, "", ""));
        assert_eq!(read(&dir, "app.s23"), expected);
    }
}

#[test]
fn check_lists_only_changed_files_and_writes_nothing() {
    let dir = fresh_dir("check");
    let dirty = "module app\nf a=-a-1";
    let clean = "module app\nf a = - a -1\n";
    put(&dir, "first.s2", dirty);
    put(&dir, "clean.s11", clean);
    put(&dir, "last.s22", dirty);
    let check = ["fmt", "--check", "first.s2", "clean.s11", "last.s22", "./last.s22"];
    assert_eq!(spl(&dir, &check), Ran::new(1, "would change first.s2\nwould change last.s22\n", ""));
    assert_eq!(read(&dir, "first.s2"), dirty);
    assert_eq!(read(&dir, "last.s22"), dirty);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
    assert_eq!(spl(&dir, &["fmt", "first.s2", "last.s22"]), Ran::new(0, "", ""));
    assert_eq!(read(&dir, "first.s2"), clean);
    assert_eq!(read(&dir, "last.s22"), clean);
    assert_eq!(spl(&dir, &check), Ran::new(0, "", ""));
}

#[test]
fn all_source_extensions() {
    let dir = fresh_dir("extensions");
    let names: Vec<_> = (2..=23).map(|n| format!("file.s{n}")).collect();
    let mut args = vec!["fmt"];
    for name in &names {
        put(&dir, name, "module   demo\nmain=1");
        args.push(name);
    }
    assert_eq!(spl(&dir, &args), Ran::new(0, "", ""));
    for name in names {
        assert_eq!(read(&dir, &name), "module demo\nmain = 1\n");
    }
}

#[test]
fn refuses_to_turn_a_definition_into_metadata() {
    let dir = fresh_dir("tokens");
    // Adding a space after the name makes the loader see a record declaration.
    let source = "module demo\nrecord=1\n";
    put(&dir, "demo.s20", source);
    let result = spl(&dir, &["fmt", "demo.s20"]);
    assert_eq!(result.status, Some(3), "{result:?}");
    assert!(result.stderr.contains("internal error"));
    assert_eq!(read(&dir, "demo.s20"), source);
}

#[test]
fn compact_headers_and_imports() {
    let dir = fresh_dir("compact");
    put(&dir, "lib.s21", "module lib\npub  record P x int\npub  f xs[ int ]->int=sum xs#test");
    put(&dir, "app.s21", "module app\n import  l   lib\nmain=l.f[ 1  2 ]");
    assert_eq!(spl(&dir, &["fmt", "app.s21", "lib.s21"]), Ran::new(0, "", ""));
    assert_eq!(read(&dir, "app.s21"), "module app\nimport l lib\nmain = l.f [1 2]\n");
    assert_eq!(read(&dir, "lib.s21"), "module lib\npub record P x int\npub f xs [int] -> int = sum xs #test\n");
    assert_eq!(spl(&dir, &["--dialect", "spl21", "check", "app.s21"]).status, Some(0));
}

#[test]
fn follows_only_reachable_modules_and_skips_installed_packages() {
    let dir = fresh_dir("project");
    put(&dir, "spl.project", "spl-project 1\ndialect spl23\nentry src/main.s23\noutput build/app.exe\n");
    let main = "module app\nimport  a   src/a.s22#dep\nmain=a.f 4";
    let dep = "module a\nimport b src/b.s20\nexport f i64->i64\nf x=b.g x";
    let leaf = "module b\nimport p pkg/p/p.s20\nexport g i64 -> i64\ng x=p.h x";
    let pkg = "module p\nexport h i64 -> i64\nh x=+ x 1";
    put(&dir, "src/main.s23", main);
    put(&dir, "src/a.s22", dep);
    put(&dir, "src/b.s20", leaf);
    put(&dir, "pkg/p/p.s20", pkg);
    put(&dir, "src/unused.s23", "module unused\nmain=1");
    let check = ["fmt", "--check"];
    let changes = "would change src/main.s23\nwould change src/a.s22\nwould change src/b.s20\n";
    assert_eq!(spl(&dir, &check), Ran::new(1, changes, ""));
    assert_eq!(read(&dir, "src/main.s23"), main);
    assert_eq!(spl(&dir, &["fmt", "src/main.s23"]), Ran::new(0, "", ""));
    assert_eq!(read(&dir, "src/a.s22"), dep);
    assert_eq!(spl(&dir, &["fmt"]), Ran::new(0, "", ""));
    assert_eq!(read(&dir, "src/main.s23"), "module app\nimport a src/a.s22 #dep\nmain = a.f 4\n");
    assert!(read(&dir, "src/a.s22").ends_with("f x = b.g x\n"));
    assert!(read(&dir, "src/b.s20").ends_with("g x = p.h x\n"));
    assert_eq!(read(&dir, "pkg/p/p.s20"), pkg);
    assert_eq!(read(&dir, "src/unused.s23"), "module unused\nmain=1");
    assert_eq!(spl(&dir, &check), Ran::new(0, "", ""));
}

#[test]
fn syntax_errors_use_compiler_diagnostics_and_preserve_the_file() {
    let dir = fresh_dir("errors");
    for expr in ["+ 1", "[1 2", "1 2", "\"oops", "\"bad\\q\""] {
        let bad = format!("module  bad\r\nmain=  {expr}  ");
        put(&dir, "bad.s20", &bad);
        let diagnostic = spl(&dir, &["--dialect", "spl20", "check", "bad.s20"]);
        assert_eq!(diagnostic.status, Some(1));
        assert_eq!(spl(&dir, &["fmt", "bad.s20"]), diagnostic);
        assert_eq!(spl(&dir, &["fmt", "--check", "bad.s20"]), diagnostic);
        assert_eq!(read(&dir, "bad.s20"), bad);
    }
    put(&dir, "good.s20", "module demo\nmain=+ true 1");
    let result = spl(&dir, &["fmt", "bad.s20", "good.s20"]);
    assert_eq!(result.status, Some(1));
    assert_eq!(read(&dir, "good.s20"), "module demo\nmain = + true 1\n");
}

#[test]
fn rejects_unsafe_paths_and_replaces_only_the_named_file() {
    let dir = fresh_dir("paths");
    let original = "module app\nmain=1";
    put(&dir, "a.s20", original);
    fs::hard_link(dir.join("a.s20"), dir.join("other.s20")).unwrap();
    for path in ["../paths/a.s20", "a.spl", "x.s24", "--bad"] {
        assert_eq!(spl(&dir, &["fmt", path]).status, Some(2));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        symlink("a.s20", dir.join("link.s20")).unwrap();
        assert_eq!(spl(&dir, &["fmt", "link.s20"]).status, Some(2));
        fs::set_permissions(dir.join("a.s20"), fs::Permissions::from_mode(0o640)).unwrap();
    }
    let old = fs::metadata(dir.join("a.s20")).unwrap().permissions();
    assert_eq!(spl(&dir, &["fmt", "a.s20"]), Ran::new(0, "", ""));
    assert_eq!(fs::metadata(dir.join("a.s20")).unwrap().permissions(), old);
    assert_eq!(read(&dir, "other.s20"), original);
    assert_eq!(read(&dir, "a.s20"), "module app\nmain = 1\n");
}

#[derive(Default)]
struct Corpus {
    files: Vec<String>,
    entries: Vec<(String, String)>,
}

fn collect(path: &Path, root: &Path, groups: &mut BTreeMap<PathBuf, Corpus>) {
    if path.is_dir() {
        let registry_package = path.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).join("packages"))
            && path.join("spl.package").is_file();
        let root = if path.join("spl.project").is_file() || registry_package {
            path
        } else {
            root
        };
        for child in fs::read_dir(path).unwrap() {
            collect(&child.unwrap().path(), root, groups);
        }
    } else if matches!(path.extension().and_then(|e| e.to_str()), Some("s20" | "s22" | "s23")) {
        let file = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
        groups.entry(root.into()).or_default().files.push(file);
    } else if path.extension().is_some_and(|e| e == "project") {
        let m = spl12_manifest::parse(&fs::read_to_string(path).unwrap()).unwrap();
        if matches!(m.dialect.as_str(), "spl20" | "spl22" | "spl23") {
            groups.entry(root.into()).or_default().entries.push((m.dialect, m.entry));
        }
    }
}

#[test]
fn repository_sources_are_idempotent_and_preserve_project_signatures() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut groups = BTreeMap::new();
    for item in fs::read_dir(repo).unwrap() {
        let item = item.unwrap();
        let name = item.file_name();
        let name = name.to_str().unwrap();
        if matches!(name, "packages" | "examples") || name.starts_with("stdlib") {
            collect(&item.path(), repo, &mut groups);
        }
    }
    let temp = fresh_dir("corpus");
    assert!(groups.values().any(|g| !g.entries.is_empty()));
    for (i, (root, group)) in groups.into_iter().enumerate() {
        let dir = temp.join(i.to_string());
        if root.join("spl.package").is_file() {
            let name = root.parent().unwrap().file_name().unwrap().to_str().unwrap();
            let version = spm::Version::parse(root.file_name().unwrap().to_str().unwrap()).unwrap();
            for p in spm::resolve(&repo.join("packages"), &[(name.into(), version)]).unwrap() {
                for file in p.files {
                    put(&dir, &format!("pkg/{}/{file}", p.name), &read(&p.dir, &file));
                }
            }
        }
        for file in &group.files {
            put(&dir, file, &read(&root, file));
        }
        let signatures = || {
            group.entries.iter().map(|(dialect, entry)| {
                let check = spl(&dir, &["--dialect", dialect, "check", entry]);
                assert_eq!(check.status, Some(0), "{root:?}: {check:?}");
                assert_eq!(check.stdout.lines().count(), 1);
                check.stdout
            }).collect::<Vec<_>>()
        };
        let before = signatures();
        let mut args = vec!["fmt"];
        args.extend(group.files.iter().map(String::as_str));
        assert_eq!(spl(&dir, &args), Ran::new(0, "", ""), "{root:?}");
        assert_eq!(signatures(), before, "{root:?}");
        args.insert(1, "--check");
        assert_eq!(spl(&dir, &args), Ran::new(0, "", ""), "{root:?}");
    }
}
