//! Compiles programs to native executables, runs them and compares the results.

mod common;

use common::{Ran, compile, compile_and_run, run, spl};
use std::fmt::Write;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};

fn sample(name: &str) -> Ran {
    let source = std::fs::read_to_string(format!("samples/{name}.spl")).unwrap();
    compile_and_run(&format!("sample-{name}"), &source)
}

/// Runs a program with `functions` on line 1 and the body of `main` from line 3.
fn main_with(test: &str, functions: &str, body: &str) -> Ran {
    let source = format!("spl0 t {functions}\nfn i64 main() {{\n{body}\nreturn 0\n}}\n");
    compile_and_run(test, &source)
}

/// The report for a trap at the first `place` in the `functions` of [`main_with`].
fn trap_in(functions: &str, kind: &str, place: &str) -> String {
    let column = "spl0 t ".len() + functions.find(place).unwrap() + 1;
    format!("trap[{kind}] at 1:{column}\n")
}

#[test]
fn samples_print_the_documented_results() {
    let factorials: String = (1..=20)
        .scan(1i64, |product, n| {
            *product *= n;
            Some(format!("{product}\n"))
        })
        .collect();
    assert_eq!(sample("factorial"), Ran::new(0, &factorials, ""));

    let fizzbuzz = "1\n2\nFizz\n4\nBuzz\nFizz\n7\n8\nFizz\nBuzz\n11\nFizz\n13\n14\nFizzBuzz\n";
    assert_eq!(sample("fizzbuzz"), Ran::new(0, fizzbuzz, ""));

    let primes = "2\n3\n5\n7\n11\n13\n17\n19\n23\n29\n31\n37\n41\n43\n47\n";
    assert_eq!(sample("primes"), Ran::new(15, primes, ""));

    let sort = "sorted\n-9\n0\n3\n5\n5\n12\noriginal\n5\n-9\n12\n0\n5\n3\n";
    assert_eq!(sample("sort"), Ran::new(0, sort, ""));
}

#[test]
fn trapping_samples_keep_earlier_output() {
    let powers = "1\n1000000\n1000000000000\n1000000000000000000\n";
    let trap = "trap[overflow] at 8:15\n";
    assert_eq!(sample("overflow"), Ran::new(101, powers, trap));

    let trap = "trap[div-by-zero] at 5:10\n";
    assert_eq!(sample("div0"), Ran::new(101, "2\n-3\n", trap));
}

#[test]
fn the_default_output_is_named_after_the_program() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ran = spl(root, &["compile", "samples/primes.spl"]);
    assert_eq!(ran, Ran::new(0, "wrote build/primes.exe\n", ""));
    // A second build replaces the first.
    assert_eq!(spl(root, &["compile", "samples/primes.spl"]), ran);
    assert_eq!(run(&mut Command::new("build/primes.exe")).status, Some(15));
}

/// Every operator on boundary values, against 128-bit arithmetic.
#[test]
fn operators_agree_with_wide_arithmetic() {
    let values = [i64::MIN, i64::MIN + 1, -7, -2, -1, 0, 1, 2, 7, i64::MAX - 1, i64::MAX];
    let (mut source, mut expected) = (String::new(), String::new());
    for a in values {
        for b in values {
            let (x, y) = (i128::from(a), i128::from(b));
            for (symbol, result) in [
                ("+", Some(x + y)),
                ("-", Some(x - y)),
                ("*", Some(x * y)),
                ("/", x.checked_div(y)),
                ("%", x.checked_rem(y)),
            ] {
                // `minimum % -1` traps although the mathematical result is 0.
                let traps = symbol == "%" && a == i64::MIN && b == -1;
                let result = result.and_then(|wide| i64::try_from(wide).ok());
                if let (Some(result), false) = (result, traps) {
                    writeln!(source, "print {symbol} {a} {b}").unwrap();
                    writeln!(expected, "{result}").unwrap();
                }
            }
            for (symbol, result) in [
                ("<", a < b),
                ("<=", a <= b),
                (">", a > b),
                (">=", a >= b),
                ("==", a == b),
                ("!=", a != b),
            ] {
                writeln!(source, "print {symbol} {a} {b}").unwrap();
                writeln!(expected, "{result}").unwrap();
            }
        }
    }
    for a in [true, false] {
        writeln!(source, "print not {a}").unwrap();
        writeln!(expected, "{}", !a).unwrap();
        for b in [true, false] {
            for (symbol, result) in [("and", a && b), ("or", a || b), ("==", a == b), ("!=", a != b)]
            {
                writeln!(source, "print {symbol} {a} {b}").unwrap();
                writeln!(expected, "{result}").unwrap();
            }
        }
    }
    assert_eq!(main_with("operators", "", &source), Ran::new(0, &expected, ""));
}

