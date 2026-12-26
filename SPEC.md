# SPL0 specification

SPL (Short Programming Language), language version `spl0`.

Frozen: grammar, static rules, trap kinds, exit codes, output formats and
diagnostic classes. Not frozen: the wording of messages.

SPL0 is a small statically typed language in prefix notation. The keyword or
operator always comes first, so there is no precedence and nothing to group:
parentheses appear only in calls and parameter lists.

```spl
spl0 factorial            # program header: language version, program name

fn i64 fact(i64 n) {      # fn RETURN-TYPE NAME(TYPE NAME ...)
  if <= n 1 { return 1 }
  return * n fact(- n 1)
}

fn i64 main() {
  print fact(10)
  return 0
}
```

This prints `3628800` and exits with status 0.

## 1. Lexical rules

- Source is UTF-8. One leading byte order mark is ignored.
- Space, tab, CR and LF separate tokens and are otherwise insignificant.
- `#` starts a comment that runs to the end of the line.
- `ident` is `[A-Za-z_][A-Za-z0-9_]*` and is not a keyword.
- Keywords: `spl0 fn let set if else while return print do true false and or
  not len i64 bool`.
- `int` is `-?[0-9]+`, always decimal, within
  `-9223372036854775808 ..= 9223372036854775807`. A `-` directly followed by a
  digit belongs to the literal: `-1` is a literal, `- x 1` is a subtraction,
  `- 5 3` is `2`. A digit sequence directly followed by a letter or `_` is an
  error.
- `string` is `"` ... `"` on one line. Escapes are `\n \t \\ \"` and no others.
  Control characters are not allowed inside a string.
- Operators and punctuation: `+ - * / % < <= > >= == != ( ) [ ] { }`.
- Non-ASCII characters are allowed only in comments and strings. Any other
  character is an error, including `,` `;` `:` and a lone `=` or `!`.

## 2. Grammar

```ebnf
program  = "spl0" ident { function } ;
function = "fn" type ident "(" { type ident } ")" block ;
type     = scalar | "[" int "]" scalar ;
scalar   = "i64" | "bool" ;
block    = "{" { stmt } "}" ;

stmt     = "let" type ident init
         | "set" ident [ "[" expr "]" ] expr
         | if
         | "while" expr block
         | "return" expr
         | "print" ( expr | string )
         | "do" call ;
if       = "if" expr block [ "else" ( if | block ) ] ;
init     = expr | "[" expr { expr } "]" ;

expr     = int | "true" | "false"
         | ident
         | ident "[" expr "]"
         | call
         | binop expr expr
         | "not" expr
         | "len" ident ;
call     = ident "(" { expr } ")" ;
binop    = "+" | "-" | "*" | "/" | "%"
         | "<" | "<=" | ">" | ">=" | "==" | "!="
         | "and" | "or" ;
```

An identifier followed by `(` is always a call and one followed by `[` is always
an element access, whatever the whitespace between them.

## 3. Types

| Type | Values |
|---|---|
| `i64` | signed 64-bit integers |
| `bool` | `true`, `false` |
| `[N]i64`, `[N]bool` | exactly `N` elements, indexed from 0 |

All types have value semantics. `let`, `set`, passing an argument and returning
copy the value, including whole arrays.

## 4. Static rules

- Function names are unique. Functions may be used before they are defined and
  may be recursive.
- `main` must exist and must be declared as `fn i64 main()`.
- Functions and locals have separate namespaces.
- A local is visible from after its `let` to the end of the enclosing block. A
  `let` must not reuse a name that is still visible, including parameters: there
  is no shadowing. Sibling blocks may reuse a name.
- Parameters are ordinary mutable locals.
- `let TYPE NAME INIT`:
  - a scalar needs an expression of that type;
  - an array `[N]T` accepts a list `[e1 ... eN]` of exactly `N` expressions of
    type `T`, or one expression of type `T` that fills every element, or an
    expression of type `[N]T`.
