//! The 3D drawn with multisampling and anisotropic filtering on a desktop OpenGL context, the
//! graphics page's two quality choices (`render::sampling`); the handheld's GL ES takes neither.
//!
//! Each 3D draw goes through a multisampled frame buffer object: the target's picture so far is
//! copied pixel for pixel into it (every sample of a pixel alike), the batches drawn over it,
//! and its samples resolved back into the target, so everything else sees the single-sample
//! picture it always did (the same as `gpu::multisample`).

use super::*;

const RENDERBUFFER: u32 = 0x8D41;
const RGBA8: u32 = 0x8058;
const DEPTH_COMPONENT24: u32 = 0x81A6;
/// `TEXTURE_MAX_ANISOTROPY_EXT`.
const MAX_ANISOTROPY: u32 = 0x84FE;
/// `TEXTURE_MAX_LOD`.
const MAX_LOD: u32 = 0x813B;
/// A sampler's linear filter across the nearest smaller level, and across both.
const LINEAR_MIPMAP_NEAREST: i32 = 0x2701;
const LINEAR_MIPMAP_LINEAR: i32 = 0x2703;

/// Which of the 3D's single-sample targets a multisampled one stands in for.
#[derive(Clone, Copy)]
pub(super) enum Slot {
    /// The screen's own target.
    Screen,
    /// The target of a 3D drawn at another share of the screen's size.
    Small,
    /// The target of a menu's larger 3D.
    High,
}

impl Slot {
    const COUNT: usize = 3;
}

/// The multisampled frame buffer object of one slot.
pub(super) struct MultisampledTarget {
    framebuffer: u32,
    colour: u32,
    depth: u32,
    /// The size and samples its storage was given.
    made: ((i32, i32), u32),
    /// The depth is to be cleared by the next draw (the frame's first).
    depth_is_new: bool,
}

/// The multisampled targets, by `Slot`, once a draw asked for them.
#[derive(Default)]
pub(super) struct MultisampledTargets {
    slots: [Option<MultisampledTarget>; Slot::COUNT],
}

impl MultisampledTargets {
    /// The next frame's first draw clears the depths.
    pub(super) fn new_frame(&mut self) {
        for target in self.slots.iter_mut().flatten() {
            target.depth_is_new = true;
        }
    }
}

/// Where a multisampled draw goes: its slot, the single-sample frame buffer object and colour
/// texture the picture is copied from and resolved into, their size, and the viewport (the part
/// of the target the 3D takes) and share of the frame's size the batches are drawn at.
pub(super) struct Through {
    pub slot: Slot,
    pub framebuffer: u32,
    pub colour: u32,
    pub size: (i32, i32),
    pub viewport: (i32, i32),
    pub percent: u32,
}

impl Gpu {
    /// What the choices come to now: the samplers' filtering made again when the anisotropy
    /// changed.
    pub(super) fn apply_sampling_choices(&mut self) {
        let anisotropy = crate::render::sampling::anisotropy();
        if anisotropy != self.anisotropy {
            self.anisotropy = anisotropy;
            self.set_filters();
        }
    }

    /// Every sampler's filter, wrap and anisotropy: nearest for the even ones and linear for the
    /// odd; the last four (mipmapping) are linear across the nearest smaller level, or across
    /// both when the anisotropy asks for the smoother blend.
    pub(super) fn set_filters(&self) {
        let anisotropic = self.anisotropy > 1;
        for (n, &sampler) in self.samplers.iter().enumerate() {
            let linear = n & 1 != 0;
            let filter: i32 = if linear { 0x2601 } else { 0x2600 };
            // The filter across levels (the smaller levels blended) is what makes a driver
            // filter anisotropically: a linear sampler takes it when the choice is on, held to
            // the full picture (no lod past 0) unless it is a mipmapping one.
            let across = linear && (n & 4 != 0 || anisotropic);
            let far = match (across, anisotropic) {
                (true, true) => LINEAR_MIPMAP_LINEAR,
                (true, false) => LINEAR_MIPMAP_NEAREST,
                (false, _) => filter,
            };
            let last_level = if n & 4 != 0 { 1000.0 } else { 0.0 };
            self.gl.sampler_parameter_float(
                sampler,
                MAX_LOD,
                if anisotropic { last_level } else { 1000.0 },
            );
            let wrap: i32 = if n & 2 != 0 { 0x812F } else { 0x2901 };
            self.gl.sampler_parameter(sampler, 0x2801, far);
            self.gl.sampler_parameter(sampler, 0x2800, filter);
            self.gl.sampler_parameter(sampler, 0x2802, wrap);
            self.gl.sampler_parameter(sampler, 0x2803, wrap);
            if crate::render::sampling::anisotropy_available() {
                let samples = if linear { self.anisotropy } else { 1 };
                self.gl
                    .sampler_parameter_float(sampler, MAX_ANISOTROPY, samples as f32);
            }
        }
    }

