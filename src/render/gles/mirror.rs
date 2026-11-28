//! The rear-view mirror's picture on the GL (`render::mirror`): the frame stretched into layers of
//! its own and loaded from there into the layer of the texture the mirror is drawn with, all on
//! the card, with nothing brought back.

use super::*;
use crate::render::TextureId;
use rc2k_core::gfx::mirror_picture::MirrorStages;

/// The two layers of the mirror's picture, of one size, in the array of that size.
pub(super) struct MirrorLayers {
    size: (usize, usize),
    stages: MirrorStages<i32>,
}

impl Gpu {
    /// The mirror's layers for pictures of `size`, made when there are none or the size changed.
    fn mirror_layers_for(&mut self, size: (usize, usize)) {
        if self.mirror.as_ref().is_some_and(|m| m.size == size) {
            return;
        }
        if let Some(old) = self.mirror.take() {
            for layer in old.stages.textures() {
                self.give_back(old.size, layer);
            }
        }
        let (first, second) = (self.new_layer(size), self.new_layer(size));
        self.mirror = Some(MirrorLayers {
            size,
            stages: MirrorStages::new(first, second),
        });
    }

    /// The stretching program, made when first needed.
    fn stretch_quad(&mut self) -> &Quad {
        if self.stretch.is_none() {
            let made = self.quad(QUAD_VS, STRETCH_FS).unwrap_or_else(|why| {
                crate::fatal::raise::end(
                    "render::gles",
                    crate::errors::BadInput(Box::leak(why.into_boxed_str())),
                )
            });
            self.stretch = Some(made);
        }
        self.stretch.as_ref().expect("made above")
    }

    /// The target's picture, with the frame so far drawn, stretched to `size` into the layer the
    /// next copy takes.
    pub(super) fn mirror_capture(&mut self, size: (usize, usize)) {
        // The frame comes as its own picture: the larger 3D of the frame so far is dropped.
        self.frame_high = None;
        self.mirror_layers_for(size);
        let Some(layer) = self.mirror.as_mut().map(|m| m.stages.capture()) else {
            return;
        };
        let array = self.arrays.get(&size).map_or(0, |a| a.name);
        let (width, height) = (self.width, self.height);
        let quad = self.stretch_quad();
        let (program, flip) = (quad.program, quad.flip);
        let picture = self.uniform(program, "picture");
        let frame = self.uniform(program, "frame");
        self.plain_state();
        let gl = &self.gl;
        gl.bind_framebuffer(DRAW_FRAMEBUFFER, self.copy_framebuffer);
        gl.framebuffer_texture_layer(DRAW_FRAMEBUFFER, array, layer);
        gl.viewport(0, 0, size.0 as i32, size.1 as i32);
        gl.use_program(program);
        gl.uniform_1f(flip, 0.0);
        gl.uniform_1i(frame, 0);
        gl.uniform_2f(picture, size.0 as f32, size.1 as f32);
        gl.active_texture(TEXTURE0);
        gl.bind_texture(TEXTURE_2D, self.colour);
        gl.bind_sampler(0, 0);
        gl.draw_arrays(TRIANGLES, 0, 3);
        gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
        gl.viewport(0, 0, width, height);
    }

    /// The last capture is the one a load takes from now on.
    pub(super) fn mirror_copy(&mut self) {
        if let Some(mirror) = self.mirror.as_mut() {
            mirror.stages.copy();
        }
    }

    /// The copy loaded into the layer of the texture `video`, which is of `size`, with its smaller
    /// levels when the arrays have them.
    pub(super) fn mirror_load(&mut self, video: TextureId, size: (usize, usize)) {
        let Some(source) = self
            .mirror
            .as_ref()
            .filter(|m| m.size == size)
            .and_then(|m| m.stages.loaded())
        else {
            return;
        };
        let known = self
            .textures
            .get(&video)
            .map(|t| ((t.width, t.height), t.layer));
        let layer = match known {
            Some((was, layer)) if was == size => layer,
            Some((was, layer)) => {
                self.give_back(was, layer);
                self.new_layer(size)
            }
            None => self.new_layer(size),
        };
        self.textures.insert(
            video,
            CachedTexture {
                layer,
                width: size.0,
                height: size.1,
            },
        );
        let Some(array) = self.arrays.get(&size) else {
            return;
        };
        let (name, levelled) = (array.name, array.levelled);
        let gl = &self.gl;
        gl.bind_framebuffer(READ_FRAMEBUFFER, self.copy_framebuffer);
        gl.framebuffer_texture_layer(READ_FRAMEBUFFER, name, source);
        gl.bind_texture(TEXTURE_2D_ARRAY, name);
        gl.copy_into_layer(layer, size.0 as i32, size.1 as i32);
        if levelled {
            // The smaller levels from the picture just copied, as `bring_texture_up` makes them
            // from the game's pixels.
            gl.framebuffer_texture_layer(READ_FRAMEBUFFER, name, layer);
            let mut picture = vec![0u8; size.0 * size.1 * 4];
            gl.read_pixels(size.0 as i32, size.1 as i32, &mut picture);
            for (n, level) in texture_levels::lower_levels(&picture, size.0, size.1)
                .iter()
                .enumerate()
            {
                gl.tex_sub_image_layer_level(
                    n as i32 + 1,
                    layer,
                    level.width as i32,
                    level.height as i32,
                    &level.pixels,
                );
            }
        }
        gl.bind_framebuffer(READ_FRAMEBUFFER, 0);
        gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
    }
}
