#![allow(unsafe_code)]
//! OpenGL ES 3 and EGL through the handheld's `libmali` (opened at run time, the entry points
//! looked up by name), the only place that calls them. `Gles` is the context made current on
//! the thread that made it (`Gles::open_panel`): it is not `Send`, and every method must be
//! called on that thread, which is what makes the calls valid. Names (textures, buffers,
//! programs) are plain numbers the caller keeps; the context checks them and sets an error for a
//! wrong one. Each method is the one GL call, or a small group that always goes together, with
//! the arguments as they are; the ones that take pixels or vertices take slices and check that
//! the call reads no more than the slice holds. The methods are `#[inline]`: the draw loop makes
//! thousands of them a frame.
//!
//! What the GPU holds, which the GL itself does not bound-check without robust access, is checked
//! from a record the wrapper keeps of the calls (`rc2k_core::gfx::gpu_extent`): the size each 2D
//! texture was given, which texture each unit has, the size each array buffer was given and the
//! attributes of each vertex array. A texture upload past its texture and a draw past the buffers
//! its attributes read end the program with the reason. The pixel calls are RGBA bytes only.

use rc2k_core::gfx::gpu_extent::{ExtentRefused, GlExtent};
use rc2k_core::gfx::sampling_levels::{ANISOTROPY, MULTISAMPLING};
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};

type P = *mut c_void;

macro_rules! library {
    ($table:ident { $($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)* }) => {
        #[allow(non_snake_case, reason = "the library's names")]
        struct $table { $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }
        impl $table {
            /// Every entry point, each found by `lookup` (a name ended by a NUL, a null pointer
            /// for one that does not exist).
            fn load(lookup: &dyn Fn(&CStr) -> P) -> Result<$table, String> {
                // SAFETY: each symbol is cast to the type the Khronos headers give it; the
                // library it comes from stays open for the program's life.
                unsafe {
                    Ok($table { $($name: {
                        let symbol = lookup(
                            CStr::from_bytes_with_nul_unchecked(
                                concat!(stringify!($name), "\0").as_bytes(),
                            ),
                        );
                        if symbol.is_null() {
                            return Err(concat!("the GL has no ", stringify!($name)).into());
                        }
                        std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(symbol)
                    },)* })
                }
            }
        }
    };
}
#[cfg(handheld)]
library! { Egl {
    eglGetDisplay: fn(P) -> P;
    eglInitialize: fn(P, *mut i32, *mut i32) -> u32;
    eglChooseConfig: fn(P, *const i32, *mut P, i32, *mut i32) -> u32;
    eglCreateWindowSurface: fn(P, P, P, *const i32) -> P;
    eglCreateContext: fn(P, P, P, *const i32) -> P;
    eglMakeCurrent: fn(P, P, P, P) -> u32;
    eglSwapBuffers: fn(P, P) -> u32;
    eglSwapInterval: fn(P, i32) -> u32;
    eglBindAPI: fn(u32) -> u32;
    eglGetError: fn() -> i32;
} }
/// The room for a shader's or a program's info log.
const INFO_LOG_BYTES: usize = 600;

/// `GL_LINK_STATUS`.
const GL_LINK_STATUS: u32 = 0x8B82;

