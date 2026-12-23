//! Dear ImGui on SDL3, ours (`dear-imgui-sdl3` pulls in an SDL built from its
//! source, which the Windows builds' `SDL3.dll` would clash with): SDL's events into ImGui's
//! input, and ImGui's frame drawn with the window's renderer (`SDL_RenderGeometryRaw`), its
//! textures (the font atlas) as SDL textures, through the crate's managed-texture requests.
//! Everything here runs on the window's thread (`platform`'s pump and frame).

use crate::platform::ffi::imgui::ui::render::{
    DrawCmd, PendingFrame, SnapshotTextureId, TextureOp,
};
use crate::platform::ffi::imgui::ui::texture::TextureFormat;
use crate::platform::ffi::imgui::ui::{
    BackendFlags, ConfigFlags, Context, Key, MouseButton, TextureId,
};
use crate::platform::ffi::imgui::{self as sdl_ui, PixelRect, Texture as SdlTexture, UiEvent};
use crate::platform::ffi::sdl::PolledEvent;
use crate::platform::ffi::sdl::{Renderer, Window};
use crate::race::owner_frame::Frame;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

static OPEN: AtomicBool = AtomicBool::new(false);

#[inline]
pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

/// SDL's text input is on (it goes off with the UI, once).
static TEXT_INPUT: AtomicBool = AtomicBool::new(false);

pub fn toggle() -> bool {
    let open = !OPEN.fetch_xor(true, Ordering::Relaxed);
    if open {
        // The UI is given no event while it is hidden: a key let go meanwhile (the Escape that
        // closed the stage editor) would still be down for it.
        with_gui(|gui| {
            let io = gui.context.io_mut();
            io.clear_input_keys();
            io.clear_input_mouse();
        });
    }
    open
}

pub fn view_drawn(frame: &Frame, scene: &crate::scene::owner::Scene) {
    if OPEN.load(Ordering::Relaxed) {
        crate::debug::ui::note_view(frame, scene);
    }
}

struct Texture {
    sdl: SdlTexture,
    format: TextureFormat,
}

struct Gui {
    context: Context,
    consumer: crate::platform::ffi::imgui::ui::render::SynchronousRendererConsumer,
    textures: HashMap<SnapshotTextureId, Texture>,
    last: std::time::Instant,
    /// The font scale the style has.
    scaled_for: f32,
}

thread_local! {
    static GUI: RefCell<Option<Gui>> = const { RefCell::new(None) };
}

fn with_gui<T>(f: impl FnOnce(&mut Gui) -> T) -> Option<T> {
    GUI.with(|gui| {
        let mut gui = gui.borrow_mut();
        if gui.is_none() {
            let mut context = Context::create();
            // In the game's `var` folder, beside its other saved files.
            let ini =
                crate::platform::beside_log(&crate::files::instance::path(b"var").map_or_else(
                    || "var".to_string(),
                    |p| String::from_utf8_lossy(&p).replace('\\', "/"),
                ))
                .join("imgui.ini");
            let _ = context.set_ini_filename(Some(ini));
            let io = context.io_mut();
            io.set_config_flags(io.config_flags() | ConfigFlags::DOCKING_ENABLE);
            // A drag's click without a move types its value.
            io.set_config_drag_click_to_input_text(true);
            let flags = io.backend_flags()
                | BackendFlags::RENDERER_HAS_TEXTURES
                | BackendFlags::RENDERER_HAS_VTX_OFFSET;
            io.set_backend_flags(flags);
            let consumer = match context.create_synchronous_renderer_consumer() {
                Ok(consumer) => consumer,
                Err(why) => {
                    crate::program_log::log(&format!("debug: ImGui has no renderer: {why}"));
                    return None;
                }
            };
            *gui = Some(Gui {
                context,
                consumer,
                textures: HashMap::new(),
                last: std::time::Instant::now(),
                scaled_for: 0.0,
            });
        }
        gui.as_mut().map(f)
    })
}