#[test]
fn failed_checks_trap_at_the_operator_or_name() {
    let min = "let i64 m -9223372036854775808";
    let array = "let [3]i64 xs 0";
    for (test, body, trap) in [
        ("add", "let i64 m 9223372036854775807\nprint + m 1", "overflow] at 4:7"),
        ("sub", &format!("{min}\nprint not == 0 - m 1"), "overflow] at 4:16"),
        ("mul", &format!("{min}\nprint * m -1"), "overflow] at 4:7"),
        ("div", &format!("{min}\nprint / m -1"), "overflow] at 4:7"),
        ("rem", &format!("{min}\nprint % m -1"), "overflow] at 4:7"),
        ("div0", "print / 1 0", "div-by-zero] at 3:7"),
        ("rem0", "print % 0 0", "div-by-zero] at 3:7"),
        ("load-high", &format!("{array}\nprint + 1 xs[3]"), "index] at 4:11"),
        ("load-low", &format!("{array}\nprint xs[-1]"), "index] at 4:7"),
        ("load-far", &format!("{array}\nprint xs[4294967296]"), "index] at 4:7"),
        ("store-high", &format!("{array}\nset xs[3] 1"), "index] at 4:5"),
        ("store-low", &format!("{array}\nset xs[-9223372036854775808] 1"), "index] at 4:5"),
        ("exit-high", "return 101", "exit-code] at 2:8"),
        ("exit-low", "return -1", "exit-code] at 2:8"),
    ] {
        let expected = Ran::new(101, "", &format!("trap[{trap}\n"));
        assert_eq!(main_with(&format!("trap-{test}"), "", body), expected, "{body}");
    }
}

#[test]
fn main_returns_the_exit_status() {
    let ran = main_with("exit-100", "", "print 1\nreturn 100\nprint 2");
    assert_eq!(ran, Ran::new(100, "1\n", ""));
}

#[test]
fn evaluation_is_left_to_right_and_lazy_for_logic() {
    let functions = "fn i64 say(i64 n) { print n return n } \
                     fn bool yes(i64 n) { print n return true } \
                     fn bool no(i64 n) { print n return false } \
                     fn i64 three(i64 a i64 b i64 c) { return 0 }";
    let body = "\
        do three(say(1) say(2) say(3))
        print + say(4) * say(5) say(6)
        print < say(7) say(8)
        print and no(9) yes(0)
        print or yes(10) no(0)
        print and yes(11) no(12)
        let [3]i64 list [say(13) say(14) say(15)]
        let [3]i64 fill say(16)
        set list[- say(17) 17] say(18)
        print + list[0] fill[2]
        set list[say(19)] say(20)";
    let printed = "1\n2\n3\n4\n5\n6\n34\n7\n8\ntrue\n9\nfalse\n10\ntrue\n11\n12\nfalse\n\
                   13\n14\n15\n16\n17\n18\n34\n19\n20\n";
    let expected = Ran::new(101, printed, "trap[index] at 13:13\n");
    assert_eq!(main_with("order", functions, body), expected);
}

#[test]
fn a_call_checks_its_depth_after_its_arguments() {
    // At the deepest level both the division and the call would trap.
    let down = "fn i64 down(i64 n) { if < n 9998 { return down(+ n 1) } return down(/ 1 0) }";
    let trap = trap_in(down, "div-by-zero", "/ 1 0");
    assert_eq!(main_with("depth-order", down, "do down(0)"), Ran::new(101, "", &trap));
}

