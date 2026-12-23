//! Big pictures (`render::hires`) on the GL: each texture's own array of one layer at the
//! picture's size, brought up when a worker thread has decoded it, under the memory budget, and
//! what the game paints into the texture as two small textures drawn over it
//! (`rc2k_core::gfx::paint_layer`, as the SDL GPU renderer does).
//!
//! Which texture has a big picture is told to both this thread and the batching thread by the
//! parts' `pictures`, in the same order, so that the batches (a texture with a big picture is
//! its own `ArrayClass`) and the draws agree. Until a big picture is up the game's copy is drawn,
//! from its own array: a batch of such a texture binds both.

use super::*;
use crate::render::hires::{Decoded, Replacement};
use rc2k_core::gfx::paint_layer::{self, PaintKind};
use rc2k_core::gfx::picture_loss;
use std::sync::Arc;

/// The most bytes of big pictures sent to the GL in one part (the first is always sent), so
/// that a stage's pictures come up over a few frames.
const PART_BIG_BYTES: u64 = 48 << 20;

/// A big picture on the GL: its one-layer array.
struct BigArray {
    name: u32,
    /// What it takes with its smaller levels.
    bytes: u64,
    /// Whether the smaller levels are made.
    levelled: bool,
    /// The part it was last drawn in.
    used: u64,
}

/// What the game paints into the texture, over its big picture.
struct PaintTextures {
    colour: u32,
    cover: u32,
    size: (usize, usize),
    tint: bool,
    sent_colour: Vec<u8>,
    sent_cover: Vec<u8>,
}

/// A texture's big picture as this thread knows it.
pub(super) struct BigState {
    replacement: Arc<Replacement>,
    painted: bool,
    up: Option<BigArray>,
    /// Never to be drawn (not decodable, or the budget was full): the game's copy is drawn until
    /// the texture has another picture.
    fallen: bool,
    /// The game's copy as the last upload brought it, when it is painted over.
    copy: Option<Vec<u8>>,
    layer: Option<PaintTextures>,
}

impl BigState {
    /// The array the big picture is read from, when it is up.
    pub(super) fn array(&self) -> Option<u32> {
        self.up.as_ref().map(|up| up.name)
    }

    /// What is painted over the picture: its textures and whether it is a tint, when there is any
    /// to draw.
    pub(super) fn paint(&self) -> Option<(u32, u32, bool)> {
        let layer = self.layer.as_ref()?;
        self.up
            .as_ref()
            .map(|_| (layer.colour, layer.cover, layer.tint))
    }
}

impl Gpu {
    /// A texture's big picture changed (`Part::pictures`).
    pub(super) fn note_picture(&mut self, picture: &super::super::gl_batching::Picture) {
        let Some(big) = &picture.big else {
            if let Some(old) = self.bigs.remove(&picture.texture) {
                self.release_big(old);
            }
            return;
        };
        if let Some(state) = self.bigs.get_mut(&picture.texture)
            && state.replacement.serial == big.serial
        {
            state.painted = picture.painted;
            return;
        }
        if let Some(old) = self.bigs.remove(&picture.texture) {
            self.release_big(old);
        }
        self.bigs.insert(
            picture.texture,
            BigState {
                replacement: big.clone(),
                painted: picture.painted,
                up: None,
                fallen: false,
                copy: None,
                layer: None,
            },
        );
    }

    /// A big picture's GL objects let go.
    fn release_big(&self, state: BigState) {
        if let Some(up) = &state.up {
            self.gl.delete_texture(up.name);
        }
        if let Some(layer) = &state.layer {
            self.gl.delete_texture(layer.colour);
            self.gl.delete_texture(layer.cover);
        }
        state.replacement.release_decoded();
    }

    /// The textures let go of by address (`Job::Forget`): their big pictures too.
    pub(super) fn forget_bigs(&mut self, gone: &[crate::render::TextureId]) {
        for id in gone {
            if let Some(old) = self.bigs.remove(id) {
                self.release_big(old);
            }
        }
    }

