//! End-to-end tests for the `spm` package manager binary.

mod common;

use common::{Ran, fresh_dir, run};
use std::fs;
use std::path::Path;
use std::process::Command;

fn spm(dir: &Path, args: &[&str]) -> Ran {
    run(Command::new(env!("CARGO_BIN_EXE_spm"))
        .current_dir(dir)
        .env_remove("SPM_REGISTRY")
        .args(args))
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A registry with `base 1.0.0`, `base 1.1.0` and `top 0.1.0` (needs base 1.0.0).
fn registry(root: &Path) {
    let reg = root.join("reg");
    write(
        &reg.join("base/1.0.0/spl.package"),
        "spl-package 1\nname base\nversion 1.0.0\ndialect spl20\nsummary basic numbers\nfile base.s20\n",
    );
    write(&reg.join("base/1.0.0/base.s20"), "module base\nexport two -> i64\ntwo = 2\n");
    write(
        &reg.join("base/1.1.0/spl.package"),
        "spl-package 1\nname base\nversion 1.1.0\ndialect spl20\nsummary basic numbers\nfile base.s20\n",
    );
    write(&reg.join("base/1.1.0/base.s20"), "module base\nexport two -> i64\ntwo = + 1 1\n");
    write(
        &reg.join("top/0.1.0/spl.package"),
        "spl-package 1\nname top\nversion 0.1.0\ndialect spl20\nsummary uses base\nfile top.s20\nrequire base 1.0.0\n",
    );
    write(
        &reg.join("top/0.1.0/top.s20"),
        "module top\nimport b pkg/base/base.s20\nexport four -> i64\nfour = * 2 b.two\n",
    );
}

#[test]
fn version_and_usage() {
    let dir = fresh_dir("spm-version");
    assert_eq!(spm(&dir, &["--version"]), Ran::new(0, "spm 0.1.0\n", ""));
    let ran = spm(&dir, &["bogus"]);
    assert_eq!(ran.status, Some(2));
    assert!(ran.stderr.starts_with("spm: usage: spm"));
    let ran = spm(&dir, &["search"]);
    assert_eq!(ran.status, Some(2));
    assert!(ran.stderr.contains("no registry"));
}

#[test]
fn search_and_info_show_newest_and_exports() {
    let dir = fresh_dir("spm-search");
    registry(&dir);
    assert_eq!(
        spm(&dir, &["--registry", "reg", "search"]),
        Ran::new(0, "base 1.1.0 spl20  basic numbers\ntop 0.1.0 spl20  uses base\n", "")
    );
    assert_eq!(
        spm(&dir, &["--registry", "reg", "search", "uses"]),
        Ran::new(0, "top 0.1.0 spl20  uses base\n", "")
    );
    assert_eq!(
        spm(&dir, &["--registry", "reg", "info", "top"]),
        Ran::new(
            0,
            "top 0.1.0 spl20  uses base\nrequire base 1.0.0\nimport pkg/top/top.s20\n  import b pkg/base/base.s20\n  export four -> i64\n",
            ""
        )
    );
    let ran = spm(&dir, &["--registry", "reg", "info", "base", "9.9.9"]);
    assert_eq!(ran, Ran::new(1, "", "spm: package base 9.9.9 is not in the registry\n"));
}

#[test]
fn add_install_verify_and_compile() {
    let dir = fresh_dir("spm-install");
    registry(&dir);
    assert_eq!(
        spm(&dir, &["--registry", "reg", "add", "top"]),
        Ran::new(0, "added top 0.1.0; run spm install\n", "")
    );
    assert_eq!(
        fs::read_to_string(dir.join("spl.deps")).unwrap(),
        "spm-deps 1\nregistry reg\nrequire top 0.1.0\n"
    );
    assert_eq!(
        spm(&dir, &["install"]),
        Ran::new(0, "base 1.0.0\ntop 0.1.0\ninstalled 2 packages, 4 files changed\n", "")
    );
    // The older base was chosen because top requires exactly 1.0.0.
    assert_eq!(fs::read_to_string(dir.join("pkg/base/base.s20")).unwrap(), "module base\nexport two -> i64\ntwo = 2\n");
    let lock = fs::read_to_string(dir.join("spl.lock")).unwrap();
    assert!(lock.starts_with("spm-lock 1\n"));
    assert!(lock.contains("package base 1.0.0\nfile pkg/base/spl.package "));
    assert_eq!(spm(&dir, &["verify"]), Ran::new(0, "ok: 2 packages, 4 files match spl.lock\n", ""));
    assert_eq!(spm(&dir, &["list"]), Ran::new(0, "base 1.0.0\ntop 0.1.0\n", ""));
    assert_eq!(
        spm(&dir, &["install"]),
        Ran::new(0, "base 1.0.0\ntop 0.1.0\ninstalled 2 packages, 0 files changed\n", "")
    );

    // The installed packages work with ordinary root-relative imports.
    write(&dir.join("main.s20"), "module app\nimport t pkg/top/top.s20\nmain = t.four\n");
    let ran = common::spl(&dir, &["--refine", "--dialect", "spl20", "check", "main.s20"]);
    assert_eq!(ran.status, Some(0), "{ran:?}");
}

#[test]
fn verify_and_install_refuse_local_edits() {
    let dir = fresh_dir("spm-drift");
    registry(&dir);
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire base 1.1.0\n");
    assert_eq!(spm(&dir, &["install"]).status, Some(0));
    fs::write(dir.join("pkg/base/base.s20"), "module base\nexport two -> i64\ntwo = 3\n").unwrap();
    assert_eq!(spm(&dir, &["verify"]), Ran::new(1, "", "spm: changed pkg/base/base.s20\n"));
    let ran = spm(&dir, &["install"]);
    assert_eq!(ran.status, Some(1));
    assert!(ran.stderr.contains("installed files differ from spl.lock"), "{ran:?}");
    // A missing file is reported and restored by install.
    fs::remove_file(dir.join("pkg/base/base.s20")).unwrap();
    assert_eq!(spm(&dir, &["verify"]), Ran::new(1, "", "spm: missing pkg/base/base.s20\n"));
    assert_eq!(spm(&dir, &["install"]).status, Some(0));
    assert_eq!(spm(&dir, &["verify"]).status, Some(0));
}

#[test]
fn install_refuses_unmanaged_files_and_conflicts() {
    let dir = fresh_dir("spm-conflict");
    registry(&dir);
    write(&dir.join("pkg/base/base.s20"), "module base\nmine = 1\n");
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire base 1.0.0\n");
    let ran = spm(&dir, &["install"]);
    assert_eq!(ran, Ran::new(1, "", "spm: `pkg/base/base.s20` exists and is not managed by spm\n"));
    assert_eq!(fs::read_to_string(dir.join("pkg/base/base.s20")).unwrap(), "module base\nmine = 1\n");

    let other = fresh_dir("spm-conflict-versions");
    registry(&other);
    write(&other.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire base 1.1.0\nrequire top 0.1.0\n");
    let ran = spm(&other, &["install"]);
    assert_eq!(
        ran,
        Ran::new(1, "", "spm: top 0.1.0 requires base 1.0.0, but base 1.1.0 is already required\n")
    );
    assert!(!other.join("pkg").exists());
}

#[test]
fn dropped_packages_are_removed() {
    let dir = fresh_dir("spm-drop");
    registry(&dir);
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire top 0.1.0\n");
    assert_eq!(spm(&dir, &["install"]).status, Some(0));
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire base 1.0.0\n");
    assert_eq!(
        spm(&dir, &["install"]),
        Ran::new(0, "base 1.0.0\ninstalled 1 packages, 2 files changed\n", "")
    );
    assert!(!dir.join("pkg/top").exists());
    assert_eq!(spm(&dir, &["list"]), Ran::new(0, "base 1.0.0\n", ""));
}

#[test]
fn bad_manifests_are_rejected() {
    let dir = fresh_dir("spm-bad");
    registry(&dir);
    write(
        &dir.join("reg/evil/1.0.0/spl.package"),
        "spl-package 1\nname evil\nversion 1.0.0\ndialect spl20\nfile ../escape.s20\n",
    );
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire evil 1.0.0\n");
    let ran = spm(&dir, &["install"]);
    assert_eq!(ran.status, Some(1));
    assert!(ran.stderr.contains("invalid or repeated file `../escape.s20`"), "{ran:?}");
    write(&dir.join("spl.deps"), "spm-deps 1\nrequire base 1.0.0\nrequire base 1.1.0\n");
    let ran = spm(&dir, &["--registry", "reg", "install"]);
    assert_eq!(ran, Ran::new(1, "", "spm: spl.deps:3: base is required twice\n"));
}

/// Every package in the repository registry has a valid manifest.
#[test]
fn repository_registry_is_valid() {
    let reg = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let ran = run(Command::new(env!("CARGO_BIN_EXE_spm")).arg("--registry").arg(&reg).arg("search"));
    assert_eq!(ran.status, Some(0), "{ran:?}");
    assert!(ran.stdout.contains("vec3 0.1.0 spl20"), "{ran:?}");
}

#[test]
fn ai_docs_index_doc_and_function() {
    let dir = fresh_dir("spm-ai-docs");
    write(&dir.join("reg/geo/1.0.0/spl.package"), "spl-package 1\nname geo\nversion 1.0.0\ndialect spl20\nsummary fallback\nfile geo.s20\n");
    write(
        &dir.join("reg/geo/1.0.0/geo.s20"),
        "module geo\n#: Tiny geometry.\nrecord P x i64 y i64\nexport record P\n#: point from x y\nexport p i64 i64 -> P\n#: x*x+y*y\nexport len2 P -> i64\np a b = P.new a b\nlen2 q = + * P.x q P.x q * P.y q P.y q\n",
    );
    let ran = spm(&dir, &["--registry", "reg", "index"]);
    assert_eq!(ran.stdout, "# SPL packages. spm doc NAME: functions. spm doc NAME.FN: one function.\ngeo: Tiny geometry.\n");
    assert_eq!(
        spm(&dir, &["--registry", "reg", "doc", "geo"]),
        Ran::new(0, "geo 1.0.0: Tiny geometry.\nimport ALIAS pkg/geo/geo.s20\nrecord P\np i64 i64 -> P: point from x y\nlen2 P -> i64: x*x+y*y\n", "")
    );
    assert_eq!(
        spm(&dir, &["--registry", "reg", "doc", "geo.len2"]),
        Ran::new(0, "geo.len2 P -> i64\nx*x+y*y\nlen2 q = + * P.x q P.x q * P.y q P.y q\n", "")
    );
    let ran = spm(&dir, &["--registry", "reg", "doc", "geo.nope"]);
    assert_eq!(ran, Ran::new(1, "", "spm: geo has no exported `nope`; run spm doc geo\n"));
    assert!(spm(&dir, &["guide"]).stdout.starts_with("SPM: SPL libraries for AI."));
}

/// A library with several modules: index > library > module > function.
#[test]
fn ai_docs_library_modules() {
    let dir = fresh_dir("spm-ai-docs-modules");
    write(&dir.join("reg/img/1.0.0/spl.package"), "spl-package 1\nname img\nversion 1.0.0\ndialect spl20\nsummary Images: aa bb.\nfile aa.s20\nfile bb.s20\n");
    write(&dir.join("reg/img/1.0.0/aa.s20"), "module aa\n#: Format AA.\n#: one\nexport f i64 -> i64\nf n = n\n");
    write(&dir.join("reg/img/1.0.0/bb.s20"), "module bb\n#: Format BB.\n#: two\nexport g i64 -> i64\ng n = + n 1\n");
    let doc = |target: &str| spm(&dir, &["--registry", "reg", "doc", target]);
    assert!(spm(&dir, &["--registry", "reg", "index"]).stdout.ends_with("\nimg: Images: aa bb.\n"));
    assert_eq!(
        doc("img"),
        Ran::new(0, "img 1.0.0: Images: aa bb.\nimport ALIAS pkg/img/MODULE.s20\nmodules, see spm doc img/MODULE:\naa: Format AA.\nbb: Format BB.\n", "")
    );
    let module = Ran::new(0, "img/bb 1.0.0: Format BB.\nimport ALIAS pkg/img/bb.s20\ng i64 -> i64: two\n", "");
    assert_eq!(doc("img/bb"), module);
    assert_eq!(doc("bb"), module);
    assert_eq!(doc("img/bb.g"), Ran::new(0, "img/bb.g i64 -> i64\ntwo\ng n = + n 1\n", ""));
    assert_eq!(doc("img/cc"), Ran::new(1, "", "spm: img has no module `cc`; run spm doc img\n"));
}

/// Every module of the registry has a `#:` line and one for every export, and type-checks.
#[test]
fn repository_packages_are_documented_and_check() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let dir = fresh_dir("spm-packages-check");
    let mut modules = Vec::new();
    for package in fs::read_dir(&root).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()) {
        let mut versions: Vec<_> = fs::read_dir(&package).unwrap().map(|e| e.unwrap().path()).collect();
        versions.sort();
        let name = package.file_name().unwrap().to_str().unwrap().to_owned();
        for file in fs::read_dir(versions.last().unwrap()).unwrap().map(|e| e.unwrap().path()) {
            let dialect = match file.extension().and_then(|e| e.to_str()) {
                Some("s20") => "spl20",
                Some("s23") => "spl23",
                _ => continue,
            };
            let text = fs::read_to_string(&file).unwrap();
            let (doc, items) = spl::spm::api(&text);
            assert!(!doc.is_empty(), "{}: no module line", file.display());
            for item in items.iter().filter(|i| !i.sig.starts_with("record ")) {
                assert!(!item.doc.is_empty(), "{}: {} is undocumented", file.display(), item.name);
            }
            let relative = format!("pkg/{name}/{}", file.file_name().unwrap().to_str().unwrap());
            write(&dir.join(&relative), &text);
            modules.push((dialect, relative));
        }
    }
    for (dialect, module) in modules {
        let ran = run(Command::new(env!("CARGO_BIN_EXE_spl"))
            .current_dir(&dir)
            .args(["--refine", "--dialect", dialect, "check", &module]));
        assert_eq!(ran.status, Some(0), "{module}: {ran:?}");
    }
}

