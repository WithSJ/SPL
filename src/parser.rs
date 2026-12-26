//! Recursive-descent parser for the grammar in SPEC.md section 2.

use crate::ast::{BinOp, Call, Expr, ExprKind, Function, Ident, Init, Program, Scalar, Stmt, Type};
use crate::diag::{Class, Pos, Result, error};
use crate::lexer::{Tok, Token};

const MAX_ARRAY_LEN: i64 = 65_536;
const MAX_FUNCTIONS: usize = 1_024;
const MAX_PARAMS: usize = 32;
const MAX_NESTING: usize = 128;

/// Parses the output of [`crate::lexer::lex`].
pub fn parse(tokens: Vec<Token>) -> Result<Program> {
    Parser { tokens, next: 0 }.program()
}

/// `next` never moves past the final `Tok::End`.
struct Parser {
    tokens: Vec<Token>,
    next: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.next]
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if token.tok != Tok::End {
            self.next += 1;
        }
        token
    }

    fn at(&self, fixed: &'static str) -> bool {
        self.peek().tok == Tok::Fixed(fixed)
    }

    fn accept(&mut self, fixed: &'static str) -> bool {
        let found = self.at(fixed);
        if found {
            self.advance();
        }
        found
    }

    fn expect(&mut self, fixed: &'static str) -> Result<()> {
        if self.accept(fixed) {
            return Ok(());
        }
        unexpected(self.peek(), &format!("`{fixed}`"))
    }

    fn ident(&mut self, role: &str) -> Result<Ident> {
        let token = self.advance();
        match token.tok {
            Tok::Ident(text) => Ok(Ident {
                text,
                pos: token.pos,
            }),
            _ => unexpected(&token, role),
        }
    }

    fn program(&mut self) -> Result<Program> {
        self.expect("spl0")?;
        let name = self.ident("a program name")?;
        let mut functions = Vec::new();
        while self.peek().tok != Tok::End {
            let pos = self.peek().pos;
            self.expect("fn")?;
            if functions.len() == MAX_FUNCTIONS {
                return limit(pos, "functions", MAX_FUNCTIONS);
            }
            functions.push(self.function()?);
        }
        Ok(Program { name, functions })
    }

    fn function(&mut self) -> Result<Function> {
        let ret = self.ty()?;
        let name = self.ident("a function name")?;
        self.expect("(")?;
        let mut params = Vec::new();
        while !self.accept(")") {
            if params.len() == MAX_PARAMS {
                return limit(self.peek().pos, "parameters", MAX_PARAMS);
            }
            params.push((self.ty()?, self.ident("a parameter name")?));
        }
        let body = self.block(1)?;
        Ok(Function {
            ret,
            name,
            params,
            body,
        })
    }

    fn ty(&mut self) -> Result<Type> {
        if !self.accept("[") {
            return Ok(Type::Scalar(self.scalar()?));
        }
        let token = self.advance();
        let Tok::Int(len) = token.tok else {
            return unexpected(&token, "an array length");
        };
        self.expect("]")?;
        let element = self.scalar()?;
        if !(1..=MAX_ARRAY_LEN).contains(&len) {
            let message = format!("array length must be in 1..={MAX_ARRAY_LEN}");
            return error(Class::Limit, token.pos, message);
        }
        Ok(Type::Array(len as usize, element))
    }

    fn scalar(&mut self) -> Result<Scalar> {
        let token = self.advance();
        match token.tok {
            Tok::Fixed("i64") => Ok(Scalar::I64),
            Tok::Fixed("bool") => Ok(Scalar::Bool),
            _ => unexpected(&token, "a type"),
        }
    }

    fn block(&mut self, nesting: usize) -> Result<Vec<Stmt>> {
        if nesting > MAX_NESTING {
            return limit(self.peek().pos, "nested blocks", MAX_NESTING);
        }
        self.expect("{")?;
        let mut stmts = Vec::new();
        while !self.accept("}") {
            stmts.push(self.stmt(nesting)?);
        }
        Ok(stmts)
    }

    /// Parses one statement of a block at the given nesting.
    fn stmt(&mut self, nesting: usize) -> Result<Stmt> {
        let token = self.advance();
        Ok(match token.tok {
            Tok::Fixed("let") => {
                let ty = self.ty()?;
                let name = self.ident("a name for the local")?;
                Stmt::Let(ty, name, self.init()?)
            }
            Tok::Fixed("set") => {
                let name = self.ident("the name of a local")?;
                if self.accept("[") {
                    let index = self.expr(1)?;
                    self.expect("]")?;
                    Stmt::SetElement(name, index, self.expr(1)?)
                } else {
                    Stmt::Set(name, self.expr(1)?)
                }
            }
            Tok::Fixed("if") => self.if_rest(nesting)?,
            Tok::Fixed("while") => Stmt::While(self.expr(1)?, self.block(nesting + 1)?),
            Tok::Fixed("return") => Stmt::Return(self.expr(1)?),
            Tok::Fixed("print") => {
                if let Tok::Str(text) = &self.peek().tok {
                    let text = text.clone();
                    self.advance();
                    Stmt::PrintText(token.pos, text)
                } else {
                    Stmt::Print(token.pos, self.expr(1)?)
                }
            }
            Tok::Fixed("do") => {
                let name = self.ident("a function name")?;
                if !self.at("(") {
                    return unexpected(self.peek(), "`(`");
                }
                Stmt::Do(self.call(name, 1)?)
            }
            _ => return unexpected(&token, "a statement or `}`"),
        })
    }

    /// Parses an `if` whose keyword has been consumed.
    fn if_rest(&mut self, nesting: usize) -> Result<Stmt> {
        let condition = self.expr(1)?;
        let then = self.block(nesting + 1)?;
        let otherwise = if !self.accept("else") {
            None
        } else if self.accept("if") {
            Some(vec![self.if_rest(nesting + 1)?])
        } else {
            Some(self.block(nesting + 1)?)
        };
        Ok(Stmt::If(condition, then, otherwise))
    }

    fn init(&mut self) -> Result<Init> {
        let pos = self.peek().pos;
        if !self.accept("[") {
            return Ok(Init::Expr(self.expr(1)?));
        }
        let mut items = vec![self.expr(1)?];
        while !self.accept("]") {
            items.push(self.expr(1)?);
        }
        Ok(Init::List(pos, items))
    }

    fn expr(&mut self, nesting: usize) -> Result<Expr> {
        let token = self.advance();
        let pos = token.pos;
        if nesting > MAX_NESTING {
            return limit(pos, "nested expressions", MAX_NESTING);
        }
        let kind = match token.tok {
            Tok::Int(value) => ExprKind::Int(value),
            Tok::Fixed("true") => ExprKind::Bool(true),
            Tok::Fixed("false") => ExprKind::Bool(false),
            Tok::Fixed("not") => ExprKind::Not(Box::new(self.expr(nesting + 1)?)),
            Tok::Fixed("len") => ExprKind::Len(self.ident("the name of an array")?),
            Tok::Fixed(text) => match BinOp::from_token(text) {
                Some(op) => {
                    let left = Box::new(self.expr(nesting + 1)?);
                    let right = Box::new(self.expr(nesting + 1)?);
                    ExprKind::Binary(op, left, right)
                }
                None => return unexpected(&token, "an expression"),
            },
            Tok::Ident(text) => {
                let name = Ident { text, pos };
                if self.at("(") {
                    ExprKind::Call(self.call(name, nesting)?)
                } else if self.accept("[") {
                    let index = self.expr(nesting + 1)?;
                    self.expect("]")?;
                    ExprKind::Element(name, Box::new(index))
                } else {
                    ExprKind::Local(name)
                }
            }
            Tok::Str(_) | Tok::End => return unexpected(&token, "an expression"),
        };
        Ok(Expr { pos, kind })
    }

    /// Parses the argument list of a call that is itself at the given nesting.
    fn call(&mut self, name: Ident, nesting: usize) -> Result<Call> {
        self.expect("(")?;
        let mut args = Vec::new();
        while !self.accept(")") {
            args.push(self.expr(nesting + 1)?);
        }
        Ok(Call { name, args })
    }
}

