//! The 3D drawn with multisampling and anisotropic filtering, the graphics page's two quality
//! choices (`render::sampling`).
//!
//! A multisampled 3D pass goes in two: the target's picture so far is copied pixel for pixel into
//! a multisampled colour target (every sample of a pixel alike), then the batches are drawn over
//! it and its samples resolved back into the target when the pass ends, so everything else (the
//! 2D, the blits, the read-backs) sees the single-sample picture it always did. The depth
//! buffer stays multisampled from one flush of a frame to the next. Pixels no batch touches come
//! out exactly as they went in.

use super::*;

/// Which of the 3D's target sets a multisampled pair belongs to.
#[derive(Clone, Copy)]
pub(super) enum Slot {
    /// The screen's own colour target.
    Screen,
    /// The target of a 3D drawn at another share of the screen's size.
    Small,
    /// The target of a menu's larger 3D.
    High,
}

impl Slot {
    const COUNT: usize = 3;
}

/// The multisampled colour and depth that go with one single-sample colour target.
pub(super) struct Multisampled {
    colour: Texture,
    depth: Texture,
    size: (u32, u32),
    /// The depth is to be cleared by the next pass (the frame's first).
    depth_is_new: Cell<bool>,
}

/// The multisampled targets, by `Slot`.
#[derive(Default)]
pub(super) struct MultisampledTargets {
    slots: [Option<Multisampled>; Slot::COUNT],
}

impl MultisampledTargets {
    /// The next frame's first pass clears the depths.
    pub(super) fn new_frame(&self) {
        for targets in self.slots.iter().flatten() {
            targets.depth_is_new.set(true);
        }
    }
}

impl Gpu {
    /// What the two choices come to now: the samplers made again when the filtering changed, and
    /// the multisampled targets (with the pipelines made for their samples) let go when the
    /// number of samples did.
    pub(super) fn apply_sampling_choices(&mut self) -> Result<(), String> {
        let anisotropy = crate::render::sampling::anisotropy();
        if anisotropy != self.anisotropy {
            for sampler in self.samplers {
                self.device.release_sampler(sampler);
            }
            self.anisotropy = anisotropy;
            self.make_samplers()?;
            // The first of them (nearest, repeating, no levels) is the one the 2D reads.
            self.nearest = self.samplers[0];
        }
        let samples = crate::render::sampling::samples();
        if samples != self.samples {
            self.release_multisampled();
            self.samples = samples;
        }
        Ok(())
    }

    /// Let go of the multisampled targets and what was made for their samples.
    pub(super) fn release_multisampled(&mut self) {
        for targets in self.multisampled.slots.iter_mut().filter_map(Option::take) {
            self.device.release_texture(targets.colour);
            self.device.release_texture(targets.depth);
        }
        if !self.copy.is_none() {
            self.device.release_pipeline(self.copy);
            self.copy = Pipeline::NONE;
        }
        let device = self.device;
        self.pipelines.retain(|(_, samples), pipeline| {
            let kept = *samples == 1;
            if !kept {
                device.release_pipeline(*pipeline);
            }
            kept
        });
    }

    /// The multisampled targets the flush's 3D goes through, made or made again (the small
    /// targets, or the menu's larger ones and the screen's, or the screen's alone).
    pub(super) fn ensure_multisampled_for(
        &mut self,
        smaller: bool,
        high: Option<u32>,
    ) -> Result<(), String> {
        let screen = (self.width, self.height);
        let small = self.small.as_ref().map(|small| small.size);
        let large = self.menu_high.as_ref().map(|large| large.size);
        match (smaller, high.is_some()) {
            (true, _) => self.ensure_multisampled(Slot::Small, small.expect("made in the plan")),
            (false, true) => {
                self.ensure_multisampled(Slot::High, large.expect("made in the plan"))?;
                self.ensure_multisampled(Slot::Screen, screen)
            }
            (false, false) => self.ensure_multisampled(Slot::Screen, screen),
        }
    }

    /// The multisampled targets of `slot` at `size`, made or made again, and the copy's pipeline.
    pub(super) fn ensure_multisampled(
        &mut self,
        slot: Slot,
        size: (u32, u32),
    ) -> Result<(), String> {
        let samples = self.samples;
        if self.copy.is_none() {
            self.copy = self.make_copy_pipeline()?;
        }
        if self.multisampled.slots[slot as usize]
            .as_ref()
            .is_some_and(|held| held.size == size)
        {
            return Ok(());
        }
        let colour = self.device.create_multisampled_texture(
            COLOUR_FORMAT,
            size.0,
            size.1,
            TextureUsage::COLOUR_TARGET,
            samples,
        )?;
        let depth = self.device.create_multisampled_texture(
            DEPTH_FORMAT,
            size.0,
            size.1,
            TextureUsage::DEPTH_TARGET,
            samples,
        );
        let depth = match depth {
            Ok(depth) => depth,
            Err(why) => {
                self.device.release_texture(colour);
                return Err(why);
            }
        };
        let made = Multisampled {
            colour,
            depth,
            size,
            depth_is_new: Cell::new(true),
        };
        if let Some(old) = self.multisampled.slots[slot as usize].replace(made) {
            self.device.release_texture(old.colour);
            self.device.release_texture(old.depth);
        }
        Ok(())
    }

    /// The pipeline that copies a picture into a multisampled colour target.
    fn make_copy_pipeline(&self) -> Result<Pipeline, String> {
        let vertex_shader = self.shader(OVERLAY_VERT, ShaderStage::Vertex, 0, 0)?;
        let fragment_shader = self.shader(COPY_FRAG, ShaderStage::Fragment, 1, 0);
        let fragment_shader = match fragment_shader {
            Ok(shader) => shader,
            Err(why) => {
                self.device.release_shader(vertex_shader);
                return Err(why);
            }
        };
        let spec = PipelineSpec {
            samples: self.samples,
            ..PipelineSpec::replacing(COLOUR_FORMAT)
        };
        let pipeline = self
            .device
            .create_pipeline(vertex_shader, fragment_shader, &spec);
        self.device.release_shader(vertex_shader);
        self.device.release_shader(fragment_shader);
        pipeline
    }

    /// The batches drawn over `into` (a single-sample colour target of the size of `slot`'s
    /// targets) with multisampling, `into` holding the result: `pipelines` are the batches'
    /// multisampled ones. The viewport is `viewport` when the 3D takes only a corner of the
    /// target.
    pub(super) fn draw_multisampled(
        &self,
        buffer: &sdl_gpu::CommandBuffer,
        flush: &super::draw::Flush,
        pipelines: &[Pipeline],
        (slot, into, viewport, percent): (Slot, Texture, Option<(u32, u32)>, u32),
    ) {
        let targets = self.multisampled.slots[slot as usize]
            .as_ref()
            .expect("made in the flush's plan");
        let copying = buffer.begin_plain_pass(targets.colour);
        copying.bind_pipeline(self.copy);
        copying.bind_fragment_sampler(into, self.nearest);
        copying.draw(3, 0);
        copying.end();
        let pass = buffer.begin_multisampled_pass(
            targets.colour,
            targets.depth,
            into,
            targets.depth_is_new.replace(false),
        );
        if let Some((width, height)) = viewport {
            pass.set_viewport(width as f32, height as f32);
        }
        self.draw_batches(buffer, &pass, flush, pipelines, percent);
        pass.end();
    }
}