library! { Table {
    glCreateShader: fn(u32) -> u32;
    glShaderSource: fn(u32, i32, *const *const c_char, *const i32);
    glCompileShader: fn(u32);
    glGetShaderiv: fn(u32, u32, *mut i32);
    glGetShaderInfoLog: fn(u32, i32, *mut i32, *mut c_char);
    glCreateProgram: fn() -> u32;
    glAttachShader: fn(u32, u32);
    glLinkProgram: fn(u32);
    glGetProgramiv: fn(u32, u32, *mut i32);
    glGetProgramInfoLog: fn(u32, i32, *mut i32, *mut c_char);
    glDeleteShader: fn(u32);
    glDeleteProgram: fn(u32);
    glUseProgram: fn(u32);
    glGetUniformLocation: fn(u32, *const c_char) -> i32;
    glUniform1i: fn(i32, i32);
    glUniform1f: fn(i32, f32);
    glUniform2f: fn(i32, f32, f32);
    glUniform4fv: fn(i32, i32, *const f32);
    glGenTextures: fn(i32, *mut u32);
    glDeleteTextures: fn(i32, *const u32);
    glBindTexture: fn(u32, u32);
    glTexImage2D: fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    glTexSubImage2D: fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    glTexParameteri: fn(u32, u32, i32);
    glTexImage3D: fn(u32, i32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    glTexSubImage3D: fn(u32, i32, i32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    glFramebufferTextureLayer: fn(u32, u32, u32, i32, i32);
    glCopyTexSubImage3D: fn(u32, i32, i32, i32, i32, i32, i32, i32, i32);
    glGenerateMipmap: fn(u32);
    glGenSamplers: fn(i32, *mut u32);
    glBindSampler: fn(u32, u32);
    glSamplerParameteri: fn(u32, u32, i32);
    glSamplerParameterf: fn(u32, u32, f32);
    glGenBuffers: fn(i32, *mut u32);
    glBindBuffer: fn(u32, u32);
    glBufferData: fn(u32, isize, *const c_void, u32);
    glGenVertexArrays: fn(i32, *mut u32);
    glBindVertexArray: fn(u32);
    glEnableVertexAttribArray: fn(u32);
    glVertexAttribPointer: fn(u32, i32, u32, u8, i32, *const c_void);
    glGenFramebuffers: fn(i32, *mut u32);
    glBindFramebuffer: fn(u32, u32);
    glFramebufferTexture2D: fn(u32, u32, u32, u32, i32);
    glGenRenderbuffers: fn(i32, *mut u32);
    glBindRenderbuffer: fn(u32, u32);
    glRenderbufferStorage: fn(u32, u32, i32, i32);
    glFramebufferRenderbuffer: fn(u32, u32, u32, u32);
    glCheckFramebufferStatus: fn(u32) -> u32;
    glBlitFramebuffer: fn(i32, i32, i32, i32, i32, i32, i32, i32, u32, u32);
    glViewport: fn(i32, i32, i32, i32);
    glScissor: fn(i32, i32, i32, i32);
    glClearColor: fn(f32, f32, f32, f32);
    glClearDepthf: fn(f32);
    glClear: fn(u32);
    glEnable: fn(u32);
    glDisable: fn(u32);
    glBlendFunc: fn(u32, u32);
    glDepthFunc: fn(u32);
    glDepthMask: fn(u8);
    glColorMask: fn(u8, u8, u8, u8);
    glCullFace: fn(u32);
    glFrontFace: fn(u32);
    glDrawArrays: fn(u32, i32, i32);
    glReadPixels: fn(i32, i32, i32, i32, u32, u32, *mut c_void);
    glFinish: fn();
    glActiveTexture: fn(u32);
    glDeleteBuffers: fn(i32, *const u32);
    glDeleteVertexArrays: fn(i32, *const u32);
    glGetString: fn(u32) -> *const c_char;
    glGetStringi: fn(u32, u32) -> *const c_char;
    glGetIntegerv: fn(u32, *mut i32);
    glGetFloatv: fn(u32, *mut f32);
    glRenderbufferStorageMultisample: fn(u32, i32, u32, i32, i32);
} }

/// `glClipControl`, which not every GL has.
type ClipControl = unsafe extern "C" fn(u32, u32);

/// The `glClipControl` of a desktop GL or of an ES one, whose name differs, found by `lookup`. One
/// that is found may still not be the context's: `Gles::clip_depth_from_zero` asks for its
/// extension.
#[cfg(not(web))]
fn clip_control(desktop: bool, lookup: &dyn Fn(&CStr) -> P) -> Option<ClipControl> {
    let symbol = lookup(if desktop {
        c"glClipControl"
    } else {
        c"glClipControlEXT"
    });
    // SAFETY: the symbol has the type the Khronos headers give both names; the library it comes
    // from stays open for the program's life.
    (!symbol.is_null()).then(|| unsafe { std::mem::transmute::<P, ClipControl>(symbol) })
}

/// Where the context's frames go, and what keeps the context alive.
enum Surface {
    /// The handheld's framebuffer device through libmali's EGL.
    #[cfg(handheld)]
    Panel { egl: Egl, display: P, surface: P },
    /// An SDL window's context (a hidden one: the frames are read back).
    #[cfg(not(any(handheld, web)))]
    Window(
        *mut sdl3_sys::everything::SDL_Window,
        sdl3_sys::everything::SDL_GLContext,
    ),
    /// A WebGL 2 context on the page's GL canvas, drawn into an off-screen frame buffer the
    /// frame's commit copies onto the canvas (`web_gl`).
    #[cfg(web)]
    Web(web_gl::Context),
}

/// The GL's entry points and the surface its context draws to, with the context current on the
/// thread that made it.
pub struct Gles {
    table: Table,
    /// What sets the clip space's depths, where the driver has it.
    clip_control: Option<ClipControl>,
    surface: Surface,
    /// Whether this is a desktop OpenGL context, whose shader language names its version
    /// differently from ES's.
    desktop: bool,
    /// The sizes of the textures and buffers the calls made, which a call is checked against
    /// before it reads or writes them on the GPU's side.
    extent: RefCell<GlExtent>,
    /// Keeps the type off `Send` and `Sync`: the context is current on one thread.
    _one_thread: std::marker::PhantomData<*const ()>,
}

#[cfg(not(any(handheld, web)))]
/// An SDL window made for an OpenGL context, hidden until the game shows it in place of its own, handed to the thread that makes the context
/// current there (`Gles::open_window`).
pub struct GlWindow(*mut sdl3_sys::everything::SDL_Window);

#[cfg(not(any(handheld, web)))]
// SAFETY: the pointer is a window nothing else uses; it moves to the one thread that makes the
// context on it and keeps it.
unsafe impl Send for GlWindow {}

#[cfg(not(any(handheld, web)))]
impl GlWindow {
    /// A hidden window of `size` with an OpenGL 3.3 core context asked for, made on the calling thread
    /// (the one that made the game's window). `Err` when SDL cannot, with its message.
    pub fn new((width, height): (usize, usize)) -> Result<GlWindow, String> {
        use sdl3_sys::everything::*;
        // SAFETY: plain attribute values and a NUL-ended title; SDL is initialised (the game's
        // window exists).
        unsafe {
            SDL_GL_ResetAttributes();
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE.0);
            SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, 0);
            let window = SDL_CreateWindow(
                c"Rally Championship".as_ptr(),
                width as i32,
                height as i32,
                SDL_WindowFlags(
                    SDL_WINDOW_OPENGL.0
                        | SDL_WINDOW_HIDDEN.0
                        | if super::sdl::RESIZABLE {
                            SDL_WINDOW_RESIZABLE.0
                        } else {
                            0
                        },
                ),
            );
            if window.is_null() {
                return Err(format!("SDL makes no OpenGL window: {}", sdl_error()));
            }
            if super::sdl::RESIZABLE {
                SDL_SetWindowMinimumSize(
                    window,
                    super::sdl::MIN_WINDOW.0 as i32,
                    super::sdl::MIN_WINDOW.1 as i32,
                );
            }
            Ok(GlWindow(window))
        }
    }
}

#[cfg(not(any(handheld, web)))]
impl GlWindow {
    /// The window as the platform's window handle, for the calls that belong to the game's
    /// thread (showing it, its size, its icon, the keyboard). It lives until `destroy`.
    pub fn handle(&self) -> super::sdl::Window {
        super::sdl::Window(self.0)
    }
}

#[cfg(not(any(handheld, web)))]
use super::sdl::error as sdl_error;

/// The picture format every pixel call here uses: four bytes a pixel, red first.
const RGBA: u32 = 0x1908;
const UNSIGNED_BYTE: u32 = 0x1401;

/// A call that would go past what the GPU holds ends the program with the reason.
#[track_caller]
fn refuse_past_extent(checked: Result<(), ExtentRefused>) {
    if let Err(why) = checked {
        panic!("the GL was asked to go past what it holds: {why}");
    }
}