fn unexpected<T>(found: &Token, expected: &str) -> Result<T> {
    let message = format!("expected {expected}, found {}", found.tok);
    error(Class::Syntax, found.pos, message)
}

fn limit<T>(pos: Pos, what: &str, max: usize) -> Result<T> {
    error(Class::Limit, pos, format!("more than {max} {what}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn program(source: &str) -> Result<Program> {
        parse(lex(source.as_bytes())?)
    }

    fn body(source: &str) -> Result<Vec<Stmt>> {
        let mut program = program(&format!("spl0 t fn i64 main() {{ {source} }}"))?;
        Ok(program.functions.remove(0).body)
    }

    fn class(result: Result<impl std::fmt::Debug>) -> Class {
        result.unwrap_err().class
    }

    #[test]
    fn prefix_operators_nest_without_parentheses() {
        let stmts = body("return - * 2 3 + 4 5").unwrap();
        let [Stmt::Return(expr)] = &stmts[..] else {
            panic!("{stmts:?}")
        };
        let ExprKind::Binary(BinOp::Sub, left, right) = &expr.kind else {
            panic!("{expr:?}")
        };
        assert!(matches!(left.kind, ExprKind::Binary(BinOp::Mul, ..)));
        assert!(matches!(right.kind, ExprKind::Binary(BinOp::Add, ..)));
    }

    #[test]
    fn else_if_is_a_nested_if() {
        let short = body("if a { print 1 } else if b { print 2 } else { print 3 }");
        let long = body("if a { print 1 } else { if b { print 2 } else { print 3 } }");
        // Positions differ, so compare the printed trees without them.
        let shape = |stmts: Vec<Stmt>| {
            let text = format!("{stmts:?}");
            let mut parts = text.split("Pos {");
            let mut out = parts.next().unwrap().to_owned();
            for part in parts {
                out.push_str(part.split_once('}').unwrap().1);
            }
            out
        };
        assert_eq!(shape(short.unwrap()), shape(long.unwrap()));
    }

    #[test]
    fn malformed_programs_are_syntax_errors() {
        for source in [
            "",
            "spl0",
            "spl0 fn",
            "spl1 t",
            "t",
            "spl0 t 1",
            "spl0 t fn",
            "spl0 t fn main() { }",
            "spl0 t fn i64 main { }",
            "spl0 t fn i64 main(i64) { }",
            "spl0 t fn i64 main(n i64) { }",
            "spl0 t fn i64 main() {",
            "spl0 t fn i64 main() { } }",
            "spl0 t fn [x]i64 main() { }",
            "spl0 t fn [2][2]i64 main() { }",
            "spl0 t fn i64 let() { }",
        ] {
            assert_eq!(class(program(source)), Class::Syntax, "{source}");
        }
    }

    #[test]
    fn malformed_statements_are_syntax_errors() {
        for source in [
            "1",
            "f()",
            "let x 1",
            "let i64 1",
            "let i64 x",
            "let i64 x \"a\"",
            "let [2]i64 xs []",
            "let [2]i64 xs [1",
            "set 1 2",
            "set xs[0 1",
            "set xs[] 1",
            "if a print 1",
            "if a { } else print 1",
            "else { }",
            "while { }",
            "return",
            "print",
            "print + 1",
            "print 1 2",
            "print (+ 1 2)",
            "print xs[]",
            "print f(1",
            "print len 3",
            "print not",
            "do f",
            "do + 1 2",
            "do 1",
        ] {
            assert_eq!(class(body(source)), Class::Syntax, "{source}");
        }
    }

    #[test]
    fn array_lengths_are_bounded() {
        assert!(body("let [1]i64 xs 0 let [65536]bool ys false").is_ok());
        for bad in ["0", "-1", "65537"] {
            let result = body(&format!("let [{bad}]i64 xs 0"));
            assert_eq!(class(result), Class::Limit, "{bad}");
        }
    }

    #[test]
    fn nesting_is_bounded() {
        let exprs = |n: usize| body(&format!("print {}1", "not ".repeat(n - 1)));
        assert!(exprs(128).is_ok());
        assert_eq!(class(exprs(129)), Class::Limit);

        let calls = |n: usize| body(&format!("do {}1{}", "f(".repeat(n - 1), ")".repeat(n - 1)));
        assert!(calls(128).is_ok());
        assert_eq!(class(calls(129)), Class::Limit);

        let blocks =
            |n: usize| body(&format!("{}{}", "while a {".repeat(n - 1), "}".repeat(n - 1)));
        assert!(blocks(128).is_ok());
        assert_eq!(class(blocks(129)), Class::Limit);

        let chain = |n: usize| body(&vec!["if a { }"; n].join(" else "));
        assert!(chain(127).is_ok());
        assert_eq!(class(chain(128)), Class::Limit);
    }

    #[test]
    fn functions_and_parameters_are_bounded() {
        let functions = |n: usize| program(&format!("spl0 t {}", "fn i64 f() { }".repeat(n)));
        assert!(functions(1024).is_ok());
        assert_eq!(class(functions(1025)), Class::Limit);

        let params = |n: usize| program(&format!("spl0 t fn i64 f({}) {{ }}", "i64 a ".repeat(n)));
        assert!(params(32).is_ok());
        assert_eq!(class(params(33)), Class::Limit);
    }
}
