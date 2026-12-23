//! SDL3 as the debug UI's backend (`sdl3-sys`), for `debug::imgui_sdl`: SDL's events decoded
//! for Dear ImGui, the window's text input, and the window's renderer drawing ImGui's
//! triangles with textures of its own. (Dear ImGui itself is reached through the safe
//! `dear-imgui-rs`: there is no ImGui C glue here, only SDL's.)
//!
//! The window's and renderer's calls are methods on `ffi::sdl`'s handles (the window the
//! platform made, used on its thread while it lives). A `Texture` is made by
//! `Texture::create` and destroyed once by its owner.

#![allow(unsafe_code)]

use super::sdl::PolledEvent;
use super::sdl::Renderer;
/// Dear ImGui's own (safe) API, named through here so that the crate is named in one place.
pub use dear_imgui_rs as ui;
use dear_imgui_rs::Key;
use dear_imgui_rs::render::DrawVert;
use sdl3_sys::everything::*;

/// A colour of SDL's floats (red, green, blue, alpha) is four of them in a row.
const _: () = assert!(size_of::<SDL_FColor>() == size_of::<[f32; 4]>());

/// A rectangle of pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl PixelRect {
    fn raw(self) -> SDL_Rect {
        SDL_Rect {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
        }
    }
}

impl super::sdl::Window {
    /// SDL's text input started for the window.
    pub fn start_text_input(self) {
        // SAFETY: the window SDL made, on its thread.
        unsafe { SDL_StartTextInput(self.0) };
    }

    /// SDL's text input stopped for the window.
    pub fn stop_text_input(self) {
        // SAFETY: as `start_text_input`.
        unsafe { SDL_StopTextInput(self.0) };
    }

    /// The window's size in screen units.
    pub fn size(self) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        // SAFETY: the window SDL made, two integers to fill.
        unsafe { SDL_GetWindowSize(self.0, &raw mut w, &raw mut h) };
        (w, h)
    }
}

impl Renderer {
    /// The renderer's output size in pixels.
    pub fn output_size(self) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        // SAFETY: the window's renderer, two integers to fill.
        unsafe { SDL_GetRenderOutputSize(self.raw(), &raw mut w, &raw mut h) };
        (w, h)
    }

    /// The clip rectangle set, or cleared with none.
    pub fn set_clip_rect(self, clip: Option<PixelRect>) {
        let clip = clip.map(PixelRect::raw);
        // SAFETY: the window's renderer; a rectangle read during the call, or null (clear).
        unsafe {
            SDL_SetRenderClipRect(
                self.raw(),
                clip.as_ref().map_or(std::ptr::null(), std::ptr::from_ref),
            )
        };
    }

    /// Triangles drawn from `vertices[first..]` (Dear ImGui's vertex records: positions
    /// `xy[first..]` already in pixels, colours `colours[first..]`, texture coordinates from the
    /// records) by `indices` (16-bit, into those vertices; SDL checks them against the count).
    /// `texture` is the texture to draw with (borrowed for the call, so alive), none for
    /// untextured triangles.
    pub fn draw_geometry(
        self,
        texture: Option<&Texture>,
        xy: &[[f32; 2]],
        colours: &[[f32; 4]],
        vertices: &[DrawVert],
        first: usize,
        indices: &[u16],
    ) {
        let count = vertices.len().saturating_sub(first);
        // The slices must hold what SDL reads: `count` vertices each.
        if first >= vertices.len() || xy.len() < vertices.len() || colours.len() < vertices.len() {
            return;
        }
        // A texture of another renderer, or of one destroyed, is not drawn with.
        if texture.is_some_and(|t| t.renderer != self.generation() || !t.renderer_alive()) {
            return;
        }
        let texture = texture.map_or(std::ptr::null_mut(), |texture| texture.raw);
        let stride = size_of::<DrawVert>() as i32;
        // SAFETY: the vertices from `first` on (`count` of them, checked above for each of the
        // three arrays), `indices.len()` 16-bit indices that SDL checks against `count`, the
        // texture one `Texture::create` made and `texture` borrows (or null); the texture coordinates are the
        // records' second pair of floats, at their stride.
        unsafe {
            SDL_RenderGeometryRaw(
                self.raw(),
                texture,
                xy[first..].as_ptr().cast(),
                8,
                colours[first..].as_ptr().cast::<SDL_FColor>(),
                size_of::<SDL_FColor>() as i32,
                vertices[first..].as_ptr().cast::<f32>().add(2),
                stride,
                count as i32,
                indices.as_ptr().cast(),
                indices.len() as i32,
                2,
            );
        }
    }
}

