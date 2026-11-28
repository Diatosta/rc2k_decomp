//! The plan of one flush, made once for both GPU backends from what the game's thread knows:
//! the textures to bring up, the canvas's written runs, the 2D quads, the menu's background
//! and the 3D's scale. The Vulkan backend draws it inline; the GL's game side sends it down
//! its channel (`gl_batching::Part`).

use super::background::{self, Picture};
use super::textures::{Held, TextureStore};
use super::{TextureId, TextureNote};
use crate::gfx::draw2d::quads::{self, Taken};

/// What a frame draws of the noted background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Underlay {
    /// No background was noted.
    None,
    /// The background texture holds it already: drawn under the canvas.
    Held,
    /// The background texture is drawn under the canvas, with this picture sent first.
    Upload(Picture),
}

impl Underlay {
    /// Whether the background texture is drawn under the canvas.
    pub fn drawn(&self) -> bool {
        *self != Self::None
    }
}

/// What a flush is made from, beyond the memory the game's thread reads itself.
pub(super) struct FlushRequest<'a> {
    /// The screen's size, in pixels.
    pub size: (u32, u32),
    /// The textures the flush's fans read, in the order they are first read.
    pub textures: &'a [TextureNote],
    /// The canvas's rows noted as written, one flag a row.
    pub rows: &'a [bool],
    /// Whether the background's picture is wanted even when the GPU holds it (the check).
    pub keep_background: bool,
}

/// One flush's inputs, gathered.
pub(super) struct FlushPlan<T> {
    /// The textures the game has let go of, which the backend lets go of.
    pub gone: Vec<(TextureId, Held<T>)>,
    /// The textures to bring up, each with its whole picture (`texture_as_bgra`).
    pub uploads: Vec<(TextureNote, Vec<u8>)>,
    /// The runs of canvas rows that hold written pixels, first and last row.
    pub runs: super::canvas_rows::Runs,
    /// The 2D's quads noted since the last flush, fitted to the screen.
    pub quads: Taken,
    pub underlay: Underlay,
    /// The background's picture, when `keep_background` asked for it and one was noted.
    #[cfg_attr(
        handheld,
        allow(
            dead_code,
            reason = "only the Vulkan backend's check keeps the picture"
        )
    )]
    pub background_picture: Option<Picture>,
    /// The percent of the screen's size the 3D is drawn at.
    pub scale: u32,
    /// The percent a menu's 3D is drawn at when that is above the frame's size.
    pub menu_high: Option<u32>,
}

/// What a backend keeps between flushes for the plan: the textures it holds (`T` its own
/// handle on each) and what its background texture holds.
pub(super) struct Flusher<T> {
    pub textures: TextureStore<T>,
    background_held: Option<background::Held>,
}

impl<T> Default for Flusher<T> {
    fn default() -> Self {
        Flusher {
            textures: TextureStore::default(),
            background_held: None,
        }
    }
}

impl<T> Flusher<T> {
    /// The background texture is made again (its size changed): it holds nothing.
    pub fn forget_background(&mut self) {
        self.background_held = None;
    }

    /// The flush `request` describes: the game's texture changes taken in, the textures and the
    /// background the backend lacks, the canvas's runs, the quads, the scale. The runs are not
    /// yet marked unwritten on the canvas. Fails when the background's picture is smaller than
    /// the screen.
    pub fn plan(&mut self, request: &FlushRequest) -> Result<FlushPlan<T>, String> {
        let gone = self.textures.take_changes();
        let uploads = self.textures.bring_up_list(request.textures);
        let quads = quads::take().fitted_to(request.size);
        let bytes = request.size.0 as usize * request.size.1 as usize * 4;
        let brought =
            background::bring_up_noted(&mut self.background_held, bytes, request.keep_background)?;
        let (underlay, background_picture) = match brought {
            None => (Underlay::None, None),
            Some(brought) => {
                let kept = brought.picture.clone().filter(|_| request.keep_background);
                let underlay = match brought.picture.filter(|_| brought.uploaded) {
                    Some(picture) => Underlay::Upload(picture),
                    None => Underlay::Held,
                };
                (underlay, kept)
            }
        };
        Ok(FlushPlan {
            gone,
            uploads,
            runs: super::canvas_rows::written_runs(request.rows),
            quads,
            underlay,
            background_picture,
            scale: super::flush_scale(),
            menu_high: super::menu_high_percent(),
        })
    }
}
