//! Draws with the graphics card, through OpenGL 3.3 in the game's own window.
//!
//! `Gpu::new` fails where this isn't possible; the caller then shows the
//! classic view with the processor.

#[cfg(any(windows, target_os = "ios", target_os = "android", target_os = "linux"))]
pub use card::Gpu;

#[cfg(not(any(windows, target_os = "ios", target_os = "android", target_os = "linux")))]
pub use stub::Gpu;

#[cfg(not(any(windows, target_os = "ios", target_os = "android", target_os = "linux")))]
mod stub {
    use crate::scene::Frame;

    pub struct Gpu(std::convert::Infallible);

    impl Gpu {
        pub fn new(_window: &minifb::Window) -> Result<Self, String> {
            Err("not available on this system yet".into())
        }
        pub fn name(&self) -> &str {
            match self.0 {}
        }
        pub fn draw_scene(&mut self, _: &Frame) {
            match self.0 {}
        }
        pub fn draw_picture(&mut self, _: &[u32], _: (usize, usize)) {
            match self.0 {}
        }
        pub fn draw_over(&mut self, _: Option<&[u32]>, _: f32) {
            match self.0 {}
        }
        pub fn read_back(&mut self) -> Vec<u32> {
            match self.0 {}
        }
        pub fn present(&mut self) {
            match self.0 {}
        }
    }
}

/// The older OpenGL functions, which Windows has in its own library.
#[cfg(any(target_os = "ios", target_os = "android", target_os = "linux"))]
#[allow(non_snake_case)]
mod older {
    use std::ffi::c_void;

    pub const GL_BLEND: u32 = 0x0BE2;
    pub const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
    pub const GL_DEPTH_BUFFER_BIT: u32 = 0x0100;
    pub const GL_DEPTH_TEST: u32 = 0x0B71;
    pub const GL_FLOAT: u32 = 0x1406;
    pub const GL_LESS: u32 = 0x0201;
    pub const GL_NEAREST: u32 = 0x2600;
    pub const GL_ONE: u32 = 1;
    pub const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
    pub const GL_RENDERER: u32 = 0x1F01;
    pub const GL_SRC_ALPHA: u32 = 0x0302;
    pub const GL_TEXTURE_2D: u32 = 0x0DE1;
    pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
    pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
    pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
    pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
    pub const GL_TRIANGLES: u32 = 0x0004;
    pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
    pub const GL_VERSION: u32 = 0x1F02;

    #[cfg(any(target_os = "ios", target_os = "android"))]
    #[cfg_attr(target_os = "ios", link(name = "OpenGLES", kind = "framework"))]
    #[cfg_attr(target_os = "android", link(name = "GLESv3"))]
    extern "C" {
        pub fn glBindTexture(target: u32, texture: u32);
        pub fn glBlendFunc(from: u32, to: u32);
        pub fn glClear(what: u32);
        pub fn glClearColor(r: f32, g: f32, b: f32, a: f32);
        pub fn glDepthFunc(test: u32);
        pub fn glDepthMask(on: u8);
        pub fn glDisable(what: u32);
        pub fn glDrawArrays(shape: u32, first: i32, count: i32);
        pub fn glGetError() -> u32;
        pub fn glEnable(what: u32);
        pub fn glGenTextures(n: i32, out: *mut u32);
        pub fn glGetString(what: u32) -> *const u8;
        pub fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, out: *mut c_void);
        pub fn glTexImage2D(
            target: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, format: u32, kind: u32,
            pixels: *const c_void
        );
        pub fn glTexParameteri(target: u32, name: u32, value: i32);
        pub fn glViewport(x: i32, y: i32, w: i32, h: i32);
        pub fn glGetIntegerv(what: u32, out: *mut i32);
    }

    /// Wraps functions the driver hands out by name, as with the newer ones.
    #[cfg(target_os = "linux")]
    macro_rules! by_name {
        ($(fn $name:ident($($arg:ident: $kind:ty),*) $(-> $ret:ty)?;)*) => {
            /// Checks that the driver has them all.
            pub fn load() -> Result<(), String> {
                $(if crate::linux::gl_function(concat!(stringify!($name), "\0")).is_none() {
                    return Err(concat!("the driver lacks ", stringify!($name)).into());
                })*
                Ok(())
            }
            $(#[allow(clippy::too_many_arguments)]
            pub unsafe fn $name($($arg: $kind),*) $(-> $ret)? {
                static AT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
                let at = *AT.get_or_init(|| {
                    crate::linux::gl_function(concat!(stringify!($name), "\0")).expect("checked by `load`") as usize
                });
                std::mem::transmute::<usize, unsafe extern "C" fn($($kind),*) $(-> $ret)?>(at)($($arg),*)
            })*
        };
    }

    #[cfg(target_os = "linux")]
    by_name! {
        fn glBindTexture(target: u32, texture: u32);
        fn glBlendFunc(from: u32, to: u32);
        fn glClear(what: u32);
        fn glClearColor(r: f32, g: f32, b: f32, a: f32);
        fn glDepthFunc(test: u32);
        fn glDepthMask(on: u8);
        fn glDisable(what: u32);
        fn glDrawArrays(shape: u32, first: i32, count: i32);
        fn glGetError() -> u32;
        fn glEnable(what: u32);
        fn glGenTextures(n: i32, out: *mut u32);
        fn glGetString(what: u32) -> *const u8;
        fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, out: *mut c_void);
        fn glTexImage2D(
            target: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, format: u32, kind: u32,
            pixels: *const c_void
        );
        fn glTexParameteri(target: u32, name: u32, value: i32);
        fn glViewport(x: i32, y: i32, w: i32, h: i32);
    }
}

