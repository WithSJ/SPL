//! Syntax tree. The shape follows the grammar in SPEC.md section 2.

use crate::diag::Pos;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    I64,
    Bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Scalar(Scalar),
    Array(usize, Scalar),
}

impl Type {
    pub const I64: Type = Type::Scalar(Scalar::I64);
    pub const BOOL: Type = Type::Scalar(Scalar::Bool);
}

impl fmt::Display for Scalar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Scalar::I64 => "i64",
            Scalar::Bool => "bool",
        })
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Scalar(scalar) => write!(f, "{scalar}"),
            Type::Array(len, scalar) => write!(f, "[{len}]{scalar}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ident {
    pub text: String,
    pub pos: Pos,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub name: Ident,
    pub functions: Vec<Function>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub ret: Type,
    pub name: Ident,
    pub params: Vec<(Type, Ident)>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Let(Type, Ident, Init),
    Set(Ident, Expr),
    SetElement(Ident, Expr, Expr),
    /// `else if` is stored as an `else` block that holds one `If`.
    If(Expr, Vec<Stmt>, Option<Vec<Stmt>>),
    While(Expr, Vec<Stmt>),
    Return(Expr),
    Print(Pos, Expr),
    PrintText(Pos, String),
    Do(Call),
}

impl Stmt {
    /// Whether control can never continue past this statement (SPEC.md section 4).
    pub fn returns(&self) -> bool {
        match self {
            Stmt::Return(_) => true,
            Stmt::If(_, then, Some(otherwise)) => {
                then.iter().any(Stmt::returns) && otherwise.iter().any(Stmt::returns)
            }
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Init {
    Expr(Expr),
    List(Pos, Vec<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub pos: Pos,
    pub kind: ExprKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Bool(bool),
    Local(Ident),
    Element(Ident, Box<Expr>),
    Len(Ident),
    Call(Call),
    Not(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub name: Ident,
    pub args: Vec<Expr>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

impl BinOp {
    pub fn from_token(token: &str) -> Option<BinOp> {
        Some(match token {
            "+" => BinOp::Add,
            "-" => BinOp::Sub,
            "*" => BinOp::Mul,
            "/" => BinOp::Div,
            "%" => BinOp::Rem,
            "<" => BinOp::Lt,
            "<=" => BinOp::Le,
            ">" => BinOp::Gt,
            ">=" => BinOp::Ge,
            "==" => BinOp::Eq,
            "!=" => BinOp::Ne,
            "and" => BinOp::And,
            "or" => BinOp::Or,
            _ => return None,
        })
    }
}