    /// The part's textures that have a big picture not up yet brought up if they can be (decoded,
    /// and room in the budget); each noted drawn in this part.
    pub(super) fn bring_bigs_up(&mut self, batches: &Batches) {
        self.flushes += 1;
        // Every big picture of this part is noted as drawn before any other is brought up: room
        // made for one must never take a picture that a later texture of the same part draws.
        for (note, class) in batches.textures.iter().zip(&batches.texture_classes) {
            if matches!(class, crate::render::batches::ArrayClass::Big { .. })
                && let Some(up) = self
                    .bigs
                    .get_mut(&note.pixels)
                    .and_then(|state| state.up.as_mut())
            {
                up.used = self.flushes;
            }
        }
        let mut sent = 0u64;
        for (note, class) in batches.textures.iter().zip(&batches.texture_classes) {
            if !matches!(class, crate::render::batches::ArrayClass::Big { .. }) {
                continue;
            }
            let Some(state) = self.bigs.get_mut(&note.pixels) else {
                continue;
            };
            if state.up.is_some() || state.fallen {
                continue;
            }
            self.bring_up(note, &mut sent);
        }
    }

    /// The big picture of the texture `note` names decoded and sent to an array of its own.
    fn bring_up(&mut self, note: &TextureNote, sent: &mut u64) {
        let Some(state) = self.bigs.get(&note.pixels) else {
            return;
        };
        let big = state.replacement.clone();
        let cost = big.gpu_bytes();
        let fell = |gpu: &mut Self, why: &str| {
            log(&format!(
                "render: the replacement picture of texture {:#x}.{} is not drawn: {why}",
                note.pixels.surface, note.pixels.serial
            ));
            big.report_lost(&picture_loss::failure(big.width, big.height, why));
            big.release_decoded();
            if let Some(state) = gpu.bigs.get_mut(&note.pixels) {
                state.fallen = true;
            }
        };
        let bytes = match big.decoded() {
            Decoded::NotYet => return,
            Decoded::Ready(bytes) => bytes,
            Decoded::Failed(why) => return fell(self, &why),
        };
        if *sent != 0 && *sent + cost > PART_BIG_BYTES {
            return;
        }
        if !self.make_room_for_big(cost, note.pixels) {
            return fell(self, "the memory the game may use for big pictures is full");
        }
        let gl = &self.gl;
        let most = gl.max_texture_size();
        if picture_loss::exceeds_card(big.width, big.height, most) {
            return fell(self, &picture_loss::card_cause(most));
        }
        let (width, height) = (big.width as i32, big.height as i32);
        let name = gl.gen_texture();
        gl.bind_texture(TEXTURE_2D_ARRAY, name);
        gl.tex_image_3d_empty(0x8058, width, height, 1);
        gl.tex_sub_image_layer(0, width, height, &bytes);
        let levelled = self.mip_levels;
        Self::make_big_levels(gl, levelled, big.width as usize, big.height as usize);
        big.release_decoded();
        *sent += cost;
        let counters = &crate::render::COUNTERS;
        counters
            .uploads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        counters
            .upload_bytes
            .fetch_add(cost, std::sync::atomic::Ordering::Relaxed);
        if let Some(state) = self.bigs.get_mut(&note.pixels) {
            state.up = Some(BigArray {
                name,
                bytes: cost,
                levelled,
                used: self.flushes,
            });
        }
        // What the game painted before it came up is drawn over it.
        self.refresh_paint(note);
    }

    /// The bound big array's levels: its smaller ones made when `levelled`, else only the first
    /// read.
    fn make_big_levels(gl: &Gles, levelled: bool, width: usize, height: usize) {
        let count = if levelled {
            texture_levels::level_count(width, height) as i32
        } else {
            1
        };
        gl.tex_parameter(TEXTURE_2D_ARRAY, 0x813D, count - 1);
        if levelled {
            gl.generate_mipmap_array();
        }
    }

    /// Every big array given its smaller levels, the first time a batch asks for mipmapping.
    pub(super) fn level_bigs(&mut self) {
        for state in self.bigs.values_mut() {
            let Some(up) = &mut state.up else { continue };
            if up.levelled {
                continue;
            }
            self.gl.bind_texture(TEXTURE_2D_ARRAY, up.name);
            Self::make_big_levels(
                &self.gl,
                true,
                state.replacement.width as usize,
                state.replacement.height as usize,
            );
            up.levelled = true;
        }
    }

