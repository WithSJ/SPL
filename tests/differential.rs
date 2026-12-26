//! Generates random programs from fixed seeds and compares the native result with a
//! direct interpreter of the syntax tree. Also mutates real programs to show that the
//! front end answers every input without a panic.

mod common;

use common::{fresh_dir, run};
use spl::ast::{BinOp, Call, Expr, ExprKind, Init, Program, Stmt, Type};
use spl::diag::Pos;
use std::collections::HashMap;
use std::fmt::Write;
use std::fs;
use std::process::Command;

const PROGRAMS: u64 = 300;

#[test]
fn random_programs_match_the_interpreter() {
    let (mut rust, mut main) = (String::new(), String::new());
    let mut sources = Vec::new();
    for seed in 0..PROGRAMS {
        let source = Generator::new(seed).program();
        let checked = spl::analyze(source.as_bytes())
            .unwrap_or_else(|e| panic!("seed {seed}: {e}\n{source}"));
        let generated = spl::codegen::generate(&checked);
        // `result` calls the translated `main` directly, so one executable can
        // hold every program.
        let result = "pub fn result() { println!(\"= {:?}\", f_main(1)); }";
        writeln!(rust, "mod p{seed} {{\n{generated}\n{result}\n}}").unwrap();
        writeln!(main, "    p{seed}::result();").unwrap();
        sources.push((source, interpret(checked.program())));
    }
    writeln!(rust, "fn main() {{\n{main}}}").unwrap();

    let dir = fresh_dir("differential");
    fs::write(dir.join("all.rs"), rust).unwrap();
    let mut rustc = Command::new("rustc");
    rustc.args(["--edition=2024", "-Cdebuginfo=0", "all.rs", "-o", "all.exe"]);
    if cfg!(windows) {
        rustc.arg("--target=x86_64-pc-windows-gnu");
    }
    let built = run(rustc.current_dir(&dir));
    assert_eq!(built.status, Some(0), "{}", built.stderr);

    let ran = run(&mut Command::new(dir.join("all.exe")));
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    let mut rest = &ran.stdout[..];
    let mut traps = 0;
    for (seed, (source, expected)) in sources.iter().enumerate() {
        let end = rest.find("= ").and_then(|at| rest[at..].find('\n').map(|len| at + len + 1));
        let (actual, tail) = rest.split_at(end.unwrap());
        assert_eq!(actual, expected, "seed {seed}\n{source}");
        traps += u64::from(actual.contains("Trap"));
        rest = tail;
    }
    assert_eq!(rest, "");
    // Both outcomes must be common for the comparison to mean much.
    assert!((PROGRAMS / 10..PROGRAMS * 9 / 10).contains(&traps), "{traps} traps");
}

#[test]
fn mutated_programs_never_panic_the_front_end() {
    let programs: Vec<Vec<String>> = SAMPLES.iter().map(|text| tokens(text)).collect();
    let words = programs.concat();
    let mut random = Random(1);
    let mut accepted = 0;
    for _ in 0..20_000 {
        let mut program = random.pick(&programs).clone();
        for _ in 0..=random.below(3) {
            let at = random.below(program.len());
            match random.below(4) {
                0 => drop(program.remove(at)),
                1 => program.insert(at, random.pick(&words).clone()),
                2 => program[at] = random.pick(&words).clone(),
                _ => {
                    let other = random.below(program.len());
                    program.swap(at, other);
                }
            }
        }
        if let Ok(checked) = spl::analyze(program.join(" ").as_bytes()) {
            spl::codegen::generate(&checked);
            accepted += 1;
        }
    }
    // Most mutants are invalid, but some must reach the code generator.
    assert!(accepted > 100, "{accepted} accepted");
}

const SAMPLES: [&str; 6] = [
    include_str!("../samples/div0.spl"),
    include_str!("../samples/factorial.spl"),
    include_str!("../samples/fizzbuzz.spl"),
    include_str!("../samples/overflow.spl"),
    include_str!("../samples/primes.spl"),
    include_str!("../samples/sort.spl"),
];

