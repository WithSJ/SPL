// `gl.map`: a GLSL function for every index of a list, on the graphics card.
// One thread owns the OpenGL 4.3 context and serves the others in turn; it is
// apart from the threads of windows, which have contexts of their own.
use dl::*;
use std::ffi::{CString, c_char, c_void};
use std::sync::mpsc::{Receiver, Sender, channel};

library!(Gl {
    fn glCreateShader(u32) -> u32;
    fn glShaderSource(u32, i32, *const *const c_char, *const i32);
    fn glCompileShader(u32);
    fn glGetShaderiv(u32, u32, *mut i32);
    fn glGetShaderInfoLog(u32, i32, *mut i32, *mut u8);
    fn glDeleteShader(u32);
    fn glCreateProgram() -> u32;
    fn glAttachShader(u32, u32);
    fn glLinkProgram(u32);
    fn glGetProgramiv(u32, u32, *mut i32);
    fn glGetProgramInfoLog(u32, i32, *mut i32, *mut u8);
    fn glDeleteProgram(u32);
    fn glUseProgram(u32);
    fn glGetUniformLocation(u32, *const c_char) -> i32;
    fn glUniform1i(i32, i32);
    fn glGenBuffers(i32, *mut u32);
    fn glBindBufferBase(u32, u32, u32);
    fn glBufferData(u32, isize, *const c_void, u32);
    fn glGetBufferSubData(u32, isize, isize, *mut c_void);
    fn glDispatchCompute(u32, u32, u32);
    fn glMemoryBarrier(u32);
    fn glFinish();
    fn glGetError() -> u32;
    fn glGetIntegerv(u32, *mut i32);
});

/// Query the actual context instead of relying on a creation request being honored.
fn validated_context(find: &dyn Fn(&str) -> Result<*mut c_void, String>) -> Result<Gl, String> {
    let gl = Gl::find(find)?;
    // SAFETY: a GL context is current on this worker thread. Each selected pname
    // is scalar, so glGetIntegerv writes at most one initialized i32.
    let get = |name| {
        let mut value = 0;
        unsafe { (gl.glGetIntegerv)(name, &mut value); }
        value
    };
    let (major, minor, profile, flags, reset) =
        (get(0x821b), get(0x821c), get(0x9126), get(0x821e), get(0x8256));
    if unsafe { (gl.glGetError)() } != 0 || (major, minor) < (4,3)
        || profile & 1 == 0 || flags & 4 == 0 || reset != 0x8252 {
        return Err("no robust OpenGL 4.3 core context with reset notification".into());
    }
    Ok(gl)
}

pub enum Fault {
    /// No driver with OpenGL 4.3.
    Missing,
    /// The function does not compile, or the driver failed.
    Broken(String),
}
struct Job { code: String, count: usize, width: usize, input: Vec<f32>, reply: Sender<Result<Vec<f32>, Fault>> }

/// The numbers that `f` in `code` returns for one index.
pub fn width(code: &str) -> Option<usize> {
    ["float f(", "vec2 f(", "vec3 f(", "vec4 f("].iter().position(|head| code.contains(head)).map(|i| i + 1)
}

/// `f(0)` to `f(count - 1)`, each `width` numbers.
pub fn map(code: &str, count: usize, width: usize, input: Vec<f32>) -> Result<Vec<f32>, Fault> {
    static JOBS: std::sync::OnceLock<Option<std::sync::Mutex<Sender<Job>>>> = std::sync::OnceLock::new();
    let jobs = JOBS.get_or_init(|| {
        let (to, jobs) = channel();
        std::thread::Builder::new().spawn(move || serve(jobs)).ok().map(|_| std::sync::Mutex::new(to))
    });
    let (reply, answer) = channel();
    let job = Job { code: code.to_owned(), count, width, input, reply };
    let sent = jobs.as_ref().is_some_and(|to| to.lock().is_ok_and(|to| to.send(job).is_ok()));
    if !sent { return Err(Fault::Missing); }
    answer.recv().unwrap_or(Err(Fault::Missing))
}