- `set` needs a visible local of the matching type; `set xs[i] v` needs an array.
- Operators:

| Form | Operands | Result |
|---|---|---|
| `+ - * / %` | `i64 i64` | `i64` |
| `< <= > >=` | `i64 i64` | `bool` |
| `== !=` | `i64 i64` or `bool bool` | `bool` |
| `and or` | `bool bool` | `bool` |
| `not` | `bool` | `bool` |
| `xs[i]` | array local, `i64` | element type |
| `len xs` | array local | `i64` |

- `if` and `while` conditions are `bool`.
- `print` takes an `i64`, a `bool` or a string literal, never an array.
- `do` discards the result of a call.
- `return` must match the declared return type. Every path through a function
  must return: a block returns if it contains a `return`, or an `if` whose
  branches all return and which has a final `else`. A `while` never counts.
  Statements after a `return` are allowed and never run.

## 5. Evaluation

- Operands and arguments are evaluated once, left to right.
- `and` and `or` evaluate the second operand only when it is needed.
- `/` truncates toward zero. `%` takes the sign of the left operand.
- `set xs[i] v` evaluates `i`, then `v`, then checks the bound, then stores.
- A call evaluates its arguments, then checks the call depth, then runs.
- `print` writes the decimal integer, `true`, `false` or the string, followed by
  one `\n` (never `\r\n`). The text is written before the next statement runs.
- The value returned by `main` is the process exit status. It must be in
  `0..=100`.

## 6. Traps

Arithmetic never wraps and nothing is undefined. A failed runtime check stops the
program, keeps the output already printed, writes exactly one line to stderr and
exits with status **101**:

```text
trap[KIND] at LINE:COL
```

| Kind | Cause | Position |
|---|---|---|
| `overflow` | `+ - *` result outside `i64`; `/` or `%` of the minimum by `-1` | operator |
| `div-by-zero` | `/` or `%` with a zero right operand | operator |
| `index` | array index below 0 or not less than `N` | array name |
| `call-depth` | more than 10000 active calls, counting `main` | called name |
| `exit-code` | `main` returned a value outside `0..=100` | `main` in its declaration |
| `output` | stdout could not be written | `print` |

`LINE` and `COL` start at 1. Columns count Unicode characters. These checks are
runtime checks only: `/ 1 0` is accepted by `check`. Running out of memory aborts
the process and is not a trap.

## 7. Limits

| Item | Limit |
|---|---|
| source size | 1048576 bytes |
| identifier length | 64 |
| array length `N` | `1..=65536` |
| functions per program | 1024 |
| parameters per function | 32 |
| locals per function, counting parameters and every `let` | 256 |
| expression nesting (an atom is 1) | 128 |
| block nesting (a function body is 1) | 128 |

An `else if` counts as an `if` nested one level deeper.

## 8. Command line

```text
spl check   FILE.spl
spl expand  FILE.spl [-o OUT.rs]
spl compile FILE.spl [-o OUT.exe]
spl --help | --version
```

- `check` validates the program and prints `ok: NAME`, the name in the header.
- `expand` prints the generated Rust to stdout, or writes it to `OUT.rs`. The
  result is deterministic, uses only `std` and forbids `unsafe`.
- `compile` builds a native executable with `rustc`. The default output is
  `build/NAME.exe`.
- When a file is written, stdout is `wrote PATH`, with `/` as the separator.

| Exit status | Meaning |
|---|---|
| 0 | success |
| 1 | the program was rejected |
| 2 | bad usage, or a path was refused |
| 3 | input/output failure, or `rustc` failed |

Paths are checked before the source is read. A rejected program produces one
diagnostic on stderr, for the first error found. Phases run in the order lex,
parse, check, and no output file is written:

```text
FILE:LINE:COL: error[CLASS]: MESSAGE
```

| Class | Meaning |
|---|---|
| `lex` | invalid character, number or string, or invalid UTF-8 |
| `syntax` | tokens do not match the grammar |
| `name` | unknown or duplicate name, or no `main` |
| `type` | type, argument count, `main` signature or missing return |
| `limit` | a limit from section 7 |

