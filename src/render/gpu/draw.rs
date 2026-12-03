//! A frame's draw: the canvas and the batches over the target, and the frame's end.

use super::*;
use crate::render::hires::Replacement;
use rc2k_core::gfx::paint_layer::{self, PaintKind};

/// The most replacement pictures a flush sends (in bytes on the GPU), the first of a flush always
/// excepted: a stage's many large pictures come up over several frames instead of one long one.
const FLUSH_BIG_BYTES: u64 = 48 << 20;

/// Each texture sent in a flush with where its bytes lie in the transfer buffer.
type Placed = Vec<(TextureNote, u32)>;

/// What one flush works on: planned first, then sent in the passes below.
struct Flush {
    cuts: Cuts,
    two_d: super::quads::Prepared,
    /// Whether the background texture is drawn under the canvas, and whether its upload is sent.
    background: bool,
    upload_background: bool,
    stride: usize,
    /// The runs of canvas rows that hold written pixels, first and last row.
    runs: smallvec::SmallVec<[(usize, usize); 4]>,
    batches: Batches,
    vertex_bytes: u32,
    /// The 3D's share of the screen's size, and whether it goes through the small targets.
    percent: u32,
    smaller: bool,
    /// A menu's 3D drawn larger, at this percent.
    high: Option<u32>,
}

impl Gpu {
    /// Draws the commands and the canvas's written rows into the colour target.
    pub fn draw(
        &mut self,
        canvas: &mut [u8],
        rows: Option<Vec<bool>>,
        commands: &CommandList,
    ) -> Result<(), String> {
        let flush = self.plan_flush(canvas, rows, commands)?;
        let uploads = self.stage_textures(&flush)?;
        let (pipelines, placed) = self.fill_transfers(&flush, canvas, &uploads)?;
        // Every handle is ours and alive; the offsets are within the buffers (the sums above);
        // the command buffer is submitted before the end of this function.
        let buffer = self.device.acquire_command_buffer()?;
        self.copy_pass(&buffer, &flush, &placed);
        self.render_passes(&buffer, &flush, &pipelines);
        buffer.submit()?;
        for &(first, last) in &flush.runs {
            mark_unwritten(&mut canvas[first * flush.stride..(last + 1) * flush.stride]);
        }
        Ok(())
    }

    /// The flush's inputs gathered and the targets it needs made.
    fn plan_flush(
        &mut self,
        canvas: &[u8],
        rows: Option<Vec<bool>>,
        commands: &CommandList,
    ) -> Result<Flush, String> {
        self.take_changes();
        let cuts = crate::render::dev::gpu_cut::live();
        self.note_cuts(cuts);
        let two_d = self.prepare_2d(crate::gfx::draw2d::quads::take())?;
        let mut background_bytes = None;
        let (background, upload_background) = self.bring_up_background(&mut background_bytes)?;
        self.ensure_check()?;
        let stride = self.width as usize * 4;
        let rows = rows
            .unwrap_or_else(|| crate::render::canvas_rows::rows_holding_written(canvas, stride));
        let runs = crate::render::canvas_rows::written_runs(&rows);
        self.check_note_canvas(canvas, &rows, stride, background_bytes.as_deref())?;
        crate::render::dev::seethru::note_list(commands, self.width, self.height);
        let batches = Batches::of(commands, self.width, self.height, None);
        let vertex_bytes = batches.vertices.len() as u32 * VERTEX_BYTES;
        // The 3D of a race at a share of the screen's size: drawn into the small targets and
        // enlarged over the screen (the debug cuts and the check draw it whole).
        let percent = crate::render::flush_scale();
        let smaller = percent != 100
            && !batches.batches.is_empty()
            && !cuts.scene
            && !cuts.half
            && self.check.is_none();
        if smaller {
            self.ensure_small(percent)?;
        }
        // A menu's 3D at the window's size, not the frame's.
        let high = crate::render::menu_high_percent().filter(|_| {
            percent == 100
                && !batches.batches.is_empty()
                && !cuts.scene
                && !cuts.half
                && self.check.is_none()
                && !crate::gfx::draw2d::quad_check::only_2d()
        });
        if let Some(high) = high {
            self.ensure_menu_high(high)?;
        }
        if !self.mip_levels && batches.batches.iter().any(|b| b.mips) {
            // The textures made so far have a level; they are made again, with the rest, as
            // they are drawn.
            self.mip_levels = true;
            for (_, old) in self.textures.drain() {
                old.release(self.device);
            }
        }
        Ok(Flush {
            cuts,
            two_d,
            background,
            upload_background,
            stride,
            runs,
            batches,
            vertex_bytes,
            percent,
            smaller,
            high,
        })
    }