#[cfg(any(windows, target_os = "ios", target_os = "android", target_os = "linux"))]
mod card {
    use std::collections::HashMap;
    use std::ffi::{c_char, c_void, CStr};

    #[cfg(windows)]
    use windows_sys::Win32::Foundation::HWND;
    #[cfg(windows)]
    use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC, HDC};
    #[cfg(windows)]
    use windows_sys::Win32::Graphics::OpenGL::*;

    #[cfg(any(target_os = "ios", target_os = "android", target_os = "linux"))]
    use super::older::*;
    use crate::game::W;
    #[cfg(target_os = "linux")]
    use crate::linux::Surface;
    use crate::scene::{Frame, Solid, Spot, MAX_LIGHTS};
    use crate::voxel::{Mesh, FLOATS};

    /// The order of a pixel's bytes: BGRA. OpenGL ES only has RGBA for certain,
    /// so on Android `upload` has the card swap red and blue as it reads.
    const BGRA: u32 = if cfg!(target_os = "android") { 0x1908 } else { 0x80E1 };
    /// How pictures are kept: Apple takes BGRA pixels only for plain RGBA.
    const STORED: u32 = if cfg!(any(target_os = "ios", target_os = "android")) { 0x1908 } else { RGBA8 };
    const RGBA8: u32 = 0x8058;
    const DEPTH24: u32 = 0x81A6;
    const CLAMP_TO_EDGE: i32 = 0x812F;
    const ARRAY_BUFFER: u32 = 0x8892;
    const STREAM_DRAW: u32 = 0x88E0;
    const FRAGMENT_SHADER: u32 = 0x8B30;
    const VERTEX_SHADER: u32 = 0x8B31;
    const FRAMEBUFFER: u32 = 0x8D40;
    const READ_FRAMEBUFFER: u32 = 0x8CA8;
    const DRAW_FRAMEBUFFER: u32 = 0x8CA9;
    const RENDERBUFFER: u32 = 0x8D41;
    const COLOUR_PART: u32 = 0x8CE0;
    const DEPTH_PART: u32 = 0x8D00;
    const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
    const COMPILE_STATUS: u32 = 0x8B81;
    const LINK_STATUS: u32 = 0x8B82;

    /// Finds an OpenGL function by its nul-ended name.
    #[cfg(windows)]
    unsafe fn find(name: &'static str) -> Option<unsafe extern "system" fn() -> isize> {
        // Some drivers return 1, 2, 3 or -1 for "missing".
        wglGetProcAddress(name.as_ptr()).filter(|f| !matches!(*f as usize as isize, -1..=3))
    }

    #[cfg(any(target_os = "ios", target_os = "android"))]
    unsafe fn find(name: &'static str) -> Option<unsafe extern "system" fn() -> isize> {
        extern "C" {
            fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
        }
        // RTLD_DEFAULT, which Apple and Android number differently: look in
        // everything already loaded.
        let everywhere = if cfg!(target_os = "ios") { -2isize } else { 0 };
        let found = dlsym(everywhere as *mut c_void, name.as_ptr().cast());
        (!found.is_null()).then(|| std::mem::transmute(found))
    }

    #[cfg(target_os = "linux")]
    unsafe fn find(name: &'static str) -> Option<unsafe extern "system" fn() -> isize> {
        crate::linux::gl_function(name).map(|f| std::mem::transmute(f))
    }

    /// Declares the OpenGL functions newer than 1.1, which the driver hands
    /// out by name, and a loader for them.
    macro_rules! gl_functions {
        ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
            #[allow(non_snake_case)]
            struct Gl { $($name: unsafe extern "system" fn($($arg),*) $(-> $ret)?,)* }
            impl Gl {
                /// Needs a current OpenGL context.
                unsafe fn load() -> Result<Self, String> {
                    Ok(Self { $($name: {
                        match find(concat!(stringify!($name), "\0")) {
                            Some(f) => std::mem::transmute(f),
                            _ => return Err(concat!("the driver lacks ", stringify!($name)).into()),
                        }
                    },)* })
                }
            }
        };
    }

    gl_functions! {
        glAttachShader: fn(u32, u32);
        glBindBuffer: fn(u32, u32);
        glBindFramebuffer: fn(u32, u32);
        glBindRenderbuffer: fn(u32, u32);
        glBindVertexArray: fn(u32);
        glBlitFramebuffer: fn(i32, i32, i32, i32, i32, i32, i32, i32, u32, u32);
        glBufferData: fn(u32, isize, *const c_void, u32);
        glCheckFramebufferStatus: fn(u32) -> u32;
        glCompileShader: fn(u32);
        glCreateProgram: fn() -> u32;
        glCreateShader: fn(u32) -> u32;
        glEnableVertexAttribArray: fn(u32);
        glFramebufferRenderbuffer: fn(u32, u32, u32, u32);
        glGenBuffers: fn(i32, *mut u32);
        glGenFramebuffers: fn(i32, *mut u32);
        glGenRenderbuffers: fn(i32, *mut u32);
        glGenVertexArrays: fn(i32, *mut u32);
        glGetProgramInfoLog: fn(u32, i32, *mut i32, *mut c_char);
        glGetProgramiv: fn(u32, u32, *mut i32);
        glGetShaderInfoLog: fn(u32, i32, *mut i32, *mut c_char);
        glGetShaderiv: fn(u32, u32, *mut i32);
        glGetUniformLocation: fn(u32, *const c_char) -> i32;
        glLinkProgram: fn(u32);
        glRenderbufferStorageMultisample: fn(u32, i32, u32, i32, i32);
        glShaderSource: fn(u32, i32, *const *const c_char, *const i32);
        glUniform1i: fn(i32, i32);
        glUniform1f: fn(i32, f32);
        glUniform2f: fn(i32, f32, f32);
        glUniform3f: fn(i32, f32, f32, f32);
        glUniform4fv: fn(i32, i32, *const f32);
        glUniformMatrix3fv: fn(i32, i32, u8, *const f32);
        glUniformMatrix4fv: fn(i32, i32, u8, *const f32);
        glUseProgram: fn(u32);
        glVertexAttribPointer: fn(u32, i32, u32, u8, i32, *const c_void);
    }

    const SOLID_VERTEX: &str = "#version 330