fn serve(jobs: Receiver<Job>) {
    // Without a context the thread ends, and every job is answered by `Missing`.
    let Ok(gl) = start() else { return };
    let mut worker = Worker { gl, buffers: [0; 2], programs: Vec::new() };
    // SAFETY: the context is current on this thread and stays so.
    unsafe { (worker.gl.glGenBuffers)(2, worker.buffers.as_mut_ptr()); }
    for job in jobs {
        let result = worker.run(&job).map_err(Fault::Broken);
        let _ = job.reply.send(result);
    }
}

struct Worker { gl: Gl, buffers: [u32; 2], programs: Vec<(String, u32)> }
const STORAGE: u32 = 0x90d2; // GL_SHADER_STORAGE_BUFFER
const GROUP: usize = 64;

impl Worker {
    fn run(&mut self, job: &Job) -> Result<Vec<f32>, String> {
        let program = self.program(job)?;
        let gl = &self.gl;
        let bytes = |n: usize| isize::try_from(n * 4).expect("lists are far smaller");
        let mut out = vec![0f32; job.count * job.width];
        // SAFETY: the context is current; every buffer is as large as the
        // sizes given. The generated wrapper bounds its output index. Shader code itself must be trusted.
        unsafe {
            if (gl.glGetError)() != 0 { return Err("graphics context is not ready".into()); }
            (gl.glUseProgram)(program);
            (gl.glBindBufferBase)(STORAGE, 0, self.buffers[0]);
            // An empty buffer cannot be bound.
            let input = if job.input.is_empty() { &[0f32][..] } else { &job.input };
            (gl.glBufferData)(STORAGE, bytes(input.len()), input.as_ptr().cast(), 0x88e8); // GL_DYNAMIC_DRAW
            (gl.glBindBufferBase)(STORAGE, 1, self.buffers[1]);
            (gl.glBufferData)(STORAGE, bytes(out.len()), std::ptr::null(), 0x88e9); // GL_DYNAMIC_READ
            if (gl.glGetError)() != 0 { return Err("the graphics card has too little memory".into()); }
            let place = |name: &[u8]| (gl.glGetUniformLocation)(program, name.as_ptr().cast());
            (gl.glUniform1i)(place(b"n\0"), i32::try_from(job.count).map_err(|_| "too many numbers")?);
            // Short pieces: a system stops a driver that does not answer for seconds.
            let (mut first, mut groups) = (0, 256);
            while first < job.count {
                let now = groups.min((job.count - first).div_ceil(GROUP));
                (gl.glUniform1i)(place(b"spl_first\0"), i32::try_from(first).expect("below count"));
                let start = std::time::Instant::now();
                (gl.glDispatchCompute)(u32::try_from(now).expect("at most 65535"), 1, 1);
                (gl.glFinish)();
                match (gl.glGetError)() { 0 => (), 0x507 => return Err("graphics context was reset".into()), e => return Err(format!("OpenGL dispatch error {e:#x}")) }
                first += now * GROUP;
                match start.elapsed().as_millis() { 0..20 => groups = (groups * 4).min(65535), 100.. => groups = (groups / 4).max(1), _ => {} }
            }
            (gl.glMemoryBarrier)(0x200); // GL_BUFFER_UPDATE_BARRIER_BIT
            (gl.glGetBufferSubData)(STORAGE, 0, bytes(out.len()), out.as_mut_ptr().cast());
            match (gl.glGetError)() { 0 => Ok(out), 0x507 => Err("the graphics card was reset: `f` took too long".into()), e => Err(format!("OpenGL error {e:#x}")) }
        }
    }