/// packages/llms.txt is the generated guide plus index.
#[test]
fn repository_llms_txt_is_current() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let reg = root.join("packages");
    let guide = run(Command::new(env!("CARGO_BIN_EXE_spm")).arg("guide")).stdout;
    let index = run(Command::new(env!("CARGO_BIN_EXE_spm")).arg("--registry").arg(&reg).arg("index")).stdout;
    let file = fs::read_to_string(reg.join("llms.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(file, format!("{guide}\n{index}"), "regenerate packages/llms.txt");
}

#[test]
fn newest_version_fits_the_project_dialect() {
    let dir = fresh_dir("spm-dialects");
    let reg = dir.join("reg");
    registry(&dir);
    write(
        &reg.join("base/2.0.0/spl.package"),
        "spl-package 1\nname base\nversion 2.0.0\ndialect spl23\nsummary basic numbers\nfile base.s23\n",
    );
    write(&reg.join("base/2.0.0/base.s23"), "module base\nexport two -> i64\ntwo = let a 1 + a a\n");
    let search = |dir: &Path| spm(dir, &["--registry", "reg", "search", "basic"]);
    assert_eq!(search(&dir), Ran::new(0, "base 2.0.0 spl23  basic numbers\n", ""));
    write(&dir.join("spl.project"), "spl-project 1\ndialect spl20\nentry main.s20\noutput build/app.exe\n");
    assert_eq!(search(&dir), Ran::new(0, "base 1.1.0 spl20  basic numbers\n", ""));
    let ran = spm(&dir, &["--registry", "reg", "add", "base"]);
    assert_eq!(ran, Ran::new(0, "added base 1.1.0; run spm install\n", ""));
    fs::remove_file(dir.join("spl.project")).unwrap();
    fs::remove_file(dir.join("spl.deps")).unwrap();
    write(&dir.join("spl.project"), "spl-project 1\ndialect spl23\nentry main.s23\noutput build/app.exe\n");
    let ran = spm(&dir, &["--registry", "reg", "add", "base"]);
    assert_eq!(ran, Ran::new(0, "added base 2.0.0; run spm install\n", ""));
}

/// An install that stopped half-way leaves some new files beside the old lock.
#[test]
fn an_interrupted_install_can_be_repeated() {
    let dir = fresh_dir("spm-resume");
    registry(&dir);
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire base 1.0.0\n");
    assert_eq!(spm(&dir, &["install"]).status, Some(0));
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire base 1.1.0\n");
    fs::copy(dir.join("reg/base/1.1.0/base.s20"), dir.join("pkg/base/base.s20")).unwrap();
    assert_eq!(
        spm(&dir, &["install"]),
        Ran::new(0, "base 1.1.0\ninstalled 1 packages, 1 files changed\n", "")
    );
    assert_eq!(spm(&dir, &["verify"]).status, Some(0));
    let names: Vec<_> = fs::read_dir(dir.join("pkg/base")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names.len(), 2, "no temporary files: {names:?}");
}

#[test]
fn a_lost_lock_is_rebuilt_and_a_cut_lock_is_noticed() {
    let dir = fresh_dir("spm-lock");
    registry(&dir);
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire top 0.1.0\n");
    assert_eq!(spm(&dir, &["install"]).status, Some(0));
    let lock = fs::read_to_string(dir.join("spl.lock")).unwrap();

    fs::remove_file(dir.join("spl.lock")).unwrap();
    let ran = spm(&dir, &["install"]);
    assert_eq!(ran.status, Some(0), "{ran:?}");
    assert!(ran.stdout.contains("now managed: pkg/base/base.s20 (it was already there, unchanged)\n"), "{ran:?}");
    assert_eq!(fs::read_to_string(dir.join("spl.lock")).unwrap(), lock);

    // Every way to lose whole lines or a whole package is an error.
    let lines: Vec<&str> = lock.lines().collect();
    let without = |gone: &dyn Fn(&str) -> bool| lines.iter().filter(|l| !gone(l)).map(|l| format!("{l}\n")).collect::<String>();
    for (cut, message) in [
        (without(&|l| l.starts_with("file pkg/top/top.s20")), "pkg/top/top.s20"),
        (without(&|l| l.starts_with("file pkg/base/spl.package")), "pkg/base/spl.package"),
        (without(&|l| l.contains("base")), "base 1.0.0, which top requires"),
    ] {
        fs::write(dir.join("spl.lock"), &cut).unwrap();
        let ran = spm(&dir, &["verify"]);
        assert_eq!(ran, Ran::new(1, "", &format!("spm: spl.lock does not lock {message}; run spm install\n")));
        assert_eq!(spm(&dir, &["install"]).status, Some(0));
        assert_eq!(fs::read_to_string(dir.join("spl.lock")).unwrap(), lock);
    }
}

/// spm never writes a file that it would refuse to read again.
#[test]
fn oversized_project_files_are_not_written() {
    let dir = fresh_dir("spm-size");
    registry(&dir);
    let deps = format!("spm-deps 1\nregistry reg\n# {}\n", "x".repeat(256 * 1024 - 40));
    write(&dir.join("spl.deps"), &deps);
    let ran = spm(&dir, &["add", "base", "1.0.0"]);
    assert_eq!(ran, Ran::new(1, "", "spm: `spl.deps` would be larger than 262144 bytes\n"));
    assert_eq!(fs::read_to_string(dir.join("spl.deps")).unwrap(), deps);
}

/// Files are replaced through a new temporary file: nobody else's file is used
/// for it, and the permissions stay.
#[test]
fn replacing_a_file_touches_nothing_else() {
    let dir = fresh_dir("spm-replace");
    registry(&dir);
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\n");
    write(&dir.join("spl.deps.spm-tmp"), "mine\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.join("spl.deps"), fs::Permissions::from_mode(0o600)).unwrap();
    }
    assert_eq!(spm(&dir, &["add", "base", "1.0.0"]).status, Some(0));
    assert_eq!(fs::read_to_string(dir.join("spl.deps.spm-tmp")).unwrap(), "mine\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(dir.join("spl.deps")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    // Where case is ignored, a directory with another spelling breaks imports.
    fs::create_dir_all(dir.join("pkg/Base")).unwrap();
    let ran = spm(&dir, &["install"]);
    if dir.join("pkg/base").exists() && ran.status != Some(0) {
        assert_eq!(ran, Ran::new(1, "", &format!("spm: `{}` is named `Base`; rename it\n", Path::new("pkg").join("base").display())));
    } else {
        assert!(!cfg!(windows), "{ran:?}");
    }
    assert_eq!(fs::read_dir(&dir).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".spm-")).count(), 1);
}

