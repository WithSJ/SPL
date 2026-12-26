//! Name, type and return checking (SPEC.md section 4).

use crate::ast::{BinOp, Call, Expr, ExprKind, Function, Ident, Init, Program, Stmt, Type};
use crate::diag::{Class, Result, error};
use std::collections::HashMap;

const MAX_LOCALS: usize = 256;

/// A program that passed every static check. Only [`check`] creates one.
#[derive(Debug)]
pub struct Checked(Program);

impl Checked {
    pub fn program(&self) -> &Program {
        &self.0
    }
}

pub fn check(program: Program) -> Result<Checked> {
    let mut functions = HashMap::new();
    for function in &program.functions {
        let Ident { text, pos } = &function.name;
        if functions.insert(text.as_str(), function).is_some() {
            let message = format!("function `{text}` is already defined");
            return error(Class::Name, *pos, message);
        }
    }
    let Some(main) = functions.get("main") else {
        return error(Class::Name, program.name.pos, "there is no `main` function");
    };
    if main.ret != Type::I64 || !main.params.is_empty() {
        let message = "`main` must be declared as `fn i64 main()`";
        return error(Class::Type, main.name.pos, message);
    }
    for function in &program.functions {
        let mut checker = Checker {
            functions: &functions,
            ret: function.ret,
            visible: Vec::new(),
            declared: 0,
        };
        checker.function(function)?;
    }
    Ok(Checked(program))
}

/// State for one function.
struct Checker<'a> {
    functions: &'a HashMap<&'a str, &'a Function>,
    ret: Type,
    visible: Vec<(&'a str, Type)>,
    /// Counts every declaration, including those no longer visible.
    declared: usize,
}

impl<'a> Checker<'a> {
    fn function(&mut self, function: &'a Function) -> Result<()> {
        for (ty, name) in &function.params {
            self.declare(name, *ty)?;
        }
        self.block(&function.body)?;
        if !function.body.iter().any(Stmt::returns) {
            let Ident { text, pos } = &function.name;
            let message = format!("`{text}` can end without a `return`");
            return error(Class::Type, *pos, message);
        }
        Ok(())
    }

    fn declare(&mut self, name: &'a Ident, ty: Type) -> Result<()> {
        let Ident { text, pos } = name;
        if self.visible.iter().any(|(other, _)| other == text) {
            let message = format!("`{text}` is already declared");
            return error(Class::Name, *pos, message);
        }
        if self.declared == MAX_LOCALS {
            let message = format!("more than {MAX_LOCALS} locals in a function");
            return error(Class::Limit, *pos, message);
        }
        self.declared += 1;
        self.visible.push((text, ty));
        Ok(())
    }

    fn block(&mut self, stmts: &'a [Stmt]) -> Result<()> {
        let outer = self.visible.len();
        for stmt in stmts {
            self.stmt(stmt)?;
        }
        self.visible.truncate(outer);
        Ok(())
    }

    fn stmt(&mut self, stmt: &'a Stmt) -> Result<()> {
        match stmt {
            Stmt::Let(ty, name, init) => {
                self.init(*ty, init)?;
                self.declare(name, *ty)?;
            }
            Stmt::Set(name, value) => {
                self.expect(value, self.local(name)?)?;
            }
            Stmt::SetElement(name, index, value) => {
                let element = self.element(name)?;
                self.expect(index, Type::I64)?;
                self.expect(value, element)?;
            }
            Stmt::If(condition, then, otherwise) => {
                self.expect(condition, Type::BOOL)?;
                self.block(then)?;
                self.block(otherwise.as_deref().unwrap_or_default())?;
            }
            Stmt::While(condition, body) => {
                self.expect(condition, Type::BOOL)?;
                self.block(body)?;
            }
            Stmt::Return(value) => {
                self.expect(value, self.ret)?;
            }
            Stmt::Print(_, value) => {
                self.scalar(value)?;
            }
            Stmt::PrintText(..) => {}
            Stmt::Do(call) => {
                self.call(call)?;
            }
        }
        Ok(())
    }

    fn init(&self, ty: Type, init: &Init) -> Result<()> {
        match (ty, init) {
            (Type::Array(len, element), Init::List(pos, items)) => {
                if items.len() != len {
                    let message = format!("expected {len} elements, found {}", items.len());
                    return error(Class::Type, *pos, message);
                }
                for item in items {
                    self.expect(item, Type::Scalar(element))?;
                }
            }
            (Type::Scalar(_), Init::List(pos, _)) => {
                return error(Class::Type, *pos, format!("expected {ty}, found a list"));
            }
            (Type::Array(_, element), Init::Expr(value)) => {
                let found = self.expr(value)?;
                if found != ty && found != Type::Scalar(element) {
                    let message = format!("expected {ty} or {element}, found {found}");
                    return error(Class::Type, value.pos, message);
                }
            }
            (Type::Scalar(_), Init::Expr(value)) => {
                self.expect(value, ty)?;
            }
        }
        Ok(())
    }