    /// The textures the batches use that the GPU does not hold up to date, as the bytes to send
    /// (with their smaller levels), and the room for them; a texture of another size is made.
    /// A texture with a replacement picture is brought up whole at once (`bring_up_big`).
    fn stage_textures(&mut self, flush: &Flush) -> Result<Vec<(TextureNote, Vec<u8>)>, String> {
        self.flushes += 1;
        let mut big_sent = 0u64;
        let mut uploads: Vec<(TextureNote, Vec<u8>)> = Vec::new();
        for note in &flush.batches.textures {
            let wanted = if crate::render::hires::wanted() {
                crate::render::hires::of(note.pixels)
                    .filter(|b| self.fallen.get(&note.pixels) != Some(&b.serial))
            } else {
                None
            };
            let held = self.textures.get_mut(&note.pixels);
            if let Some(held) = held {
                held.used = self.flushes;
                // A texture holding the picture wanted is current whatever was written to the
                // game's copy since; what was painted into the copy is drawn over it.
                let current = match &wanted {
                    Some(wanted) => held.big == Some(wanted.serial),
                    None => {
                        held.big.is_none()
                            && !held.stale
                            && (held.width, held.height) == (note.width, note.height)
                    }
                };
                if current {
                    if let Some(wanted) = &wanted
                        && held.stale
                    {
                        self.refresh_paint(note, wanted);
                    }
                    continue;
                }
            }
            if let Some(wanted) = &wanted
                && self.bring_up_big(note, wanted, &mut big_sent)
            {
                self.refresh_paint(note, wanted);
                continue;
            }
            let mut bytes = crate::render::texture_as_bgra(note);
            if self.mip_levels {
                // The smaller levels follow the full picture, largest first.
                let whole = bytes.len();
                for (_, _, level) in
                    mip_levels::lower_levels(&bytes[..whole], note.width, note.height)
                {
                    bytes.extend_from_slice(&level);
                }
            }
            uploads.push((*note, bytes));
        }
        let upload_bytes: usize = uploads.iter().map(|(_, b)| b.len()).sum();
        self.ensure_room(
            flush.vertex_bytes.max(1),
            (flush.vertex_bytes as usize + upload_bytes).max(1) as u32,
        )?;
        for (note, _) in &uploads {
            let fits = self.textures.get(&note.pixels).is_some_and(|t| {
                t.big.is_none() && (t.width, t.height) == (note.width, note.height)
            });
            if !fits {
                let texture = self.make_picture_texture(note.width as u32, note.height as u32)?;
                if let Some(old) = self.textures.insert(
                    note.pixels,
                    CachedTexture {
                        texture,
                        width: note.width,
                        height: note.height,
                        stale: false,
                        levels: if self.mip_levels {
                            mip_levels::level_count(note.width, note.height) as u32
                        } else {
                            1
                        },
                        big: None,
                        big_bytes: 0,
                        used: self.flushes,
                        layer: None,
                    },
                ) {
                    old.release(self.device);
                }
            }
        }
        Ok(uploads)
    }