/// SDL's `event` given to ImGui while the debug UI is shown; true when ImGui takes it (the
/// game then does not see it).
pub fn event(event: &PolledEvent) -> bool {
    if !OPEN.load(Ordering::Relaxed) {
        return false;
    }
    with_gui(|gui| {
        let io = gui.context.io_mut();
        match sdl_ui::decode_event(event) {
            UiEvent::MouseMotion { x, y } => {
                io.add_mouse_pos_event([x, y]);
                io.want_capture_mouse()
            }
            UiEvent::MouseButton { button, down } => {
                let button = match button {
                    1 => MouseButton::Left,
                    2 => MouseButton::Middle,
                    3 => MouseButton::Right,
                    _ => return false,
                };
                io.add_mouse_button_event(button, down);
                io.want_capture_mouse()
            }
            UiEvent::MouseWheel { x, y } => {
                io.add_mouse_wheel_event([x, y]);
                io.want_capture_mouse()
            }
            UiEvent::Text(text) => {
                if let Some(text) = text {
                    io.add_input_characters_utf8(text);
                }
                io.want_capture_keyboard()
            }
            UiEvent::Key {
                down,
                modifiers,
                key,
            } => {
                io.add_key_event(Key::ModCtrl, modifiers.ctrl);
                io.add_key_event(Key::ModShift, modifiers.shift);
                io.add_key_event(Key::ModAlt, modifiers.alt);
                if let Some(key) = key {
                    io.add_key_event(key, down);
                }
                io.want_capture_keyboard()
            }
            UiEvent::Other => false,
        }
    })
    .unwrap_or(false)
}

/// The window's renderer is about to be destroyed (the 3D's renderer is swapped): the UI's
/// textures are destroyed with it and the UI is made again, on the new one, when it is next
/// drawn. The stage editor's thumbnails lived in the UI's context and are made again.
pub fn renderer_going() {
    GUI.with(|gui| {
        if let Some(gui) = gui.borrow_mut().take() {
            crate::editor::forget_thumbnail_pages();
            for (_, texture) in gui.textures {
                texture.sdl.destroy();
            }
        }
    });
}

/// The debug UI drawn on `renderer` (after the game's frame, before the present).
pub fn draw(owners: &crate::owners::Owners<'static>, renderer: Renderer, window: Window) {
    let open = OPEN.load(Ordering::Relaxed);
    // ImGui's text fields need SDL's text input, started while the UI is shown.
    if open != TEXT_INPUT.swap(open, Ordering::Relaxed) {
        if open {
            window.start_text_input();
        } else {
            window.stop_text_input();
        }
    }
    // Closed: nothing else, and ImGui not even made until it is first opened.
    if !open {
        return;
    }
    with_gui(|gui| {
        let (w, h) = window.size();
        let (pw, ph) = renderer.output_size();
        if w <= 0 || h <= 0 {
            return;
        }
        // Sizes with the screen, so that the menus' 480 lines are not filled; while the stage
        // editor is open its own interface settings decide.
        let scale =
            crate::editor::font_scale(h as f32).unwrap_or_else(|| (h as f32 / 720.0).max(0.7));
        if gui.scaled_for != scale {
            gui.context.style_mut().set_font_scale_main(scale);
            gui.scaled_for = scale;
        }
        let now = std::time::Instant::now();
        let delta = now.duration_since(gui.last).as_secs_f32().max(1e-4);
        gui.last = now;
        let io = gui.context.io_mut();
        io.set_display_size([w as f32, h as f32]);
        io.set_display_framebuffer_scale([pw as f32 / w as f32, ph as f32 / h as f32]);
        io.set_delta_time(delta);
        // The stage editor's texture browser has its thumbnails made between frames.
        crate::editor::feed_thumbnails(&mut gui.context);
        let frame = gui.context.begin_frame();
        crate::debug::ui::build(owners, frame.ui());
        let pending = frame.render(&gui.consumer);
        if let Err(why) = render(&mut gui.textures, renderer, pending) {
            crate::program_log::log(&format!("debug: the UI not drawn: {why}"));
        }
    });
}

/// RGBA bytes of a texture's rows (an alpha texture's as white with its alpha).
fn rgba(format: TextureFormat, rows: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    match format {
        TextureFormat::RGBA32 => std::borrow::Cow::Borrowed(rows),
        TextureFormat::Alpha8 => rows.iter().flat_map(|&a| [255, 255, 255, a]).collect(),
    }
}

/// Bytes a pixel.
fn wide(format: TextureFormat) -> usize {
    match format {
        TextureFormat::RGBA32 => 4,
        TextureFormat::Alpha8 => 1,
    }
}