/// An SDL texture of Dear ImGui's, with its width (the bytes a row of its pixels takes).
pub struct Texture {
    raw: *mut SDL_Texture,
    /// The renderer it was made on (`Renderer::generation`); SDL frees the texture with it.
    renderer: u64,
    width: i32,
}

impl Texture {
    /// A static ABGR8888 texture (RGBA bytes on a little-endian machine) of `width` x `height`
    /// pixels holding `rows` (`pitch` bytes a row), blended and linearly scaled. SDL's error
    /// text when it makes none; a short `rows` makes none.
    pub fn create(
        renderer: Renderer,
        width: i32,
        height: i32,
        rows: &[u8],
        pitch: i32,
    ) -> Result<Self, String> {
        // SAFETY: the window's renderer.
        let sdl = unsafe {
            SDL_CreateTexture(
                renderer.raw(),
                SDL_PIXELFORMAT_ABGR8888,
                SDL_TEXTUREACCESS_STATIC,
                width,
                height,
            )
        };
        if sdl.is_null() {
            return Err("SDL makes no texture".into());
        }
        let texture = Self {
            raw: sdl,
            renderer: renderer.generation(),
            width,
        };
        if !texture.update(None, height, rows, pitch) {
            texture.destroy();
            return Err("SDL's texture is given too few pixels".into());
        }
        // SAFETY: the texture made above.
        unsafe {
            SDL_SetTextureBlendMode(sdl, SDL_BLENDMODE_BLEND);
            SDL_SetTextureScaleMode(sdl, SDL_SCALEMODE_LINEAR);
        }
        Ok(texture)
    }

    /// The pixels of `rect` (the whole texture with none) from `rows`: `height` rows of `pitch`
    /// bytes. False, and nothing done, when `rows` is too short for that.
    pub fn update(&self, rect: Option<PixelRect>, height: i32, rows: &[u8], pitch: i32) -> bool {
        // The call reads the rectangle's rows (the texture's, with none): as wide as the
        // rectangle, as many as it is high, `pitch` bytes apart.
        let (width, rows_read) = rect.map_or((self.width, height), |r| (r.w, r.h));
        let rect = rect.map(PixelRect::raw);
        if !self.renderer_alive()
            || pitch < 0
            || height < 0
            || width < 0
            || rows_read > height
            || !super::sdl::rows_fit(
                rows.len(),
                pitch as usize,
                (width as usize).saturating_mul(4),
                height as usize,
            )
        {
            return false;
        }
        // SAFETY: a texture `create` made and not yet destroyed; `rows` holds `height` rows
        // of `pitch` bytes, each at least as wide as what the call reads (checked above), the
        // rectangle read during the call.
        unsafe {
            SDL_UpdateTexture(
                self.raw,
                rect.as_ref().map_or(std::ptr::null(), std::ptr::from_ref),
                rows.as_ptr().cast(),
                pitch,
            );
        }
        true
    }

    /// The number Dear ImGui carries for this texture (the owner of the textures looks a drawn
    /// id up among them, and hands `Renderer::draw_geometry` the texture it names).
    pub fn id(&self) -> u64 {
        self.raw.expose_provenance() as u64
    }

    /// Whether the renderer it was made on is alive.
    fn renderer_alive(&self) -> bool {
        super::sdl::is_live(self.renderer)
    }

    /// Destroyed; no id of it is drawn after. One whose renderer was destroyed first has gone
    /// with it already: nothing is done.
    pub fn destroy(self) {
        if self.renderer_alive() {
            // SAFETY: a texture `create` made, destroyed once, its renderer alive (checked).
            unsafe { SDL_DestroyTexture(self.raw) };
        }
    }
}