/// The window's size in pixels as the game's thread last read it from SDL, width in the high half
/// and height in the low half (one word, so the two never come from different sizes); 0 until the
/// first `publish_drawable_size`. SDL's window calls belong to the thread that made the window, so
/// the GL's thread reads this record, not the window.
#[cfg(not(handheld))]
static DRAWABLE_SIZE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The window's size in pixels `(width, height)`, as the game's thread read it, for the GL's
/// thread to draw to. Called on the game's thread at the window's start and every frame it shows.
#[cfg(not(handheld))]
pub fn publish_drawable_size((width, height): (u32, u32)) {
    DRAWABLE_SIZE.store(
        (u64::from(width) << 32) | u64::from(height),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// The size the game's thread last published, if it was a size a frame can be drawn on.
#[cfg(not(handheld))]
fn published_drawable_size() -> Option<(i32, i32)> {
    let word = DRAWABLE_SIZE.load(std::sync::atomic::Ordering::Relaxed);
    let (width, height) = (
        i32::try_from(word >> 32).ok()?,
        i32::try_from(word & 0xFFFF_FFFF).ok()?,
    );
    (width > 0 && height > 0).then_some((width, height))
}

/// The bytes of `width` x `height` RGBA pixels, for a call that reads them. Saturating, so that a
/// size too large for `usize` (32-bit targets) asks for more than any slice holds instead of
/// wrapping round to a small number that a short slice would pass.
#[inline]
fn pixel_bytes(width: i32, height: i32) -> usize {
    (width.max(0) as usize)
        .saturating_mul(height.max(0) as usize)
        .saturating_mul(4)
}

#[cfg(not(any(handheld, web)))]
impl Gles {
    /// Makes an OpenGL context on `window` current on this thread and finds the entry points
    /// by SDL.
    pub fn open_window(window: GlWindow) -> Result<Gles, (String, GlWindow)> {
        use sdl3_sys::everything::*;
        let failed = |why: String| (why, GlWindow(window.0));
        let window = window.0;
        // SAFETY: the window is ours alone and made for OpenGL; the context stays current on
        // this thread, which keeps the `Gles`; each name is NUL-ended.
        unsafe {
            let context = SDL_GL_CreateContext(window);
            if context.is_null() {
                return Err(failed(format!("no OpenGL context: {}", sdl_error())));
            }
            if !SDL_GL_MakeCurrent(window, context) {
                let why = format!("the OpenGL context is not made current: {}", sdl_error());
                SDL_GL_DestroyContext(context);
                return Err(failed(why));
            }
            SDL_GL_SetSwapInterval(0);
            let lookup = |name: &CStr| match SDL_GL_GetProcAddress(name.as_ptr()) {
                Some(function) => function as P,
                None => std::ptr::null_mut(),
            };
            let table = match Table::load(&lookup) {
                Ok(table) => table,
                Err(why) => {
                    SDL_GL_MakeCurrent(window, std::ptr::null_mut());
                    SDL_GL_DestroyContext(context);
                    return Err(failed(why));
                }
            };
            Ok(Gles {
                table,
                clip_control: clip_control(true, &lookup),
                surface: Surface::Window(window, context),
                desktop: true,
                extent: RefCell::new(GlExtent::new()),
                _one_thread: std::marker::PhantomData,
            })
        }
    }
}

#[cfg(not(any(handheld, web)))]
impl Gles {
    /// The context destroyed (it is current on the calling thread, the one that made it),
    /// and its window handed back: it is destroyed on the thread that made it.
    pub fn close(self) -> GlWindow {
        use sdl3_sys::everything::*;
        let Surface::Window(window, context) = self.surface;
        // SAFETY: the context `open_window` made, current on this thread, which owns the
        // `Gles`; nothing draws with it after this; the window is the one it was made on.
        unsafe {
            SDL_GL_MakeCurrent(window, std::ptr::null_mut());
            SDL_GL_DestroyContext(context);
        }
        GlWindow(window)
    }
}

#[cfg(not(any(handheld, web)))]
impl GlWindow {
    /// The hidden window destroyed, on the thread that made it, once the context on it is gone.
    pub fn destroy(self) {
        // SAFETY: a window `new` made, whose context is destroyed; not used again.
        unsafe { sdl3_sys::everything::SDL_DestroyWindow(self.0) };
    }
}

#[cfg(handheld)]
impl Gles {
    /// The panel's context stays for the program's life: nothing comes back.
    pub fn close_after_failure(self) -> Option<()> {
        None
    }
}

#[cfg(not(handheld))]
impl Gles {
    /// `close`, for a start that failed after the context was made.
    pub fn close_after_failure(self) -> Option<GlWindow> {
        Some(self.close())
    }
}

impl Gles {
    /// Opens the library, makes an OpenGL ES 3 context current on the framebuffer device's
    /// `width` x `height` window (leaked: libmali holds on to it).
    #[cfg(handheld)]
    pub fn open_panel(width: u16, height: u16) -> Result<Gles, String> {
        // SAFETY: a constant name; each symbol is looked up by name and the library stays open
        // for the program's life.
        let handle = unsafe { libc::dlopen(c"/usr/lib/libmali.so".as_ptr(), libc::RTLD_NOW) };
        if handle.is_null() {
            return Err("no /usr/lib/libmali.so".into());
        }
        // SAFETY: `handle` is the open library; the names are NUL-ended.
        let lookup = |name: &CStr| unsafe { libc::dlsym(handle, name.as_ptr()) };
        let egl = Egl::load(&lookup)?;
        let table = Table::load(&lookup)?;
        // SAFETY: EGL's calls with the values their documents ask for; the attribute lists are
        // ended by EGL_NONE and live through their calls; the window record's lifetime is the
        // program's.
        unsafe {
            let display = (egl.eglGetDisplay)(std::ptr::null_mut());
            let (mut major, mut minor) = (0, 0);
            if (egl.eglInitialize)(display, &raw mut major, &raw mut minor) == 0 {
                return Err(format!("eglInitialize: {:#x}", (egl.eglGetError)()));
            }
            let wanted = [
                0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3033, 4, 0x3040, 0x40, 0x3038i32,
            ];
            let (mut config, mut found) = (std::ptr::null_mut(), 0);
            (egl.eglChooseConfig)(display, wanted.as_ptr(), &raw mut config, 1, &raw mut found);
            if found == 0 {
                return Err("EGL has no such config".into());
            }
            (egl.eglBindAPI)(0x30A0);
            #[repr(C)]
            struct FbdevWindow {
                width: u16,
                height: u16,
            }
            let window = Box::leak(Box::new(FbdevWindow { width, height }));
            let surface = (egl.eglCreateWindowSurface)(
                display,
                config,
                std::ptr::from_mut(window).cast(),
                std::ptr::null(),
            );
            let attributes = [0x3098, 3, 0x3038i32];
            let context =
                (egl.eglCreateContext)(display, config, std::ptr::null_mut(), attributes.as_ptr());
            if surface.is_null()
                || context.is_null()
                || (egl.eglMakeCurrent)(display, surface, surface, context) == 0
            {
                return Err(format!("the EGL context: {:#x}", (egl.eglGetError)()));
            }
            (egl.eglSwapInterval)(display, 0);
            Ok(Gles {
                table,
                clip_control: clip_control(false, &lookup),
                surface: Surface::Panel {
                    egl,
                    display,
                    surface,
                },
                desktop: false,
                extent: RefCell::new(GlExtent::new()),
                _one_thread: std::marker::PhantomData,
            })
        }
    }

    /// The size in pixels of what the context draws to, when it is a window (the panel's is
    /// fixed): what the game's thread last published, as SDL's window record is the game
    /// thread's to read.
    #[cfg(not(any(handheld, web)))]
    pub fn drawable_size(&self) -> Option<(i32, i32)> {
        published_drawable_size()
    }

    #[cfg(handheld)]
    pub fn drawable_size(&self) -> Option<(i32, i32)> {
        None
    }

    /// The game's window size in pixels, which the GL canvas takes (the page scales the canvas to
    /// its place).
    #[cfg(web)]
    pub fn drawable_size(&self) -> Option<(i32, i32)> {
        let Surface::Web(context) = &self.surface;
        context.sized()
    }

    #[inline]
    pub fn swap_buffers(&self) {
        match &self.surface {
            #[cfg(handheld)]
            Surface::Panel {
                egl,
                display,
                surface,
            } => {
                // SAFETY: the display and surface made in `open_panel`, current on this thread.
                unsafe { (egl.eglSwapBuffers)(*display, *surface) };
            }
            #[cfg(not(any(handheld, web)))]
            Surface::Window(window, _) => {
                // SAFETY: the window `open_window` made the context on, current on this thread.
                unsafe { sdl3_sys::everything::SDL_GL_SwapWindow(*window) };
            }
            #[cfg(web)]
            Surface::Web(context) => context.commit_frame(),
        }
    }

    /// A shader of `kind` made from `text`; the compiler's log (up to `INFO_LOG_BYTES` bytes) on failure, the shader let go.
    ///
    /// The sources are written for ES 3.0 (`#version 300 es`); a desktop context gets the same
    /// text under desktop GLSL 3.30's version line, which takes the rest unchanged.
    pub fn compile_shader(&self, kind: u32, text: &CStr) -> Result<u32, String> {
        let desktop_text;
        let text = match text.to_bytes().strip_prefix(b"#version 300 es") {
            Some(rest) if self.desktop => {
                let mut bytes = b"#version 330 core".to_vec();
                bytes.extend_from_slice(rest);
                desktop_text = CString::new(bytes).map_err(|_| "a shader holds a NUL")?;
                desktop_text.as_c_str()
            }
            _ => text,
        };
        // SAFETY: the text lives through the call, ended by its NUL; the log's room is given.
        unsafe {
            let shader = (self.table.glCreateShader)(kind);
            let pointer = text.as_ptr();
            (self.table.glShaderSource)(shader, 1, &raw const pointer, std::ptr::null());
            (self.table.glCompileShader)(shader);
            let mut done = 0;
            (self.table.glGetShaderiv)(shader, 0x8B81, &raw mut done);
            if done == 0 {
                let mut log = [0 as c_char; INFO_LOG_BYTES];
                (self.table.glGetShaderInfoLog)(
                    shader,
                    INFO_LOG_BYTES as i32,
                    std::ptr::null_mut(),
                    log.as_mut_ptr(),
                );
                (self.table.glDeleteShader)(shader);
                return Err(CStr::from_ptr(log.as_ptr()).to_string_lossy().into_owned());
            }
            Ok(shader)
        }
    }

    /// The GL's version text (`GL_VERSION`), as the driver words it.
    pub fn version(&self) -> String {
        // SAFETY: the GL answers a NUL-ended text that stays valid, or null.
        unsafe {
            let text = (self.table.glGetString)(0x1F02);
            if text.is_null() {
                String::from("unknown")
            } else {
                CStr::from_ptr(text).to_string_lossy().into_owned()
            }
        }
    }

    /// Whether this is a desktop OpenGL context (not ES, not the browser's).
    pub fn is_desktop(&self) -> bool {
        self.desktop
    }

    /// The most samples a pixel of a colour and a depth renderbuffer can have (1: none): 2, 4
    /// or 8.
    pub fn max_samples(&self) -> u32 {
        let mut samples = 0;
        // SAFETY: room for the one out-value.
        unsafe { (self.table.glGetIntegerv)(0x8D57, &raw mut samples) };
        MULTISAMPLING.nearest(samples.max(0) as u32)
    }

    /// The most pixels a side of a texture of the context may have.
    pub fn max_texture_size(&self) -> u32 {
        let mut size = 0;
        // SAFETY: room for the one out-value.
        unsafe { (self.table.glGetIntegerv)(0x0D33, &raw mut size) };
        size.max(0) as u32
    }

    /// Whether the context lists one of the extensions `names`.
    pub fn has_extension(&self, names: &[&[u8]]) -> bool {
        let mut count = 0;
        // SAFETY: room for the one out-value.
        unsafe { (self.table.glGetIntegerv)(0x821D, &raw mut count) };
        (0..count.max(0) as u32).any(|n| {
            // SAFETY: the GL answers a NUL-ended text that stays valid, or null.
            let name = unsafe { (self.table.glGetStringi)(0x1F03, n) };
            // SAFETY: as above; a non-null answer is a C string.
            !name.is_null() && names.contains(&unsafe { CStr::from_ptr(name) }.to_bytes())
        })
    }

    /// Makes the clip space's depths go from 0 to 1, as the depth buffer's do, in place of from -1
    /// to 1: a float buffer then holds a depth near 0 as finely as it was given. Whether the
    /// context has it; without it nothing changes.
    pub fn clip_depth_from_zero(&self) -> bool {
        const LOWER_LEFT: u32 = 0x8CA1;
        const ZERO_TO_ONE: u32 = 0x935F;
        let Some(clip_control) = self.clip_control else {
            return false;
        };
        let extension: &[u8] = if self.desktop {
            b"GL_ARB_clip_control"
        } else {
            b"GL_EXT_clip_control"
        };
        if !self.has_extension(&[extension]) {
            return false;
        }
        // SAFETY: the context has the extension, so the entry point is its own; plain numbers.
        unsafe { clip_control(LOWER_LEFT, ZERO_TO_ONE) };
        true
    }

    /// The most anisotropy the context's textures take (1: none), when the driver has the
    /// extension for it.
    pub fn max_anisotropy(&self) -> u32 {
        let has = self.has_extension(&[
            b"GL_EXT_texture_filter_anisotropic",
            b"GL_ARB_texture_filter_anisotropic",
        ]);
        if !has {
            return 1;
        }
        let mut limit = 1.0_f32;
        // SAFETY: room for the one out-value.
        unsafe { (self.table.glGetFloatv)(0x84FF, &raw mut limit) };
        ANISOTROPY.nearest(limit.max(1.0) as u32)
    }

    /// A shader let go (one a program is made from is kept by the program until it is deleted).
    pub fn delete_shader(&self, shader: u32) {
        // SAFETY: a plain number; the GL ignores a name it does not know.
        unsafe { (self.table.glDeleteShader)(shader) };
    }

    /// A program linking the two shaders, which are let go either way; the linker's log (up to
    /// `INFO_LOG_BYTES` bytes) on failure.
    pub fn link_program(&self, vertex: u32, fragment: u32) -> Result<u32, String> {
        // SAFETY: plain numbers, and the log's room is given.
        unsafe {
            let program = (self.table.glCreateProgram)();
            (self.table.glAttachShader)(program, vertex);
            (self.table.glAttachShader)(program, fragment);
            (self.table.glLinkProgram)(program);
            (self.table.glDeleteShader)(vertex);
            (self.table.glDeleteShader)(fragment);
            let mut linked = 0;
            (self.table.glGetProgramiv)(program, GL_LINK_STATUS, &raw mut linked);
            if linked == 0 {
                let mut log = [0 as c_char; INFO_LOG_BYTES];
                (self.table.glGetProgramInfoLog)(
                    program,
                    INFO_LOG_BYTES as i32,
                    std::ptr::null_mut(),
                    log.as_mut_ptr(),
                );
                (self.table.glDeleteProgram)(program);
                return Err(CStr::from_ptr(log.as_ptr()).to_string_lossy().into_owned());
            }
            Ok(program)
        }
    }

    #[inline]
    pub fn use_program(&self, program: u32) {
        // SAFETY: a plain number.
        unsafe { (self.table.glUseProgram)(program) };
    }

    pub fn uniform_location(&self, program: u32, name: &str) -> i32 {
        let name = CString::new(name).expect("no NUL in a uniform's name");
        // SAFETY: the name lives through the call.
        unsafe { (self.table.glGetUniformLocation)(program, name.as_ptr()) }
    }

    #[inline]
    pub fn uniform_1i(&self, location: i32, value: i32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glUniform1i)(location, value) };
    }

    #[inline]
    pub fn uniform_1f(&self, location: i32, value: f32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glUniform1f)(location, value) };
    }

    #[inline]
    pub fn uniform_2f(&self, location: i32, x: f32, y: f32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glUniform2f)(location, x, y) };
    }

    #[inline]
    pub fn uniform_4fv(&self, location: i32, value: &[f32; 4]) {
        // SAFETY: four floats, read in the call.
        unsafe { (self.table.glUniform4fv)(location, 1, value.as_ptr()) };
    }

    pub fn gen_texture(&self) -> u32 {
        let mut name = 0;
        // SAFETY: one out-value.
        unsafe { (self.table.glGenTextures)(1, &raw mut name) };
        name
    }

    pub fn delete_texture(&self, name: u32) {
        self.extent.borrow_mut().delete_texture(name);
        // SAFETY: one value, read in the call.
        unsafe { (self.table.glDeleteTextures)(1, &raw const name) };
    }

    #[inline]
    pub fn bind_texture(&self, target: u32, name: u32) {
        self.extent.borrow_mut().bind_texture(target, name);
        // SAFETY: plain numbers.
        unsafe { (self.table.glBindTexture)(target, name) };
    }

    #[inline]
    pub fn active_texture(&self, unit: u32) {
        self.extent.borrow_mut().active_texture(unit);
        // SAFETY: a plain number.
        unsafe { (self.table.glActiveTexture)(unit) };
    }

    /// `glTexImage2D` of level 0 of the bound 2D texture: `width` x `height` pixels, from `pixels`
    /// (at least that many RGBA bytes, four a pixel) or, with none, left unset.
    pub fn tex_image_2d(
        &self,
        internal_format: i32,
        width: i32,
        height: i32,
        pixels: Option<&[u8]>,
    ) {
        if let Some(pixels) = pixels {
            assert!(
                pixels.len() >= pixel_bytes(width, height),
                "a short picture"
            );
        }
        // SAFETY: the pixels, when given, hold the picture (checked above), read in the call; the
        // picture is four-byte pixels, which `RGBA` of `UNSIGNED_BYTE` is.
        unsafe {
            (self.table.glTexImage2D)(
                0x0DE1,
                0,
                internal_format,
                width,
                height,
                0,
                RGBA,
                UNSIGNED_BYTE,
                pixels.map_or(std::ptr::null(), |p| p.as_ptr().cast()),
            );
        }
        self.extent
            .borrow_mut()
            .texture_sized((i64::from(width), i64::from(height)));
    }

    /// A `TEXTURE_2D_ARRAY` of `layers` pictures of `width` x `height`, no pixels given.
    pub fn tex_image_3d_empty(&self, internal_format: i32, width: i32, height: i32, layers: i32) {
        self.tex_image_3d_level_empty(0, internal_format, width, height, layers);
    }

    /// Level `level` of the bound `TEXTURE_2D_ARRAY`: `layers` pictures of `width` x `height`,
    /// no pixels given.
    pub fn tex_image_3d_level_empty(
        &self,
        level: i32,
        internal_format: i32,
        width: i32,
        height: i32,
        layers: i32,
    ) {
        // SAFETY: plain numbers; no pixels are read (a null pointer).
        unsafe {
            (self.table.glTexImage3D)(
                0x8C1A,
                level,
                internal_format,
                width,
                height,
                layers,
                0,
                RGBA,
                UNSIGNED_BYTE,
                std::ptr::null(),
            );
        }
    }

    /// One layer of the bound `TEXTURE_2D_ARRAY`: `width` x `height` RGBA bytes.
    pub fn tex_sub_image_layer(&self, layer: i32, width: i32, height: i32, pixels: &[u8]) {
        self.tex_sub_image_layer_level(0, layer, width, height, pixels);
    }

    /// One layer of level `level` of the bound `TEXTURE_2D_ARRAY`: `width` x `height` RGBA bytes.
    pub fn tex_sub_image_layer_level(
        &self,
        level: i32,
        layer: i32,
        width: i32,
        height: i32,
        pixels: &[u8],
    ) {
        assert!(
            pixels.len() >= pixel_bytes(width, height),
            "a short picture"
        );
        // SAFETY: the pixels hold the picture (checked above), read in the call.
        unsafe {
            (self.table.glTexSubImage3D)(
                0x8C1A,
                level,
                0,
                0,
                layer,
                width,
                height,
                1,
                RGBA,
                UNSIGNED_BYTE,
                pixels.as_ptr().cast(),
            );
        }
    }

    /// Every smaller level of every layer of the bound `TEXTURE_2D_ARRAY` made from level 0.
    pub fn generate_mipmap_array(&self) {
        // SAFETY: plain number.
        unsafe { (self.table.glGenerateMipmap)(0x8C1A) };
    }

    /// Layer `layer` of the texture array `texture` as the bound `target` framebuffer's
    /// colour.
    pub fn framebuffer_texture_layer(&self, target: u32, texture: u32, layer: i32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glFramebufferTextureLayer)(target, 0x8CE0, texture, 0, layer) };
    }

    /// The read framebuffer's `width` x `height` pixels into layer `layer` of the bound
    /// `TEXTURE_2D_ARRAY`.
    pub fn copy_into_layer(&self, layer: i32, width: i32, height: i32) {
        // SAFETY: plain numbers; the GL reads its own framebuffer.
        unsafe { (self.table.glCopyTexSubImage3D)(0x8C1A, 0, 0, 0, layer, 0, 0, width, height) };
    }

    /// `glTexSubImage2D` of level 0 of the bound 2D texture: `width` x `height` RGBA bytes at
    /// (`x`, `y`) from `pixels`, which must lie inside the texture as it was sized.
    pub fn tex_sub_image_2d(&self, (x, y): (i32, i32), (width, height): (i32, i32), pixels: &[u8]) {
        assert!(
            pixels.len() >= pixel_bytes(width, height),
            "a short picture"
        );
        refuse_past_extent(self.extent.borrow().sub_image_allowed(
            (i64::from(x), i64::from(y)),
            (i64::from(width), i64::from(height)),
        ));
        // SAFETY: the pixels hold the picture (checked above), read in the call; the picture is
        // four-byte pixels, which `RGBA` of `UNSIGNED_BYTE` is.
        unsafe {
            (self.table.glTexSubImage2D)(
                0x0DE1,
                0,
                x,
                y,
                width,
                height,
                RGBA,
                UNSIGNED_BYTE,
                pixels.as_ptr().cast(),
            );
        }
    }

    #[inline]
    pub fn tex_parameter(&self, target: u32, parameter: u32, value: i32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glTexParameteri)(target, parameter, value) };
    }

    /// Four new sampler objects.
    pub fn gen_samplers(&self) -> [u32; 8] {
        let mut names = [0; 8];
        // SAFETY: room for the eight out-values.
        unsafe { (self.table.glGenSamplers)(8, names.as_mut_ptr()) };
        names
    }

    #[inline]
    pub fn bind_sampler(&self, unit: u32, sampler: u32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glBindSampler)(unit, sampler) };
    }

    pub fn sampler_parameter(&self, sampler: u32, parameter: u32, value: i32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glSamplerParameteri)(sampler, parameter, value) };
    }

    /// A sampler's float parameter (the anisotropy).
    pub fn sampler_parameter_float(&self, sampler: u32, parameter: u32, value: f32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glSamplerParameterf)(sampler, parameter, value) };
    }

    pub fn gen_buffer(&self) -> u32 {
        let mut name = 0;
        // SAFETY: one out-value.
        unsafe { (self.table.glGenBuffers)(1, &raw mut name) };
        name
    }

    pub fn delete_buffer(&self, name: u32) {
        self.extent.borrow_mut().delete_buffer(name);
        // SAFETY: one value, read in the call.
        unsafe { (self.table.glDeleteBuffers)(1, &raw const name) };
    }

    #[inline]
    pub fn bind_buffer(&self, target: u32, name: u32) {
        self.extent.borrow_mut().bind_buffer(target, name);
        // SAFETY: plain numbers.
        unsafe { (self.table.glBindBuffer)(target, name) };
    }

    /// `glBufferData` of the records, which the GL copies in the call.
    #[inline]
    pub fn buffer_data<const N: usize>(&self, target: u32, records: &[[u32; N]], usage: u32) {
        self.extent
            .borrow_mut()
            .buffer_sized(target, size_of_val(records));
        // SAFETY: the records' memory, `size_of_val` bytes of it, read in the call.
        unsafe {
            (self.table.glBufferData)(
                target,
                size_of_val(records) as isize,
                records.as_ptr().cast(),
                usage,
            );
        }
    }

    /// `glBufferData` of the first `bytes` bytes of the records (the bench's small buffer).
    pub fn buffer_data_first<const N: usize>(
        &self,
        target: u32,
        records: &[[u32; N]],
        bytes: usize,
        usage: u32,
    ) {
        assert!(bytes <= size_of_val(records), "a short buffer");
        self.extent.borrow_mut().buffer_sized(target, bytes);
        // SAFETY: `bytes` of the records' memory (checked above), read in the call.
        unsafe {
            (self.table.glBufferData)(target, bytes as isize, records.as_ptr().cast(), usage);
        }
    }

    pub fn gen_vertex_array(&self) -> u32 {
        let mut name = 0;
        // SAFETY: one out-value.
        unsafe { (self.table.glGenVertexArrays)(1, &raw mut name) };
        name
    }

    pub fn delete_vertex_array(&self, name: u32) {
        self.extent.borrow_mut().delete_vertex_array(name);
        // SAFETY: one value, read in the call.
        unsafe { (self.table.glDeleteVertexArrays)(1, &raw const name) };
    }

    #[inline]
    pub fn bind_vertex_array(&self, name: u32) {
        self.extent.borrow_mut().bind_vertex_array(name);
        // SAFETY: a plain number.
        unsafe { (self.table.glBindVertexArray)(name) };
    }

    /// An attribute enabled and read from the bound buffer at byte `offset` (a position in the
    /// buffer, not a pointer, while a buffer is bound). `draw_arrays` checks the draw against
    /// the size the buffer is given.
    pub fn attribute(
        &self,
        index: u32,
        count: i32,
        kind: u32,
        normalised: bool,
        stride: i32,
        offset: usize,
    ) {
        refuse_past_extent(
            self.extent
                .borrow_mut()
                .attribute(index, count, kind, stride, offset),
        );
        // SAFETY: the offset is a position in the bound array buffer; nothing is read before
        // a draw, which checks the vertices against the buffers' sizes.
        unsafe {
            (self.table.glEnableVertexAttribArray)(index);
            (self.table.glVertexAttribPointer)(
                index,
                count,
                kind,
                normalised as u8,
                stride,
                offset as *const c_void,
            );
        }
    }

    pub fn gen_framebuffer(&self) -> u32 {
        let mut name = 0;
        // SAFETY: one out-value.
        unsafe { (self.table.glGenFramebuffers)(1, &raw mut name) };
        name
    }

    #[inline]
    pub fn bind_framebuffer(&self, target: u32, name: u32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glBindFramebuffer)(target, name) };
    }

    pub fn framebuffer_texture_2d(&self, target: u32, attachment: u32, texture: u32) {
        // SAFETY: plain numbers; level 0 of a 2D texture.
        unsafe { (self.table.glFramebufferTexture2D)(target, attachment, 0x0DE1, texture, 0) };
    }

    pub fn gen_renderbuffer(&self) -> u32 {
        let mut name = 0;
        // SAFETY: one out-value.
        unsafe { (self.table.glGenRenderbuffers)(1, &raw mut name) };
        name
    }

    pub fn bind_renderbuffer(&self, target: u32, name: u32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glBindRenderbuffer)(target, name) };
    }

    pub fn renderbuffer_storage(&self, target: u32, format: u32, width: i32, height: i32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glRenderbufferStorage)(target, format, width, height) };
    }

    /// As `renderbuffer_storage`, with `samples` samples a pixel.
    pub fn renderbuffer_storage_multisample(
        &self,
        target: u32,
        samples: u32,
        format: u32,
        width: i32,
        height: i32,
    ) {
        // SAFETY: plain numbers.
        unsafe {
            (self.table.glRenderbufferStorageMultisample)(
                target,
                samples as i32,
                format,
                width,
                height,
            );
        }
    }

    pub fn framebuffer_renderbuffer(&self, target: u32, attachment: u32, renderbuffer: u32) {
        // SAFETY: plain numbers; the target is a renderbuffer's.
        unsafe {
            (self.table.glFramebufferRenderbuffer)(target, attachment, 0x8D41, renderbuffer);
        }
    }

    pub fn framebuffer_status(&self, target: u32) -> u32 {
        // SAFETY: a plain number.
        unsafe { (self.table.glCheckFramebufferStatus)(target) }
    }

    /// The colour of the read framebuffer's rectangle (0, 0) to `from` copied to the draw
    /// framebuffer's (0, 0) to `to`, each pixel the nearest, or with `smooth` the bilinear mean.
    pub fn blit_colour(&self, from: (i32, i32), to: (i32, i32), smooth: bool) {
        // SAFETY: plain numbers; the framebuffers are bound by the caller.
        unsafe {
            (self.table.glBlitFramebuffer)(
                0,
                0,
                from.0,
                from.1,
                0,
                0,
                to.0,
                to.1,
                0x4000,
                if smooth { 0x2601 } else { 0x2600 },
            );
        }
    }

    #[inline]
    pub fn viewport(&self, x: i32, y: i32, width: i32, height: i32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glViewport)(x, y, width, height) };
    }

    #[inline]
    pub fn scissor(&self, x: i32, y: i32, width: i32, height: i32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glScissor)(x, y, width, height) };
    }

    pub fn clear_colour(&self, red: f32, green: f32, blue: f32, alpha: f32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glClearColor)(red, green, blue, alpha) };
    }

    pub fn clear_depth(&self, depth: f32) {
        // SAFETY: a plain number.
        unsafe { (self.table.glClearDepthf)(depth) };
    }

    pub fn clear(&self, bits: u32) {
        // SAFETY: a plain number.
        unsafe { (self.table.glClear)(bits) };
    }

    #[inline]
    pub fn enable(&self, capability: u32) {
        // SAFETY: a plain number.
        unsafe { (self.table.glEnable)(capability) };
    }

    #[inline]
    pub fn disable(&self, capability: u32) {
        // SAFETY: a plain number.
        unsafe { (self.table.glDisable)(capability) };
    }

    #[inline]
    pub fn blend_func(&self, source: u32, target: u32) {
        // SAFETY: plain numbers.
        unsafe { (self.table.glBlendFunc)(source, target) };
    }

    #[inline]
    pub fn depth_func(&self, function: u32) {
        // SAFETY: a plain number.
        unsafe { (self.table.glDepthFunc)(function) };
    }

    #[inline]
    pub fn depth_mask(&self, write: bool) {
        // SAFETY: a plain number.
        unsafe { (self.table.glDepthMask)(write as u8) };
    }

    #[inline]
    pub fn colour_mask(&self, write: bool) {
        let c = write as u8;
        // SAFETY: plain numbers.
        unsafe { (self.table.glColorMask)(c, c, c, c) };
    }

    #[inline]
    pub fn cull_face(&self, face: u32) {
        // SAFETY: a plain number.
        unsafe { (self.table.glCullFace)(face) };
    }

    pub fn front_face(&self, direction: u32) {
        // SAFETY: a plain number.
        unsafe { (self.table.glFrontFace)(direction) };
    }

    /// Draws `count` vertices from `first` of the bound arrays, which must hold that many
    /// (every attribute's buffer, as it was last given its size).
    #[inline]
    pub fn draw_arrays(&self, mode: u32, first: i32, count: i32) {
        refuse_past_extent(self.extent.borrow_mut().draw_allowed(first, count));
        // SAFETY: plain numbers; the vertices are inside the buffers (checked above).
        unsafe { (self.table.glDrawArrays)(mode, first, count) };
    }

    /// The bound framebuffer's `width` x `height` pixels as RGBA bytes into `out`.
    pub fn read_pixels(&self, width: i32, height: i32, out: &mut [u8]) {
        assert!(out.len() >= pixel_bytes(width, height), "a short picture");
        // SAFETY: `out` holds the picture (checked above), written in the call; the GL writes
        // four bytes a pixel, rows packed to four bytes.
        unsafe {
            (self.table.glReadPixels)(
                0,
                0,
                width,
                height,
                RGBA,
                UNSIGNED_BYTE,
                out.as_mut_ptr().cast(),
            );
        }
    }

    pub fn finish(&self) {
        // SAFETY: no arguments.
        unsafe { (self.table.glFinish)() };
    }
}

