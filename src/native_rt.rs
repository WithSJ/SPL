//! The runtime of SPL's native backend, built once into a static library when
//! `spl` itself is built (see build.rs) and linked into every native program.
//! Building a native program therefore needs no Rust toolchain.
//!
//! The program's machine code (from `src/native/`) calls into this library
//! for what is not worth writing in machine code: the command line, output,
//! traps and memory. The host part is the same file that the Rust backend and
//! `spl run` use, so arguments, `--output` and error messages behave the same.
//!
//! Memory: lists are never freed in this first version, so no value can be
//! used after it is freed. Each list is limited by the list limit, checked in
//! the generated code before allocation.

#![allow(dead_code)]
#![allow(unsafe_code)]

#[path = "spl11_host_runtime.rs"]
mod host;

unsafe extern "C" {
    /// The program's root `main`, given the command line and the input: an
    /// i64, a bool, or a pointer to a list or a text.
    fn spl_entry(args: i64, input: i64) -> i64;
    /// 0 i64, 1 bool, 2 [i64], 3 [bool], 4 text, 5 [text].
    fn spl_kind() -> i64;
    /// How many parameters `main` takes (0, 1 or 2).
    fn spl_arity() -> i64;
    /// The input `main` takes: 0 none, 1 text, 2 bytes as [i64].
    fn spl_input() -> i64;
    /// Bytes of stack the program needs, for its deepest recursion.
    fn spl_stack_bytes() -> i64;
    /// The `limit data` of the project.
    fn spl_data_limit() -> i64;
}

/// A list is one block: its length, then its items, eight bytes each.
#[unsafe(no_mangle)]
pub extern "C" fn spl_rt_list(len: i64) -> *mut i64 {
    let n = usize::try_from(len).expect("checked list length");
    let block = vec![0i64; n + 1].into_boxed_slice();
    let p = Box::leak(block).as_mut_ptr();
    // SAFETY: the block has n + 1 elements.
    unsafe { *p = len };
    p
}

/// Reports a trap: `message` is the whole line, as the other backends write it.
#[unsafe(no_mangle)]
pub extern "C" fn spl_rt_trap(message: *const u8, len: usize) -> ! {
    // SAFETY: the generated code passes one of its own read-only strings.
    let text = unsafe { std::slice::from_raw_parts(message, len) };
    let _ = std::io::Write::write_all(&mut std::io::stderr(), text);
    std::process::exit(101)
}

/// A text is one block: its length in bytes, then its UTF-8 bytes.
fn new_text(s: &str) -> i64 {
    let words = s.len().div_ceil(8);
    let block = vec![0i64; words + 1].into_boxed_slice();
    let p = Box::leak(block).as_mut_ptr();
    // SAFETY: the block has room for the length and every byte.
    unsafe {
        *p = s.len() as i64;
        std::ptr::copy_nonoverlapping(s.as_ptr(), p.add(1) as *mut u8, s.len());
    }
    p as i64
}

fn text(p: i64) -> &'static str {
    let p = p as *const i64;
    // SAFETY: the generated code passes a text block (a literal or one made here),
    // which holds valid UTF-8 and is never freed.
    unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p.add(1) as *const u8, *p as usize)) }
}

fn new_list(items: &[i64]) -> i64 {
    let p = spl_rt_list(items.len() as i64);
    // SAFETY: the block has room for every item after its length.
    unsafe { std::ptr::copy_nonoverlapping(items.as_ptr(), p.add(1), items.len()) };
    p as i64
}

/// The text operations that cannot fail, by number (see `text_code` in codegen.rs).
#[unsafe(no_mangle)]
pub extern "C" fn spl_rt_text(op: i64, a: i64, b: i64) -> i64 {
    let blank = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r');
    match op {
        0 => new_text(&format!("{}{}", text(a), text(b))),
        1 => text(a).chars().count() as i64,
        2 => text(a).len() as i64,
        3 => i64::from(text(a) == text(b)),
        4 => i64::from(text(a).contains(text(b))),
        5 => i64::from(text(a).starts_with(text(b))),
        6 => i64::from(text(a).ends_with(text(b))),
        7 => new_text(&a.to_string()),
        8 => new_text(&(a != 0).to_string()),
        9 => i64::from(text(a).chars().all(blank)),
        10 => new_text(text(a).trim_matches(blank)),
        _ => std::process::abort(),
    }
}

/// `text.split`; 0 when there would be more than `limit` parts.
#[unsafe(no_mangle)]
pub extern "C" fn spl_rt_split(t: i64, sep: i64, limit: i64) -> i64 {
    let (s, d) = (text(t), text(sep));
    let parts: Vec<i64> = if d.is_empty() { s.chars().map(|c| new_text(&c.to_string())).collect() } else { s.split(d).map(new_text).collect() };
    if parts.len() as i64 > limit { return 0; }
    new_list(&parts)
}

#[unsafe(no_mangle)]
pub extern "C" fn spl_rt_join(xs: i64, sep: i64) -> i64 {
    let parts: Vec<&str> = list(xs).iter().map(|&p| text(p)).collect();
    new_text(&parts.join(text(sep)))
}

fn list(p: i64) -> &'static [i64] {
    let p = p as *const i64;
    // SAFETY: the generated code returns a block made by `spl_rt_list`, never freed.
    unsafe { std::slice::from_raw_parts(p.add(1), *p as usize) }
}

#[unsafe(no_mangle)]
pub extern "C" fn main(_argc: i32, _argv: *const *const u8) -> i32 {
    // SAFETY: these functions take no arguments and only return values.
    let (kind, stack, data, arity, input_kind) = unsafe { (spl_kind(), spl_stack_bytes(), spl_data_limit(), spl_arity(), spl_input()) };
    host::SPL_HOST_DATA_LIMIT.store(data as usize, std::sync::atomic::Ordering::Relaxed);
    let raw = kind == 2;
    let input = host::spl_host_input_args(arity as usize, kind == 4 || raw, input_kind == 2, std::env::args_os().skip(1));
    let args = if arity > 0 { new_list(&input.args.iter().map(|a| new_text(a)).collect::<Vec<i64>>()) } else { 0 };
    let given = match (&input.input, &input.bytes) { (Some(s), _) => new_text(s), (_, Some(b)) => new_list(b), _ => 0 };
    // SAFETY: the program runs on a thread with the stack it asked for.
    let run = std::thread::Builder::new().stack_size(stack as usize).spawn(move || unsafe { spl_entry(args, given) });
    let value = match run.map(|t| t.join()) {
        Ok(Ok(v)) => v,
        _ => std::process::abort(),
    };
    let shown = match kind {
        0 => value.to_string(),
        1 => (value != 0).to_string(),
        2 if input.output.is_some() => {
            host::spl_host_finish_bytes(list(value), input.output.unwrap());
            return 0;
        }
        2 => format!("{:?}", list(value)),
        3 => format!("{:?}", list(value).iter().map(|&b| b != 0).collect::<Vec<bool>>()),
        4 => text(value).to_owned(),
        _ => format!("{:?}", list(value).iter().map(|&p| text(p)).collect::<Vec<&str>>()),
    };
    host::spl_host_finish(shown, input.output);
    0
}