/// Splits a program into tokens. The samples have no blanks inside strings.
fn tokens(text: &str) -> Vec<String> {
    let mut spaced = String::new();
    for line in text.lines() {
        for c in line.split('#').next().unwrap().chars() {
            match c {
                '(' | ')' | '[' | ']' | '{' | '}' => write!(spaced, " {c} ").unwrap(),
                _ => spaced.push(c),
            }
        }
        spaced.push('\n');
    }
    spaced.split_whitespace().map(str::to_owned).collect()
}

/// A xorshift generator: the same seed gives the same program on every host.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

const INTS: &str = "[3]i64";
const BOOLS: &str = "[2]bool";

/// Writes well-typed programs. Functions call only earlier functions and loops use
/// a counter that nothing else changes, so every program ends.
struct Generator {
    random: Random,
    out: String,
    /// Name, type and whether `set` may change it.
    scope: Vec<(String, &'static str, bool)>,
    /// Parameter types and return type of `f0`, `f1`, ...
    functions: Vec<(Vec<&'static str>, &'static str)>,
    names: usize,
}

impl Generator {
    fn new(seed: u64) -> Self {
        let mut random = Random(seed + 1);
        for _ in 0..20 {
            random.below(2);
        }
        Generator {
            random,
            out: String::from("spl0 random\n"),
            scope: Vec::new(),
            functions: Vec::new(),
            names: 0,
        }
    }

    fn program(mut self) -> String {
        for _ in 0..self.random.below(4) {
            let params = (0..self.random.below(4)).map(|_| self.ty()).collect();
            let ret = self.ty();
            self.function(params, ret, false);
        }
        self.function(Vec::new(), "i64", true);
        self.out
    }

    fn ty(&mut self) -> &'static str {
        self.random.pick(&["i64", "i64", "bool", INTS, BOOLS])
    }

    fn function(&mut self, params: Vec<&'static str>, ret: &'static str, main: bool) {
        self.scope.clear();
        let name = if main { "main".to_owned() } else { format!("f{}", self.functions.len()) };
        write!(self.out, "fn {ret} {name}(").unwrap();
        for ty in &params {
            let name = self.declare(ty, true);
            write!(self.out, "{ty} {name} ").unwrap();
        }
        self.out += ") {\n";
        // One local of each array type makes every type available.
        for ty in [INTS, BOOLS] {
            self.local(ty);
        }
        self.block(3);
        let value = self.expr(ret, 3);
        writeln!(self.out, "return {value}\n}}").unwrap();
        self.functions.push((params, ret));
    }

    fn declare(&mut self, ty: &'static str, settable: bool) -> String {
        let name = format!("v{}", self.names);
        self.names += 1;
        self.scope.push((name.clone(), ty, settable));
        name
    }

    fn local(&mut self, ty: &'static str) {
        let init = match (ty, self.random.below(3)) {
            (INTS, 0) => format!("[{} {} {}]", self.int(), self.int(), self.int()),
            (BOOLS, 0) => format!("[{} {}]", self.expr("bool", 2), self.expr("bool", 2)),
            (INTS, 1) => self.expr("i64", 2),
            (BOOLS, 1) => self.expr("bool", 2),
            _ if self.scope.iter().any(|(_, other, _)| *other == ty) => self.expr(ty, 3),
            (INTS, _) => "7".to_owned(),
            (BOOLS, _) => "true".to_owned(),
            _ => self.expr(ty, 3),
        };
        let name = self.declare(ty, true);
        writeln!(self.out, "let {ty} {name} {init}").unwrap();
    }

    fn int(&mut self) -> String {
        self.expr("i64", 2)
    }

    fn block(&mut self, depth: usize) {
        let outer = self.scope.len();
        for _ in 0..1 + self.random.below(5) {
            self.stmt(depth);
        }
        self.scope.truncate(outer);
    }

