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
    /// The program's root `main`: an i64, a bool or a pointer to a list.
    fn spl_entry() -> i64;
    /// 0 i64, 1 bool, 2 [i64], 3 [bool].
    fn spl_kind() -> i64;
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

fn list(p: i64) -> &'static [i64] {
    let p = p as *const i64;
    // SAFETY: the generated code returns a block made by `spl_rt_list`, never freed.
    unsafe { std::slice::from_raw_parts(p.add(1), *p as usize) }
}

#[unsafe(no_mangle)]
pub extern "C" fn main(_argc: i32, _argv: *const *const u8) -> i32 {
    // SAFETY: the four functions take no arguments and only return values.
    let (kind, stack, data) = unsafe { (spl_kind(), spl_stack_bytes(), spl_data_limit()) };
    host::SPL_HOST_DATA_LIMIT.store(data as usize, std::sync::atomic::Ordering::Relaxed);
    let raw = kind == 2;
    let input = host::spl_host_input_args(0, raw, false, std::env::args_os().skip(1));
    // SAFETY: as above; the program runs on a thread with the stack it asked for.
    let run = std::thread::Builder::new().stack_size(stack as usize).spawn(|| unsafe { spl_entry() });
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
        _ => format!("{:?}", list(value).iter().map(|&b| b != 0).collect::<Vec<bool>>()),
    };
    host::spl_host_finish(shown, input.output);
    0
}
