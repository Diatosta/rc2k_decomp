//! How a frame ends, for every backend: the frame the GPU holds is brought back into the canvas,
//! stretched, read back for a video, or shown. Where the game has a window of its own, the OpenGL
//! backend shows its frames on a window of its own, the GPU API's colour target goes to the window's
//! swap chain, and the video's frames come back from the card one frame behind. The handheld's
//! panel is drawn to by the GL ES backend straight, with none of that.

use super::*;
use backend::Running;
#[cfg(not(handheld))]
use gpu::Collected;

/// The canvas's rows as bytes, for a call of this module that reads or writes them.
fn canvas<'a>(target: &Target) -> &'a mut [u8] {
    // SAFETY: `Target::bytes`' promise: every caller here runs on the game's thread, which waits
    // for the call, so nothing else reaches the canvas; no caller keeps the slice past its own
    // end (the frame's showing takes its own after, `platform::with_frame`), and none holds a
    // second slice of it; the screen keeps its pixels.
    unsafe { target.bytes() }
}

/// A read-back of the frame took until now: counted with its time.
pub(super) fn note_read_back(began: std::time::Instant) {
    COUNTERS.read_backs.fetch_add(1, Relaxed);
    COUNTERS
        .read_back_micros
        .fetch_add(began.elapsed().as_micros() as u64, Relaxed);
}

/// A read-back made by a backend itself: counted, and its time kept as a span of the platform's
/// timing report.
fn note_backend_read_back(began: std::time::Instant) {
    COUNTERS.read_backs.fetch_add(1, Relaxed);
    crate::platform::timing::note_span(
        &crate::platform::timing::READ_BACK_MICROS,
        &crate::platform::timing::READ_BACK_MAX,
        began.elapsed().as_micros() as u64,
    );
}

/// `bring_back`, when the GPU holds the frame.
pub(super) fn bring_back_now(target: &Target) {
    if !gpu_frame::holds_frame() {
        return;
    }
    match backend::lock().as_mut() {
        Some(Running::Gl(gl)) => {
            // The handheld's panel counts the read-back here; the desktop's window counts it in
            // `bring_back` alone.
            #[cfg(handheld)]
            let began = std::time::Instant::now();
            gl.bring_back(target, canvas(target));
            #[cfg(handheld)]
            note_backend_read_back(began);
            target.note_all_rows_written();
        }
        #[cfg(not(handheld))]
        Some(Running::Vulkan(gpu)) => {
            let canvas = canvas(target);
            let began = std::time::Instant::now();
            let rows = canvas_rows::written_rows(target, canvas);
            if let Err(why) = gpu.bring_back(Some(rows), canvas) {
                crate::program_log::log(&format!("render: the frame did not come back: {why}"));
            }
            note_backend_read_back(began);
            // The picture written in place, unnoted.
            target.note_all_rows_written();
        }
        None => {}
    }
}

/// The frame's picture stretched to `size` (width, height) pixels, each the frame's pixel at its
/// place scaled down in whole numbers, as 0xAARRGGBB dwords, rows top first: what a texture
/// made from the screen reads, without bringing the whole frame back into the canvas. `None`
/// when the GPU does not hold the frame or its backend cannot (the caller then brings the frame
/// back and reads the canvas). The handheld's panel never can.
#[cfg(not(handheld))]
pub fn stretched_frame(target: &Target, size: (u32, u32)) -> Option<Vec<u32>> {
    if !gpu_frame::holds_frame() {
        return None;
    }
    let mut running = backend::lock();
    let began = std::time::Instant::now();
    if let Some(gl) = running.as_mut().and_then(Running::gl) {
        let picture = gl.stretched(target, canvas(target), (size.0 as usize, size.1 as usize));
        note_read_back(began);
        return picture;
    }
    let gpu = running.as_mut()?.vulkan()?;
    let canvas = canvas(target);
    // The canvas's size is `target`'s, as the card's frame (`read_stretched` checks).
    let rows = canvas_rows::written_rows(target, canvas);
    let screen = (target.width as u32, target.height as u32);
    let picture = gpu.read_stretched(Some(rows), canvas, screen, size);
    note_read_back(began);
    match picture {
        Ok(Some(bytes)) => Some(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| u32::from_le_bytes(*p))
                .collect(),
        ),
        Ok(None) => None,
        Err(why) => {
            crate::program_log::log(&format!(
                "render: the stretched frame did not come back: {why}"
            ));
            None
        }
    }
}

