//! A frame's draw: the canvas and the batches over the target, and the frame's end.

use super::*;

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
    /// The 3D's share of the screen's size, and whether it goes through the small targets.
    percent: u32,
    smaller: bool,
    /// A menu's 3D drawn larger, at this percent.
    high: Option<u32>,
    /// The samples a pixel of this flush's 3D has: 1 (the plain passes) or the chosen number.
    samples: u32,
}

impl Flush {
    /// Whether the 3D is drawn in the colour target's own pass, and not through other targets.
    fn draws_in_target_pass(&self) -> bool {
        !self.smaller && self.high.is_none() && self.samples == 1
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
                self.device.release_texture(old.gpu.texture);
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
        // The 3D of a race at a share of the screen's size: drawn into the small targets and
        // enlarged over the screen (the debug cuts and the check draw it whole).
        let smaller = percent != 100
            && !batches.batches.is_empty()
            && !cuts.scene
            && !cuts.half
            && self.check.is_none();
        if smaller {
            self.ensure_small(percent)?;
        }
        // A menu's 3D at the window's size, not the frame's.
        let high = menu_high.filter(|_| {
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
            self.ensure_multisampled_for(smaller, high)?;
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
            percent,
            smaller,
            high,
            samples,
        })
    }

    /// The smaller levels of the textures to send put after their pictures when textures are
    /// made with levels, and the room for the bytes; a texture of another size is made.
    fn stage_textures(&mut self, flush: &mut Flush) -> Result<(), String> {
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
            if !self.flusher.textures.holds_size(note.pixels, size) {
                let texture = self.make_picture_texture(note.width as u32, note.height as u32)?;
                let levels = if self.mip_levels {
                    texture_levels::level_count(note.width, note.height) as u32
                } else {
                    1
                };
                let made = CachedTexture {
                    texture,
                    levels,
                    blit_target: false,
                };
                if let Some(old) = self
                    .flusher
                    .textures
                    .insert(note.pixels, Held::fresh(size, made))
                {
                    self.device.release_texture(old.gpu.texture);
                }
            }
        }
        Ok(())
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
        if flush.samples > 1 && !flush.smaller && flush.high.is_none() {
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
        let down = |n: i32| (n as i64 * i64::from(percent) / 100) as i32;
        let up = |n: i32| ((n as i64 * i64::from(percent) + 99) / 100) as i32;
        let (full_width, full_height) = (up(self.width as i32), up(self.height as i32));
        buffer.push_vertex_uniform(0, &[self.width as f32, self.height as f32]);
        pass.bind_vertex_buffer(self.vertices);
        let mut last_pipeline = None;
        let mut last_values = None;
        let mut last_sampling = None;
        let mut scissored = false;
        for (batch, &pipeline) in batches.batches.iter().zip(pipelines) {
            if last_pipeline != Some(pipeline) {
                pass.bind_pipeline(pipeline);
                last_pipeline = Some(pipeline);
            }
            if last_values != Some(batch.values) {
                let mut words = batch.values.to_words();
                words[7] |= cuts.flag_bits();
                buffer.push_fragment_uniform(0, &words);
                last_values = Some(batch.values);
            }
            let sampling = (batch.texture, batch.linear, batch.clamp, batch.mips);
            if last_sampling != Some(sampling) {
                let texture = batch.texture.map_or(self.white, |n| {
                    self.flusher
                        .textures
                        .get(&batches.textures[n as usize].pixels)
                        .expect("a texture a batch reads was made before the passes")
                        .gpu
                        .texture
                });
                pass.bind_fragment_sampler(texture, self.samplers[sampler_number(batch)]);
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
                let inputs = (self.merge, self.colour, self.smooth, self.nearest);
                Self::merge_into(buffer, inputs, &high, high.colour[held], high.colour[into]);
                into
            }
        };
        if flush.samples > 1 {
            let larger = (Slot::High, high.colour[into], Some(size), percent);
            self.draw_multisampled(buffer, flush, pipelines, larger);
        } else {
            let clear = std::mem::replace(&mut high.depth_is_new, false);
            let pass = buffer.begin_render_pass(high.colour[into], high.depth, clear);
            pass.set_viewport(size.0 as f32, size.1 as f32);
            self.draw_batches(buffer, &pass, flush, pipelines, percent);
            pass.end();
        }
        // The same 3D in the frame's own picture, which the 2D after it is drawn over, and
        // what it then holds kept to tell where that 2D is.
        if flush.samples > 1 {
            let own = (Slot::Screen, self.colour, None, 100);
            self.draw_multisampled(buffer, flush, pipelines, own);
        } else {
            let pass = buffer.begin_render_pass(self.colour, self.depth, false);
            self.draw_batches(buffer, &pass, flush, pipelines, 100);
            pass.end();
        }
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
        if flush.samples > 1 {
            let smaller = (Slot::Small, small.colour, Some(part), percent);
            self.draw_multisampled(buffer, flush, pipelines, smaller);
        } else {
            let clear = std::mem::replace(&mut small.depth_is_new, false);
            let pass = buffer.begin_render_pass(small.colour, small.depth, clear);
            pass.set_viewport(part.0 as f32, part.1 as f32);
            self.draw_batches(buffer, &pass, flush, pipelines, percent);
            pass.end();
        }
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
