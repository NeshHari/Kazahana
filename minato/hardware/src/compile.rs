//! Compiles shaders with whatever OpenGL driver is there, and reports the result.
//!
//!   compile FILE.shader_test ...
//!
//! The files are what Mesa writes for MESA_SHADER_CAPTURE_PATH. Each program is linked and
//! used to draw, without blending and with it, as drivers finish compiling only then.
//! The first line names the driver, so that a fallback is not mistaken for the right one.

use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::sync::Mutex;

type P = *const c_void;
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

extern "C" fn heard(_: c_uint, kind: c_uint, _: c_uint, level: c_uint, len: c_int, text: *const c_char, _: P) {
    // SAFETY: the driver gives a text of this length.
    let t =
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text.cast(), len as usize) }).trim().to_string();
    // 0x824C: an error; 0x9146: of high severity
    let bad = kind == 0x824C || level == 0x9146;
    SAID.lock().unwrap().push(if bad { format!("ERROR {t}") } else { t });
}

macro_rules! gl {
    ($get:expr, $($name:ident($($a:ty),*) $(-> $r:ty)?;)*) => {
        $(#[allow(non_snake_case)] let $name: extern "C" fn($($a),*) $(-> $r)? = {
            let p = $get(concat!("gl", stringify!($name)));
            assert!(!p.is_null(), "the driver has no {}", stringify!($name));
            // SAFETY: the function of that name has this form.
            unsafe { std::mem::transmute(p) }
        };)*
    };
}

/// Vertex and fragment shader of a .shader_test file.
fn parts(text: &str) -> (String, String) {
    let part = |name: &str| {
        text.split(&format!("[{name}]\n"))
            .nth(1)
            .map(|t| t.split("\n[").next().unwrap().to_string())
            .unwrap_or_default()
    };
    (part("vertex shader"), part("fragment shader"))
}