/// The modifier keys held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// The Dear ImGui key for an SDL key, when it uses it.
fn key_of(code: SDL_Keycode) -> Option<Key> {
    Some(match code {
        SDLK_TAB => Key::Tab,
        SDLK_LEFT => Key::LeftArrow,
        SDLK_RIGHT => Key::RightArrow,
        SDLK_UP => Key::UpArrow,
        SDLK_DOWN => Key::DownArrow,
        SDLK_PAGEUP => Key::PageUp,
        SDLK_PAGEDOWN => Key::PageDown,
        SDLK_HOME => Key::Home,
        SDLK_END => Key::End,
        SDLK_INSERT => Key::Insert,
        SDLK_DELETE => Key::Delete,
        SDLK_BACKSPACE => Key::Backspace,
        SDLK_SPACE => Key::Space,
        SDLK_RETURN => Key::Enter,
        SDLK_KP_ENTER => Key::KeypadEnter,
        SDLK_ESCAPE => Key::Escape,
        // Every letter and digit: the editors' shortcuts (G grab, Ctrl+J merge, H hide, ...) and
        // the fly camera's keys.
        SDLK_A => Key::A,
        SDLK_B => Key::B,
        SDLK_C => Key::C,
        SDLK_D => Key::D,
        SDLK_E => Key::E,
        SDLK_F => Key::F,
        SDLK_G => Key::G,
        SDLK_H => Key::H,
        SDLK_I => Key::I,
        SDLK_J => Key::J,
        SDLK_K => Key::K,
        SDLK_L => Key::L,
        SDLK_M => Key::M,
        SDLK_N => Key::N,
        SDLK_O => Key::O,
        SDLK_P => Key::P,
        SDLK_Q => Key::Q,
        SDLK_R => Key::R,
        SDLK_S => Key::S,
        SDLK_T => Key::T,
        SDLK_U => Key::U,
        SDLK_V => Key::V,
        SDLK_W => Key::W,
        SDLK_X => Key::X,
        SDLK_Y => Key::Y,
        SDLK_Z => Key::Z,
        SDLK_0 => Key::Key0,
        SDLK_1 => Key::Key1,
        SDLK_2 => Key::Key2,
        SDLK_3 => Key::Key3,
        SDLK_4 => Key::Key4,
        SDLK_5 => Key::Key5,
        SDLK_6 => Key::Key6,
        SDLK_7 => Key::Key7,
        SDLK_8 => Key::Key8,
        SDLK_9 => Key::Key9,
        SDLK_LSHIFT => Key::LeftShift,
        SDLK_RSHIFT => Key::RightShift,
        SDLK_MINUS => Key::Minus,
        SDLK_EQUALS => Key::Equal,
        SDLK_PLUS | SDLK_KP_PLUS => Key::KeypadAdd,
        SDLK_KP_MINUS => Key::KeypadSubtract,
        _ => return None,
    })
}

/// What Dear ImGui takes from one of SDL's events.
pub enum UiEvent {
    MouseMotion {
        x: f32,
        y: f32,
    },
    /// A mouse button's number (1 left, 2 middle, 3 right) and whether it went down.
    MouseButton {
        button: i32,
        down: bool,
    },
    MouseWheel {
        x: f32,
        y: f32,
    },
    /// Typed text (none when SDL gave a null one).
    Text(Option<String>),
    /// A key going down or up, with the modifiers held, and the key when Dear ImGui has a use
    /// for it.
    Key {
        down: bool,
        modifiers: KeyModifiers,
        key: Option<Key>,
    },
    /// Anything else.
    Other,
}

/// SDL's `event` as Dear ImGui's kinds.
pub fn decode_event(event: &PolledEvent) -> UiEvent {
    let event = event.as_sdl();
    // SAFETY: `type` says which member of the event SDL filled.
    unsafe {
        match SDL_EventType(event.r#type) {
            SDL_EVENT_MOUSE_MOTION => UiEvent::MouseMotion {
                x: event.motion.x,
                y: event.motion.y,
            },
            kind @ (SDL_EVENT_MOUSE_BUTTON_DOWN | SDL_EVENT_MOUSE_BUTTON_UP) => {
                UiEvent::MouseButton {
                    button: i32::from(event.button.button),
                    down: kind == SDL_EVENT_MOUSE_BUTTON_DOWN,
                }
            }
            SDL_EVENT_MOUSE_WHEEL => UiEvent::MouseWheel {
                x: event.wheel.x,
                y: event.wheel.y,
            },
            SDL_EVENT_TEXT_INPUT => UiEvent::Text(if event.text.text.is_null() {
                None
            } else {
                Some(
                    std::ffi::CStr::from_ptr(event.text.text)
                        .to_string_lossy()
                        .into_owned(),
                )
            }),
            SDL_EVENT_KEY_DOWN | SDL_EVENT_KEY_UP => UiEvent::Key {
                down: event.key.down,
                modifiers: KeyModifiers {
                    ctrl: event.key.r#mod.0 & SDL_KMOD_CTRL.0 != 0,
                    shift: event.key.r#mod.0 & SDL_KMOD_SHIFT.0 != 0,
                    alt: event.key.r#mod.0 & SDL_KMOD_ALT.0 != 0,
                },
                key: key_of(event.key.key),
            },
            _ => UiEvent::Other,
        }
    }
}