layout(location=0) in vec3 corner;
layout(location=1) in vec3 outward;
layout(location=2) in vec3 rgb;
layout(location=3) in float shine;
uniform mat4 camera;
uniform mat3 axes;
uniform vec3 at;
out vec3 world;
flat out vec3 normal;
flat out vec4 paint;
void main() {
    world = axes * corner + at;
    normal = axes * outward;
    paint = vec4(rgb, shine);
    gl_Position = camera * vec4(world, 1.0);
}";

    const SOLID_FRAGMENT: &str = "#version 330
uniform int lights;
uniform vec4 light_at[MAX_LIGHTS];     // place, radius
uniform vec4 light_rgb[MAX_LIGHTS];
uniform float opacity;
uniform vec3 sun;
uniform vec3 eye;
in vec3 world;
flat in vec3 normal;
flat in vec4 paint;
out vec4 colour;
void main() {
    vec3 n = normalize(normal);
    // The main light, and a dim blue one from below.
    float key = max(dot(n, normalize(sun)), 0.0);
    float fill = max(dot(n, normalize(vec3(0.5, 0.8, 0.2))), 0.0);
    vec3 light = vec3(0.34, 0.35, 0.42) + key * vec3(0.92, 0.88, 0.82) + fill * vec3(0.10, 0.14, 0.26);
    vec3 thrown = vec3(0.0);
    for (int i = 0; i < lights; i++) {
        vec3 d = light_at[i].xyz - world;
        float near = max(1.0 - dot(d, d) / (light_at[i].w * light_at[i].w), 0.0);
        thrown += light_rgb[i].rgb * near * near * (0.35 + 0.65 * max(dot(n, normalize(d)), 0.0));
    }
    // A soft highlight, and a rim of light where the shape turns away.
    vec3 to_eye = normalize(eye - world);
    float gloss = pow(max(dot(n, normalize(normalize(sun) + to_eye)), 0.0), 28.0) * 0.30;
    float rim = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0) * 0.22;
    vec3 lit = paint.rgb * (light + thrown) + thrown * 0.10 + gloss + rim * mix(paint.rgb, vec3(0.5, 0.6, 1.0), 0.4);
    colour = vec4(mix(lit, paint.rgb * 1.08, paint.a), opacity);
}";

    const FLAT_VERTEX: &str = "#version 330
layout(location=0) in vec2 pos;      // window pixels
layout(location=1) in vec2 uv;
layout(location=2) in vec4 tint;
layout(location=3) in float mode;
uniform vec2 size;
out vec2 at;
out vec4 shade;
flat out int what;
void main() {
    at = uv;
    shade = tint;
    what = int(mode + 0.5);
    gl_Position = vec4(2.0 * pos.x / size.x - 1.0, 1.0 - 2.0 * pos.y / size.y, 0.0, 1.0);
}";

    const FLAT_FRAGMENT: &str = "#version 330
