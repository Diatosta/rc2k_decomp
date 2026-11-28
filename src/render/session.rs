//! The renderers' lifecycle, as the shell and the remote driver see it: which backend the window
//! has, started in the order the choice names (`choice`), its window, its targets' size and its
//! stop. Nothing outside `render` names a backend (`gles`, `gpu`) to start or stop it.

#[cfg(not(handheld))]
use crate::platform::ffi::{sdl, sdl_gpu};
#[cfg(not(handheld))]
use crate::program_log::log;
#[cfg(not(handheld))]
use std::sync::Mutex;

/// The GPU device the window's renderer runs on, while there is one (destroyed after the
/// renderer by `stop`).
#[cfg(not(handheld))]
static WINDOW_DEVICE: Mutex<Option<sdl_gpu::Device>> = Mutex::new(None);

/// The window's renderer and the 3D's backend, started in the order the choice names (the GPU
/// API's renderer on its device, OpenGL beside SDL's own renderer, SDL's own renderer with the
/// software rasteriser); `None` when SDL makes no renderer at all. Logs what runs. `size` is the
/// screen's: the OpenGL backend's window is made at it.
#[cfg(not(handheld))]
pub(crate) fn start(window: sdl::Window, size: (usize, usize)) -> Option<sdl::Renderer> {
    let gpu_renderer = start_gpu_renderer(window);
    // Next in the order: OpenGL, which shows its frames on a window of its own in place of
    // the one SDL's renderer has (`gles`).
    if gpu_renderer.is_none() {
        super::gles::start_on_window(window, size);
    }
    let renderer = gpu_renderer.or_else(|| sdl::create_renderer(window))?;
    log(&format!(
        "platform: the window's renderer is SDL's `{}`{}",
        renderer.name(),
        threed_note()
    ));
    Some(renderer)
}

/// The window's renderer on a GPU device, with the GPU backend started on the same device.
/// `None` (each failure logged) when the GPU is not wanted or a step fails; the device is
/// then given up and the caller makes SDL's own renderer. A backend that does not start
/// leaves the window's GPU renderer in place, drawing the rasteriser's frames.
#[cfg(not(handheld))]
fn start_gpu_renderer(window: sdl::Window) -> Option<sdl::Renderer> {
    if !super::gpu::wanted() {
        if !super::gles::wanted() {
            log("render: the software rasteriser draws the 3D (--renderer or RC2K_RENDERER)");
        }
        return None;
    }
    let device = if super::choice::forced_failure("device") {
        None
    } else {
        super::gpu::make_device()
    }?;
    let renderer = if super::choice::forced_failure("gpu_renderer") {
        None
    } else {
        sdl::create_gpu_renderer(device, window)
    };
    let Some(renderer) = renderer else {
        log(&format!(
            "render: SDL makes no renderer on the GPU device: {}",
            sdl_gpu::error()
        ));
        device.destroy();
        return None;
    };
    *WINDOW_DEVICE.lock().unwrap() = Some(device);
    super::gpu::start(device);
    Some(renderer)
}

/// The backends stopped, then the window's `renderer` and the GPU device it ran on.
#[cfg(not(handheld))]
pub(crate) fn stop(renderer: sdl::Renderer) {
    super::gles::stop();
    super::gpu::stop();
    sdl::destroy_renderer(renderer);
    if let Some(device) = WINDOW_DEVICE.lock().unwrap().take() {
        device.destroy();
    }
}

/// The OpenGL backend's own window, while it shows the frames.
#[cfg(not(handheld))]
pub(crate) fn window() -> Option<sdl::Window> {
    super::gles::window()
}

/// The GPU backend's targets at the screen's size; a backend that cannot make them is given up
/// (the software rasteriser draws the 3D from here).
#[cfg(not(handheld))]
pub(crate) fn size_targets(width: u32, height: u32) {
    super::gpu::size_targets(width, height);
}

/// Where the window's frames come from in the log's words: whether the 3D runs on a GPU backend.
#[cfg(not(handheld))]
pub(crate) fn threed_note() -> &'static str {
    if super::gpu_running() {
        ", the 3D on a GPU backend"
    } else {
        ", the 3D on the software rasteriser"
    }
}

/// A phone finds out now whether it has a GPU device: the race's size depends on it.
#[cfg(target_os = "android")]
pub(crate) fn probe_early() {
    super::gpu::probe_early();
}

/// Whether this is a phone whose 3D has to run on the software rasteriser.
pub(crate) fn software_phone() -> bool {
    super::gpu::software_phone()
}
