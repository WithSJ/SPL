// Runtime support. `codegen` copies this file into every generated program.

use std::fmt::Display;
use std::io::{Write, stderr, stdout};
use std::process::ExitCode;

const MAX_CALLS: u32 = 10_000;
/// Address space for `MAX_CALLS` frames. Memory is committed only when touched.
const STACK_BYTES: usize = 256 << 20;
const TRAP_STATUS: u8 = 101;

/// Line and column in the SPL source.
type At = (u32, u32);

/// A failed runtime check: its kind and position.
#[derive(Debug, PartialEq)]
struct Trap(&'static str, At);

type Run<T> = Result<T, Trap>;

fn add(a: i64, b: i64, at: At) -> Run<i64> {
    a.checked_add(b).ok_or(Trap("overflow", at))
}

fn sub(a: i64, b: i64, at: At) -> Run<i64> {
    a.checked_sub(b).ok_or(Trap("overflow", at))
}

fn mul(a: i64, b: i64, at: At) -> Run<i64> {
    a.checked_mul(b).ok_or(Trap("overflow", at))
}

fn div(a: i64, b: i64, at: At) -> Run<i64> {
    if b == 0 {
        return Err(Trap("div-by-zero", at));
    }
    a.checked_div(b).ok_or(Trap("overflow", at))
}

fn rem(a: i64, b: i64, at: At) -> Run<i64> {
    if b == 0 {
        return Err(Trap("div-by-zero", at));
    }
    a.checked_rem(b).ok_or(Trap("overflow", at))
}

fn load<T: Copy>(array: &[T], index: i64, at: At) -> Run<T> {
    let element = usize::try_from(index).ok().and_then(|i| array.get(i));
    element.copied().ok_or(Trap("index", at))
}

fn store<T>(index: i64, value: T, array: &mut [T], at: At) -> Run<()> {
    let element = usize::try_from(index).ok().and_then(|i| array.get_mut(i));
    *element.ok_or(Trap("index", at))? = value;
    Ok(())
}

/// Returns the depth of a callee, given the depth of its caller.
fn enter(depth: u32, at: At) -> Run<u32> {
    if depth < MAX_CALLS {
        Ok(depth + 1)
    } else {
        Err(Trap("call-depth", at))
    }
}

fn print(value: impl Display, at: At) -> Run<()> {
    let mut out = stdout().lock();
    let written = writeln!(out, "{value}").and_then(|()| out.flush());
    written.map_err(|_| Trap("output", at))
}

fn exit_status(value: i64, at: At) -> Run<u8> {
    match value {
        0..=100 => Ok(value as u8),
        _ => Err(Trap("exit-code", at)),
    }
}

/// Runs the translated `main`, declared at `at`, on a stack of `STACK_BYTES`.
fn start(main: fn(u32) -> Run<i64>, at: At) -> ExitCode {
    let thread = std::thread::Builder::new().stack_size(STACK_BYTES);
    let result = thread.spawn(move || exit_status(main(1)?, at));
    match result.map(|worker| worker.join()) {
        Ok(Ok(Ok(status))) => ExitCode::from(status),
        Ok(Ok(Err(Trap(kind, (line, col))))) => {
            let _ = writeln!(stderr(), "trap[{kind}] at {line}:{col}");
            ExitCode::from(TRAP_STATUS)
        }
        // There was no memory for the stack.
        _ => std::process::abort(),
    }
}
