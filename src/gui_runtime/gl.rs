// OpenGL 3.3 for `canvas` widgets, on a context that the window code makes
// current. Shaders get the lines of `before`; docs/GPU.md explains them.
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
    fn glUniform1fv(i32, i32, *const f32);
    fn glUniform2f(i32, f32, f32);
    fn glGenVertexArrays(i32, *mut u32);
    fn glBindVertexArray(u32);
    fn glDeleteVertexArrays(i32, *const u32);
    fn glGenBuffers(i32, *mut u32);
    fn glBindBuffer(u32, u32);
    fn glBufferData(u32, isize, *const c_void, u32);
    fn glDeleteBuffers(i32, *const u32);
    fn glEnableVertexAttribArray(u32);
    fn glVertexAttribPointer(u32, i32, u32, u8, i32, *const c_void);
    fn glDrawArrays(u32, i32, i32);
    fn glViewport(i32, i32, i32, i32);
    fn glClearColor(f32, f32, f32, f32);
    fn glClear(u32);
    fn glEnable(u32);
    fn glDepthFunc(u32);
    fn glBlendFunc(u32, u32);
    fn glPixelStorei(u32, i32);
    fn glReadPixels(i32, i32, i32, i32, u32, u32, *mut c_void);
    fn glGetError() -> u32;
});

/// The program and buffers of one canvas, and the drawing they were made from.
#[derive(Default)]
pub struct Canvas { program: u32, array: u32, buffer: u32, size: i32, numbers: i32, made: Drawing }

const FRAGMENT: u32 = 0x8b30;
const VERTEX: u32 = 0x8b31;
const ARRAY_BUFFER: u32 = 0x8892;
/// A triangle that covers the canvas; `at` is (0,0) at the top left, (1,1) at the bottom right.
const COVER: &str = "out vec2 at;\nvoid main() {\n    vec2 p = vec2(gl_VertexID == 1 ? 4.0 : 0.0, gl_VertexID == 2 ? 4.0 : 0.0);\n    at = p;\n    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);\n}\n";

/// The lines before a shader of the program. Its own lines count from 1.
fn before(d: &Drawing, kind: u32) -> String {
    let mut lines = format!("#version 330 core\nuniform vec2 size;\nuniform float u[{}];\n", d.numbers.len().max(1));
    if kind == FRAGMENT {
        lines.push_str("out vec4 color;\n");
        if d.vertex.is_empty() { lines.push_str("in vec2 at;\n"); }
    } else {
        for (i, n) in d.parts.iter().enumerate() {
            let ty = ["float", "vec2", "vec3", "vec4"][*n as usize - 1];
            lines.push_str(&format!("layout(location = {i}) in {ty} a{i};\n"));
        }
    }
    lines + "#line 1\n"
}

impl Gl {
    fn shader(&self, kind: u32, source: &str) -> Result<u32, String> {
        let source = CString::new(source).map_err(|_| "a shader contains a zero character")?;
        // SAFETY: the source outlives the call; `log` has the given size.
        unsafe {
            let shader = (self.glCreateShader)(kind);
            (self.glShaderSource)(shader, 1, &source.as_ptr(), std::ptr::null());
            (self.glCompileShader)(shader);
            let (mut done, mut length, mut log) = (0, 0, [0u8; 2048]);
            (self.glGetShaderiv)(shader, 0x8b81, &mut done); // GL_COMPILE_STATUS
            if done != 0 { return Ok(shader); }
            (self.glGetShaderInfoLog)(shader, log.len() as i32, &mut length, log.as_mut_ptr());
            (self.glDeleteShader)(shader);
            let log = String::from_utf8_lossy(&log[..length.clamp(0, log.len() as i32) as usize]).trim().to_owned();
            Err(format!("{} shader: {log}", if kind == FRAGMENT { "fragment" } else { "vertex" }))
        }
    }

    fn program(&self, d: &Drawing) -> Result<u32, String> {
        let vertex = if d.vertex.is_empty() { COVER } else { &d.vertex };
        let vertex = self.shader(VERTEX, &(before(d, VERTEX) + vertex))?;
        let fragment = self.shader(FRAGMENT, &(before(d, FRAGMENT) + &d.fragment))?;
        // SAFETY: the shaders were just made; `log` has the given size.
        unsafe {
            let program = (self.glCreateProgram)();
            (self.glAttachShader)(program, vertex);
            (self.glAttachShader)(program, fragment);
            (self.glLinkProgram)(program);
            (self.glDeleteShader)(vertex);
            (self.glDeleteShader)(fragment);
            let (mut done, mut length, mut log) = (0, 0, [0u8; 2048]);
            (self.glGetProgramiv)(program, 0x8b82, &mut done); // GL_LINK_STATUS
            if done != 0 { return Ok(program); }
            (self.glGetProgramInfoLog)(program, log.len() as i32, &mut length, log.as_mut_ptr());
            (self.glDeleteProgram)(program);
            Err(format!("shaders: {}", String::from_utf8_lossy(&log[..length.clamp(0, log.len() as i32) as usize]).trim()))
        }
    }