#[cfg(web)]
pub use web_gl::GlWindow;

/// The browser's WebGL 2 through Emscripten: its entry points are found by name like the
/// handheld's, and the context is made on the page's GL canvas (`tools/web/index.html`) from the
/// GL's own thread, drawing into an off-screen frame buffer that `commit_frame` copies onto the
/// canvas on the page's thread (`-sOFFSCREEN_FRAMEBUFFER`).
#[cfg(web)]
mod web_gl {
    use super::{CStr, GlExtent, Gles, P, Surface, Table, c_char};
    use std::cell::{Cell, RefCell};

    /// The attributes `emscripten_webgl_create_context` takes (`emscripten/html5_webgl.h`).
    #[repr(C)]
    #[derive(Default)]
    struct Attributes {
        alpha: bool,
        depth: bool,
        stencil: bool,
        antialias: bool,
        premultiplied_alpha: bool,
        preserve_drawing_buffer: bool,
        power_preference: i32,
        fail_if_major_performance_caveat: bool,
        major_version: i32,
        minor_version: i32,
        enable_extensions_by_default: bool,
        explicit_swap_control: bool,
        proxy_context_to_main_thread: i32,
        render_via_offscreen_back_buffer: bool,
        desynchronized: bool,
    }

    unsafe extern "C" {
        fn emscripten_webgl_init_context_attributes(attributes: *mut Attributes);
        fn emscripten_webgl_create_context(
            target: *const c_char,
            attributes: *const Attributes,
        ) -> i32;
        fn emscripten_webgl_make_context_current(context: i32) -> i32;
        fn emscripten_webgl_destroy_context(context: i32) -> i32;
        fn emscripten_webgl_commit_frame() -> i32;
        fn emscripten_set_canvas_element_size(
            target: *const c_char,
            width: i32,
            height: i32,
        ) -> i32;
        fn emscripten_GetProcAddress(name: *const c_char) -> P;
    }