#[test]
fn exactly_ten_thousand_calls_may_be_active() {
    let down = "fn i64 down(i64 n) { if == n 0 { return 0 } return + 1 down(- n 1) }";
    let fits = main_with("depth-ok", down, "print down(9998)\nprint down(9998)");
    assert_eq!(fits, Ran::new(0, "9998\n9998\n", ""));
    let traps = main_with("depth-trap", down, "print down(9999)");
    assert_eq!(traps, Ran::new(101, "", &trap_in(down, "call-depth", "down(- n 1)")));
}

/// The largest function by locals and nesting still recurses to the depth limit.
#[test]
fn large_frames_fit_on_the_stack() {
    let mut f = String::from("fn i64 big(i64 n) { if == n 0 { return 0 } let [2]i64 a0 n ");
    for i in 1..254 {
        write!(f, "let [2]i64 a{i} % + * a{}[1] 31 {i} 1009 ", i - 1).unwrap();
    }
    let terms: String = (0..120).map(|i| format!("+ a{}[0] ", i * 2)).collect();
    write!(f, "let i64 rest big(- n 1) return % {terms}rest 1000003 }}").unwrap();
    let ran = main_with("large-frame", &f, "print >= big(9998) 0");
    assert_eq!(ran, Ran::new(0, "true\n", ""));
}

#[test]
fn arrays_are_copied_and_may_be_large() {
    let functions = "fn i64 clear([65536]i64 xs) { set xs[0] 0 return xs[0] } \
                     fn [65536]i64 with([65536]i64 xs i64 i i64 v) { set xs[i] v return xs }";
    let body = "\
        let [65536]i64 a 1
        let [65536]i64 b a
        set b[65535] 5
        print clear(b)
        print + a[65535] b[65535]
        set a with(b 7 9)
        print + a[7] b[7]
        let i64 sum 0
        let i64 i 0
        while < i len a { set sum + sum a[i] set i + i 1 }
        print sum
        let [2]bool flags [true false]
        set flags[1] not flags[1]
        print == flags[0] flags[1]
        let i64 round 0
        while < round 1000 { set b with(b round round) set round + round 1 }
        print b[999]";
    let expected = Ran::new(0, "0\n6\n10\n65548\ntrue\n999\n", "");
    assert_eq!(main_with("arrays", functions, body), expected);
}