    fn stmt(&mut self, depth: usize) {
        match self.random.below(if depth == 0 { 7 } else { 10 }) {
            0 | 1 => {
                let ty = self.ty();
                self.local(ty);
            }
            2 | 3 => {
                let settable: Vec<_> = self.scope.iter().filter(|v| v.2).cloned().collect();
                let (name, ty, _) = self.random.pick(&settable).clone();
                let element = if ty == INTS { "i64" } else { "bool" };
                if ty.starts_with('[') && self.random.below(3) > 0 {
                    let (index, value) = (self.index(ty), self.expr(element, 3));
                    writeln!(self.out, "set {name}[{index}] {value}").unwrap();
                } else {
                    let value = self.expr(ty, 3);
                    writeln!(self.out, "set {name} {value}").unwrap();
                }
            }
            4 | 5 => {
                let ty = *self.random.pick(&["i64", "bool"]);
                let value = self.expr(ty, 4);
                writeln!(self.out, "print {value}").unwrap();
            }
            6 => {
                if let Some(call) = self.call(None, 3) {
                    writeln!(self.out, "do {call}").unwrap();
                }
            }
            7 | 8 => {
                let condition = self.expr("bool", 3);
                writeln!(self.out, "if {condition} {{").unwrap();
                self.block(depth - 1);
                if self.random.below(2) == 0 {
                    self.out += "} else {\n";
                    self.block(depth - 1);
                }
                self.out += "}\n";
            }
            _ => {
                let counter = self.declare("i64", false);
                let rounds = 1 + self.random.below(3);
                writeln!(self.out, "let i64 {counter} 0\nwhile < {counter} {rounds} {{").unwrap();
                self.block(depth - 1);
                writeln!(self.out, "set {counter} + {counter} 1\n}}").unwrap();
            }
        }
    }

    /// Usually in bounds.
    fn index(&mut self, array: &str) -> String {
        match self.random.below(12) {
            0 => self.expr("i64", 1),
            _ => self.random.below(if array == INTS { 3 } else { 2 }).to_string(),
        }
    }

    fn expr(&mut self, ty: &'static str, depth: usize) -> String {
        let locals: Vec<_> = self.scope.iter().filter(|v| v.1 == ty).map(|v| v.0.clone()).collect();
        if ty.starts_with('[') {
            let nest = depth > 0 && self.random.below(2) == 0;
            let call = nest.then(|| self.call(Some(ty), depth - 1)).flatten();
            return call.unwrap_or_else(|| self.random.pick(&locals).clone());
        }
        let choice = if depth == 0 { self.random.below(3) } else { self.random.below(9) };
        let next = depth.saturating_sub(1);
        match (choice, ty) {
            (0 | 1, _) if !locals.is_empty() => self.random.pick(&locals).clone(),
            (0..=2, "i64") => {
                let small = ["0", "1", "2", "3", "-1", "-7", "10", "65536"];
                let large = ["9223372036854775807", "-9223372036854775808", "-3037000500"];
                let rare = self.random.below(25) == 0;
                (*self.random.pick(if rare { &large } else { &small })).to_owned()
            }
            (0..=2, _) => (*self.random.pick(&["true", "false"])).to_owned(),
            (3, _) => {
                let array = if ty == "i64" { INTS } else { BOOLS };
                let arrays: Vec<_> = self.scope.iter().filter(|v| v.1 == array).cloned().collect();
                match arrays.is_empty() {
                    true => self.expr(ty, next),
                    false => format!("{}[{}]", self.random.pick(&arrays).0, self.index(array)),
                }
            }
            (4, _) => self.call(Some(ty), next).unwrap_or_else(|| self.expr(ty, next)),
            (5, "i64") => {
                let arrays: Vec<_> = self.scope.iter().filter(|v| v.1.starts_with('[')).collect();
                match arrays.is_empty() {
                    true => "0".to_owned(),
                    false => format!("len {}", arrays[self.names % arrays.len()].0),
                }
            }
            (_, "i64") => {
                let op = *self.random.pick(&["+", "-", "*", "+", "-", "/", "%"]);
                format!("{op} {} {}", self.expr(ty, next), self.expr(ty, next))
            }
            (5, _) => format!("not {}", self.expr(ty, next)),
            (6, _) => {
                let op = *self.random.pick(&["and", "or", "==", "!="]);
                format!("{op} {} {}", self.expr(ty, next), self.expr(ty, next))
            }
            _ => {
                let op = *self.random.pick(&["<", "<=", ">", ">=", "==", "!="]);
                format!("{op} {} {}", self.expr("i64", next), self.expr("i64", next))
            }
        }
    }