    fn program(&mut self, job: &Job) -> Result<u32, String> {
        if let Some((_, program)) = self.programs.iter().find(|(code, _)| *code == job.code) { return Ok(*program); }
        let (kind, store) = [("float", "spl_y[i] = v;"), ("vec2", "spl_y[i*2] = v.x; spl_y[i*2+1] = v.y;"), ("vec3", "spl_y[i*3] = v.x; spl_y[i*3+1] = v.y; spl_y[i*3+2] = v.z;"),
            ("vec4", "spl_y[i*4] = v.x; spl_y[i*4+1] = v.y; spl_y[i*4+2] = v.z; spl_y[i*4+3] = v.w;")][job.width - 1];
        let source = CString::new(format!("#version 430 core\nlayout(local_size_x = {GROUP}) in;\n\
            layout(std430, binding = 0) readonly buffer SplX {{ float x[]; }};\nlayout(std430, binding = 1) writeonly buffer SplY {{ float spl_y[]; }};\n\
            uniform int n;\nuniform int spl_first;\n#line 1\n{}\n\
            void main() {{ int i = spl_first + int(gl_GlobalInvocationID.x); if (i < n) {{ {kind} v = f(i); {store} }} }}\n", job.code)).map_err(|_| "the code contains a zero character")?;
        let gl = &self.gl;
        // SAFETY: the context is current; the source and logs outlive the calls.
        let program = unsafe {
            let shader = (gl.glCreateShader)(0x91b9); // GL_COMPUTE_SHADER
            (gl.glShaderSource)(shader, 1, &source.as_ptr(), std::ptr::null());
            (gl.glCompileShader)(shader);
            let text = |log: &[u8], length: i32| String::from_utf8_lossy(&log[..usize::try_from(length).unwrap_or(0).min(log.len())]).trim().to_owned();
            let (mut done, mut length, mut log) = (0, 0, [0u8; 2048]);
            (gl.glGetShaderiv)(shader, 0x8b81, &mut done); // GL_COMPILE_STATUS
            if done == 0 {
                (gl.glGetShaderInfoLog)(shader, 2048, &mut length, log.as_mut_ptr());
                (gl.glDeleteShader)(shader);
                return Err(text(&log, length));
            }
            let program = (gl.glCreateProgram)();
            (gl.glAttachShader)(program, shader);
            (gl.glLinkProgram)(program);
            (gl.glDeleteShader)(shader);
            (gl.glGetProgramiv)(program, 0x8b82, &mut done); // GL_LINK_STATUS
            if done == 0 {
                (gl.glGetProgramInfoLog)(program, 2048, &mut length, log.as_mut_ptr());
                (gl.glDeleteProgram)(program);
                return Err(text(&log, length));
            }
            program
        };
        if self.programs.len() == 32 {
            let (_, old) = self.programs.remove(0);
            // SAFETY: made above and no longer listed.
            unsafe { (gl.glDeleteProgram)(old); }
        }
        self.programs.push((job.code.clone(), program));
        Ok(program)
    }
}

#[cfg(windows)]
library!(Hidden { fn CreateWindowExW(u32, *const u16, *const u16, u32, i32, i32, i32, i32, isize, isize, isize, *const c_void) -> isize; fn GetDC(isize) -> isize; });
#[cfg(windows)]
library!(Pixels { fn ChoosePixelFormat(isize, *const [u32; 10]) -> i32; fn SetPixelFormat(isize, i32, *const [u32; 10]) -> i32; });
#[cfg(windows)]
library!(Wgl { fn wglCreateContext(isize) -> isize; fn wglMakeCurrent(isize, isize) -> i32; fn wglGetProcAddress(*const c_char) -> *mut c_void; });

/// An OpenGL context for this thread, on a window that is never shown.
#[cfg(windows)]
fn start() -> Result<Gl, String> {
    // OpenGL needs gdi32 loaded, or its first calls fail.
    let (user, gdi, wgl) = (Hidden::load(&["user32.dll"])?, Pixels::load(&["gdi32.dll"])?, Wgl::load(&["opengl32.dll"])?);
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // PIXELFORMATDESCRIPTOR: window, OpenGL
    let wish = [1 << 16 | 40, 0x24, 24 << 8, 0, 0, 0, 0, 0, 0, 0];
    // SAFETY: the signatures and the layout of `wish` match the Windows headers.
    unsafe {
        let window = (user.CreateWindowExW)(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 1, 1, 0, 0, 0, std::ptr::null());
        let dc = (user.GetDC)(window);
        let ready = window != 0 && (gdi.SetPixelFormat)(dc, (gdi.ChoosePixelFormat)(dc, &wish), &wish) != 0;
        let context = if ready { (wgl.wglCreateContext)(dc) } else { 0 };
        if context == 0 || (wgl.wglMakeCurrent)(dc, context) == 0 { return Err("no OpenGL".into()); }
        let find = |name: &str| {
            let found = (wgl.wglGetProcAddress)(CString::new(name).expect("plain name").as_ptr());
            // Drivers also say 1, 2, 3 or -1 for no.
            if matches!(found as isize, -1..=3) { symbol(open(&["opengl32.dll"])?, name) } else { Ok(found) }
        };
        // The bootstrap context resolves only the WGL extension; never dispatch on it.
        let create = find("wglCreateContextAttribsARB")?;
        let create = std::mem::transmute::<*mut c_void, unsafe extern "system" fn(isize, isize, *const i32) -> isize>(create);
        let robust = (create)(dc, 0, [0x2091, 4, 0x2092, 3, 0x2094, 4, 0x9126, 1, 0x8256, 0x8252, 0].as_ptr());
        if robust == 0 || (wgl.wglMakeCurrent)(dc, robust) == 0 {
            return Err("no robust OpenGL 4.3 context".into());
        }
        validated_context(&find)
    }
}