    /// The batches drawn through the multisampled target of `through.slot` when the player chose
    /// multisampling (and no debug cut draws the picture whole), else drawn into the target as
    /// it is bound.
    pub(super) fn draw_batches_through(
        &mut self,
        batches: &Batches,
        frame: (i32, i32),
        through: &Through,
    ) -> Result<(), String> {
        let samples = crate::render::sampling::samples();
        if samples <= 1 || self.cuts.half || self.cuts.scene {
            self.draw_batches(batches, frame.0, frame.1, through.percent);
            return Ok(());
        }
        self.ensure_multisampled(through.slot, through.size, samples)?;
        let gl = &self.gl;
        gl.disable(SCISSOR_TEST);
        let target = self.multisampled.slots[through.slot as usize]
            .as_mut()
            .expect("made above");
        let (framebuffer, clear) = (
            target.framebuffer,
            std::mem::replace(&mut target.depth_is_new, false),
        );
        // The picture so far into every sample.
        gl.bind_framebuffer(FRAMEBUFFER, framebuffer);
        gl.viewport(0, 0, through.size.0, through.size.1);
        self.plain_state();
        let gl = &self.gl;
        gl.active_texture(TEXTURE0);
        gl.bind_texture(TEXTURE_2D, through.colour);
        gl.bind_sampler(0, 0);
        let copy = self.copy_quad();
        self.draw_quad(&copy, false, None);
        let gl = &self.gl;
        gl.viewport(0, 0, through.viewport.0, through.viewport.1);
        if clear {
            gl.depth_mask(true);
            gl.clear_depth(1.0);
            gl.clear(DEPTH_BIT);
        }
        self.draw_batches(batches, frame.0, frame.1, through.percent);
        let gl = &self.gl;
        gl.bind_framebuffer(READ_FRAMEBUFFER, framebuffer);
        gl.bind_framebuffer(DRAW_FRAMEBUFFER, through.framebuffer);
        gl.blit_colour(through.size, through.size, false);
        gl.bind_framebuffer(FRAMEBUFFER, through.framebuffer);
        gl.viewport(0, 0, through.viewport.0, through.viewport.1);
        Ok(())
    }

    /// The copying program, made when first needed.
    fn copy_quad(&mut self) -> Quad {
        if self.copy.is_none() {
            let made = self.quad(QUAD_VS, COPY_FS).unwrap_or_else(|why| {
                crate::fatal::raise::end(
                    "render::gles",
                    crate::errors::BadInput(Box::leak(why.into_boxed_str())),
                )
            });
            self.gl.use_program(made.program);
            self.gl.uniform_1i(self.uniform(made.program, "frame"), 0);
            self.copy = Some(made);
        }
        self.copy.clone().expect("made above")
    }

    /// The multisampled target of `slot` with storage for `size` and `samples`, made or made
    /// again.
    fn ensure_multisampled(
        &mut self,
        slot: Slot,
        size: (i32, i32),
        samples: u32,
    ) -> Result<(), String> {
        let gl = &self.gl;
        let target =
            self.multisampled.slots[slot as usize].get_or_insert_with(|| MultisampledTarget {
                framebuffer: gl.gen_framebuffer(),
                colour: gl.gen_renderbuffer(),
                depth: gl.gen_renderbuffer(),
                made: ((0, 0), 0),
                depth_is_new: true,
            });
        if target.made == (size, samples) {
            return Ok(());
        }
        gl.bind_renderbuffer(RENDERBUFFER, target.colour);
        gl.renderbuffer_storage_multisample(RENDERBUFFER, samples, RGBA8, size.0, size.1);
        gl.bind_renderbuffer(RENDERBUFFER, target.depth);
        gl.renderbuffer_storage_multisample(
            RENDERBUFFER,
            samples,
            DEPTH_COMPONENT24,
            size.0,
            size.1,
        );
        gl.bind_framebuffer(FRAMEBUFFER, target.framebuffer);
        gl.framebuffer_renderbuffer(FRAMEBUFFER, 0x8CE0, target.colour);
        gl.framebuffer_renderbuffer(FRAMEBUFFER, 0x8D00, target.depth);
        let complete = gl.framebuffer_status(FRAMEBUFFER) == FRAMEBUFFER_COMPLETE;
        gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
        target.made = (size, samples);
        target.depth_is_new = true;
        if complete {
            Ok(())
        } else {
            Err(format!(
                "the multisampled frame buffer object of {samples} samples is not complete"
            ))
        }
    }

    /// Tells the game's side what this context takes: on a desktop one, what the driver has; on
    /// ES and the browser's, nothing.
    pub(super) fn note_sampling_limits(&self) {
        use crate::render::sampling::{Limits, set_limits};
        set_limits(if self.gl.is_desktop() {
            Limits {
                anisotropy: self.gl.max_anisotropy(),
                samples: self.gl.max_samples(),
            }
        } else {
            Limits::NONE
        });
    }
}
