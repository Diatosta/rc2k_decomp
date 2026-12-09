//! A frame's draw: the canvas and the batches over the target, and the frame's end.

use super::*;
use crate::render::hires::{Decoded, Replacement};
use rc2k_core::gfx::paint_layer::{self, PaintKind};
use rc2k_core::gfx::picture_loss;
use std::sync::Arc;

/// The most replacement pictures a flush sends (in bytes on the GPU), the first of a flush always
/// excepted: a stage's many large pictures come up over several frames instead of one long one.
const FLUSH_BIG_BYTES: u64 = 48 << 20;

/// The lists one flush fills, kept in the `Gpu` and cleared (not made again) for the next.
#[derive(Default)]
pub(super) struct FlushScratch {
    /// Each batch's pipeline: for the plain passes, or when the flush's 3D is multisampled, for
    /// those.
    pipelines: Vec<Pipeline>,
    /// Each texture sent, with where its bytes lie in the transfer buffer.
    placed: Vec<(TextureNote, u32)>,
}

/// What one flush works on: planned first, then sent in the passes below.
pub(super) struct Flush {
    cuts: Cuts,
    two_d: super::quads::Prepared,
    /// The textures to send with their bytes (and smaller levels).
    uploads: Vec<(TextureNote, Vec<u8>)>,
    /// The background texture under the canvas.
    underlay: Underlay,
    stride: usize,
    /// The runs of canvas rows that hold written pixels, first and last row.
    runs: crate::render::canvas_rows::Runs,
    batches: Batches,
    vertex_bytes: u32,
    /// How the 3D is drawn: whole, at a share of the screen's size, or a menu's larger.
    frame: ScaledFrame,
    /// The samples a pixel of this flush's 3D has: 1 (the plain passes) or the chosen number.
    samples: u32,
}

impl Flush {
    /// Whether the 3D is drawn in the colour target's own pass, and not through other targets.
    fn draws_in_target_pass(&self) -> bool {
        self.frame == ScaledFrame::Whole && self.samples == 1
    }
}

impl Gpu {
    /// Draws the commands and the canvas's written rows into the colour target.
    pub fn draw(
        &mut self,
        canvas: &mut [u8],
        rows: Option<Vec<bool>>,
        commands: &CommandList,
    ) -> Result<(), String> {
        let mut flush = self.plan_flush(canvas, rows, commands)?;
        let mut scratch = std::mem::take(&mut self.scratch);
        let drawn = self.send_and_draw(&mut flush, canvas, &mut scratch);
        self.scratch = scratch;
        drawn?;
        crate::render::canvas_rows::mark_runs_unwritten(canvas, &flush.runs, flush.stride);
        // The batches' vectors, grown to a frame's fans, are the next flush's.
        crate::render::batches::give_back_batches(flush.batches);
        Ok(())
    }

    /// The flush's textures staged, its buffers filled and its passes submitted.
    fn send_and_draw(
        &mut self,
        flush: &mut Flush,
        canvas: &[u8],
        scratch: &mut FlushScratch,
    ) -> Result<(), String> {
        self.stage_textures(flush)?;
        self.fill_transfers(flush, canvas, scratch)?;
        // Every handle is ours and alive; the offsets are within the buffers (the sums above);
        // the command buffer is submitted before the end of this function.
        let buffer = self.device.acquire_command_buffer()?;
        self.copy_pass(&buffer, flush, &scratch.placed);
        self.render_passes(&buffer, flush, &scratch.pipelines);
        buffer.submit()
    }