fn main() {
    // SAFETY: plain calls into libEGL, used as its documentation says, on one thread.
    let (egl, find) = unsafe {
        let lib = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW);
        assert!(!lib.is_null(), "there is no libEGL");
        let find: extern "C" fn(*const c_char) -> P =
            std::mem::transmute(libc::dlsym(lib, c"eglGetProcAddress".as_ptr()));
        (
            move |n: &str| libc::dlsym(lib, CString::new(n).unwrap().as_ptr()) as P,
            move |n: &str| find(CString::new(n).unwrap().as_ptr()),
        )
    };
    // SAFETY: the forms are those of EGL 1.5.
    unsafe {
        let platform: extern "C" fn(c_uint, P, P) -> P = std::mem::transmute(egl("eglGetPlatformDisplay"));
        let init: extern "C" fn(P, *mut c_int, *mut c_int) -> c_uint = std::mem::transmute(egl("eglInitialize"));
        let api: extern "C" fn(c_uint) -> c_uint = std::mem::transmute(egl("eglBindAPI"));
        let context: extern "C" fn(P, P, P, *const c_int) -> P = std::mem::transmute(egl("eglCreateContext"));
        let current: extern "C" fn(P, P, P, P) -> c_uint = std::mem::transmute(egl("eglMakeCurrent"));
        // 0x31DD: surfaceless
        let display = platform(0x31DD, std::ptr::null(), std::ptr::null());
        assert_eq!(init(display, std::ptr::null_mut(), std::ptr::null_mut()), 1, "the driver does not start");
        api(0x30A0);
        // OpenGL ES 2, with debug messages
        let c = context(display, std::ptr::null(), std::ptr::null(), [0x3098, 2, 0x31B0, 1, 0x3038].as_ptr());
        assert!(!c.is_null(), "the driver gives no context");
        assert_eq!(current(display, std::ptr::null(), std::ptr::null(), c), 1);
    }
    gl! { find,
        GetString(c_uint) -> *const c_char; DebugMessageCallbackKHR(extern "C" fn(c_uint, c_uint, c_uint, c_uint, c_int, *const c_char, P), P); Enable(c_uint); Disable(c_uint);
        CreateShader(c_uint) -> c_uint; ShaderSource(c_uint, c_int, *const *const c_char, *const c_int); CompileShader(c_uint);
        GetShaderiv(c_uint, c_uint, *mut c_int); GetShaderInfoLog(c_uint, c_int, *mut c_int, *mut c_char);
        CreateProgram() -> c_uint; AttachShader(c_uint, c_uint); LinkProgram(c_uint); UseProgram(c_uint);
        GetProgramiv(c_uint, c_uint, *mut c_int); GetProgramInfoLog(c_uint, c_int, *mut c_int, *mut c_char);
        GenTextures(c_int, *mut c_uint); BindTexture(c_uint, c_uint); TexParameteri(c_uint, c_uint, c_int);
        TexImage2D(c_uint, c_int, c_int, c_int, c_int, c_int, c_uint, c_uint, P);
        GenFramebuffers(c_int, *mut c_uint); BindFramebuffer(c_uint, c_uint); FramebufferTexture2D(c_uint, c_uint, c_uint, c_uint, c_int);
        Viewport(c_int, c_int, c_int, c_int); BlendFunc(c_uint, c_uint); DrawArrays(c_uint, c_int, c_int); Finish(); GetError() -> c_uint;
        VertexAttribPointer(c_uint, c_int, c_uint, u8, c_int, P); EnableVertexAttribArray(c_uint);
    }
    // SAFETY: a text of the driver's own that stays.
    println!("driver: {}", unsafe { CStr::from_ptr(GetString(0x1F01)) }.to_string_lossy());
    DebugMessageCallbackKHR(heard, std::ptr::null());
    Enable(0x92E0);
    Enable(0x8242);
    let (mut textures, mut fb) = ([0; 2], 0);
    GenTextures(2, textures.as_mut_ptr());
    for t in textures {
        BindTexture(0x0DE1, t);
        [0x2800, 0x2801].iter().for_each(|f| TexParameteri(0x0DE1, *f, 0x2601));
        TexImage2D(0x0DE1, 0, 0x1908, 64, 64, 0, 0x1908, 0x1401, std::ptr::null());
    }
    GenFramebuffers(1, &mut fb);
    BindFramebuffer(0x8D40, fb);
    FramebufferTexture2D(0x8D40, 0x8CE0, 0x0DE1, textures[0], 0);
    Viewport(0, 0, 64, 64);
    BlendFunc(1, 0x0303);
    let corners = [0f32; 64];
    let mut failed = 0;
    for file in std::env::args().skip(1) {
        SAID.lock().unwrap().clear();
        let (vert, frag) = parts(&std::fs::read_to_string(&file).expect("a file that can be read"));
        let mut log = vec![0u8; 4096];
        let mut wrong = String::new();
        let text = |log: &[u8]| {
            CStr::from_bytes_until_nul(log).map(|t| t.to_string_lossy().trim().replace('\n', "; ")).unwrap_or_default()
        };
        let program = CreateProgram();
        for (kind, source) in [(0x8B31, vert), (0x8B30, frag)] {
            let (s, source) = (CreateShader(kind), CString::new(source).unwrap());
            ShaderSource(s, 1, &source.as_ptr(), std::ptr::null());
            CompileShader(s);
            let mut ok = 0;
            GetShaderiv(s, 0x8B81, &mut ok);
            log[0] = 0;
            GetShaderInfoLog(s, 4096, std::ptr::null_mut(), log.as_mut_ptr().cast());
            wrong += &text(&log);
            failed += (ok == 0) as i32;
            AttachShader(program, s);
        }
        LinkProgram(program);
        let mut ok = 0;
        GetProgramiv(program, 0x8B82, &mut ok);
        log[0] = 0;
        GetProgramInfoLog(program, 4096, std::ptr::null_mut(), log.as_mut_ptr().cast());
        wrong += &text(&log);
        failed += (ok == 0) as i32;
        if ok != 0 {
            UseProgram(program);
            for n in 0..2 {
                VertexAttribPointer(n, 4, 0x1406, 0, 0, corners.as_ptr().cast());
                EnableVertexAttribArray(n);
            }
            Disable(0x0BE2);
            DrawArrays(5, 0, 4);
            Enable(0x0BE2);
            DrawArrays(5, 0, 4);
            Finish();
        }
        let e = GetError();
        let said = SAID.lock().unwrap();
        failed += said.iter().any(|s| s.starts_with("ERROR")) as i32 + (e != 0) as i32;
        let name = file.rsplit('/').next().unwrap();
        println!(
            "{name}: {}{}{}",
            if ok != 0 { "compiles" } else { "FAILS" },
            if e != 0 { format!(", error {e:#x}") } else { String::new() },
            if wrong.is_empty() { String::new() } else { format!(", it says: {wrong}") }
        );
        said.iter().for_each(|s| println!("  {}", s.replace('\n', " ")));
    }
    // end at once: the driver's own cleanup is not tested here
    unsafe { libc::_exit((failed > 0) as i32) }
}