    /// Calls an earlier function with the wanted type, if there is one whose array
    /// arguments are in scope.
    fn call(&mut self, want: Option<&str>, depth: usize) -> Option<String> {
        let has = |ty: &str| self.scope.iter().any(|v| v.1 == ty);
        let usable = |(params, ret): &(Vec<&str>, &str)| {
            want.is_none_or(|want| want == *ret)
                && params.iter().all(|ty| !ty.starts_with('[') || has(ty))
        };
        let indices = 0..self.functions.len();
        let candidates: Vec<_> = indices.filter(|i| usable(&self.functions[*i])).collect();
        if candidates.is_empty() {
            return None;
        }
        let chosen = *self.random.pick(&candidates);
        let params = self.functions[chosen].0.clone();
        let args: Vec<_> =
            params.into_iter().map(|ty| self.expr(ty, depth.saturating_sub(1))).collect();
        Some(format!("f{chosen}({})", args.join(" ")))
    }
}

#[derive(Clone, PartialEq)]
enum Value {
    Int(i64),
    Bool(bool),
    Array(Vec<Value>),
}

/// The text of `Err(Trap(..))` as the generated program prints it.
struct Trap(String);

fn trap<T>(kind: &str, pos: Pos) -> Result<T, Trap> {
    Err(Trap(format!("Err(Trap({kind:?}, ({}, {})))", pos.line, pos.col)))
}

/// Returns everything the program prints, then the result of `main`.
fn interpret(program: &Program) -> String {
    let mut machine = Machine { program, out: String::new() };
    let result = match machine.call("main", Vec::new()) {
        Ok(value) => format!("Ok({})", show(&value)),
        Err(Trap(text)) => text,
    };
    machine.out + "= " + &result + "\n"
}

fn show(value: &Value) -> String {
    match value {
        Value::Int(value) => value.to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Array(_) => unreachable!("arrays cannot be printed"),
    }
}

type Locals = HashMap<String, Value>;

struct Machine<'a> {
    program: &'a Program,
    out: String,
}

impl<'a> Machine<'a> {
    fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Value, Trap> {
        let functions = &self.program.functions;
        let function = functions.iter().find(|f| f.name.text == name).unwrap();
        let names = function.params.iter().map(|(_, name)| name.text.clone());
        let mut locals: Locals = names.zip(args).collect();
        Ok(self.block(&function.body, &mut locals)?.unwrap())
    }

    fn block(&mut self, stmts: &'a [Stmt], locals: &mut Locals) -> Result<Option<Value>, Trap> {
        for stmt in stmts {
            let returned = match stmt {
                Stmt::Let(ty, name, init) => {
                    let value = self.init(*ty, init, locals)?;
                    locals.insert(name.text.clone(), value);
                    None
                }
                Stmt::Set(name, value) => {
                    let value = self.expr(value, locals)?;
                    locals.insert(name.text.clone(), value);
                    None
                }
                Stmt::SetElement(name, index, value) => {
                    let index = self.int(index, locals)?;
                    let value = self.expr(value, locals)?;
                    let Some(Value::Array(array)) = locals.get_mut(&name.text) else {
                        unreachable!()
                    };
                    if index < 0 || index >= array.len() as i64 {
                        return trap("index", name.pos);
                    }
                    array[index as usize] = value;
                    None
                }
                Stmt::If(condition, then, otherwise) => {
                    if self.expr(condition, locals)? == Value::Bool(true) {
                        self.block(then, locals)?
                    } else {
                        self.block(otherwise.as_deref().unwrap_or_default(), locals)?
                    }
                }
                Stmt::While(condition, body) => loop {
                    if self.expr(condition, locals)? == Value::Bool(false) {
                        break None;
                    }
                    if let Some(value) = self.block(body, locals)? {
                        break Some(value);
                    }
                },
                Stmt::Return(value) => Some(self.expr(value, locals)?),
                Stmt::Print(_, value) => {
                    let value = self.expr(value, locals)?;
                    self.out += &(show(&value) + "\n");
                    None
                }
                Stmt::PrintText(_, text) => {
                    self.out += &(text.clone() + "\n");
                    None
                }
                Stmt::Do(call) => {
                    self.do_call(call, locals)?;
                    None
                }
            };
            if returned.is_some() {
                return Ok(returned);
            }
        }
        Ok(None)
    }

