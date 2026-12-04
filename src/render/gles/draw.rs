//! A frame's drawing on the GL's thread: the canvas, the quads, the batches and the pipeline state.

use super::*;

/// What the batches before the one being drawn left set, so that a batch sets only what differs,
/// and the counts the frame's statistics take.
#[derive(Default)]
struct BatchState {
    last_pipeline: Option<PipelineKey>,
    /// The program in use and what it is for.
    in_use: Option<(ShaderKind, usize)>,
    last_second: Option<crate::render::batches::Second>,
    free_draws: u64,
    switches: u64,
    last_arrays: Option<ArrayClass>,
    last_sampler: Option<u32>,
    scissored: bool,
}

/// The buffers `fill_vertex_layers` works in, kept from one flush to the next.
#[derive(Default)]
pub(super) struct LayerScratch {
    /// Each batch texture's array and layer, packed.
    places: Vec<u32>,
    /// Each vertex's two passes' places.
    layers: Vec<[u32; 2]>,
}

impl Gpu {
    /// Everything a quad needs off.
    pub(super) fn plain_state(&self) {
        let gl = &self.gl;
        gl.disable(DEPTH_TEST);
        gl.disable(BLEND);
        gl.disable(CULL_FACE);
        gl.disable(SCISSOR_TEST);
        gl.colour_mask(true);
        gl.bind_vertex_array(self.empty_array);
    }

    pub(super) fn draw_quad(&self, quad: &Quad, flip: bool, placed: Option<Placement>) {
        let gl = &self.gl;
        // A program made in `set_up`; three vertices of no attributes.
        gl.use_program(quad.program);
        gl.uniform_1f(quad.flip, if flip { 1.0 } else { 0.0 });
        if let Some(placed) = placed {
            gl.uniform_4fv(quad.fit, &placed.fit);
            gl.uniform_1f(quad.bars, if placed.bars { 1.0 } else { 0.0 });
            // The wash is on unit 1 (`bind_wash`).
            gl.uniform_1i(quad.wash, 1);
            gl.uniform_1f(quad.has_wash, if self.wash.is_some() { 1.0 } else { 0.0 });
        }
        gl.draw_arrays(TRIANGLES, 0, 3);
    }

    /// A frame's part: the textures brought up, the canvas's written rows over the target, then
    /// the batches.
    pub(super) fn draw(&mut self, batched: Batched) {
        let Batched {
            part,
            mut batches,
            quad_vertices,
        } = batched;
        let size = part.size;
        self.take_cuts();
        self.apply_sampling_choices();
        self.cuts.apply(&mut batches);
        if let Err(why) = self.set_size(size.0, size.1) {
            crate::fatal::raise::end(
                "render::gles",
                crate::errors::BadInput(Box::leak(why.into_boxed_str())),
            );
        }
        self.send_part(&part, &quad_vertices, &batches);
        self.begin_target(size);
        self.draw_overlays(
            part.background.drawn(),
            &part.written,
            quad_vertices.len(),
            size,
        );
        self.draw_scene(&batches, size, part.scale, part.high);
        crate::render::give_back(part.commands);
        crate::render::batches::give_back_batches(batches);
    }