#[test]
fn text_is_printed_literally() {
    let body = r#"
        print "{} {0} {value} %s $HOME"
        print "quote \" backslash \\ tab \t end"
        print "two\nlines # no comment"
        print "é 漢 🦀"
        print """#;
    let expected = "{} {0} {value} %s $HOME\nquote \" backslash \\ tab \t end\n\
                    two\nlines # no comment\né 漢 🦀\n\n";
    assert_eq!(main_with("text", "", body), Ran::new(0, expected, ""));
}

#[test]
fn names_never_collide_with_rust() {
    let functions = "fn i64 add(i64 depth i64 match) { return + depth match } \
                     fn i64 start(i64 Vec) { return Vec } \
                     fn i64 f_main(i64 self) { return self } \
                     fn i64 print_(i64 crate i64 Crate) { return - crate Crate } \
                     fn bool Ok(bool Err) { return Err }";
    let body = "\
        let i64 main 1
        let i64 r 2
        let i64 v_main 3
        let [2]i64 vec [main r]
        let i64 _ 4
        let i64 async f_main(+ vec[1] _)
        print add(add(main r) + v_main async)
        print print_(start(10) 1)
        print Ok(true)";
    assert_eq!(main_with("names", functions, body), Ran::new(0, "12\n9\ntrue\n", ""));
}

#[test]
fn unreachable_and_unused_code_is_allowed() {
    let functions = "fn i64 a(bool b) { if b { return 1 } else { return 2 } while b { } } \
                     fn i64 b() { while true { return 3 } return 4 } \
                     fn [2]bool c() { return c() print 1 } \
                     fn i64 d(i64 n) { if true { return 5 print 1 } return 6 return true_() } \
                     fn i64 true_() { return 7 }";
    let body = "let i64 unused 1\nprint a(false)\nprint b()\nprint d(0)\nif true { } else { }";
    assert_eq!(main_with("unreachable", functions, body), Ran::new(0, "2\n3\n5\n", ""));
}

#[test]
fn scopes_end_with_their_block() {
    let body = "\
        let i64 i 0
        while < i 3 {
          let i64 fresh 10
          set fresh + fresh i
          print fresh
          set i + i 1
        }
        if true { let bool x true print x } else { let i64 x 1 print x }
        let [1]i64 x 7
        print x[0]";
    assert_eq!(main_with("scopes", "", body), Ran::new(0, "10\n11\n12\ntrue\n7\n", ""));
}

#[test]
fn the_deepest_nesting_compiles() {
    let sum = format!("print {} 0", "+ 1 ".repeat(127));
    let logic = format!("print {}true", "not ".repeat(127));
    let calls = format!("print {}0{}", "inc(".repeat(127), ")".repeat(127));
    let blocks = format!("{} print 1 {}", "if true { ".repeat(127), "} ".repeat(127));
    let arms: String = (0..126).map(|i| format!("if == n {i} {{ print {i} }} else ")).collect();
    let body = format!(
        "{sum}\n{logic}\n{calls}\n{blocks}\nlet i64 n 125\n{arms} if true {{ print -1 }}"
    );
    let inc = "fn i64 inc(i64 n) { return + n 1 }";
    let ran = main_with("deepest", inc, &body);
    assert_eq!(ran, Ran::new(0, "127\nfalse\n127\n1\n125\n", ""));

    // Both limits at once need the most stack in the compiler.
    let both = blocks.replace("print 1", &format!("{calls} {logic}"));
    assert_eq!(main_with("deepest-both", inc, &both), Ran::new(0, "127\nfalse\n", ""));
}

/// All arguments of 120 nested calls are waiting while `f` calls itself.
#[test]
#[ignore = "extreme diagnostic; compile cancelled before completion; run explicitly"]
fn nested_arguments_fit_on_the_stack() {
    let params: String = (0..32).map(|i| format!("i64 p{i} ")).collect();
    let sum: String = (0..31).map(|i| format!("+ p{i} ")).collect();
    let mut value = String::from("f(- n 1)");
    for level in 0..120 {
        let args: String = (0..31).map(|i| format!("xs[{}] ", level * 31 + i)).collect();
        value = format!("g({args}{value})");
    }
    let functions = format!(
        "fn i64 g({params}) {{ return % {sum}p31 1000003 }} \
         fn i64 f(i64 n) {{ if == n 0 {{ return 0 }} let [3720]i64 xs n return {value} }}"
    );
    let start = std::time::Instant::now();
    let ran = main_with("nested-arguments", &functions, "print > f(9998) 0");
    println!("{:?}", start.elapsed());
    assert_eq!(ran, Ran::new(0, "true\n", ""));
}

/// Building a list must not take stack space in proportion to its length.
#[test]
fn long_lists_work_at_the_depth_limit() {
    let functions = format!(
        "fn i64 f(i64 n) {{ if == n 0 {{ return 0 }} let i64 s 0 \
         if true {{ let [4000]i64 xs [{}] set s xs[% n 4000] }} return + s f(- n 1) }}",
        "n ".repeat(4000)
    );
    let ran = main_with("long-list", &functions, "print f(9998)");
    assert_eq!(ran, Ran::new(0, "49985001\n", ""));
}

/// `print` reaches the reader at once, and a reader that leaves stops the program.
#[test]
fn output_is_immediate_and_its_failure_traps() {
    let source = "spl0 t\nfn i64 main() {\n  while true { print 7 }\n  return 0\n}\n";
    let mut child = Command::new(compile("closed-stdout", source))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    stdout.read_line(&mut line).unwrap();
    assert_eq!(line, "7\n");
    drop(stdout);
    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    assert_eq!(stderr, "trap[output] at 3:16\n");
    assert_eq!(child.wait().unwrap().code(), Some(101));
}