    /// The page's canvas for the GL (a second one over the game's own).
    const CANVAS: &CStr = c"#glcanvas";

    /// The context, the game's window whose size the canvas follows, and the canvas size set.
    pub struct Context {
        handle: i32,
        window: *mut sdl3_sys::everything::SDL_Window,
        size: Cell<(i32, i32)>,
    }

    impl Context {
        /// The window's published size in pixels, the canvas made that size when it changes.
        pub fn sized(&self) -> Option<(i32, i32)> {
            let (width, height) = super::published_drawable_size()?;
            if self.size.get() != (width, height) {
                // SAFETY: a constant NUL-ended selector and plain numbers.
                unsafe { emscripten_set_canvas_element_size(CANVAS.as_ptr(), width, height) };
                self.size.set((width, height));
            }
            Some((width, height))
        }

        /// The frame drawn so far shown on the canvas.
        pub fn commit_frame(&self) {
            // SAFETY: the context is current on this thread.
            unsafe { emscripten_webgl_commit_frame() };
        }
    }

    /// The game's own window, whose canvas size the GL canvas takes; nothing of it is made or
    /// destroyed here.
    pub struct GlWindow(crate::ffi::sdl::Window);

    // SAFETY: the GL's thread only holds the window's pointer to hand it back; every call on the
    // window is the game's thread's (the size the GL reads is the published one).
    unsafe impl Send for GlWindow {}

