//! A 3D drawn smaller than the screen, enlarged over the screen with sharp scaling
//! (`rc2k_core::gfx::sharp_scaling`) in a pass of its own: the card's blit has only the nearest
//! pixel and the bilinear mean.

use super::{Gpu, Pipeline, SHARP_FRAG, Texture};
use crate::platform::ffi::sdl_gpu;

impl Gpu {
    /// The pipeline that enlarges with sharp scaling, made when first asked for.
    pub(super) fn sharp_pipeline(&mut self) -> Result<Pipeline, String> {
        if self.sharp.is_none() {
            // One sampled picture, one uniform (the sizes).
            self.sharp = self.make_plane_pipeline(SHARP_FRAG, super::COLOUR_FORMAT, 1)?;
        }
        Ok(self.sharp)
    }

    /// The top-left `drawn` pixels of `small` enlarged over the whole screen picture of `full`
    /// pixels, in `buffer`.
    pub(super) fn enlarge_sharp(
        &self,
        buffer: &sdl_gpu::CommandBuffer,
        small: Texture,
        drawn: (u32, u32),
        full: (u32, u32),
    ) {
        let sizes = [full.0, full.1, drawn.0, drawn.1].map(|n| (n as f32).to_bits());
        let pass = buffer.begin_plain_pass(self.colour);
        buffer.push_fragment_uniform(0, &[sizes[0], sizes[1], sizes[2], sizes[3], 0, 0, 0, 0]);
        pass.set_viewport(full.0 as f32, full.1 as f32);
        pass.bind_pipeline(self.sharp);
        pass.bind_fragment_sampler(small, self.smooth);
        pass.draw(3, 0);
        pass.end();
    }
}