uniform sampler2D picture;
in vec2 at;
in vec4 shade;
flat in int what;
out vec4 colour;
void main() {
    if (what == 0) { colour = shade; return; }
    if (what == 1) {                 // a soft round glow
        float near = max(1.0 - length(at), 0.0);
        colour = vec4(shade.rgb, shade.a * near * near);
        return;
    }
    if (what == 4) {                 // a picture made smaller: keep the brightest
        ivec2 from = ivec2(floor(at - fwidth(at) * 0.5)), to = max(from, ivec2(ceil(at + fwidth(at) * 0.5)) - 1);
        vec3 most = vec3(0.0);
        for (int y = from.y; y <= to.y; y++)
            for (int x = from.x; x <= to.x; x++)
                most = max(most, texelFetch(picture, clamp(ivec2(x, y), ivec2(0), textureSize(picture, 0) - 1), 0).rgb);
        colour = vec4(most, 1.0);
        return;
    }
    vec3 p = texelFetch(picture, clamp(ivec2(floor(at)), ivec2(0), textureSize(picture, 0) - 1), 0).rgb;
    // 2 is a whole picture; 3 leaves black out.
    if (what == 3 && p == vec3(0.0)) discard;
    colour = vec4(p, 1.0);
}";

    const FILL: f32 = 0.0;
    const GLOW: f32 = 1.0;
    const PICTURE: f32 = 2.0;
    const LETTERS: f32 = 3.0;
    const SMALL: f32 = 4.0;
    /// Floats per corner of a flat shape.
    const FLAT_FLOATS: usize = 9;

    /// Shapes drawn in window pixels.
    #[derive(Default)]
    struct Shapes(Vec<f32>);

    impl Shapes {
        /// A rectangle `[left, top, right, bottom]` showing the same of `uv`.
        fn rect(&mut self, r: [f32; 4], uv: [f32; 4], top: [f32; 4], bottom: [f32; 4], mode: f32) {
            for (x, y) in [(0, 1), (2, 1), (0, 3), (0, 3), (2, 1), (2, 3)] {
                self.0.extend([r[x], r[y], uv[x], uv[y]]);
                self.0.extend(if y == 1 { top } else { bottom });
                self.0.push(mode);
            }
        }

        fn spots(list: &[Spot], mode: f32) -> Self {
            let mut s = Self::default();
            for p in list {
                let r = [p.x - p.half, p.y - p.half, p.x + p.half, p.y + p.half];
                s.rect(r, [-1.0, -1.0, 1.0, 1.0], p.rgba, p.rgba, mode);
            }
            s
        }
    }

    struct Buffers {
        vao: u32,
        vbo: u32,
    }

    /// A mesh on the card.
    struct Kept {
        buffers: Buffers,
        corners: i32,
        /// The last frame that drew it.
        used: u64,
    }

    /// Where pictures are drawn before they are shown: `rough` has several
    /// samples a pixel for smooth edges, `done` one.
    struct Canvas {
        rough: u32,
        done: u32,
        parts: [u32; 3],
        size: (i32, i32),
        samples: i32,
    }

    /// The window's OpenGL context.
    #[cfg(windows)]
    struct Surface {
        window: HWND,
        dc: HDC,
        context: HGLRC,
    }

    #[cfg(windows)]
    impl Surface {
        fn swap(&self) {
            // SAFETY: `dc` belongs to the open window, whose context is current.
            unsafe { SwapBuffers(self.dc) };
        }
    }

    #[cfg(windows)]
    impl Drop for Surface {
        fn drop(&mut self) {
            // SAFETY: both handles came from `new` and are released once.
            unsafe {
                wglMakeCurrent(self.dc, std::ptr::null_mut());
                wglDeleteContext(self.context);
                ReleaseDC(self.window, self.dc);
            }
        }
    }

    /// On iOS the app owns the context, and shows what is in its own
    /// framebuffer. These are that and its colour part.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    struct Surface {
        frame: u32,
        part: u32,
    }

    #[cfg(any(target_os = "ios", target_os = "android"))]
    impl Surface {
        fn bound() -> Self {
            let (mut frame, mut part) = (0, 0);
            // SAFETY: each writes one number.
            unsafe {
                glGetIntegerv(0x8CA6, &mut frame);
                glGetIntegerv(0x8CA7, &mut part);
            }
            Self { frame: frame as u32, part: part as u32 }
        }

        /// The app does this.
        fn swap(&self) {}
    }

    pub struct Gpu {
        gl: Gl,
        surface: Surface,
        name: String,
        solid: u32,
        flat: u32,
        flat_buffers: Buffers,
        meshes: HashMap<u64, Kept>,
        /// Buffers of meshes no longer drawn, to be filled again.
        spare: Vec<Buffers>,
        /// The whole picture, the bars, and the menu's letters.
        pictures: [u32; 3],
        canvas: Canvas,
        frames: u64,
    }

    impl Gpu {
        /// Sets the window up for the graphics card. Call before anything
        /// else is drawn in it, and drop the `Gpu` before the window.
        #[cfg(windows)]
        pub fn new(window: &minifb::Window) -> Result<Self, String> {
            let hwnd = window.get_window_handle() as HWND;
            // SAFETY: the window is open, the context is made current on this
            // thread before any OpenGL call, and is destroyed on failure.
            unsafe {
                let dc = GetDC(hwnd);
                if dc.is_null() {
                    return Err("the window has no drawing surface".into());
                }
                let mut pfd: PIXELFORMATDESCRIPTOR = std::mem::zeroed();
                pfd.nSize = std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16;
                pfd.nVersion = 1;
                pfd.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
                pfd.iPixelType = PFD_TYPE_RGBA;
                pfd.cColorBits = 32;
                pfd.cDepthBits = 24;
                let format = ChoosePixelFormat(dc, &pfd);
                if format == 0 || SetPixelFormat(dc, format, &pfd) == 0 {
                    ReleaseDC(hwnd, dc);
                    return Err("no suitable pixel format".into());
                }
                let context = wglCreateContext(dc);
                if context.is_null() || wglMakeCurrent(dc, context) == 0 {
                    if !context.is_null() {
                        wglDeleteContext(context);
                    }
                    ReleaseDC(hwnd, dc);
                    return Err("OpenGL would not start".into());
                }
                // Dropping the surface on failure closes it.
                Self::set_up(Surface { window: hwnd, dc, context })
            }
        }

        /// Takes over the OpenGL ES 3.0 context current on this thread, which
        /// must stay current for every later call.
        #[cfg(any(target_os = "ios", target_os = "android"))]
        pub fn current() -> Result<Self, String> {
            // Setting up changes what is bound, so note the screen first.
            let screen = Surface::bound();
            // SAFETY: the caller made a context current.
            unsafe { Self::set_up(screen) }
        }

        /// Shows the next picture in the framebuffer bound now. Call before
        /// drawing each one.
        #[cfg(any(target_os = "ios", target_os = "android"))]
        pub fn aim(&mut self) {
            self.surface = Surface::bound();
        }

        /// As on Windows.
        #[cfg(target_os = "linux")]
        pub fn new(window: &minifb::Window) -> Result<Self, String> {
            let surface = Surface::new(window.get_window_handle() as std::ffi::c_ulong)?;
            load()?;
            // SAFETY: the surface's context is current on this thread.
            unsafe { Self::set_up(surface) }
        }

        unsafe fn set_up(surface: Surface) -> Result<Self, String> {
            let text = |what: u32| {
                let p = glGetString(what);
                if p.is_null() { String::new() } else { CStr::from_ptr(p as *const c_char).to_string_lossy().into_owned() }
            };
            let (name, version) = (text(GL_RENDERER), text(GL_VERSION));
            let mut parts = version.split(['.', ' ']).map(|n| n.parse::<u32>().unwrap_or(0));
            let number = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
            // "OpenGL ES 3.0" is asked for by the app itself.
            if !cfg!(any(target_os = "ios", target_os = "android")) && number < (3, 3) || name.contains("GDI Generic") {
                return Err(format!("needs OpenGL 3.3, but {name} has {version}"));
            }
            // No waiting for the monitor: `FrameClock` sets the pace.
            #[cfg(windows)]
            if let Some(f) = find("wglSwapIntervalEXT\0") {
                let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
                set(0);
            }
            let gl = Gl::load()?;
            let solid = link(&gl, SOLID_VERTEX, &SOLID_FRAGMENT.replace("MAX_LIGHTS", &MAX_LIGHTS.to_string()))?;
            let flat = link(&gl, FLAT_VERTEX, FLAT_FRAGMENT)?;
            let flat_buffers = buffers(&gl, &[2, 2, 4, 1]);
            let mut pictures = [0; 3];
            glGenTextures(3, pictures.as_mut_ptr());
            for id in pictures {
                glBindTexture(GL_TEXTURE_2D, id);
                for (key, value) in [
                    (GL_TEXTURE_MIN_FILTER, GL_NEAREST as i32),
                    (GL_TEXTURE_MAG_FILTER, GL_NEAREST as i32),
                    (GL_TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                    (GL_TEXTURE_WRAP_T, CLAMP_TO_EDGE),
                ] {
                    glTexParameteri(GL_TEXTURE_2D, key, value);
                }
            }
            let (mut frames, mut parts) = ([0; 2], [0; 3]);
            (gl.glGenFramebuffers)(2, frames.as_mut_ptr());
            (gl.glGenRenderbuffers)(3, parts.as_mut_ptr());
            let canvas = Canvas { rough: frames[0], done: frames[1], parts, size: (0, 0), samples: 4 };
            glDepthFunc(GL_LESS);
            let (meshes, spare) = (HashMap::new(), Vec::new());
            let mut gpu = Self { gl, surface, name, solid, flat, flat_buffers, meshes, spare, pictures, canvas, frames: 0 };
            if gpu.start((64, 64)) { Ok(gpu) } else { Err("the driver can't draw off screen".into()) }
        }

        /// The graphics card's name.
        pub fn name(&self) -> &str {
            &self.name
        }

        /// Starts a picture of this size. False if the card can't.
        unsafe fn start(&mut self, (w, h): (usize, usize)) -> bool {
            let size = (w as i32, h as i32);
            let gl = &self.gl;
            let c = &mut self.canvas;
            while c.size != size {
                let [colour, depth, plain] = c.parts;
                for (frame, part, kind, place, samples) in [
                    (c.rough, colour, RGBA8, COLOUR_PART, c.samples),
                    (c.rough, depth, DEPTH24, DEPTH_PART, c.samples),
                    (c.done, plain, RGBA8, COLOUR_PART, 0),
                ] {
                    (gl.glBindFramebuffer)(FRAMEBUFFER, frame);
                    (gl.glBindRenderbuffer)(RENDERBUFFER, part);
                    (gl.glRenderbufferStorageMultisample)(RENDERBUFFER, samples, kind, size.0, size.1);
                    (gl.glFramebufferRenderbuffer)(FRAMEBUFFER, place, RENDERBUFFER, part);
                }
                let good = [c.rough, c.done].iter().all(|f| {
                    (gl.glBindFramebuffer)(FRAMEBUFFER, *f);
                    (gl.glCheckFramebufferStatus)(FRAMEBUFFER) == FRAMEBUFFER_COMPLETE
                });
                if good {
                    c.size = size;
                } else if c.samples > 0 {
                    c.samples = 0;
                } else {
                    return false;
                }
            }
            (gl.glBindFramebuffer)(FRAMEBUFFER, c.rough);
            glViewport(0, 0, size.0, size.1);
            glDepthMask(1);
            glClearColor(0.0, 0.0, 0.0, 1.0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
            true
        }

        /// Draws the voxel view. Call `present` to show it.
        pub fn draw_scene(&mut self, frame: &Frame) {
            let (w, h) = frame.size;
            let full = [0.0, 0.0, w as f32, h as f32];
            self.frames += 1;
            // SAFETY: the context is current on this thread, buffers outlive
            // each call, and picture sizes are checked in `upload`.
            unsafe {
                self.start(frame.size);
                glDisable(GL_DEPTH_TEST);
                glDisable(GL_BLEND);
                let mut sky = Shapes::default();
                sky.rect(full, [0.0; 4], [0.004, 0.004, 0.016, 1.0], [0.016, 0.012, 0.045, 1.0], FILL);
                self.draw_shapes(&sky, 0);
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                self.draw_shapes(&Shapes::spots(&frame.stars, FILL), 0);

                glDisable(GL_BLEND);
                glEnable(GL_DEPTH_TEST);
                self.set_scene(frame);
                for solid in &frame.solids {
                    self.draw_solid(solid, 1.0);
                }
                // What shines is added to what is behind it.
                glEnable(GL_BLEND);
                glDepthMask(0);
                for beam in &frame.beams {
                    self.draw_solid(beam, if frame.beams.len() > 1 { 0.2 } else { 0.75 });
                }
                glDisable(GL_DEPTH_TEST);
                self.draw_shapes(&Shapes::spots(&frame.glows, GLOW), 0);

                let rows = frame.bars.len() / W;
                upload(self.pictures[1], &frame.bars, W, rows);
                glDisable(GL_BLEND);
                let k = frame.bar_scale as f32;
                let (wide, tall) = (W as f32 * k, rows as f32 / 2.0 * k);
                let left = ((w as f32 - wide) / 2.0).floor();
                let mut bars = Shapes::default();
                for (top, row) in [(0.0, 0.0), (h as f32 - tall, rows as f32 / 2.0)] {
                    let uv = [0.0, row, W as f32, row + rows as f32 / 2.0];
                    bars.rect([left, top, left + wide, top + tall], uv, [0.0; 4], [0.0; 4], LETTERS);
                }
                self.draw_shapes(&bars, self.pictures[1]);
                if let Some((picture, k)) = &frame.radar {
                    self.draw_radar(picture, *k, ((w - frame.margin.min(w)) as f32, tall));
                }
            }
            self.tidy();
        }

        /// Shows the field small in the corner, under the score.
        unsafe fn draw_radar(&self, picture: &[u32], k: f32, (right, top): (f32, f32)) {
            let rows = picture.len() / W;
            let edge = (k * 2.0).ceil();
            let (wide, tall) = ((W as f32 * k).round(), ((rows - 32) as f32 * k).round());
            let (x, y) = (right - wide - edge * 4.0, top + edge * 2.0);
            let mut shapes = Shapes::default();
            let border = [0.18, 0.30, 0.50, 1.0];
            shapes.rect([x - edge, y - edge, x + wide + edge, y + tall + edge], [0.0; 4], border, border, FILL);
            shapes.rect([x, y, x + wide, y + tall], [0.0, 16.0, W as f32, (rows - 16) as f32], [0.0; 4], [0.0; 4], SMALL);
            upload(self.pictures[0], picture, W, rows);
            self.draw_shapes(&shapes, self.pictures[0]);
        }

        /// Draws a picture the size of the window.
        pub fn draw_picture(&mut self, pixels: &[u32], (w, h): (usize, usize)) {
            let full = [0.0, 0.0, w as f32, h as f32];
            let mut shape = Shapes::default();
            shape.rect(full, full, [0.0; 4], [0.0; 4], PICTURE);
            // SAFETY: as in `draw_scene`.
            unsafe {
                self.start((w, h));
                upload(self.pictures[0], pixels, w, h);
                glDisable(GL_DEPTH_TEST);
                glDisable(GL_BLEND);
                self.draw_shapes(&shape, self.pictures[0]);
            }
        }

        /// Darkens what is drawn, then draws letters over it: a picture of
        /// the same size, 0 where empty, or None for the last one again.
        pub fn draw_over(&mut self, letters: Option<&[u32]>, darken: f32) {
            let (w, h) = self.canvas.size;
            let full = [0.0, 0.0, w as f32, h as f32];
            let mut shapes = Shapes::default();
            shapes.rect(full, full, [0.0, 0.0, 0.0, darken], [0.0, 0.0, 0.0, darken], FILL);
            shapes.rect(full, full, [0.0; 4], [0.0; 4], LETTERS);
            // SAFETY: as in `draw_scene`.
            unsafe {
                if let Some(pixels) = letters {
                    upload(self.pictures[2], pixels, w as usize, h as usize);
                }
                glDisable(GL_DEPTH_TEST);
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                self.draw_shapes(&shapes, self.pictures[2]);
            }
        }

        /// Finishes the picture, with smooth edges.
        unsafe fn finish(&self) {
            let c = &self.canvas;
            self.copy(c.rough, c.done);
        }

        unsafe fn copy(&self, from: u32, to: u32) {
            let (w, h) = self.canvas.size;
            (self.gl.glBindFramebuffer)(READ_FRAMEBUFFER, from);
            (self.gl.glBindFramebuffer)(DRAW_FRAMEBUFFER, to);
            (self.gl.glBlitFramebuffer)(0, 0, w, h, 0, 0, w, h, GL_COLOR_BUFFER_BIT, GL_NEAREST);
        }

        /// Copies the drawn picture back, for checks.
        pub fn read_back(&mut self) -> Vec<u32> {
            let (w, h) = self.canvas.size;
            let mut raw = vec![0u32; (w * h) as usize];
            // SAFETY: `raw` holds w * h 4-byte pixels.
            unsafe {
                self.finish();
                (self.gl.glBindFramebuffer)(READ_FRAMEBUFFER, self.canvas.done);
                glReadPixels(0, 0, w, h, BGRA, GL_UNSIGNED_BYTE, raw.as_mut_ptr().cast());
                assert_eq!(glGetError(), 0, "OpenGL reported an error");
            }
            if cfg!(target_os = "android") {
                raw.iter_mut().for_each(|p| *p = *p & 0xFF00_FF00 | (*p & 0xFF) << 16 | *p >> 16 & 0xFF);
            }
            raw.chunks(w as usize).rev().flatten().map(|p| p & 0xFF_FFFF).collect()
        }

        /// Shows what was drawn.
        pub fn present(&mut self) {
            // SAFETY: the context is current.
            unsafe {
                self.finish();
                #[cfg(any(target_os = "ios", target_os = "android"))]
                {
                    self.copy(self.canvas.done, self.surface.frame);
                    (self.gl.glBindFramebuffer)(FRAMEBUFFER, self.surface.frame);
                    (self.gl.glBindRenderbuffer)(RENDERBUFFER, self.surface.part);
                }
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                self.copy(self.canvas.done, 0);
            }
            self.surface.swap();
        }

        /// Sets what is the same for everything solid.
        unsafe fn set_scene(&self, frame: &Frame) {
            let Frame { camera, lights, sun, eye, .. } = frame;
            let gl = &self.gl;
            (gl.glUseProgram)(self.solid);
            let at = |name: &CStr| (gl.glGetUniformLocation)(self.solid, name.as_ptr());
            (gl.glUniformMatrix4fv)(at(c"camera"), 1, 1, camera.as_ptr().cast());
            (gl.glUniform3f)(at(c"sun"), sun[0], sun[1], sun[2]);
            (gl.glUniform3f)(at(c"eye"), eye[0], eye[1], eye[2]);
            let lights = &lights[..lights.len().min(MAX_LIGHTS)];
            (gl.glUniform1i)(at(c"lights"), lights.len() as i32);
            if !lights.is_empty() {
                let places: Vec<[f32; 4]> = lights.iter().map(|l| [l.at[0], l.at[1], l.at[2], l.radius]).collect();
                let colours: Vec<[f32; 4]> = lights.iter().map(|l| [l.rgb[0], l.rgb[1], l.rgb[2], 0.0]).collect();
                (gl.glUniform4fv)(at(c"light_at"), lights.len() as i32, places.as_ptr().cast());
                (gl.glUniform4fv)(at(c"light_rgb"), lights.len() as i32, colours.as_ptr().cast());
            }
        }

        unsafe fn draw_solid(&mut self, s: &Solid, opacity: f32) {
            if s.mesh.corners.is_empty() {
                return;
            }
            self.keep(&s.mesh);
            let gl = &self.gl;
            let kept = &self.meshes[&s.mesh.id];
            (gl.glUseProgram)(self.solid);
            let at = |name: &CStr| (gl.glGetUniformLocation)(self.solid, name.as_ptr());
            (gl.glUniformMatrix3fv)(at(c"axes"), 1, 0, s.axes.as_ptr().cast());
            (gl.glUniform3f)(at(c"at"), s.at[0], s.at[1], s.at[2]);
            (gl.glUniform1f)(at(c"opacity"), opacity);
            (gl.glBindVertexArray)(kept.buffers.vao);
            glDrawArrays(GL_TRIANGLES, 0, kept.corners);
        }

        /// Sends a mesh to the card, if it isn't there.
        unsafe fn keep(&mut self, mesh: &Mesh) {
            if let Some(kept) = self.meshes.get_mut(&mesh.id) {
                kept.used = self.frames;
                return;
            }
            let buffers = self.spare.pop().unwrap_or_else(|| buffers(&self.gl, &[3, 3, 3, 1]));
            self.fill(&buffers, &mesh.corners);
            let corners = (mesh.corners.len() / FLOATS) as i32;
            self.meshes.insert(mesh.id, Kept { buffers, corners, used: self.frames });
        }

        /// Frees meshes that haven't been drawn for a while.
        fn tidy(&mut self) {
            let old: Vec<u64> = self.meshes.iter().filter(|m| m.1.used + 240 < self.frames).map(|m| *m.0).collect();
            for id in old {
                self.spare.extend(self.meshes.remove(&id).map(|k| k.buffers));
            }
        }

        unsafe fn fill(&self, b: &Buffers, data: &[f32]) {
            (self.gl.glBindBuffer)(ARRAY_BUFFER, b.vbo);
            let bytes = std::mem::size_of_val(data) as isize;
            (self.gl.glBufferData)(ARRAY_BUFFER, bytes, data.as_ptr().cast(), STREAM_DRAW);
        }

        unsafe fn draw_shapes(&self, shapes: &Shapes, picture: u32) {
            if shapes.0.is_empty() {
                return;
            }
            let gl = &self.gl;
            self.fill(&self.flat_buffers, &shapes.0);
            (gl.glUseProgram)(self.flat);
            let at = |name: &CStr| (gl.glGetUniformLocation)(self.flat, name.as_ptr());
            (gl.glUniform2f)(at(c"size"), self.canvas.size.0 as f32, self.canvas.size.1 as f32);
            (gl.glUniform1i)(at(c"picture"), 0);
            glBindTexture(GL_TEXTURE_2D, picture);
            (gl.glBindVertexArray)(self.flat_buffers.vao);
            glDrawArrays(GL_TRIANGLES, 0, (shapes.0.len() / FLAT_FLOATS) as i32);
        }
    }

    /// Replaces a texture's picture (0xRRGGBB pixels).
    unsafe fn upload(texture: u32, pixels: &[u32], w: usize, h: usize) {
        assert!(pixels.len() >= w * h);
        glBindTexture(GL_TEXTURE_2D, texture);
        let (w, h) = (w as i32, h as i32);
        glTexImage2D(GL_TEXTURE_2D, 0, STORED as i32, w, h, 0, BGRA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
        if cfg!(target_os = "android") {
            // Red is read from blue, and blue from red.
            glTexParameteri(GL_TEXTURE_2D, 0x8E42, 0x1905);
            glTexParameteri(GL_TEXTURE_2D, 0x8E44, 0x1903);
        }
    }

    /// How shaders for OpenGL ES begin.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    const ES_VERSION: &str = "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;";

    /// Compiles a program.
    unsafe fn link(gl: &Gl, vertex: &str, fragment: &str) -> Result<u32, String> {
        let mut ok = 0;
        let mut log = [0u8; 1024];
        let mut len = 0;
        let message = |log: &[u8], len: i32| String::from_utf8_lossy(&log[..len.max(0) as usize]).into_owned();
        let id = (gl.glCreateProgram)();
        for (kind, source) in [(VERTEX_SHADER, vertex), (FRAGMENT_SHADER, fragment)] {
            let shader = (gl.glCreateShader)(kind);
            #[cfg(any(target_os = "ios", target_os = "android"))]
            let source = &source.replace("#version 330", ES_VERSION);
            let (text, size) = (source.as_ptr() as *const c_char, source.len() as i32);
            (gl.glShaderSource)(shader, 1, &text, &size);
            (gl.glCompileShader)(shader);
            (gl.glGetShaderiv)(shader, COMPILE_STATUS, &mut ok);
            if ok == 0 {
                (gl.glGetShaderInfoLog)(shader, 1024, &mut len, log.as_mut_ptr().cast());
                return Err(format!("shader: {}", message(&log, len)));
            }
            (gl.glAttachShader)(id, shader);
        }
        (gl.glLinkProgram)(id);
        (gl.glGetProgramiv)(id, LINK_STATUS, &mut ok);
        if ok == 0 {
            (gl.glGetProgramInfoLog)(id, 1024, &mut len, log.as_mut_ptr().cast());
            return Err(format!("shader link: {}", message(&log, len)));
        }
        Ok(id)
    }

    /// An empty buffer whose corners have inputs of these many floats.
    unsafe fn buffers(gl: &Gl, sizes: &[i32]) -> Buffers {
        let (mut vao, mut vbo) = (0, 0);
        (gl.glGenVertexArrays)(1, &mut vao);
        (gl.glGenBuffers)(1, &mut vbo);
        (gl.glBindVertexArray)(vao);
        (gl.glBindBuffer)(ARRAY_BUFFER, vbo);
        let stride = sizes.iter().sum::<i32>() * 4;
        let mut offset = 0usize;
        for (i, n) in sizes.iter().enumerate() {
            (gl.glVertexAttribPointer)(i as u32, *n, GL_FLOAT, 0, stride, offset as *const c_void);
            (gl.glEnableVertexAttribArray)(i as u32);
            offset += *n as usize * 4;
        }
        Buffers { vao, vbo }
    }}
