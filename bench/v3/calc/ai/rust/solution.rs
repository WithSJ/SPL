use std::collections::HashMap;
use std::io::Write;

#[derive(Clone, Copy, PartialEq)]
enum Tok {
    Int(Option<i64>),
    Name(usize, usize),
    Let,
    Print,
    Min,
    Max,
    Abs,
    Sym(u8),
}

enum Op {
    Lit(Option<i64>),
    Var(usize, usize),
    Neg,
    Abs,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Min,
    Max,
}

fn tokenize(s: &[u8]) -> Option<Vec<Tok>> {
    let mut out = Vec::new();
    let mut i = 0;
    let n = s.len();
    while i < n {
        let c = s[i];
        if c == b' ' {
            i += 1;
        } else if c.is_ascii_digit() {
            let mut v: Option<i64> = Some(0);
            while i < n && s[i].is_ascii_digit() {
                let d = (s[i] - b'0') as i64;
                v = v.and_then(|x| x.checked_mul(10)).and_then(|x| x.checked_add(d));
                i += 1;
            }
            out.push(Tok::Int(v));
        } else if c.is_ascii_lowercase() {
            let st = i;
            while i < n && (s[i].is_ascii_lowercase() || s[i].is_ascii_digit() || s[i] == b'_') {
                i += 1;
            }
            let w = &s[st..i];
            out.push(match w {
                b"let" => Tok::Let,
                b"print" => Tok::Print,
                b"min" => Tok::Min,
                b"max" => Tok::Max,
                b"abs" => Tok::Abs,
                _ => Tok::Name(st, i),
            });
        } else if b"+-*/%(),=".contains(&c) {
            out.push(Tok::Sym(c));
            i += 1;
        } else {
            return None;
        }
    }
    Some(out)
}

struct P<'a> {
    t: &'a [Tok],
    i: usize,
    code: Vec<Op>,
}