/// The handheld's panel cannot stretch the frame on the card: the caller brings it back.
#[cfg(handheld)]
pub fn stretched_frame(target: &Target, size: (u32, u32)) -> Option<Vec<u32>> {
    let _ = (target, size);
    None
}

/// Collects the frame queued by the last call into `spare` (the buffer is kept in `previous`) and
/// queues the frame now drawn. Only the Vulkan backend queues; any other leaves `started` false.
#[cfg(not(handheld))]
pub fn video_read_next(target: &Target, spare: Vec<u8>, nv12: bool) -> VideoRead {
    let mut read = VideoRead {
        previous: None,
        started: false,
    };
    let mut running = backend::lock();
    let Some(gpu) = running.as_mut().and_then(Running::vulkan) else {
        return read;
    };
    // Whatever was queued comes first, so that the frames stay in order.
    let mut buffer = spare;
    match gpu.collect_video_read(&mut buffer) {
        Ok(Collected::Picture) => read.previous = Some(buffer),
        Ok(Collected::Nothing) => {}
        Err(why) => crate::program_log::log(&format!(
            "render: the video's last frame did not come back: {why}"
        )),
    }
    if !gpu_frame::holds_frame() {
        return read;
    }
    let canvas = canvas(target);
    let rows = canvas_rows::written_rows(target, canvas);
    match gpu.start_video_read(Some(rows), canvas, nv12) {
        Ok(()) => read.started = true,
        Err(why) => crate::program_log::log(&format!(
            "render: the video's frame did not start back: {why}"
        )),
    }
    read
}

/// The handheld's panel has no pipelined read-back: every frame is brought back at once.
#[cfg(handheld)]
pub fn video_read_next(_target: &Target, _spare: Vec<u8>, _nv12: bool) -> VideoRead {
    VideoRead {
        previous: None,
        started: false,
    }
}

/// Whether the video's frames can come from the card as NV12 (`video_read_next`'s `nv12`): the
/// Vulkan renderer is the one in use. The handheld's panel queues no frame, so its frames stay
/// 32 bits a pixel.
pub fn video_nv12_possible() -> bool {
    #[cfg(not(handheld))]
    return backend::vulkan_runs();
    #[cfg(handheld)]
    return false;
}

/// The last frame `video_read_next` queued, collected into `spare`; `None` when none is queued.
/// The GPU is only tried, never waited for, so that a program ending in a fault cannot hang here.
/// The handheld's panel queues none.
#[cfg(not(handheld))]
pub fn video_read_last(spare: Vec<u8>) -> Option<Vec<u8>> {
    let mut running = backend::try_lock()?;
    let mut buffer = spare;
    matches!(
        running.as_mut()?.vulkan()?.collect_video_read(&mut buffer),
        Ok(Collected::Picture)
    )
    .then_some(buffer)
}

/// The handheld's panel queues no frame (`video_read_next`): nothing is left to collect.
#[cfg(handheld)]
pub fn video_read_last(_spare: Vec<u8>) -> Option<Vec<u8>> {
    None
}

/// The frame's end, before it is shown. The GPU's colour target when that is what to show, the
/// canvas's written pixels over it, with the number of its set of targets and its size
/// (`Gpu::colour_texture`).
#[cfg(not(handheld))]
pub fn finish_frame(
    racing: bool,
    target: &Target,
) -> Option<(crate::platform::ffi::sdl_gpu::Texture, u64, (u32, u32))> {
    if !gpu_frame::holds_frame() {
        return None;
    }
    // The OpenGL backend's window shows its own frames (`show_on_gl_window`); a frame that
    // comes here is read back into the canvas.
    let stays = frame_stays_on_gpu(racing);
    if !stays || backend::gl_runs() {
        give_frame_back(target);
        if stays {
            dev::seethru::frame_end();
        }
        return None;
    }
    let mut running = backend::lock();
    let gpu = running.as_mut()?.vulkan()?;
    let canvas = canvas(target);
    let rows = canvas_rows::written_rows(target, canvas);
    if let Err(why) = gpu.finish_frame(Some(rows), canvas) {
        crate::program_log::log(&format!("render: the frame did not finish: {why}"));
    }
    if let Err(why) = gpu.finish_high() {
        crate::program_log::log(&format!(
            "render: the menu's larger 3D did not finish: {why}"
        ));
    }
    Some(gpu.colour_texture())
}