    /// The flush's inputs gathered and the targets it needs made.
    fn plan_flush(
        &mut self,
        canvas: &[u8],
        rows: Option<Vec<bool>>,
        commands: &CommandList,
    ) -> Result<Flush, String> {
        let cuts = crate::render::dev::gpu_cut::live();
        self.note_cuts(cuts);
        self.apply_sampling_choices()?;
        self.ensure_check()?;
        let stride = self.width as usize * 4;
        let rows = rows
            .unwrap_or_else(|| crate::render::canvas_rows::rows_holding_written(canvas, stride));
        crate::render::dev::seethru::note_list(commands, self.width, self.height);
        let mut batches = Batches::of(commands, self.width, self.height, None);
        let vertex_bytes = batches.vertices.len() as u32 * VERTEX_BYTES;
        if !self.mip_levels && batches.batches.iter().any(|b| b.mips) {
            // The textures made so far have a level; they are made again, with the rest, as
            // they are drawn.
            self.mip_levels = true;
            for old in self.flusher.textures.drain() {
                old.gpu.release(self.device);
            }
        }
        let plan = self.flusher.plan(&FlushRequest {
            size: (self.width, self.height),
            textures: &batches.textures,
            rows: &rows,
            keep_background: check::wanted(),
        })?;
        let FlushPlan {
            gone,
            uploads,
            runs,
            quads,
            underlay,
            background_picture,
            scale: percent,
            menu_high,
        } = plan;
        self.release_gone(gone);
        let two_d = self.prepare_2d(quads)?;
        if let Underlay::Upload(picture) = &underlay {
            self.device
                .fill_transfer(self.background_transfer, 0, picture.rows(), true)?;
            crate::render::COUNTERS.background_upload_bytes.fetch_add(
                picture.rows().len() as u64,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        self.check_note_canvas(
            canvas,
            &rows,
            stride,
            background_picture.as_ref().map(Picture::rows),
        )?;
        // The 3D of a race at a share of the screen's size drawn into the small targets, a menu's
        // at the window's size into the larger ones (the debug cuts and the check draw it whole).
        let screen = FrameSize::new(self.width, self.height);
        let sharp = crate::render::sampling::sharp_scaling();
        let frame = ScaledFrame::plan(&scaled_frame::Request {
            screen,
            share: percent,
            menu_high: menu_high.filter(|_| !crate::gfx::draw2d::quad_check::only_2d()),
            through_targets: !batches.batches.is_empty()
                && !cuts.scene
                && !cuts.half
                && self.check.is_none(),
            sharp,
        });
        match frame {
            ScaledFrame::Whole => {}
            ScaledFrame::Small(small) => {
                self.ensure_small(small)?;
                if small.sharp {
                    self.sharp_pipeline()?;
                }
            }
            ScaledFrame::High(high) => self.ensure_menu_high(high)?,
        }
        // Multisampling (the debug cuts and the check draw it whole, as the plain passes).
        let samples = if self.samples > 1
            && !batches.batches.is_empty()
            && !cuts.scene
            && !cuts.half
            && self.check.is_none()
            && !crate::gfx::draw2d::quad_check::only_2d()
        {
            self.samples
        } else {
            1
        };
        if samples > 1 {
            for (slot, size) in frame.multisampled(screen) {
                self.ensure_multisampled(slot, size)?;
            }
        }
        cuts.apply(&mut batches);
        Ok(Flush {
            cuts,
            two_d,
            uploads,
            underlay,
            stride,
            runs,
            batches,
            vertex_bytes,
            frame,
            samples,
        })
    }

    /// The smaller levels of the textures to send put after their pictures when textures are
    /// made with levels, and the room for the bytes; a texture of another size is made. The
    /// textures with a replacement picture are dealt with first (`stage_big_pictures`).
    fn stage_textures(&mut self, flush: &mut Flush) -> Result<(), String> {
        self.stage_big_pictures(flush);
        if self.mip_levels {
            for (note, bytes) in &mut flush.uploads {
                // The smaller levels follow the full picture, largest first.
                let whole = bytes.len();
                for level in texture_levels::lower_levels(&bytes[..whole], note.width, note.height)
                {
                    bytes.extend_from_slice(&level.pixels);
                }
            }
        }
        let upload_bytes: usize = flush.uploads.iter().map(|(_, b)| b.len()).sum();
        self.ensure_room(
            flush.vertex_bytes.max(1),
            (flush.vertex_bytes as usize + upload_bytes).max(1) as u32,
        )?;
        for (note, _) in &flush.uploads {
            let size = (note.width, note.height);
            // A texture that holds a big picture does not hold the game's copy.
            let fits = self
                .flusher
                .textures
                .get(&note.pixels)
                .is_some_and(|held| held.size == size && held.gpu.big.is_none());
            if !fits {
                let texture = self.make_picture_texture(note.width as u32, note.height as u32)?;
                let levels = if self.mip_levels {
                    texture_levels::level_count(note.width, note.height) as u32
                } else {
                    1
                };
                let made = CachedTexture::of_copy(texture, levels, false, self.flushes);
                if let Some(old) = self
                    .flusher
                    .textures
                    .insert(note.pixels, Held::fresh(size, made))
                {
                    old.gpu.release(self.device);
                }
            }
        }
        Ok(())
    }

    /// The batches' textures that have a replacement picture (`render::hires`) wanted, or hold
    /// one that is not wanted now, dealt with before the game's copies are sent: a texture holding
    /// the picture wanted is current whatever was written to the game's copy since (what was
    /// painted into the copy is drawn over it), so its upload is taken out of `flush.uploads`; one
    /// whose picture is not up yet is brought up if it can be; one that holds a picture and is to
    /// draw the game's copy is given an upload of it.
    fn stage_big_pictures(&mut self, flush: &mut Flush) {
        self.flushes += 1;
        // Every texture of this flush is noted as drawn before any picture is brought up: room
        // made for one picture must never take a picture a later batch of the same flush draws.
        for note in &flush.batches.textures {
            if let Some(held) = self.flusher.textures.get_mut(&note.pixels) {
                held.gpu.used = self.flushes;
            }
        }
        let mut big_sent = 0u64;
        for note in &flush.batches.textures {
            let wanted = if crate::render::hires::wanted() {
                crate::render::hires::of(note.pixels)
                    .filter(|big| self.fallen.get(&note.pixels) != Some(&big.serial))
            } else {
                None
            };
            let held_big = self
                .flusher
                .textures
                .get(&note.pixels)
                .map(|held| held.gpu.big);
            let upload_at = |uploads: &[(TextureNote, Vec<u8>)]| {
                uploads.iter().position(|(n, _)| n.pixels == note.pixels)
            };
            if let Some(wanted) = &wanted {
                if held_big == Some(Some(wanted.serial)) {
                    if let Some(at) = upload_at(&flush.uploads) {
                        let (_, copy) = flush.uploads.remove(at);
                        self.refresh_paint(note, wanted, &copy);
                    }
                    continue;
                }
                if self.bring_up_big(note, wanted, &mut big_sent) {
                    let copy = match upload_at(&flush.uploads) {
                        Some(at) => flush.uploads.remove(at).1,
                        None => crate::render::texture_as_bgra(note),
                    };
                    self.refresh_paint(note, wanted, &copy);
                    continue;
                }
            }
            // The game's copy is drawn: a texture holding a picture is made again from it.
            if held_big.flatten().is_some() && upload_at(&flush.uploads).is_none() {
                flush
                    .uploads
                    .push((*note, crate::render::texture_as_bgra(note)));
            }
        }
    }

    /// The replacement picture `big` of the texture `note` names, decoded (by a worker thread) and
    /// sent to a texture of its own size, with its smaller levels made on the GPU. False (the game's
    /// copy is drawn) when the picture is not decoded yet or this flush has sent as much as it may
    /// already (`big_sent`; the picture is tried again in a later flush), or when the picture
    /// cannot be had for good: it does not decode, it does not fit the memory budget after the
    /// pictures not drawn lately are let go, or the GPU refuses it.
    fn bring_up_big(
        &mut self,
        note: &TextureNote,
        big: &Arc<Replacement>,
        big_sent: &mut u64,
    ) -> bool {
        let cost = if self.mip_levels {
            big.gpu_bytes()
        } else {
            u64::from(big.width) * u64::from(big.height) * 4
        };
        let fell = |gpu: &mut Self, why: &str| {
            log(&format!(
                "render: the replacement picture of texture {:#x}.{} is not drawn: {why}",
                note.pixels.surface, note.pixels.serial
            ));
            big.report_lost(&picture_loss::failure(big.width, big.height, why));
            gpu.fallen.insert(note.pixels, big.serial);
            big.release_decoded();
            false
        };
        // Decoded on a worker thread: the game's copy is drawn until it is ready.
        let bytes = match big.decoded() {
            Decoded::NotYet => return false,
            Decoded::Ready(bytes) => bytes,
            Decoded::Failed(why) => return fell(self, &why),
        };
        if *big_sent != 0 && *big_sent + cost > FLUSH_BIG_BYTES {
            return false;
        }
        if !self.make_room_for(cost, note.pixels) {
            return fell(self, "the memory the game may use for big pictures is full");
        }
        let sent = self.send_big(&bytes, big.width, big.height);
        big.release_decoded();
        let texture = match sent {
            Ok(texture) => texture,
            Err(why) => {
                return fell(
                    self,
                    &format!("the graphics card refused the texture ({why})"),
                );
            }
        };
        *big_sent += cost;
        let levels = if self.mip_levels {
            texture_levels::level_count(big.width as usize, big.height as usize) as u32
        } else {
            1
        };
        let mut cached = CachedTexture::of_copy(texture, levels, false, self.flushes);
        cached.big = Some(big.serial);
        cached.big_bytes = cost;
        let held = Held::fresh((note.width, note.height), cached);
        if let Some(old) = self.flusher.textures.insert(note.pixels, held) {
            old.gpu.release(self.device);
        }
        let counters = &crate::render::COUNTERS;
        counters
            .uploads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        counters
            .upload_bytes
            .fetch_add(cost, std::sync::atomic::Ordering::Relaxed);
        true
    }

    /// Room in the budget for `cost` more bytes of replacement pictures: the ones not drawn in
    /// this flush are let go, the least recently drawn first (they are drawn from the game's
    /// copy from then on). False when that would not make room.
    fn make_room_for(&mut self, cost: u64, keep: crate::render::TextureId) -> bool {
        let budget = crate::render::hires::budget_bytes();
        let mut total: u64 = self
            .flusher
            .textures
            .iter()
            .map(|(_, held)| held.gpu.big_bytes)
            .sum();
        if total + cost <= budget {
            return true;
        }
        let mut idle: Vec<(u64, crate::render::TextureId)> = self
            .flusher
            .textures
            .iter()
            .filter(|(id, held)| {
                held.gpu.big.is_some() && held.gpu.used != self.flushes && **id != keep
            })
            .map(|(id, held)| (held.gpu.used, *id))
            .collect();
        idle.sort_unstable();
        for (_, id) in idle {
            if total + cost <= budget {
                break;
            }
            if let Some(gone) = self.flusher.textures.remove(&id) {
                total -= gone.gpu.big_bytes;
                let serial = gone.gpu.big;
                gone.gpu.release(self.device);
                if let Some(serial) = serial {
                    self.fallen.insert(id, serial);
                }
            }
        }
        total + cost <= budget
    }

    /// A texture of `width` x `height` holding `bytes` (0xAARRGGBB), sent in a command buffer of
    /// its own with a transfer buffer made for it and let go after, and its smaller levels made
    /// on the GPU.
    fn send_big(&self, bytes: &[u8], width: u32, height: u32) -> Result<Texture, String> {
        let levels = if self.mip_levels {
            texture_levels::level_count(width as usize, height as usize) as u32
        } else {
            1
        };
        let texture = self.device.create_texture_levels(
            COLOUR_FORMAT,
            width,
            height,
            // Both usages: the smaller levels are made by drawing into them.
            TextureUsage::SAMPLER | TextureUsage::COLOUR_TARGET,
            levels,
        )?;
        let sent = (|| {
            let transfer = self.make_transfer(TransferUsage::Upload, bytes.len() as u32)?;
            let filled = self.fill_transfer(transfer, 0, bytes);
            let submitted = filled.and_then(|()| {
                // The command buffer is submitted at once; the transfer buffer is let go after.
                let commands = self.device.acquire_command_buffer()?;
                let copy = commands.begin_copy_pass();
                copy.upload_texture(transfer, 0, texture, width, height);
                copy.end();
                if levels > 1 {
                    commands.generate_mipmaps(texture);
                }
                commands.submit()
            });
            self.device.release_transfer(transfer);
            submitted
        })();
        match sent {
            Ok(()) => Ok(texture),
            Err(why) => {
                self.device.release_texture(texture);
                Err(why)
            }
        }
    }

    /// What the game has painted into the texture `note` names, whose big picture `big` is drawn
    /// and whose game's copy is now `copy` (0xAARRGGBB), made into the layer drawn over it: only
    /// the rows that changed since the last time are sent. The layer is what differs between the
    /// copy now and the copy as it was loaded (`render::hires`); a texture the game never wrote
    /// into has none.
    fn refresh_paint(&mut self, note: &TextureNote, big: &Arc<Replacement>, copy: &[u8]) {
        let Some(baseline) = big.baseline() else {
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
        let kind = big.paint_kind();
        let now = paint_layer::layer(copy, &crate::render::pixels_as_bgra(&baseline, note), kind);
        let cover: Vec<u8> = now.cover.iter().flat_map(|&c| [c; 4]).collect();
        let (width, height) = (note.width, note.height);
        let tint = kind == PaintKind::Speckled;
        let Some(held) = self.flusher.textures.get_mut(&note.pixels) else {
            return;
        };
        let fits = held
            .gpu
            .layer
            .as_ref()
            .is_some_and(|layer| (layer.width, layer.height) == (width, height));
        if !fits && now.is_empty() {
            return;
        }
        if !fits && let Some(old) = held.gpu.layer.take() {
            self.device.release_texture(old.colour);
            self.device.release_texture(old.cover);
        }
        if held.gpu.layer.is_none() {
            match self.make_paint_textures(note, tint) {
                Ok(layer) => {
                    if let Some(held) = self.flusher.textures.get_mut(&note.pixels) {
                        held.gpu.layer = Some(layer);
                    }
                }
                Err(why) => {
                    log(&format!(
                        "render: what the game paints into texture {:#x}.{} is not drawn over its \
                         big picture: {why}",
                        note.pixels.surface, note.pixels.serial
                    ));
                    return;
                }
            }
        }
        let Some(layer) = self
            .flusher
            .textures
            .get_mut(&note.pixels)
            .and_then(|held| held.gpu.layer.as_mut())
        else {
            return;
        };
        layer.tint = tint;
        let row = width * 4;
        let rows = [
            paint_layer::changed_rows(&layer.sent_colour, &now.colour, row),
            paint_layer::changed_rows(&layer.sent_cover, &cover, row),
        ];
        let Some((first, last)) = rows
            .into_iter()
            .flatten()
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        else {
            return;
        };
        let (colour_texture, cover_texture) = (layer.colour, layer.cover);
        layer.sent_colour = now.colour;
        layer.sent_cover = cover;
        let part = |bytes: &[u8]| bytes[first * row..(last + 1) * row].to_vec();
        let (colour_rows, cover_rows) = (part(&layer.sent_colour), part(&layer.sent_cover));
        let count = (last + 1 - first) as u32;
        let (first, width) = (first as u32, width as u32);
        let sent = self
            .send_rows(colour_texture, &colour_rows, first, width, count)
            .and_then(|()| self.send_rows(cover_texture, &cover_rows, first, width, count));
        if let Err(why) = sent {
            log(&format!(
                "render: what the game paints into texture {:#x}.{} could not be sent: {why}",
                note.pixels.surface, note.pixels.serial
            ));
        }
    }

    /// The two textures of a paint layer for the texture `note` names, made empty at the game's
    /// copy's size.
    fn make_paint_textures(&self, note: &TextureNote, tint: bool) -> Result<PaintTextures, String> {
        let (width, height) = (note.width, note.height);
        let usage = TextureUsage::SAMPLER;
        let colour = self.make_texture(width as u32, height as u32, usage)?;
        let cover = match self.make_texture(width as u32, height as u32, usage) {
            Ok(cover) => cover,
            Err(why) => {
                self.device.release_texture(colour);
                return Err(why);
            }
        };
        log(&format!(
            "render: what the game paints into texture {:#x}.{} is drawn over its big picture ({})",
            note.pixels.surface,
            note.pixels.serial,
            if tint {
                "a tint, as specks"
            } else {
                "as painted"
            }
        ));
        Ok(PaintTextures {
            colour,
            cover,
            width,
            height,
            tint,
            sent_colour: Vec::new(),
            sent_cover: Vec::new(),
        })
    }

    /// `rows` rows of `bytes` (0xAARRGGBB) into `texture` from row `first`, in a command buffer
    /// of their own, submitted at once.
    fn send_rows(
        &self,
        texture: Texture,
        bytes: &[u8],
        first: u32,
        width: u32,
        rows: u32,
    ) -> Result<(), String> {
        let transfer = self.make_transfer(TransferUsage::Upload, bytes.len() as u32)?;
        let sent = self.fill_transfer(transfer, 0, bytes).and_then(|()| {
            let commands = self.device.acquire_command_buffer()?;
            let copy = commands.begin_copy_pass();
            copy.upload_texture_rows(transfer, 0, texture, first, width, rows);
            copy.end();
            commands.submit()
        });
        self.device.release_transfer(transfer);
        sent
    }

    /// The pipelines the batches need, and the vertices, the textures' bytes and the canvas's
    /// written rows put into the transfer buffers: the pipelines (made first, as making one in
    /// a render pass would keep `self` borrowed) and where each texture's bytes lie, in
    /// `scratch`.
    fn fill_transfers(
        &mut self,
        flush: &Flush,
        canvas: &[u8],
        scratch: &mut FlushScratch,
    ) -> Result<(), String> {
        let FlushScratch {
            pipelines, placed, ..
        } = scratch;
        pipelines.clear();
        for batch in &flush.batches.batches {
            pipelines.push(self.pipeline(batch.pipeline, flush.samples)?);
        }
        let vertex_data: &[u8] = sdl_gpu::words_as_bytes(&flush.batches.vertices);
        self.fill_transfer(self.transfer, 0, vertex_data)?;
        let mut at = vertex_data.len();
        placed.clear();
        for (note, bytes) in &flush.uploads {
            self.fill_transfer(self.transfer, at, bytes)?;
            placed.push((*note, at as u32));
            at += bytes.len();
        }
        let stride = flush.stride;
        let parts: smallvec::SmallVec<[(usize, &[u8]); 4]> = flush
            .runs
            .iter()
            .map(|&(first, last)| (first * stride, &canvas[first * stride..(last + 1) * stride]))
            .collect();
        crate::render::COUNTERS
            .gpu_flushes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if !parts.is_empty() {
            crate::render::COUNTERS
                .canvas_uploads
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.device
                .fill_transfer_parts(self.canvas_transfer, &parts)?;
            let sent: usize = parts.iter().map(|(_, bytes)| bytes.len()).sum();
            crate::render::COUNTERS
                .canvas_upload_bytes
                .fetch_add(sent as u64, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(())
    }

    /// The copy pass: vertices, textures (with their levels), the background, the canvas's
    /// written rows and the 2D's quads go from the transfer buffers to the GPU's.
    fn copy_pass(
        &mut self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &Flush,
        placed: &[(TextureNote, u32)],
    ) {
        let copy = buffer.begin_copy_pass();
        if flush.vertex_bytes > 0 {
            copy.upload_buffer(self.transfer, self.vertices, flush.vertex_bytes);
        }
        for (note, offset) in placed {
            let held = self
                .flusher
                .textures
                .get_mut(&note.pixels)
                .expect("made above");
            let texture = &held.gpu;
            copy.upload_texture(
                self.transfer,
                *offset,
                texture.texture,
                note.width as u32,
                note.height as u32,
            );
            if self.mip_levels {
                let mut at = *offset + (note.width * note.height * 4) as u32;
                for level in 1..texture.levels as usize {
                    let (w, h) = (
                        texture_levels::side_at(note.width, level) as u32,
                        texture_levels::side_at(note.height, level) as u32,
                    );
                    copy.upload_texture_level(
                        self.transfer,
                        at,
                        texture.texture,
                        level as u32,
                        w,
                        h,
                    );
                    at += w * h * 4;
                }
            }
            held.stale = false;
        }
        if matches!(flush.underlay, Underlay::Upload(_)) {
            copy.upload_texture(
                self.background_transfer,
                0,
                self.background,
                self.width,
                self.height,
            );
        }
        for &(first, last) in &flush.runs {
            copy.upload_texture_rows(
                self.canvas_transfer,
                (first * flush.stride) as u32,
                self.canvas,
                first as u32,
                self.width,
                (last + 1 - first) as u32,
            );
        }
        self.copy_2d(&copy, &flush.two_d);
        copy.end();
    }

    /// The render passes: the colour target's own (the overlays and the 3D), the scaled frame's
    /// (a menu's larger 3D, or the small 3D enlarged over the screen), and the check's second
    /// drawing.
    fn render_passes(
        &mut self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &Flush,
        pipelines: &[Pipeline],
    ) {
        let clear_depth = std::mem::replace(&mut self.depth_is_new, false);
        let check_targets = self.check_targets();
        self.target_pass(buffer, flush, pipelines, clear_depth);
        self.scaled_passes(buffer, flush, pipelines);
        if flush.samples > 1 && flush.frame == ScaledFrame::Whole {
            let drawn = (Slot::Screen, self.colour, None, 100);
            self.draw_multisampled(buffer, flush, pipelines, drawn);
        }
        if let Some(targets) = check_targets {
            self.check_second_drawing(buffer, flush, pipelines, targets);
        }
    }

    /// The batches' draws into `pass`, their rectangles scaled with the viewport (the `half`
    /// cut's and the small 3D's) by `percent`.
    pub(super) fn draw_batches(
        &self,
        buffer: &sdl_gpu::CommandBuffer,
        pass: &sdl_gpu::RenderPass,
        flush: &Flush,
        pipelines: &[Pipeline],
        percent: u32,
    ) {
        let cuts = flush.cuts;
        let batches = &flush.batches;
        let [_, _, full_width, full_height] =
            scaled_rectangle([0, 0, self.width as i32, self.height as i32], percent);
        buffer.push_vertex_uniform(0, &[self.width as f32, self.height as f32]);
        pass.bind_vertex_buffer(self.vertices);
        let mut last_pipeline = None;
        let mut last_values = None;
        let mut last_paint = 0;
        let mut last_sampling = None;
        let mut scissored = false;
        for (batch, &pipeline) in batches.batches.iter().zip(pipelines) {
            if last_pipeline != Some(pipeline) {
                pass.bind_pipeline(pipeline);
                last_pipeline = Some(pipeline);
            }
            let held = batch.texture.map(|n| {
                &self
                    .flusher
                    .textures
                    .get(&batches.textures[n as usize].pixels)
                    .expect("a texture a batch reads was made before the passes")
                    .gpu
            });
            let paint = held.and_then(|held| held.layer.as_ref());
            let paint_flags = paint.map_or(0, PaintTextures::shader_flags);
            if last_values != Some(batch.values) || last_paint != paint_flags {
                let mut words = batch.values.to_words();
                words[7] |= cuts.flag_bits() | paint_flags;
                buffer.push_fragment_uniform(0, &words);
                last_values = Some(batch.values);
                last_paint = paint_flags;
            }
            let sampling = (batch.texture, batch.linear, batch.clamp, batch.mips);
            if last_sampling != Some(sampling) {
                let sampler = self.samplers[sampler_number(batch)];
                // The paint's textures are bound whatever the batch, white ones when it has none.
                pass.bind_fragment_samplers3([
                    (held.map_or(self.white, |held| held.texture), sampler),
                    (paint.map_or(self.white, |layer| layer.colour), sampler),
                    (paint.map_or(self.white, |layer| layer.cover), sampler),
                ]);
                last_sampling = Some(sampling);
            }
            if let Some([left, top, right, bottom]) = batch.scissor {
                let [x0, y0, x1, y1] =
                    scaled_rectangle([left, top, right, bottom].map(|n| n as i32), percent);
                pass.set_scissor(x0, y0, x1 - x0, y1 - y0);
                scissored = true;
            } else if scissored {
                pass.set_scissor(0, 0, full_width, full_height);
                scissored = false;
            }
            pass.draw(batch.vertices, batch.first_vertex);
        }
    }

    /// The colour target's own pass: the background and the canvas's written rows, the 2D, then
    /// the 3D unless it goes through other targets.
    fn target_pass(
        &self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &Flush,
        pipelines: &[Pipeline],
        clear_depth: bool,
    ) {
        let cuts = flush.cuts;
        let pass = buffer.begin_render_pass(self.colour, self.depth, clear_depth);
        let shrink = |n: i32| if cuts.half { n / 2 } else { n };
        if cuts.half {
            pass.set_viewport((self.width / 2) as f32, (self.height / 2) as f32);
        }
        if flush.underlay.drawn() && !cuts.two_d {
            self.draw_overlay(&pass, self.background);
        }
        if !cuts.two_d {
            for &(first, last) in &flush.runs {
                pass.set_scissor(
                    0,
                    shrink(first as i32),
                    shrink(self.width as i32),
                    shrink((last + 1 - first) as i32),
                );
                self.draw_overlay(&pass, self.canvas);
            }
            if !flush.runs.is_empty() {
                pass.set_scissor(0, 0, self.width as i32, self.height as i32);
            }
            self.draw_2d(buffer, &pass, &flush.two_d);
        }
        if !cuts.scene && flush.draws_in_target_pass() && !crate::gfx::draw2d::quad_check::only_2d()
        {
            self.draw_batches(
                buffer,
                &pass,
                flush,
                pipelines,
                if cuts.half { 50 } else { 100 },
            );
        }
        pass.end();
    }

    /// The scaled frame's passes, in the order its plan gives: a race's 3D at a share of the
    /// screen's size (the picture so far made smaller or larger, the 3D drawn over it, the
    /// result brought back to the screen's size; the 3D may blend with what the screen held), or
    /// a menu's 3D larger than the frame (over the picture so far enlarged or what an earlier
    /// flush of the frame left, then the same 3D in the frame's own picture, which the 2D after
    /// it is drawn over, and what it then holds kept to tell where that 2D is).
    fn scaled_passes(
        &mut self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &Flush,
        pipelines: &[Pipeline],
    ) {
        let steps = flush.frame.steps(self.frame_high);
        if steps.is_empty() {
            return;
        }
        let full = FrameSize::new(self.width, self.height);
        let frame = flush.frame;
        let drawn = |surface| frame.drawn(surface, full);
        let size = |surface| {
            let FrameSize { width, height } = drawn(surface);
            (width, height)
        };
        let full_size = size(Surface::Screen);
        let mut small = self.small.take();
        let mut high = self.menu_high.take();
        for step in steps {
            match step {
                Step::ScreenInto { into, filter } => {
                    let (to, _) = self.surface_textures(&small, &high, into);
                    buffer.blit(
                        self.colour,
                        full_size,
                        to,
                        size(into),
                        filter == Filter::Linear,
                    );
                }
                Step::Merge { held, into } => {
                    let high = high.as_ref().expect("made in the plan");
                    let inputs = (self.merge, self.colour, self.smooth, self.nearest);
                    Self::merge_into(buffer, inputs, high, high.colour[held], high.colour[into]);
                }
                Step::Draw { target, percent } => {
                    let (colour, depth) = self.surface_textures(&small, &high, target);
                    // The whole screen's own target is drawn into without a viewport.
                    let viewport = (target != Surface::Screen).then(|| size(target));
                    if flush.samples > 1 {
                        let multisampled = (target.slot(), colour, viewport, percent);
                        self.draw_multisampled(buffer, flush, pipelines, multisampled);
                    } else {
                        let clear = match target {
                            Surface::Screen => false,
                            Surface::Small => std::mem::replace(
                                &mut small.as_mut().expect("made in the plan").depth_is_new,
                                false,
                            ),
                            Surface::High(_) => std::mem::replace(
                                &mut high.as_mut().expect("made in the plan").depth_is_new,
                                false,
                            ),
                        };
                        let pass = buffer.begin_render_pass(colour, depth, clear);
                        if let Some((width, height)) = viewport {
                            pass.set_viewport(width as f32, height as f32);
                        }
                        self.draw_batches(buffer, &pass, flush, pipelines, percent);
                        pass.end();
                    }
                }
                Step::ScreenFrom { from, filter } => {
                    let (from_colour, _) = self.surface_textures(&small, &high, from);
                    if filter == Filter::Sharp {
                        self.enlarge_sharp(buffer, from_colour, size(from), full_size);
                    } else {
                        buffer.blit(
                            from_colour,
                            size(from),
                            self.colour,
                            full_size,
                            filter == Filter::Linear,
                        );
                    }
                }
                Step::Keep { into } => {
                    let kept = high.as_ref().expect("made in the plan").kept;
                    buffer.blit(self.colour, full_size, kept, full_size, false);
                    self.frame_high = Some(into);
                }
            }
        }
        self.small = small;
        self.menu_high = high;
    }

    /// The colour and depth textures of `surface`, among the screen's and the plan's targets.
    fn surface_textures(
        &self,
        small: &Option<Small>,
        high: &Option<MenuHigh>,
        surface: Surface,
    ) -> (Texture, Texture) {
        match surface {
            Surface::Screen => (self.colour, self.depth),
            Surface::Small => {
                let small = small.as_ref().expect("made in the plan");
                (small.colour, small.depth)
            }
            Surface::High(n) => {
                let high = high.as_ref().expect("made in the plan");
                (high.colour[n], high.depth)
            }
        }
    }

    /// The check's second drawing of the frame into its own targets.
    fn check_second_drawing(
        &self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &Flush,
        pipelines: &[Pipeline],
        targets: check::Targets,
    ) {
        let same_overlay = |pass: &sdl_gpu::RenderPass| {
            if flush.underlay.drawn() {
                self.draw_overlay(pass, self.background);
            }
            for &(first, last) in &flush.runs {
                let rows = (last + 1 - first) as i32;
                pass.set_scissor(0, first as i32, self.width as i32, rows);
                self.draw_overlay(pass, self.canvas);
            }
            pass.set_scissor(0, 0, self.width as i32, self.height as i32);
            self.draw_2d(buffer, pass, &flush.two_d);
        };
        self.check_pass(buffer, targets, &same_overlay, &|pass| {
            self.draw_batches(buffer, pass, flush, pipelines, 100);
        });
    }

    /// The frame's end: what the canvas has written goes over the target.
    pub fn finish_frame(
        &mut self,
        rows: Option<Vec<bool>>,
        canvas: &mut [u8],
    ) -> Result<(), String> {
        self.draw(canvas, rows, &CommandList::new())?;
        crate::render::dev::seethru::frame_end();
        // The next frame starts with a fresh depth buffer. The game clears the depth only where
        // it needs the clear, and the GPU keeps the depths between frames: what the last frame
        // wrote (the rear-view mirror's, a car's) would otherwise fail the depth test of the
        // next one in patches.
        self.depth_is_new = true;
        if let Some(small) = self.small.as_mut() {
            small.depth_is_new = true;
        }
        if let Some(high) = self.menu_high.as_mut() {
            high.depth_is_new = true;
        }
        self.multisampled.new_frame();
        if let Some(check) = self.check.as_mut() {
            check.depth_is_new = true;
        }
        self.compare_check()
    }
}