    fn expr(&self, expr: &Expr) -> Result<Type> {
        match &expr.kind {
            ExprKind::Int(_) => Ok(Type::I64),
            ExprKind::Bool(_) => Ok(Type::BOOL),
            ExprKind::Local(name) => self.local(name),
            ExprKind::Element(name, index) => {
                let element = self.element(name)?;
                self.expect(index, Type::I64)?;
                Ok(element)
            }
            ExprKind::Len(name) => {
                self.element(name)?;
                Ok(Type::I64)
            }
            ExprKind::Call(call) => self.call(call),
            ExprKind::Not(operand) => self.expect(operand, Type::BOOL),
            ExprKind::Binary(op, left, right) => {
                let (operand, result) = match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                        (self.expect(left, Type::I64)?, Type::I64)
                    }
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        (self.expect(left, Type::I64)?, Type::BOOL)
                    }
                    BinOp::Eq | BinOp::Ne => (self.scalar(left)?, Type::BOOL),
                    BinOp::And | BinOp::Or => (self.expect(left, Type::BOOL)?, Type::BOOL),
                };
                self.expect(right, operand)?;
                Ok(result)
            }
        }
    }

    /// Requires `want` and returns it.
    fn expect(&self, expr: &Expr, want: Type) -> Result<Type> {
        let found = self.expr(expr)?;
        if found != want {
            let message = format!("expected {want}, found {found}");
            return error(Class::Type, expr.pos, message);
        }
        Ok(found)
    }

    /// Requires any type except an array.
    fn scalar(&self, expr: &Expr) -> Result<Type> {
        let found = self.expr(expr)?;
        if let Type::Array(..) = found {
            let message = format!("expected i64 or bool, found {found}");
            return error(Class::Type, expr.pos, message);
        }
        Ok(found)
    }

    fn call(&self, call: &Call) -> Result<Type> {
        let Ident { text, pos } = &call.name;
        let Some(function) = self.functions.get(text.as_str()) else {
            return error(Class::Name, *pos, format!("unknown function `{text}`"));
        };
        let (want, found) = (function.params.len(), call.args.len());
        if want != found {
            let message = format!("`{text}` takes {want} arguments, found {found}");
            return error(Class::Type, *pos, message);
        }
        for ((ty, _), arg) in function.params.iter().zip(&call.args) {
            self.expect(arg, *ty)?;
        }
        Ok(function.ret)
    }

    fn local(&self, name: &Ident) -> Result<Type> {
        let Ident { text, pos } = name;
        match self.visible.iter().find(|(other, _)| other == text) {
            Some((_, ty)) => Ok(*ty),
            None => error(Class::Name, *pos, format!("unknown local `{text}`")),
        }
    }

    /// The element type of an array local.
    fn element(&self, name: &Ident) -> Result<Type> {
        match self.local(name)? {
            Type::Array(_, element) => Ok(Type::Scalar(element)),
            ty => {
                let message = format!("`{}` is {ty}, not an array", name.text);
                error(Class::Type, name.pos, message)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::analyze;
    use crate::diag::Class;

    /// Checks a whole program and returns the class and position of its error.
    fn program(source: &str) -> Option<(Class, String)> {
        let result = analyze(format!("spl0 t {source}").as_bytes());
        result.err().map(|e| (e.class, e.pos.to_string()))
    }

    /// Checks statements inside `main`, next to a few helper functions.
    fn body(source: &str) -> Option<Class> {
        let helpers = "fn i64 one(i64 n) { return n } fn bool yes() { return true } \
                       fn [2]i64 pair([2]i64 p) { return p }";
        let main = format!("fn i64 main() {{ {source} return 0 }}");
        program(&format!("{helpers} {main}")).map(|(class, _)| class)
    }

    #[test]
    fn well_typed_statements_are_accepted() {
        for source in [
            "let i64 x 1 set x + x one(x) print x",
            "let bool b and yes() not == 1 2 print b",
            "print == true false print != 1 2 print or true false",
            "let [2]i64 a 7 let [2]i64 b [1 one(2)] let [2]i64 c a let [2]i64 d pair(b)",
            "let [2]i64 a 7 set a pair(a) set a[len a] a[0]",
            "let [2]bool f yes() if f[1] { print 1 } else { print 2 }",
            "if true { let i64 x 1 } else { let bool x true } while false { let i64 x 2 }",
            "if true { let i64 x 1 } let bool x true",
            "do one(1) do yes() do main()",
            "let i64 one 1 print one(one)",
            "return 1 print 2",
            "print / 1 0",
        ] {
            assert_eq!(body(source), None, "{source}");
        }
    }

    #[test]
    fn unknown_and_duplicate_names_are_rejected() {
        for source in [
            "print x",
            "set x 1",
            "set x[0] 1",
            "print x[0]",
            "print len x",
            "print x()",
            "do x()",
            "let i64 x x",
            "let i64 x 1 let i64 x 2",
            "let i64 x 1 if true { let bool x true }",
            "if true { let i64 x 1 } print x",
            "while true { let i64 x 1 } print x",
            "print one",
        ] {
            assert_eq!(body(source), Some(Class::Name), "{source}");
        }
    }

    #[test]
    fn ill_typed_statements_are_rejected() {
        for source in [
            "let i64 x true",
            "let bool x 1",
            "let i64 x [1]",
            "let i64 x 1 set x true",
            "let i64 x 1 print x[0]",
            "let i64 x 1 set x[0] 1",
            "let i64 x 1 print len x",
            "let [2]i64 a [1]",
            "let [2]i64 a [1 2 3]",
            "let [2]i64 a [1 true]",
            "let [2]i64 a true",
            "let [2]i64 a 0 let [3]i64 b a",
            "let [2]i64 a 0 let [2]bool b a",
            "let [2]i64 a 0 set a 1",
            "let [2]i64 a 0 set a[0] true",
            "let [2]i64 a 0 set a[true] 1",
            "let [2]i64 a 0 print a[true]",
            "let [2]i64 a 0 print a",
            "let [2]i64 a 0 print == a a",
            "let [2]i64 a 0 print + a 1",
            "print + 1 true",
            "print + true 1",
            "print < true false",
            "print == 1 true",
            "print and 1 true",
            "print or true 1",
            "print not 1",
            "if 1 { }",
            "while 1 { }",
            "return true",
            "do one()",
            "do one(1 2)",
            "do one(true)",
            "let [3]i64 a 0 do pair(a)",
            "do pair(1)",
        ] {
            assert_eq!(body(source), Some(Class::Type), "{source}");
        }
    }

    #[test]
    fn every_path_must_return() {
        for source in [
            "return 1",
            "if true { return 1 } else { return 2 }",
            "if true { return 1 } else if false { return 2 } else { return 3 }",
            "if true { } return 1",
            "return 1 while true { }",
        ] {
            let source = format!("fn i64 main() {{ {source} }}");
            assert_eq!(program(&source), None, "{source}");
        }
        for source in [
            "",
            "print 1",
            "if true { return 1 }",
            "if true { return 1 } else { }",
            "if true { return 1 } else if false { return 2 }",
            "while true { return 1 }",
        ] {
            let source = format!("fn i64 main() {{ {source} }}");
            let missing = Some((Class::Type, "1:15".to_owned()));
            assert_eq!(program(&source), missing, "{source}");
        }
    }

    #[test]
    fn main_and_function_names_are_checked() {
        let class = |source| program(source).map(|(class, _)| class);
        assert_eq!(class(""), Some(Class::Name));
        assert_eq!(class("fn i64 f() { return 0 }"), Some(Class::Name));
        assert_eq!(class("fn bool main() { return true }"), Some(Class::Type));
        assert_eq!(class("fn i64 main(i64 n) { return n }"), Some(Class::Type));
        let twice = "fn i64 f() { return 0 }".repeat(2) + "fn i64 main() { return 0 }";
        assert_eq!(class(&twice), Some(Class::Name));
        let params = "fn i64 f(i64 a i64 a) { return 0 } fn i64 main() { return 0 }";
        assert_eq!(class(params), Some(Class::Name));
    }

    #[test]
    fn locals_are_bounded_per_function() {
        let locals = |n: usize| {
            let lets: String = (0..n).map(|i| format!("let i64 v{i} 0 ")).collect();
            body(&lets)
        };
        assert_eq!(locals(256), None);
        assert_eq!(locals(257), Some(Class::Limit));
        // Locals of finished blocks still count.
        let blocks = |n: usize| body(&"if true { let i64 x 0 } ".repeat(n));
        assert_eq!(blocks(256), None);
        assert_eq!(blocks(257), Some(Class::Limit));
    }

    #[test]
    fn deep_programs_are_checked_in_linear_time() {
        let depth = 127;
        let equal = format!("print {} {}", "== ".repeat(depth), "true ".repeat(depth + 1));
        assert_eq!(body(&equal), None);
        let blocks = format!("{} {}", "if true {".repeat(depth), "}".repeat(depth));
        assert_eq!(body(&blocks), None);
    }
}
