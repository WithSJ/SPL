//! Runs the examples in SPEC.md, so that the document and the compiler agree.

mod common;

use common::{Ran, compile_and_run};

const SPEC: &str = include_str!("../SPEC.md");

/// The two quoted columns of the table rows below `heading`.
fn rows(heading: &str) -> Vec<(&'static str, &'static str)> {
    let section = SPEC.split_once(heading).unwrap().1;
    let section = section.split("\n#").next().unwrap();
    let cells = |line: &'static str| {
        line.strip_prefix("| `")?
            .strip_suffix("` |")?
            .split_once("` | `")
    };
    section.lines().filter_map(cells).collect()
}

fn in_main(body: &str) -> String {
    format!("spl0 t fn i64 main() {{ {body} return 0 }}")
}

#[test]
fn programs_print_what_the_text_says() {
    let blocks = SPEC.split("```spl").skip(1);
    let programs: Vec<_> = blocks
        .map(|rest| rest.split("```").next().unwrap())
        .collect();
    let results = [
        Ran::new(0, "3628800\n", ""),
        Ran::new(0, "1\n2\nFizz\n4\nBuzz\n", ""),
        Ran::new(4, "1\n2\n5\n9\nfalse\n", ""),
    ];
    assert_eq!(programs.len(), results.len());
    for (i, (program, result)) in programs.iter().zip(results).enumerate() {
        assert_eq!(compile_and_run(&format!("spec-program-{i}"), program), result);
    }
}

#[test]
fn rejected_examples_have_the_documented_class() {
    let rows = rows("### Rejected");
    assert_eq!(rows.len(), 23);
    for (text, class) in rows {
        let source = if text.starts_with("spl") {
            text.to_owned()
        } else {
            in_main(text)
        };
        let error = spl::analyze(source.as_bytes()).unwrap_err();
        assert_eq!(error.class.to_string(), class, "{text}: {error}");
    }
}

#[test]
fn trapping_examples_have_the_documented_kind() {
    let rows = rows("### Trapping");
    assert_eq!(rows.len(), 9);
    for (i, (body, kind)) in rows.into_iter().enumerate() {
        let ran = compile_and_run(&format!("spec-trap-{i}"), &in_main(body));
        assert_eq!((ran.status, &ran.stdout[..]), (Some(101), ""), "{body}");
        let start = format!("trap[{kind}] at 1:");
        assert!(ran.stderr.starts_with(&start), "{body}: {}", ran.stderr);
        assert_eq!(ran.stderr.lines().count(), 1, "{body}");
    }
}