    /// Everything the part draws from sent to the GL: the textures, the canvas's written rows,
    /// the atlas, the background and the quads' vertices (each timed; the slow ones are noted).
    fn send_part(
        &mut self,
        part: &Part,
        quad_vertices: &[[u32; quads::VERTEX_WORDS]],
        batches: &Batches,
    ) {
        let Part {
            uploads,
            written,
            quads,
            background,
            size: (width, height),
            ..
        } = part;
        let (width, height) = (*width, *height);
        let started = std::time::Instant::now();
        for picture in &part.pictures {
            self.note_picture(picture);
        }
        for (note, bytes) in uploads {
            self.bring_texture_up(note, bytes);
        }
        self.bring_bigs_up(batches);
        note_if_slow(
            "textures",
            started,
            uploads.iter().map(|(_, b)| b.len()).sum(),
        );
        crate::render::COUNTERS.gpu_draws.fetch_add(
            batches.batches.len() as u64,
            std::sync::atomic::Ordering::Relaxed,
        );
        crate::render::COUNTERS
            .gpu_flushes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if !written.is_empty() {
            crate::render::COUNTERS
                .canvas_uploads
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let started = std::time::Instant::now();
        if !written.is_empty() {
            self.next_canvas(width, height);
        }
        for w in written {
            self.upload_canvas_rows(&w.bytes, width, w.first, w.last);
            crate::render::COUNTERS
                .canvas_upload_bytes
                .fetch_add(w.bytes.len() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        note_if_slow(
            "canvas rows",
            started,
            written.iter().map(|w| w.bytes.len()).sum(),
        );
        let started = std::time::Instant::now();
        self.send_atlas(&quads.uploads);
        note_if_slow(
            "atlas",
            started,
            quads.uploads.iter().map(|u| u.texels.len() * 4).sum(),
        );
        let started = std::time::Instant::now();
        self.send_background(background, (width, height));
        note_if_slow("background", started, 0);
        let started = std::time::Instant::now();
        self.send_quad_vertices(quad_vertices);
        note_if_slow("quad vertices", started, quad_vertices.len() * 24);
    }

    /// The part's target bound, its viewport set (`half`: a quarter of the target, a quarter of
    /// the fragments) and its depth cleared when it is new.
    fn begin_target(&mut self, (width, height): (i32, i32)) {
        self.plain_state();
        let gl = &self.gl;
        gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
        let (view_width, view_height) = if self.cuts.half {
            (width / 2, height / 2)
        } else {
            (width, height)
        };
        gl.viewport(0, 0, view_width, view_height);
        if self.depth_is_new {
            gl.depth_mask(true);
            gl.clear_depth(1.0);
            gl.clear(DEPTH_BIT);
            self.depth_is_new = false;
        }
    }

    /// The background, the canvas's written rows and the 2D's quads, under the 3D. Up in clip
    /// space is the picture's top for the 2D as for the 3D; the object's last row is that top,
    /// which `show_target` and `bring_back` turn over.
    fn draw_overlays(
        &mut self,
        has_background: bool,
        written: &[Written],
        quad_count: usize,
        (width, height): (i32, i32),
    ) {
        let gl = &self.gl;
        if has_background && !self.cuts.two_d {
            self.draw_background((width, height));
        }
        if !written.is_empty() && !self.cuts.two_d {
            gl.enable(SCISSOR_TEST);
            for w in written {
                gl.bind_texture(TEXTURE_2D, self.canvases[self.canvas_now].texture);
                let rows = (w.last - w.first + 1) as i32;
                gl.scissor(0, height - w.last as i32 - 1, width, rows);
                gl.enable(BLEND);
                gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
                self.draw_quad(&self.overlay, false, None);
                gl.disable(BLEND);
            }
            gl.disable(SCISSOR_TEST);
        }
        if !self.cuts.two_d {
            self.draw_quads(quad_count, (width, height));
        }
    }

    /// The part's 3D: larger than the frame for a menu, at a share of it for a race, else whole
    /// (half under the `half` cut).
    fn draw_scene(&mut self, batches: &Batches, size: (i32, i32), scale: u32, high: Option<u32>) {
        if batches.batches.is_empty() || self.cuts.scene {
            return;
        }
        let screen = FrameSize::new(size.0 as u32, size.1 as u32);
        let frame = ScaledFrame::plan(&scaled_frame::Request {
            screen,
            share: scale,
            menu_high: high,
            through_targets: !self.cuts.half,
            sharp: crate::render::sampling::sharp_scaling(),
        });
        let made = match frame {
            ScaledFrame::Whole => {
                let through = Through {
                    slot: Slot::Screen,
                    framebuffer: self.framebuffer,
                    colour: self.colour,
                    size,
                    viewport: if self.cuts.half {
                        (size.0 / 2, size.1 / 2)
                    } else {
                        size
                    },
                    percent: if self.cuts.half { 50 } else { 100 },
                };
                self.draw_through_or_fatal(batches, size, &through);
                return;
            }
            ScaledFrame::Small(small) => self.ensure_small(small),
            ScaledFrame::High(large) => self.ensure_high(large, screen),
        };
        if let Err(why) = made.and_then(|()| self.draw_scaled(batches, screen, frame)) {
            crate::fatal::raise::end(
                "render::gles",
                crate::errors::BadInput(Box::leak(why.into_boxed_str())),
            );
        }
    }

    /// `draw_batches_through`, the program ending with the reason when it fails.
    pub(super) fn draw_through_or_fatal(
        &mut self,
        batches: &Batches,
        frame: (i32, i32),
        through: &Through,
    ) {
        if let Err(why) = self.draw_batches_through(batches, frame, through) {
            crate::fatal::raise::end(
                "render::gles",
                crate::errors::BadInput(Box::leak(why.into_boxed_str())),
            );
        }
    }

    /// The part's 3D: its vertices sent up and each batch drawn, by the program for its kind.
    /// The target is bound and the quads' state set (`plain_state`).
    pub(super) fn draw_batches(
        &mut self,
        batches: &Batches,
        width: i32,
        height: i32,
        percent: u32,
    ) {
        self.send_scene_vertices(batches);
        self.gl.enable(DEPTH_TEST);
        // Anisotropic filtering needs the smaller levels made too (a driver ignores it for a
        // filter that does not read levels).
        if !self.mip_levels
            && (self.anisotropy > 1
                || batches
                    .batches
                    .iter()
                    .any(|b| b.mips || b.second.is_some_and(|s| s.mips)))
        {
            self.level_arrays();
        }
        let mut state = BatchState::default();
        for batch in &batches.batches {
            self.draw_batch(batch, batches, &mut state, (width, height), percent);
        }
        let gl = &self.gl;
        for unit in 0..6 {
            gl.bind_sampler(unit, 0);
        }
        crate::render::COUNTERS
            .gpu_free_draws
            .fetch_add(state.free_draws, std::sync::atomic::Ordering::Relaxed);
        crate::render::COUNTERS
            .gpu_program_switches
            .fetch_add(state.switches, std::sync::atomic::Ordering::Relaxed);
    }

    /// The batches' vertices, second passes and layers sent to their buffers.
    fn send_scene_vertices(&mut self, batches: &Batches) {
        let mut scratch = std::mem::take(&mut self.layer_scratch);
        self.fill_vertex_layers(batches, &mut scratch);
        let gl = &self.gl;
        gl.bind_vertex_array(self.scene_array);
        gl.bind_buffer(ARRAY_BUFFER, self.vertices);
        gl.buffer_data(ARRAY_BUFFER, &batches.vertices, 0x88E0);
        gl.bind_buffer(ARRAY_BUFFER, self.seconds);
        gl.buffer_data(ARRAY_BUFFER, &batches.seconds, 0x88E0);
        gl.bind_buffer(ARRAY_BUFFER, self.layers);
        gl.buffer_data(ARRAY_BUFFER, &scratch.layers, 0x88E0);
        self.layer_scratch = scratch;
    }

    /// One batch drawn: its pipeline's states, its program and values, its textures and
    /// samplers and its scissor, each only when they differ from the batch before (`state`).
    fn draw_batch(
        &mut self,
        batch: &Batch,
        batches: &Batches,
        state: &mut BatchState,
        (width, height): (i32, i32),
        percent: u32,
    ) {
        if state.last_pipeline != Some(batch.pipeline) {
            self.set_pipeline(&batch.pipeline, state.last_pipeline.as_ref());
            state.last_pipeline = Some(batch.pipeline);
        }
        let kind = ShaderKind::of(batch);
        let number = self.select_program(kind, state);
        let gl = &self.gl;
        let program = &mut self.programs[number];
        if program.size != Some((width, height)) {
            gl.uniform_2f(program.locations.size, width as f32, height as f32);
            program.size = Some((width, height));
        }
        if batch.scissor.is_none() {
            state.free_draws += u64::from(kind.first.alpha_test.is_none());
        }
        set_values(
            gl,
            &program.locations.first,
            &mut program.first,
            &batch.values,
        );
        if let Some(second) = &batch.second {
            set_values(
                gl,
                &program.locations.second,
                &mut program.second,
                &second.values,
            );
        }
        let paint = self.bind_batch_textures(batch, batches, state);
        let program = &mut self.programs[number];
        if program.paint != paint {
            self.gl.uniform_1i(program.locations.paint, paint);
            program.paint = paint;
        }
        let gl = &self.gl;
        if let Some([left, top, right, bottom]) = batch.scissor {
            gl.enable(SCISSOR_TEST);
            // The rectangle is scaled with the viewport (`half`, a smaller 3D): its place from
            // the bottom, in the scaled picture's rows.
            let p = i64::from(percent);
            let down = |n: i32| (i64::from(n) * p / 100) as i32;
            let up = |n: i32| ((i64::from(n) * p + 99) / 100) as i32;
            let rows = up(height);
            let (x0, y0) = (down(left as i32), rows - up(bottom as i32));
            gl.scissor(
                x0,
                y0,
                up(right as i32) - x0,
                up(bottom as i32) - down(top as i32),
            );
            state.scissored = true;
        } else if state.scissored {
            gl.disable(SCISSOR_TEST);
            state.scissored = false;
        }
        gl.draw_arrays(TRIANGLES, batch.first_vertex as i32, batch.vertices as i32);
    }

    /// The program for `kind`, in use after this (the one already in use when it is the same
    /// kind); its number.
    fn select_program(&mut self, kind: ShaderKind, state: &mut BatchState) -> usize {
        match state.in_use {
            Some((was, number)) if was == kind => number,
            _ => {
                let number = match self.program_number(self.cuts, kind) {
                    Ok(number) => number,
                    Err(why) => crate::fatal::raise::end(
                        "render::gles",
                        crate::errors::BadInput(Box::leak(why.into_boxed_str())),
                    ),
                };
                self.gl.use_program(self.programs[number].name);
                state.switches += u64::from(state.in_use.is_some());
                state.in_use = Some((kind, number));
                number
            }
        }
    }

    /// The batch's textures and samplers bound, where they differ from the batch before; what is
    /// painted over its first texture's big picture (0 none, 1 as painted, 2 a tint as specks)
    /// bound too, and which it is returned.
    fn bind_batch_textures(
        &mut self,
        batch: &Batch,
        batches: &Batches,
        state: &mut BatchState,
    ) -> i32 {
        let class = |n: Option<u32>| n.map(|n| batches.texture_classes[n as usize]);
        // The second pass's textures are bound whichever program is in use.
        if let Some(second) = &batch.second
            && state.last_second != Some(*second)
        {
            if let Some(class) = class(second.texture) {
                self.bind_arrays(2, class);
                self.gl.active_texture(TEXTURE0);
            }
            let sampler = self.samplers[second.sampler_index()];
            self.gl.bind_sampler(2, sampler);
            self.gl.bind_sampler(3, sampler);
            state.last_second = Some(*second);
        }
        // A batch's textures are all read from the arrays its first one's class names.
        let first = class(batch.texture);
        if let Some(class) = first
            && state.last_arrays != Some(class)
        {
            self.bind_arrays(0, class);
            self.gl.active_texture(TEXTURE0);
            state.last_arrays = Some(class);
        }
        let gl = &self.gl;
        let sampler = self.samplers[batch.sampler_index()];
        if state.last_sampler != Some(sampler) {
            gl.bind_sampler(0, sampler);
            gl.bind_sampler(1, sampler);
            state.last_sampler = Some(sampler);
        }
        // What is painted over a big picture that is up.
        let Some(ArrayClass::Big {
            texture,
            painted: true,
            ..
        }) = first
        else {
            return PAINT_NONE;
        };
        let Some((colour, cover, tint)) = self
            .bigs
            .get(&texture)
            .and_then(big_pictures::BigState::paint)
        else {
            return PAINT_NONE;
        };
        let filtered =
            self.samplers[crate::render::batches::sampler_index(batch.linear, batch.clamp, false)];
        for (unit, name) in PAINT_UNITS.into_iter().zip([colour, cover]) {
            gl.active_texture(TEXTURE0 + unit);
            gl.bind_texture(TEXTURE_2D, name);
            gl.bind_sampler(unit, filtered);
        }
        gl.active_texture(TEXTURE0);
        if tint { PAINT_TINT } else { PAINT_AS_PAINTED }
    }

    /// Each vertex's passes' arrays and layers (`unit_of`, the texture's layer), two
    /// sixteen-bit numbers each, as the scene's attribute 7 reads them, written into `scratch`.
    fn fill_vertex_layers(&self, batches: &Batches, scratch: &mut LayerScratch) {
        scratch.places.clear();
        scratch
            .places
            .extend(
                batches
                    .textures
                    .iter()
                    .zip(&batches.texture_classes)
                    .map(|(note, class)| {
                        // A texture with its big picture up is read from the first array's one layer;
                        // until then, as any other, from its copy's layer.
                        if let ArrayClass::Big { texture, .. } = class
                            && self.bigs.get(texture).is_some_and(|s| s.array().is_some())
                        {
                            return 0;
                        }
                        self.textures.get(&note.pixels).map_or(0, |t| {
                            let unit = match class {
                                ArrayClass::Main => unit_of((t.width, t.height)),
                                ArrayClass::Sized(..) => 0,
                                // The copy's array is the second of the two bound.
                                ArrayClass::Big { .. } => 1,
                            };
                            u32::from(unit) | (t.layer as u32) << 16
                        })
                    }),
            );
        let places = &scratch.places;
        let place = |n: u16| {
            if n == NO_TEXTURE {
                0
            } else {
                places.get(n as usize).copied().unwrap_or(0)
            }
        };
        scratch.layers.clear();
        scratch.layers.extend(
            batches
                .vertex_textures
                .iter()
                .map(|&[first, second]| [place(first), place(second)]),
        );
    }

    /// The key's states that differ from `was`'s (all of them without one).
    pub(super) fn set_pipeline(&self, key: &PipelineKey, was: Option<&PipelineKey>) {
        let gl = &self.gl;
        let change = key.changes_from(was);
        if change.cull {
            match key.cull_face() {
                Some(face) => {
                    if was.is_none_or(|w| w.cull_face().is_none()) {
                        gl.enable(CULL_FACE);
                    }
                    gl.cull_face(face);
                }
                None => gl.disable(CULL_FACE),
            }
        }
        if change.depth_function {
            gl.depth_func(key.depth_func());
        }
        if change.depth_write {
            gl.depth_mask(key.depth_write);
        }
        if change.blend {
            match key.blend {
                Some((source, target)) => {
                    if was.is_none_or(|w| w.blend.is_none()) {
                        gl.enable(BLEND);
                    }
                    gl.blend_func(blend_factor(source), blend_factor(target));
                }
                None => gl.disable(BLEND),
            }
        }
        if change.colour {
            gl.colour_mask(key.colour);
        }
    }
}