    /// The replacement picture `big` of the texture `note` names, decoded (by a worker thread) and
    /// sent to a texture of its own size, with its smaller levels made on the GPU. False (the game's
    /// copy is drawn) when the picture is not decoded yet or this flush has sent as much as it may
    /// already (`big_sent`; the picture is tried again in a later flush), or when the picture
    /// cannot be had for good: it does not decode,
    /// it does not fit the memory budget after the pictures not drawn lately are let go, or the
    /// GPU refuses it.
    fn bring_up_big(
        &mut self,
        note: &TextureNote,
        big: &std::sync::Arc<crate::render::hires::Replacement>,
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
            gpu.fallen.insert(note.pixels, big.serial);
            big.release_decoded();
            false
        };
        // Decoded on a worker thread: the game's copy is drawn until it is ready.
        let bytes = match big.decoded() {
            crate::render::hires::Decoded::NotYet => return false,
            crate::render::hires::Decoded::Ready(bytes) => bytes,
            crate::render::hires::Decoded::Failed(why) => return fell(self, &why),
        };
        if *big_sent != 0 && *big_sent + cost > FLUSH_BIG_BYTES {
            return false;
        }
        if !self.make_room_for(cost, note.pixels) {
            return fell(self, "the memory budget is full");
        }
        let (width, height) = (big.width, big.height);
        let sent = self.send_big(&bytes, width, height);
        big.release_decoded();
        let texture = match sent {
            Ok(texture) => texture,
            Err(why) => return fell(self, &why),
        };
        *big_sent += cost;
        let levels = if self.mip_levels {
            mip_levels::level_count(width as usize, height as usize) as u32
        } else {
            1
        };
        if let Some(old) = self.textures.insert(
            note.pixels,
            CachedTexture {
                texture,
                width: width as usize,
                height: height as usize,
                // Stale: what the game painted before it was brought up is drawn over it.
                stale: true,
                levels,
                big: Some(big.serial),
                big_bytes: cost,
                used: self.flushes,
                layer: None,
            },
        ) {
            old.release(self.device);
        }
        crate::render::UPLOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        crate::render::UPLOAD_BYTES.fetch_add(cost, std::sync::atomic::Ordering::Relaxed);
        true
    }

    /// Room in the budget for `cost` more bytes of replacement pictures: the ones not drawn in
    /// this flush are let go, the least recently drawn first (they are drawn from the game's
    /// copy from then on). False when that would not make room.
    fn make_room_for(&mut self, cost: u64, keep: crate::render::TextureId) -> bool {
        let budget = crate::render::hires::budget_bytes();
        let held = |gpu: &Self| gpu.textures.values().map(|t| t.big_bytes).sum::<u64>();
        let mut total = held(self);
        if total + cost <= budget {
            return true;
        }
        let mut idle: Vec<(u64, crate::render::TextureId)> = self
            .textures
            .iter()
            .filter(|(id, t)| t.big.is_some() && t.used != self.flushes && **id != keep)
            .map(|(id, t)| (t.used, *id))
            .collect();
        idle.sort_unstable();
        for (_, id) in idle {
            if total + cost <= budget {
                break;
            }
            if let Some(gone) = self.textures.remove(&id) {
                total -= gone.big_bytes;
                let serial = gone.big;
                gone.release(self.device);
                if let Some(serial) = serial {
                    self.fallen.insert(id, serial);
                }
            }
        }
        total + cost <= budget
    }

    /// A texture of `width` x `height` holding `pixels` (0xAARRGGBB), sent in a command buffer of
    /// its own with a transfer buffer made for it and let go after, and its smaller levels made
    /// on the GPU.
    fn send_big(&self, bytes: &[u8], width: u32, height: u32) -> Result<Texture, String> {
        let levels = if self.mip_levels {
            mip_levels::level_count(width as usize, height as usize) as u32
        } else {
            1
        };
        let texture = self.device.create_texture_levels(
            COLOUR_FORMAT,
            width,
            height,
            // Both usages: the smaller levels are made by drawing into them.
            SDL_GPU_TEXTUREUSAGE_SAMPLER | SDL_GPU_TEXTUREUSAGE_COLOR_TARGET,
            levels,
        )?;
        let sent = (|| {
            let transfer =
                self.make_transfer(SDL_GPU_TRANSFERBUFFERUSAGE_UPLOAD, bytes.len() as u32)?;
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

    /// What the game has painted into the texture `note` names, whose big picture `big` is drawn,
    /// made into the layer drawn over it: only the rows that changed since the last time are sent.
    /// The layer is what differs between the game's copy now and the copy as it was loaded
    /// (`render::hires`); a texture the game never wrote into has none.
    fn refresh_paint(&mut self, note: &TextureNote, big: &std::sync::Arc<Replacement>) {
        let Some(held) = self.textures.get_mut(&note.pixels) else {
            return;
        };
        held.stale = false;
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
        let now = paint_layer::layer(
            &crate::render::texture_as_bgra(note),
            &crate::render::pixels_as_bgra(&baseline, note),
            kind,
        );
        let cover: Vec<u8> = now.cover.iter().flat_map(|&c| [c; 4]).collect();
        let (width, height) = (note.width, note.height);
        let tint = kind == PaintKind::Speckled;
        let fits = held
            .layer
            .as_ref()
            .is_some_and(|layer| (layer.width, layer.height) == (width, height));
        if !fits && now.is_empty() {
            return;
        }
        if !fits && let Some(old) = held.layer.take() {
            self.device.release_texture(old.colour);
            self.device.release_texture(old.cover);
        }
        if held.layer.is_none() {
            let made = (|| {
                let colour =
                    self.make_texture(width as u32, height as u32, SDL_GPU_TEXTUREUSAGE_SAMPLER)?;
                match self.make_texture(width as u32, height as u32, SDL_GPU_TEXTUREUSAGE_SAMPLER) {
                    Ok(cover) => Ok((colour, cover)),
                    Err(why) => {
                        self.device.release_texture(colour);
                        Err(why)
                    }
                }
            })();
            match made {
                Ok((colour, cover)) => {
                    log(&format!(
                        "render: what the game paints into texture {:#x}.{} is drawn over its big \
                         picture ({})",
                        note.pixels.surface,
                        note.pixels.serial,
                        if tint {
                            "a tint, as specks"
                        } else {
                            "as painted"
                        }
                    ));
                    if let Some(held) = self.textures.get_mut(&note.pixels) {
                        held.layer = Some(PaintTextures {
                            colour,
                            cover,
                            width,
                            height,
                            tint,
                            sent_colour: Vec::new(),
                            sent_cover: Vec::new(),
                        });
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
            .textures
            .get_mut(&note.pixels)
            .and_then(|h| h.layer.as_mut())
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
        let sent = self
            .send_rows(
                colour_texture,
                &colour_rows,
                first as u32,
                width as u32,
                count,
            )
            .and_then(|()| {
                self.send_rows(
                    cover_texture,
                    &cover_rows,
                    first as u32,
                    width as u32,
                    count,
                )
            });
        if let Err(why) = sent {
            log(&format!(
                "render: what the game paints into texture {:#x}.{} could not be sent: {why}",
                note.pixels.surface, note.pixels.serial
            ));
        }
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
        let transfer =
            self.make_transfer(SDL_GPU_TRANSFERBUFFERUSAGE_UPLOAD, bytes.len() as u32)?;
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
    /// a render pass would keep `self` borrowed) and where each texture's bytes lie.
    fn fill_transfers(
        &mut self,
        flush: &Flush,
        canvas: &[u8],
        uploads: &[(TextureNote, Vec<u8>)],
    ) -> Result<(Vec<Pipeline>, Placed), String> {
        let mut pipelines = Vec::with_capacity(flush.batches.batches.len());
        for batch in &flush.batches.batches {
            pipelines.push(self.pipeline(cut_key(batch.pipeline, flush.cuts))?);
        }
        let vertex_data: &[u8] = sdl_gpu::words_as_bytes(&flush.batches.vertices);
        self.fill_transfer(self.transfer, 0, vertex_data)?;
        let mut at = vertex_data.len();
        let mut placed = Vec::with_capacity(uploads.len());
        for (note, bytes) in uploads {
            self.fill_transfer(self.transfer, at, bytes)?;
            placed.push((*note, at as u32));
            at += bytes.len();
        }
        let stride = flush.stride;
        let parts: Vec<(usize, &[u8])> = flush
            .runs
            .iter()
            .map(|&(first, last)| (first * stride, &canvas[first * stride..(last + 1) * stride]))
            .collect();
        crate::render::GPU_FLUSHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if !parts.is_empty() {
            crate::render::CANVAS_UPLOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.device
                .fill_transfer_parts(self.canvas_transfer, &parts)?;
            let sent: usize = parts.iter().map(|(_, bytes)| bytes.len()).sum();
            crate::render::CANVAS_UPLOAD_BYTES
                .fetch_add(sent as u64, std::sync::atomic::Ordering::Relaxed);
        }
        Ok((pipelines, placed))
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
            let texture = self.textures.get_mut(&note.pixels).expect("made above");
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
                        mip_levels::side_at(note.width, level) as u32,
                        mip_levels::side_at(note.height, level) as u32,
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
            texture.stale = false;
        }
        if flush.upload_background {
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

    /// The render passes: the colour target's own (the overlays and the 3D), the menu's larger
    /// 3D, the small 3D enlarged over it, and the check's second drawing.
    fn render_passes(
        &mut self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &Flush,
        pipelines: &[Pipeline],
    ) {
        let clear_depth = std::mem::replace(&mut self.depth_is_new, false);
        let check_targets = self.check_targets();
        self.target_pass(buffer, flush, pipelines, clear_depth);
        if let Some(percent) = flush.high {
            self.menu_high_passes(buffer, flush, pipelines, percent);
        }
        if flush.smaller {
            self.small_passes(buffer, flush, pipelines);
        }
        if let Some(targets) = check_targets {
            self.check_second_drawing(buffer, flush, pipelines, targets);
        }
    }

    /// The batches' draws into `pass`, their rectangles scaled with the viewport (the `half`
    /// cut's and the small 3D's) by `percent`.
    fn draw_batches(
        &self,
        buffer: &sdl_gpu::CommandBuffer,
        pass: &sdl_gpu::RenderPass,
        flush: &Flush,
        pipelines: &[Pipeline],
        percent: u32,
    ) {
        let cuts = flush.cuts;
        let batches = &flush.batches;
        let down = |n: i32| (n as i64 * i64::from(percent) / 100) as i32;
        let up = |n: i32| ((n as i64 * i64::from(percent) + 99) / 100) as i32;
        let (full_width, full_height) = (up(self.width as i32), up(self.height as i32));
        buffer.push_vertex_uniform(0, &[self.width as f32, self.height as f32]);
        pass.bind_vertex_buffer(self.vertices);
        let mut last_pipeline = None;
        let mut last_values = None;
        let mut last_paint = 0;
        let mut last_sampling = None;
        let mut scissored = false;
        for (batch, &pipeline) in batches.batches.iter().zip(pipelines) {
            if cuts.drops(batch.pipeline.blend.is_some()) {
                continue;
            }
            if last_pipeline != Some(pipeline) {
                pass.bind_pipeline(pipeline);
                last_pipeline = Some(pipeline);
            }
            let held = batch
                .texture
                .map(|n| &self.textures[&batches.textures[n as usize].pixels]);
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
                let sampler = self.samplers[sampler_number(batch, cuts)];
                // The paint's textures are bound whatever the batch, white ones when it has none.
                pass.bind_fragment_samplers3([
                    (held.map_or(self.white, |held| held.texture), sampler),
                    (paint.map_or(self.white, |layer| layer.colour), sampler),
                    (paint.map_or(self.white, |layer| layer.cover), sampler),
                ]);
                last_sampling = Some(sampling);
            }
            if let Some([left, top, right, bottom]) = batch.scissor {
                let (x0, y0) = (down(left as i32), down(top as i32));
                pass.set_scissor(x0, y0, up(right as i32) - x0, up(bottom as i32) - y0);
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
        if flush.background && !cuts.two_d {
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
        if !cuts.scene
            && !flush.smaller
            && flush.high.is_none()
            && !crate::gfx::draw2d::quad_check::only_2d()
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

    /// A menu's 3D drawn larger than the frame: over the picture so far enlarged (or what an
    /// earlier flush of the frame left), then the same 3D in the frame's own picture.
    fn menu_high_passes(
        &mut self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &Flush,
        pipelines: &[Pipeline],
        percent: u32,
    ) {
        let Some(mut high) = self.menu_high.take() else {
            return;
        };
        let full = (self.width, self.height);
        let size = high.size;
        // The picture so far enlarged (or, when an earlier flush of the frame drew 3D, what
        // that left, with the 2D drawn since in its place) is what the 3D is drawn over.
        let into = match self.frame_high {
            None => {
                buffer.blit(self.colour, full, high.colour[0], size, true);
                0
            }
            Some(held) => {
                let into = 1 - held;
                let inputs = (self.merge, self.colour, self.samplers[3], self.nearest);
                Self::merge_into(buffer, inputs, &high, high.colour[held], high.colour[into]);
                into
            }
        };
        let clear = std::mem::replace(&mut high.depth_is_new, false);
        let pass = buffer.begin_render_pass(high.colour[into], high.depth, clear);
        pass.set_viewport(size.0 as f32, size.1 as f32);
        self.draw_batches(buffer, &pass, flush, pipelines, percent);
        pass.end();
        // The same 3D in the frame's own picture, which the 2D after it is drawn over, and
        // what it then holds kept to tell where that 2D is.
        let pass = buffer.begin_render_pass(self.colour, self.depth, false);
        self.draw_batches(buffer, &pass, flush, pipelines, 100);
        pass.end();
        buffer.blit(self.colour, full, high.kept, full, false);
        self.frame_high = Some(into);
        self.menu_high = Some(high);
    }

    /// The 3D at a share of the screen's size: the picture so far made smaller (or larger), the
    /// 3D drawn over it, the result brought back to the screen's size: nearest when enlarging,
    /// the bilinear filter when reducing (exactly the mean of four pixels at 200 percent). The
    /// 3D may blend with what the screen held.
    fn small_passes(
        &mut self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &Flush,
        pipelines: &[Pipeline],
    ) {
        let percent = flush.percent;
        let Some(mut small) = self.small.take() else {
            return;
        };
        let full = (self.width, self.height);
        let part = (
            rc2k_core::gfx::render_scale::scaled(full.0 as usize, percent) as u32,
            rc2k_core::gfx::render_scale::scaled(full.1 as usize, percent) as u32,
        );
        buffer.blit(self.colour, full, small.colour, part, false);
        let clear = std::mem::replace(&mut small.depth_is_new, false);
        let pass = buffer.begin_render_pass(small.colour, small.depth, clear);
        pass.set_viewport(part.0 as f32, part.1 as f32);
        self.draw_batches(buffer, &pass, flush, pipelines, percent);
        pass.end();
        buffer.blit(small.colour, part, self.colour, full, percent > 100);
        self.small = Some(small);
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
            if flush.background {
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
        if let Some(check) = self.check.as_mut() {
            check.depth_is_new = true;
        }
        self.compare_check()
    }
}