#[cfg(unix)]
library!(Egl {
    fn eglGetProcAddress(*const c_char) -> *mut c_void;
    fn eglGetDisplay(*mut c_void) -> *mut c_void;
    fn eglInitialize(*mut c_void, *mut i32, *mut i32) -> u32;
    fn eglBindAPI(u32) -> u32;
    fn eglChooseConfig(*mut c_void, *const i32, *mut *mut c_void, i32, *mut i32) -> u32;
    fn eglCreateContext(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void;
    fn eglMakeCurrent(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32;
});

/// An OpenGL context for this thread without any window, also on a server.
#[cfg(unix)]
fn start() -> Result<Gl, String> {
    use std::ptr::null_mut;
    let egl = Egl::load(&["libEGL.so.1"])?;
    let find = |name: &str| {
        // SAFETY: the name is zero-terminated.
        let found = unsafe { (egl.eglGetProcAddress)(CString::new(name).expect("plain name").as_ptr()) };
        if found.is_null() { Err(format!("no `{name}`")) } else { Ok(found) }
    };
    // SAFETY: the signatures and constants are those of the EGL headers; the
    // extension functions are used only where EGL knows them.
    unsafe {
        // The display of the desktop, then every graphics card, then Mesa on its own.
        let mut displays = vec![(egl.eglGetDisplay)(null_mut())];
        if let Ok(platform) = find("eglGetPlatformDisplayEXT") {
            let platform = std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32, *mut c_void, *const i32) -> *mut c_void>(platform);
            if let Ok(query) = find("eglQueryDevicesEXT") {
                let query = std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32, *mut *mut c_void, *mut i32) -> u32>(query);
                let (mut cards, mut count) = ([null_mut(); 8], 0);
                if (query)(8, cards.as_mut_ptr(), &mut count) != 0 {
                    for card in &cards[..usize::try_from(count).unwrap_or(0).min(8)] { displays.push((platform)(0x313f, *card, std::ptr::null())); }
                }
            }
            displays.push((platform)(0x31dd, null_mut(), std::ptr::null())); // EGL_PLATFORM_SURFACELESS_MESA
        }
        for display in displays {
            if display.is_null() || (egl.eglInitialize)(display, null_mut(), null_mut()) == 0 || (egl.eglBindAPI)(0x30a2) == 0 { continue; }
            // EGL_SURFACE_TYPE: pbuffer; EGL_RENDERABLE_TYPE: OpenGL
            let (mut config, mut count) = (null_mut(), 0);
            (egl.eglChooseConfig)(display, [0x3033, 1, 0x3040, 8, 0x3038].as_ptr(), &mut config, 1, &mut count);
            if count == 0 { config = null_mut(); }
            // Version 4.3, core profile; better one that checks indexes and survives
            // a reset of the card: robust access, lose the context on a reset.
            let context = (egl.eglCreateContext)(display, config, null_mut(), [0x3098, 4, 0x30fb, 3, 0x30fd, 1, 0x31b2, 1, 0x31bd, 0x31bf, 0x3038].as_ptr());
            if context.is_null() || (egl.eglMakeCurrent)(display, null_mut(), null_mut(), context) == 0 { continue; }
            if let Ok(gl) = validated_context(&find) { return Ok(gl); }
        }
    }
    Err("no OpenGL 4.3".into())
}