Other failures are reported as `spl: MESSAGE` on stderr.

## 9. Path policy

The root is the canonical current directory. Every path must satisfy all of:

- It is relative and has no `..`, drive or network prefix. `.` is ignored.
- Each component uses only `A-Z a-z 0-9 _ - .`, starts with a letter, digit or
  `_`, does not end with `.`, and is not a Windows device name such as `NUL`.
- No existing component is a symbolic link or junction, and the canonical
  location is inside the root.
- A source is an existing regular file ending in `.spl`. An output ends in `.rs`
  for `expand` and in `.exe` for `compile`.
- The directory of an output already exists. Only `build` is created on demand.
- An existing output is replaced only if it is a regular file inside `build`.
  Anywhere else the output must not exist yet.

## 10. Conformance examples

### Accepted

Prints `1`, `2`, `Fizz`, `4`, `Buzz`, one per line, and exits with status 0:

```spl
spl0 fizz

fn i64 main() {
  let i64 i 1
  while <= i 5 {
    if == % i 3 0 { print "Fizz" }
    else if == % i 5 0 { print "Buzz" }
    else { print i }
    set i + i 1
  }
  return 0
}
```

Prints `1`, `2`, `5`, `9`, then `false`, and exits with status 4:

```spl
spl0 sorting

fn [4]i64 sort([4]i64 xs) {
  let i64 i 1
  while < i len xs {
    let i64 j i
    while and > j 0 > xs[- j 1] xs[j] {
      let i64 t xs[j]
      set xs[j] xs[- j 1]
      set xs[- j 1] t
      set j - j 1
    }
    set i + i 1
  }
  return xs
}

fn i64 main() {
  let [4]i64 raw [5 9 1 2]
  let [4]i64 out sort(raw)
  let i64 i 0
  while < i len out {
    print out[i]
    set i + i 1
  }
  print == raw[0] out[0]
  return len out
}
```

### Rejected

Each body stands in `spl0 t fn i64 main() { BODY return 0 }`.

| Body | Class |
|---|---|
| `let i64 x 9223372036854775808` | `lex` |
| `print 12ab` | `lex` |
| `print "a\q"` | `lex` |
| `print 1;` | `lex` |
| `print + 1` | `syntax` |
| `print 1 2` | `syntax` |
| `print (+ 1 2)` | `syntax` |
| `do + 1 2` | `syntax` |
| `print y` | `name` |
| `do nope()` | `name` |
| `let i64 x 1 let i64 x 2` | `name` |
| `let i64 x true` | `type` |
| `if 1 { print 1 }` | `type` |
| `print + 1 true` | `type` |
| `let [2]i64 xs [1 2 3]` | `type` |
| `let [2]i64 xs 0 print xs` | `type` |
| `return false` | `type` |
| `let [0]i64 xs 0` | `limit` |
| `let [65537]i64 xs 0` | `limit` |

| Whole program | Class |
|---|---|
| `spl1 t fn i64 main() { return 0 }` | `syntax` |
| `spl0 t fn i64 f() { return 0 }` | `name` |
| `spl0 t fn i64 main(i64 n) { return 0 }` | `type` |
| `spl0 t fn i64 main() { print 1 }` | `type` |

### Trapping

Same wrapper as above.

| Body | Trap |
|---|---|
| `let i64 x 9223372036854775807 print + x 1` | `overflow` |
| `let i64 x -9223372036854775808 print - x 1` | `overflow` |
| `let i64 x -9223372036854775808 print / x -1` | `overflow` |
| `let i64 z 0 print / 1 z` | `div-by-zero` |
| `let i64 z 0 print % 1 z` | `div-by-zero` |
| `let [3]i64 xs 0 print xs[3]` | `index` |
| `let [3]i64 xs 0 set xs[-1] 7` | `index` |
| `do main()` | `call-depth` |
| `return 101` | `exit-code` |
