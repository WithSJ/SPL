//! Compiler for SPL0, the language described in `SPEC.md`.

pub mod ask;
pub mod ai_view;
pub mod json_errors;
pub mod ast;
pub mod check;
pub mod cli;
pub mod codegen;
pub mod diag;
mod formatter;
mod interp;
pub mod lexer;
pub mod parser;
pub mod paths;
pub mod native;
pub mod rustc;
pub mod sir;
pub mod spl1d_parse;
pub mod spl1d_check;
pub mod spl1d_emit;
pub mod spl2_iface;
pub mod spl2_project;
pub mod spl3_record;
pub mod spl3_record_parse;
pub mod spl4_adt;
pub mod spl5_text;
pub mod spl6_vec;
pub mod spl7_control;
pub mod spl8_opt;
pub mod spl12_manifest;
pub mod spl12_runner;
pub mod spl19_float;
pub mod spl21_compact;
pub mod spm;
pub mod spl23_limits;

/// Runs the whole front end: lex, parse, check.
pub fn analyze(source: &[u8]) -> diag::Result<check::Checked> {
    check::check(parser::parse(lexer::lex(source)?)?)
}

pub mod spl22_dict;