    /// Room in the budget for `cost` more bytes of big pictures: the ones not drawn in this part
    /// are let go, the least recently drawn first (the game's copy is drawn from then on).
    fn make_room_for_big(&mut self, cost: u64, keep: crate::render::TextureId) -> bool {
        let budget = crate::render::hires::budget_bytes();
        let mut total: u64 = self
            .bigs
            .values()
            .filter_map(|s| s.up.as_ref())
            .map(|up| up.bytes)
            .sum();
        if total + cost <= budget {
            return true;
        }
        let mut idle: Vec<(u64, crate::render::TextureId)> = self
            .bigs
            .iter()
            .filter_map(|(id, s)| {
                s.up.as_ref()
                    .filter(|up| up.used != self.flushes && *id != keep)
                    .map(|up| (up.used, *id))
            })
            .collect();
        idle.sort_unstable();
        for (_, id) in idle {
            if total + cost <= budget {
                break;
            }
            if let Some(state) = self.bigs.get_mut(&id)
                && let Some(up) = state.up.take()
            {
                total -= up.bytes;
                self.gl.delete_texture(up.name);
                state.fallen = true;
            }
        }
        total + cost <= budget
    }

    /// The game's copy of texture `note` brought up with `bytes`: kept when it is painted over a
    /// big picture, and the layer made from it.
    pub(super) fn copy_brought_up(&mut self, note: &TextureNote, bytes: &[u8]) {
        let Some(state) = self.bigs.get_mut(&note.pixels) else {
            return;
        };
        if !state.painted {
            state.copy = None;
            return;
        }
        state.copy = Some(bytes[..(note.width * note.height * 4).min(bytes.len())].to_vec());
        self.refresh_paint(note);
    }

    /// What the game painted into texture `note`, made into the layer drawn over its big picture:
    /// the texels the game's copy now has that its clean picture does not, sent whole (only the
    /// rows that changed are).
    fn refresh_paint(&mut self, note: &TextureNote) {
        let Some(state) = self.bigs.get(&note.pixels) else {
            return;
        };
        if state.up.is_none() || !state.painted {
            return;
        }
        let (Some(copy), Some(baseline)) = (state.copy.as_ref(), state.replacement.baseline())
        else {
            return;
        };
        if baseline.len() != note.len {
            static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log(&format!(
                    "render: texture {:#x}.{}'s pixels are not the size of the copy it was loaded \
                     as: what the game paints into it is not drawn over its big picture",
                    note.pixels.surface, note.pixels.serial
                ));
            }
            return;
        }
        let kind = state.replacement.paint_kind();
        let now = paint_layer::layer(copy, &crate::render::pixels_as_bgra(&baseline, note), kind);
        let cover: Vec<u8> = now.cover.iter().flat_map(|&c| [c; 4]).collect();
        let size = (note.width, note.height);
        let tint = kind == PaintKind::Speckled;
        let gl = &self.gl;
        let Some(state) = self.bigs.get_mut(&note.pixels) else {
            return;
        };
        if state.layer.as_ref().is_some_and(|layer| layer.size != size)
            && let Some(old) = state.layer.take()
        {
            gl.delete_texture(old.colour);
            gl.delete_texture(old.cover);
        }
        if state.layer.is_none() {
            if now.is_empty() {
                return;
            }
            let make = || {
                let name = gl.gen_texture();
                gl.bind_texture(TEXTURE_2D, name);
                gl.tex_image_2d(0x8058, size.0 as i32, size.1 as i32, None);
                name
            };
            let (colour, cover) = (make(), make());
            state.layer = Some(PaintTextures {
                colour,
                cover,
                size,
                tint,
                sent_colour: Vec::new(),
                sent_cover: Vec::new(),
            });
        }
        let Some(layer) = state.layer.as_mut() else {
            return;
        };
        layer.tint = tint;
        let row = size.0 * 4;
        let changed = [
            paint_layer::changed_rows(&layer.sent_colour, &now.colour, row),
            paint_layer::changed_rows(&layer.sent_cover, &cover, row),
        ];
        let Some((first, last)) = changed
            .into_iter()
            .flatten()
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        else {
            return;
        };
        let rows = (last + 1 - first) as i32;
        for (texture, bytes) in [(layer.colour, &now.colour), (layer.cover, &cover)] {
            gl.bind_texture(TEXTURE_2D, texture);
            gl.tex_sub_image_2d(
                (0, first as i32),
                (size.0 as i32, rows),
                &bytes[first * row..(last + 1) * row],
            );
        }
        layer.sent_colour = now.colour;
        layer.sent_cover = cover;
    }
}