/// The frame on the OpenGL backend's own window, which shows it without the frame's coming back
/// through the canvas: the target during a race (and in the menus that keep their background on
/// the GPU), else the canvas's picture, which `with_frame` hands over. False: the backend does
/// not show a window (it is not running), and the caller shows the frame.
#[cfg(not(handheld))]
pub fn show_on_gl_window(
    racing: bool,
    target: &Target,
    with_frame: impl FnOnce(&mut dyn FnMut(&[u8])),
    width: usize,
    height: usize,
    menu: bool,
) -> bool {
    let Some(window) = gles::window() else {
        return false;
    };
    if !backend::gl_runs() {
        return false;
    }
    let window_size = gles::publish_window_size(window);
    show_on_front(
        racing,
        target,
        with_frame,
        (width, height),
        menu,
        window_size,
    )
}

/// The frame on the panel, by the GPU when it is running: the target during a race, else
/// the canvas's picture, which `with_frame` hands over (taken only after the GPU's writes to the
/// canvas here, so that no slice of it is held across them). False: it is not running. The menu's
/// 4:3 frame leaves room beside it on the 3:2 panel: its wash fills that.
#[cfg(handheld)]
pub fn show_on_panel(
    racing: bool,
    target: &Target,
    with_frame: impl FnOnce(&mut dyn FnMut(&[u8])),
    width: usize,
    height: usize,
    menu: bool,
) -> bool {
    gpu::start_if_wanted();
    let panel = (gles::PANEL.0 as u32, gles::PANEL.1 as u32);
    show_on_front(
        racing,
        target,
        with_frame,
        (width, height),
        menu,
        Some(panel),
    )
}

/// The frame shown by the OpenGL backend (`Front`), whose window or panel is `wash_size` pixels
/// (`None`: not known): its menu wash made and sent only when the background or that size has
/// changed. False when the backend is not running.
fn show_on_front(
    racing: bool,
    target: &Target,
    with_frame: impl FnOnce(&mut dyn FnMut(&[u8])),
    (width, height): (usize, usize),
    menu: bool,
    wash_size: Option<(u32, u32)>,
) -> bool {
    if gpu_frame::holds_frame() && !frame_stays_on_gpu(racing) {
        give_frame_back(target);
    }
    let mut running = backend::lock();
    let Some(gl) = running.as_mut().and_then(Running::gl) else {
        return false;
    };
    if menu
        && let Some(size) = wash_size
        && let Some(image) = wash::image_for(size)
    {
        gl.set_wash(&image);
    }
    if gpu_frame::holds_frame() {
        gl.finish_and_show(target, canvas(target), menu);
    } else {
        with_frame(&mut |frame| gl.show_picture(frame, width, height, menu));
    }
    true
}

/// A GPU backend that had started is given up (the screen's targets could not be made): its
/// texture changes are no longer kept.
#[cfg(not(handheld))]
pub(crate) fn gpu_stopped() {
    gpu_frame::set_started(false);
    sampling::set_limits(sampling::Limits::NONE);
    background::clear();
    super::textures::forget_changes();
}

/// Whether the desktop's OpenGL backend is the one running (the handheld's GL ES is its GPU
/// renderer, `gpu_running`).
pub(super) fn gl_running() -> bool {
    #[cfg(not(handheld))]
    return backend::gl_runs();
    #[cfg(handheld)]
    return false;
}

/// Whether the GPU's frame may be given up: a frame the GPU holds is brought back into the
/// canvas, and the rasteriser draws from here. For the renderer's swap.
#[cfg(not(handheld))]
pub(crate) fn release_frame(target: Option<&Target>) {
    if let Some(target) = target {
        give_frame_back(target);
    }
    gpu_frame::set_holds_frame(false);
    GPU_DREW_THIS_FRAME.store(false, Relaxed);
    // The mirror's picture goes with the card's textures: the game's own copy stands until the
    // next capture.
    mirror::forget();
}