    impl GlWindow {
        /// The game's window `window` for the GL.
        pub fn new(window: crate::ffi::sdl::Window) -> GlWindow {
            GlWindow(window)
        }

        /// The window as the platform's handle.
        pub fn handle(&self) -> crate::ffi::sdl::Window {
            self.0
        }

        /// Nothing to destroy: the window is the game's.
        pub fn destroy(self) {}
    }

    impl Gles {
        /// A WebGL 2 context on the page's GL canvas, current on this thread.
        pub fn open_window(window: GlWindow) -> Result<Gles, (String, GlWindow)> {
            let mut attributes = Attributes::default();
            // SAFETY: the attributes are the record the call fills in.
            unsafe { emscripten_webgl_init_context_attributes(&raw mut attributes) };
            attributes.alpha = false;
            attributes.depth = false;
            attributes.stencil = false;
            attributes.antialias = false;
            attributes.major_version = 2;
            attributes.explicit_swap_control = true;
            attributes.render_via_offscreen_back_buffer = true;
            attributes.proxy_context_to_main_thread = 1;
            // SAFETY: a constant NUL-ended selector and the filled record.
            let handle =
                unsafe { emscripten_webgl_create_context(CANVAS.as_ptr(), &raw const attributes) };
            if handle <= 0 {
                return Err((
                    format!("no WebGL 2 context on the page's GL canvas: {handle}"),
                    window,
                ));
            }
            // SAFETY: the context just made, for this thread.
            let current = unsafe { emscripten_webgl_make_context_current(handle) };
            if current != 0 {
                // SAFETY: the context just made.
                unsafe { emscripten_webgl_destroy_context(handle) };
                return Err((
                    format!("the WebGL context is not made current: {current}"),
                    window,
                ));
            }
            let table = Table::load(&|name| {
                // SAFETY: a NUL-ended name; the call answers null for one it does not have.
                unsafe { emscripten_GetProcAddress(name.as_ptr()) }
            });
            let table = match table {
                Ok(table) => table,
                Err(why) => {
                    // SAFETY: the context just made.
                    unsafe { emscripten_webgl_destroy_context(handle) };
                    return Err((why, window));
                }
            };
            Ok(Gles {
                table,
                // The browser's own way to it is not one of these entry points.
                clip_control: None,
                surface: Surface::Web(Context {
                    handle,
                    window: window.0.0,
                    size: Cell::new((0, 0)),
                }),
                desktop: false,
                extent: RefCell::new(GlExtent::new()),
                _one_thread: std::marker::PhantomData,
            })
        }

        /// The context destroyed, the window handed back.
        pub fn close(self) -> GlWindow {
            let Surface::Web(context) = self.surface;
            // SAFETY: the context `open_window` made, current on this thread.
            unsafe { emscripten_webgl_destroy_context(context.handle) };
            GlWindow(crate::ffi::sdl::Window(context.window))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::pixel_bytes;

    #[test]
    fn pixel_bytes_counts_four_bytes_a_pixel_and_never_wraps() {
        assert_eq!(pixel_bytes(3, 2), 24);
        assert_eq!(pixel_bytes(-1, 5), 0);
        assert_eq!(pixel_bytes(5, -1), 0);
        // The largest sizes asked for ask for the most `usize` can say, not a wrapped small number.
        let most = pixel_bytes(i32::MAX, i32::MAX);
        assert!(most >= usize::MAX / 4);
    }
}