/// A linked package directory would let install write outside the project.
#[test]
fn linked_package_directories_are_refused() {
    let dir = fresh_dir("spm-link");
    registry(&dir);
    write(&dir.join("spl.deps"), "spm-deps 1\nregistry reg\nrequire base 1.0.0\n");
    let outside = fresh_dir("spm-link-outside");
    fs::create_dir(dir.join("pkg")).unwrap();
    let link = dir.join("pkg/base");
    #[cfg(windows)]
    {
        let made = Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .args([&link, &outside].map(|p| p.to_string_lossy().replace('/', "\\")))
            .output().unwrap();
        assert!(made.status.success(), "{made:?}");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    let ran = spm(&dir, &["install"]);
    assert_eq!(ran.status, Some(1), "{ran:?}");
    assert!(ran.stderr.contains("is a link"), "{ran:?}");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

/// docs/SPM_SECURITY.md: a locked version is pinned, a look-alike name gets a
/// note, and a changed installed file stops `spl` builds and runs.
#[test]
fn pinned_versions_look_alikes_and_checked_builds() {
    let dir = fresh_dir("spm-pin");
    registry(&dir);
    assert_eq!(spm(&dir, &["--registry", "reg", "add", "base", "1.0.0"]).status, Some(0));
    assert_eq!(spm(&dir, &["install"]).status, Some(0));
    // Someone changes the published 1.0.0 in the registry.
    write(&dir.join("reg/base/1.0.0/base.s20"), "module base\nexport two -> i64\ntwo = 3\n");
    let ran = spm(&dir, &["install"]);
    assert_eq!(ran.status, Some(1), "{ran:?}");
    assert!(ran.stderr.contains("the registry copy of base 1.0.0 differs from spl.lock"), "{ran:?}");
    assert_eq!(fs::read_to_string(dir.join("pkg/base/base.s20")).unwrap(), "module base\nexport two -> i64\ntwo = 2\n");
    // Accepting it on purpose.
    let ran = spm(&dir, &["update", "base"]);
    assert_eq!(ran.status, Some(0), "{ran:?}");
    assert!(fs::read_to_string(dir.join("pkg/base/base.s20")).unwrap().contains("two = 3"));

    // A name one letter from another package gets a note.
    write(&dir.join("reg/bose/1.0.0/spl.package"), "spl-package 1\nname bose\nversion 1.0.0\ndialect spl20\nsummary look-alike\nfile bose.s20\n");
    write(&dir.join("reg/bose/1.0.0/bose.s20"), "module bose\nexport two -> i64\ntwo = 2\n");
    let ran = spm(&dir, &["add", "bose"]);
    assert_eq!(ran.status, Some(0), "{ran:?}");
    assert!(ran.stdout.contains("note: `bose` is one letter away from `base`"), "{ran:?}");

    // An edited file in pkg/ stops `spl run` and project builds.
    assert_eq!(spm(&dir, &["install"]).status, Some(0));
    write(&dir.join("pkg/base/base.s20"), "module base\nexport two -> i64\ntwo = 9\n");
    write(&dir.join("app.s23"), "module app\nmain = 1\n");
    let ran = run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(&dir).args(["run", "app.s23"]));
    assert_eq!(ran.status, Some(1), "{ran:?}");
    assert!(ran.stderr.contains("installed packages differ from spl.lock: changed pkg/base/base.s20"), "{ran:?}");
}