/// ImGui's texture requests met and its triangles drawn.
fn render(
    textures: &mut HashMap<SnapshotTextureId, Texture>,
    renderer: Renderer,
    frame: PendingFrame<'_>,
) -> Result<(), String> {
    let mut feedback = Vec::with_capacity(frame.texture_requests().len());
    for request in frame.texture_requests() {
        match request.operation() {
            TextureOp::Create {
                format,
                width,
                height,
                row_pitch,
                pixels,
            } => {
                if let Some(old) = textures.remove(&request.texture()) {
                    old.sdl.destroy();
                }
                let rows = rgba(*format, pixels);
                let pitch = row_pitch * 4 / wide(*format);
                let sdl = SdlTexture::create(
                    renderer,
                    *width as i32,
                    *height as i32,
                    &rows,
                    pitch as i32,
                )?;
                let id = TextureId::new(sdl.id());
                textures.insert(
                    request.texture(),
                    Texture {
                        sdl,
                        format: *format,
                    },
                );
                feedback.push(request.uploaded(id).map_err(|e| e.to_string())?);
            }
            TextureOp::Update { rects, .. } => {
                let Some(texture) = textures.get(&request.texture()) else {
                    feedback.push(request.retry());
                    continue;
                };
                for update in rects {
                    let r = update.rect;
                    let rows = rgba(texture.format, &update.data);
                    let pitch = update.row_pitch * 4 / wide(texture.format);
                    let rect = PixelRect {
                        x: i32::from(r.x),
                        y: i32::from(r.y),
                        w: i32::from(r.w),
                        h: i32::from(r.h),
                    };
                    texture
                        .sdl
                        .update(Some(rect), i32::from(r.h), &rows, pitch as i32);
                }
                let id = TextureId::new(texture.sdl.id());
                feedback.push(request.uploaded(id).map_err(|e| e.to_string())?);
            }
            TextureOp::Destroy => {
                if let Some(old) = textures.remove(&request.texture()) {
                    old.sdl.destroy();
                }
                feedback.push(request.destroyed().map_err(|e| e.to_string())?);
            }
        }
    }
    let frame = frame
        .reconcile_texture_feedback(feedback)
        .map_err(|e| e.to_string())?;
    let data = frame.draw_data();
    // The textures by the number ImGui carries for each: a draw command names one of them.
    let by_id: HashMap<u64, &SdlTexture> = textures
        .values()
        .map(|texture| (texture.sdl.id(), &texture.sdl))
        .collect();
    let origin = data.display_pos();
    let scale = data.framebuffer_scale();
    for list in data.draw_lists() {
        let vertices = list.vtx_buffer();
        let indices = list.idx_buffer();
        let xy: Vec<[f32; 2]> = vertices
            .iter()
            .map(|v| {
                [
                    (v.pos[0] - origin[0]) * scale[0],
                    (v.pos[1] - origin[1]) * scale[1],
                ]
            })
            .collect();
        let colours: Vec<[f32; 4]> = vertices
            .iter()
            .map(|v| {
                let [r, g, b, a] = v.rgba();
                [r, g, b, a].map(|channel| f32::from(channel) / 255.0)
            })
            .collect();
        for command in list.commands() {
            let DrawCmd::Elements { count, cmd_params } = command else {
                continue;
            };
            let [l, t, r, b] = cmd_params.clip_rect;
            let clip = PixelRect {
                x: ((l - origin[0]) * scale[0]) as i32,
                y: ((t - origin[1]) * scale[1]) as i32,
                w: ((r - l) * scale[0]) as i32,
                h: ((b - t) * scale[1]) as i32,
            };
            if clip.w <= 0 || clip.h <= 0 {
                continue;
            }
            let first = cmd_params.vtx_offset;
            let Some(index) = indices.get(cmd_params.idx_offset..cmd_params.idx_offset + count)
            else {
                return Err("a draw command past its indices".into());
            };
            if first >= vertices.len() {
                return Err("a draw command past its vertices".into());
            }
            // Zero is "no texture"; any other number must be one of ours.
            let id = cmd_params.texture_id.id();
            let texture = if id == 0 {
                None
            } else if let Some(&texture) = by_id.get(&id) {
                Some(texture)
            } else {
                return Err("a draw command names a texture that was not made".into());
            };
            renderer.set_clip_rect(Some(clip));
            renderer.draw_geometry(texture, &xy, &colours, vertices, first, index);
        }
    }
    renderer.set_clip_rect(None);
    Ok(())
}