    fn init(&mut self, ty: Type, init: &'a Init, locals: &Locals) -> Result<Value, Trap> {
        match (ty, init) {
            (_, Init::List(_, items)) => {
                let items: Result<_, _> =
                    items.iter().map(|item| self.expr(item, locals)).collect();
                Ok(Value::Array(items?))
            }
            (Type::Array(len, _), Init::Expr(value)) => Ok(match self.expr(value, locals)? {
                Value::Array(array) => Value::Array(array),
                scalar => Value::Array(vec![scalar; len]),
            }),
            (Type::Scalar(_), Init::Expr(value)) => self.expr(value, locals),
        }
    }

    fn do_call(&mut self, call: &'a Call, locals: &Locals) -> Result<Value, Trap> {
        let args: Result<_, _> = call.args.iter().map(|arg| self.expr(arg, locals)).collect();
        self.call(&call.name.text, args?)
    }

    fn int(&mut self, expr: &'a Expr, locals: &Locals) -> Result<i64, Trap> {
        match self.expr(expr, locals)? {
            Value::Int(value) => Ok(value),
            _ => unreachable!(),
        }
    }

    fn expr(&mut self, expr: &'a Expr, locals: &Locals) -> Result<Value, Trap> {
        Ok(match &expr.kind {
            ExprKind::Int(value) => Value::Int(*value),
            ExprKind::Bool(value) => Value::Bool(*value),
            ExprKind::Local(name) => locals[&name.text].clone(),
            ExprKind::Element(name, index) => {
                let index = self.int(index, locals)?;
                match &locals[&name.text] {
                    Value::Array(array) if (0..array.len() as i64).contains(&index) => {
                        array[index as usize].clone()
                    }
                    _ => return trap("index", name.pos),
                }
            }
            ExprKind::Len(name) => match &locals[&name.text] {
                Value::Array(array) => Value::Int(array.len() as i64),
                _ => unreachable!(),
            },
            ExprKind::Call(call) => self.do_call(call, locals)?,
            ExprKind::Not(operand) => Value::Bool(self.expr(operand, locals)? == Value::Bool(false)),
            ExprKind::Binary(op, left, right) => {
                let left = self.expr(left, locals)?;
                match (op, &left) {
                    (BinOp::And, Value::Bool(false)) | (BinOp::Or, Value::Bool(true)) => {
                        return Ok(left);
                    }
                    _ => {}
                }
                let right = self.expr(right, locals)?;
                let (Value::Int(a), Value::Int(b)) = (&left, &right) else {
                    return Ok(match op {
                        BinOp::And | BinOp::Or => right,
                        BinOp::Eq => Value::Bool(left == right),
                        BinOp::Ne => Value::Bool(left != right),
                        _ => unreachable!(),
                    });
                };
                let (a, b) = (i128::from(*a), i128::from(*b));
                let result = match op {
                    BinOp::Lt => return Ok(Value::Bool(a < b)),
                    BinOp::Le => return Ok(Value::Bool(a <= b)),
                    BinOp::Gt => return Ok(Value::Bool(a > b)),
                    BinOp::Ge => return Ok(Value::Bool(a >= b)),
                    BinOp::Eq => return Ok(Value::Bool(a == b)),
                    BinOp::Ne => return Ok(Value::Bool(a != b)),
                    BinOp::Div | BinOp::Rem if b == 0 => return trap("div-by-zero", expr.pos),
                    BinOp::Rem if a == i128::from(i64::MIN) && b == -1 => i128::MAX,
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => a / b,
                    BinOp::Rem => a % b,
                    BinOp::And | BinOp::Or => unreachable!(),
                };
                match i64::try_from(result) {
                    Ok(value) => Value::Int(value),
                    Err(_) => return trap("overflow", expr.pos),
                }
            }
        })
    }
}