impl<'a> P<'a> {
    fn peek(&self) -> Option<Tok> {
        self.t.get(self.i).copied()
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(Tok::Sym(c)) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> bool {
        if !self.term() {
            return false;
        }
        loop {
            let op = if self.eat(b'+') {
                Op::Add
            } else if self.eat(b'-') {
                Op::Sub
            } else {
                return true;
            };
            if !self.term() {
                return false;
            }
            self.code.push(op);
        }
    }
    fn term(&mut self) -> bool {
        if !self.unary() {
            return false;
        }
        loop {
            let op = if self.eat(b'*') {
                Op::Mul
            } else if self.eat(b'/') {
                Op::Div
            } else if self.eat(b'%') {
                Op::Mod
            } else {
                return true;
            };
            if !self.unary() {
                return false;
            }
            self.code.push(op);
        }
    }
    fn unary(&mut self) -> bool {
        // iterative handling of chains of unary minus
        let mut negs = 0usize;
        while self.eat(b'-') {
            negs += 1;
        }
        if !self.primary() {
            return false;
        }
        for _ in 0..negs {
            self.code.push(Op::Neg);
        }
        true
    }
    fn primary(&mut self) -> bool {
        let t = match self.peek() {
            Some(t) => t,
            None => return false,
        };
        self.i += 1;
        match t {
            Tok::Int(v) => {
                self.code.push(Op::Lit(v));
                true
            }
            Tok::Name(a, b) => {
                self.code.push(Op::Var(a, b));
                true
            }
            Tok::Min | Tok::Max => {
                if !self.eat(b'(') || !self.expr() || !self.eat(b',') || !self.expr() || !self.eat(b')') {
                    return false;
                }
                self.code.push(if t == Tok::Min { Op::Min } else { Op::Max });
                true
            }
            Tok::Abs => {
                if !self.eat(b'(') || !self.expr() || !self.eat(b')') {
                    return false;
                }
                self.code.push(Op::Abs);
                true
            }
            Tok::Sym(b'(') => self.expr() && self.eat(b')'),
            _ => false,
        }
    }
}

#[derive(Debug)]
enum E {
    Syntax,
    Undefined,
    Overflow,
    DivZero,
}

fn eval(code: &[Op], line: &[u8], vars: &HashMap<Vec<u8>, i64>) -> Result<i64, E> {
    let mut st: Vec<i64> = Vec::with_capacity(16);
    for op in code {
        match op {
            Op::Lit(v) => st.push(v.ok_or(E::Overflow)?),
            Op::Var(a, b) => st.push(*vars.get(&line[*a..*b]).ok_or(E::Undefined)?),
            Op::Neg => {
                let x = st.pop().unwrap();
                st.push(x.checked_neg().ok_or(E::Overflow)?);
            }
            Op::Abs => {
                let x = st.pop().unwrap();
                st.push(x.checked_abs().ok_or(E::Overflow)?);
            }
            _ => {
                let b = st.pop().unwrap();
                let a = st.pop().unwrap();
                let r = match op {
                    Op::Add => a.checked_add(b).ok_or(E::Overflow)?,
                    Op::Sub => a.checked_sub(b).ok_or(E::Overflow)?,
                    Op::Mul => a.checked_mul(b).ok_or(E::Overflow)?,
                    Op::Div => {
                        if b == 0 {
                            return Err(E::DivZero);
                        }
                        a.checked_div(b).ok_or(E::Overflow)?
                    }
                    Op::Mod => {
                        if b == 0 {
                            return Err(E::DivZero);
                        }
                        a.checked_rem(b).ok_or(E::Overflow)?
                    }
                    Op::Min => a.min(b),
                    Op::Max => a.max(b),
                    _ => unreachable!(),
                };
                st.push(r);
            }
        }
    }
    Ok(st.pop().unwrap())
}

fn run() {
    let path = std::env::args().nth(1).expect("usage: solution INPUT");
    let data = std::fs::read(&path).expect("read");
    let mut out: Vec<u8> = Vec::new();
    let mut vars: HashMap<Vec<u8>, i64> = HashMap::new();
    let mut stmts = 0u64;
    let mut errs = 0u64;
    for (idx, line) in data.split(|&b| b == b'\n').enumerate() {
        let ln = idx + 1;
        match line.iter().find(|&&b| b != b' ') {
            None => continue,
            Some(b'#') => continue,
            _ => {}
        }
        stmts += 1;
        let res: Result<Option<(Option<(usize, usize)>, i64)>, E> = (|| {
            let toks = tokenize(line).ok_or(E::Syntax)?;
            let mut p = P { t: &toks, i: 0, code: Vec::new() };
            let target = match p.peek() {
                Some(Tok::Let) => {
                    p.i += 1;
                    let nm = match p.peek() {
                        Some(Tok::Name(a, b)) => (a, b),
                        _ => return Err(E::Syntax),
                    };
                    p.i += 1;
                    if !p.eat(b'=') {
                        return Err(E::Syntax);
                    }
                    Some(nm)
                }
                Some(Tok::Print) => {
                    p.i += 1;
                    None
                }
                _ => return Err(E::Syntax),
            };
            if !p.expr() || p.i != toks.len() {
                return Err(E::Syntax);
            }
            let v = eval(&p.code, line, &vars)?;
            Ok(Some((target, v)))
        })();
        match res {
            Ok(Some((Some((a, b)), v))) => {
                vars.insert(line[a..b].to_vec(), v);
            }
            Ok(Some((None, v))) => {
                writeln!(out, "{}", v).unwrap();
            }
            Ok(None) => {}
            Err(e) => {
                errs += 1;
                let k = match e {
                    E::Syntax => "syntax",
                    E::Undefined => "undefined",
                    E::Overflow => "overflow",
                    E::DivZero => "divzero",
                };
                writeln!(out, "error {} {}", ln, k).unwrap();
            }
        }
    }
    writeln!(out, "lines {} errors {} vars {}", stmts, errs, vars.len()).unwrap();
    let mut h: u32 = 2166136261;
    for &b in &out {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    writeln!(out, "checksum {}", h).unwrap();
    std::io::stdout().write_all(&out).unwrap();
}

fn main() {
    let t = std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap();
    t.join().unwrap();
}
