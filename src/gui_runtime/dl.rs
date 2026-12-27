// System libraries, opened when a window is needed: a GUI program builds without
// their development files, and replays events on systems that have none.
use std::ffi::{CString, c_char, c_void};

#[cfg(windows)]
unsafe extern "system" {
    fn LoadLibraryExA(name: *const c_char, file: *const c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *mut c_void;
}
#[cfg(unix)]
unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Opens the first library of `names` that exists. It is never closed.
pub fn open(names: &[&str]) -> Result<*mut c_void, String> {
    for name in names {
        let c = CString::new(*name).expect("library names hold no zero");
        // SAFETY: `c` is a zero-terminated string that outlives the call.
        #[cfg(windows)]
        // LOAD_LIBRARY_SEARCH_SYSTEM32: never a file beside the program.
        let library = unsafe { LoadLibraryExA(c.as_ptr(), std::ptr::null(), 0x800) };
        #[cfg(unix)]
        // RTLD_NOW | RTLD_GLOBAL
        let library = unsafe { dlopen(c.as_ptr(), if cfg!(target_os = "macos") { 0xa } else { 0x102 }) };
        if !library.is_null() { return Ok(library); }
    }
    Err(format!("`{}` is not installed", names[0]))
}

pub fn symbol(library: *mut c_void, name: &str) -> Result<*mut c_void, String> {
    let c = CString::new(name).expect("function names hold no zero");
    // SAFETY: `library` comes from `open` and is never closed.
    #[cfg(windows)]
    let found = unsafe { GetProcAddress(library, c.as_ptr()) };
    #[cfg(unix)]
    let found = unsafe { dlsym(library, c.as_ptr()) };
    if found.is_null() { Err(format!("this system has no `{name}`")) } else { Ok(found) }
}

/// A struct of functions of one library, with `load` to fill it. The signatures
/// are the only promise made to the compiler: they must match the C headers.
macro_rules! library {
    ($lib:ident { $(fn $name:ident($($a:ty),*) $(-> $r:ty)?;)* }) => {
        #[allow(non_snake_case)]
        struct $lib { $($name: unsafe extern "system" fn($($a),*) $(-> $r)?),* }
        impl $lib {
            fn load(names: &[&str]) -> Result<Self, String> {
                let library = open(names)?;
                Self::find(&|name| symbol(library, name))
            }
            /// `find` must return the function with this name.
            fn find(find: &dyn Fn(&str) -> Result<*mut c_void, String>) -> Result<Self, String> {
                // SAFETY: a function pointer of the declared type, see above.
                Ok(Self { $($name: unsafe {
                    std::mem::transmute::<*mut c_void, unsafe extern "system" fn($($a),*) $(-> $r)?>(find(stringify!($name))?)
                }),* })
            }
        }
    };
}