    /// Draws `d` on the current surface of `pixels` device pixels; shaders and
    /// mouse events count in `size`, which does not depend on the screen.
    pub fn draw(&self, canvas: &mut Canvas, d: &Drawing, pixels: (i32, i32), size: (f32, f32)) -> Result<(), String> {
        if canvas.program == 0 || (&canvas.made.vertex, &canvas.made.fragment, &canvas.made.parts, canvas.numbers)
            != (&d.vertex, &d.fragment, &d.parts, d.numbers.len() as i32)
        {
            let program = self.program(d)?;
            // SAFETY: names of ours; 0 is ignored.
            unsafe { (self.glDeleteProgram)(canvas.program) };
            (canvas.program, canvas.numbers) = (program, d.numbers.len() as i32);
        }
        // SAFETY: sizes are those of the slices, which outlive the calls that
        // copy them; the attributes describe exactly `parts` numbers per vertex.
        unsafe {
            if canvas.array == 0 || canvas.made.parts != d.parts {
                (self.glDeleteVertexArrays)(1, &canvas.array);
                (self.glDeleteBuffers)(1, &canvas.buffer);
                (self.glGenVertexArrays)(1, &mut canvas.array);
                (self.glGenBuffers)(1, &mut canvas.buffer);
                canvas.size = 0;
            }
            (self.glBindVertexArray)(canvas.array);
            if canvas.size == 0 || canvas.made.mesh != d.mesh {
                (self.glBindBuffer)(ARRAY_BUFFER, canvas.buffer);
                (self.glBufferData)(ARRAY_BUFFER, size_of_val(&d.mesh[..]) as isize, d.mesh.as_ptr().cast(), 0x88e8); // GL_DYNAMIC_DRAW
                let vertex = d.parts.iter().sum::<i32>();
                let mut start = 0usize;
                for (i, n) in d.parts.iter().enumerate() {
                    (self.glEnableVertexAttribArray)(i as u32);
                    (self.glVertexAttribPointer)(i as u32, *n, 0x1406, 0, vertex * 4, start as *const c_void); // GL_FLOAT
                    start += *n as usize * 4;
                }
                canvas.size = if vertex == 0 { 3 } else { d.mesh.len() as i32 / vertex };
            }
            (self.glViewport)(0, 0, pixels.0, pixels.1);
            (self.glClearColor)(0.0, 0.0, 0.0, 1.0);
            (self.glEnable)(0x0b71); // GL_DEPTH_TEST
            (self.glDepthFunc)(0x0203); // GL_LEQUAL: of equal depths the last one shows
            (self.glEnable)(0x0be2); // GL_BLEND
            (self.glBlendFunc)(0x0302, 0x0303); // GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA
            (self.glClear)(0x4100);
            (self.glUseProgram)(canvas.program);
            let place = |name: &std::ffi::CStr| (self.glGetUniformLocation)(canvas.program, name.as_ptr());
            (self.glUniform2f)(place(c"size"), size.0, size.1);
            if !d.numbers.is_empty() { (self.glUniform1fv)(place(c"u"), d.numbers.len() as i32, d.numbers.as_ptr()); }
            if canvas.size > 0 { (self.glDrawArrays)(4, 0, canvas.size); }
            if canvas.made != *d { canvas.made = d.clone(); }
            match (self.glGetError)() {
                0 => Ok(()),
                code => Err(format!("OpenGL error {code:#x}")),
            }
        }
    }

    /// Frees what a canvas holds, in the context that made it.
    pub fn free(&self, canvas: &Canvas) {
        // SAFETY: names of ours; 0 is ignored.
        unsafe {
            (self.glDeleteProgram)(canvas.program);
            (self.glDeleteBuffers)(1, &canvas.buffer);
            (self.glDeleteVertexArrays)(1, &canvas.array);
        }
    }

    /// The drawn pixels as RGB, rows from the top.
    pub fn picture(&self, (width, height): (i32, i32)) -> Picture {
        let row = width.max(0) as usize * 3;
        let mut rgb = vec![0u8; row * height.max(0) as usize];
        // SAFETY: rows without padding, so that `rgb` has the size of the read.
        unsafe {
            (self.glPixelStorei)(0x0d05, 1); // GL_PACK_ALIGNMENT
            (self.glReadPixels)(0, 0, width, height, 0x1907, 0x1401, rgb.as_mut_ptr().cast()); // GL_RGB, GL_UNSIGNED_BYTE
        }
        (row / 3, height.max(0) as usize, rgb.chunks(row.max(1)).rev().flatten().copied().collect())
    }
}

/// Puts `part` into `whole` with its top left corner at (x, y).
pub fn paste(whole: &mut Picture, part: &Picture, x: i32, y: i32) {
    for row in 0..part.1 {
        for column in 0..part.0 {
            let (to_x, to_y) = (x + column as i32, y + row as i32);
            if to_x < 0 || to_y < 0 || to_x as usize >= whole.0 || to_y as usize >= whole.1 { continue; }
            let (from, to) = ((row * part.0 + column) * 3, (to_y as usize * whole.0 + to_x as usize) * 3);
            whole.2[to..to + 3].copy_from_slice(&part.2[from..from + 3]);
        }
    }
}
