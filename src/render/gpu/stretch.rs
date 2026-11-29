//! The frame's picture stretched to a smaller one on the card: a texture made from the screen (the
//! rear-view mirror's) reads a few thousand pixels of it, not the whole frame's millions. Either
//! brought back at that size (`read_stretched`, which waits for the card), or kept on the card as the
//! mirror's picture (`MirrorPicture`: captured, copied and loaded into the video texture there, with
//! the smaller levels mipmapping asks for).

use super::{
    CachedTexture, Gpu, Held, MIP_DOWN_FRAG, Pipeline, STRETCH_FRAG, Target, Texture, log,
    texture_levels,
};
use crate::platform::ffi::sdl_gpu::{self, TextureUsage, Transfer, TransferUsage};
use crate::render::TextureId;
use crate::render::mirror::MirrorBackend;
use rc2k_core::gfx::mirror_picture::MirrorStages;

/// The target and the buffer for stretched pictures of one size.
pub struct Stretched {
    /// The stretched picture's width and height.
    size: (u32, u32),
    target: Texture,
    transfer: Transfer,
}

impl Stretched {
    pub fn release(self, device: sdl_gpu::Device) {
        device.release_texture(self.target);
        device.release_transfer(self.transfer);
    }
}

/// The rear-view mirror's picture kept on the card, at its size.
pub struct MirrorPicture {
    size: (u32, u32),
    stages: MirrorStages<Texture>,
    /// The smaller levels of the picture being loaded, one texture each (level 1 first), made
    /// when the textures have their smaller levels.
    smaller: Vec<Texture>,
}

impl MirrorPicture {
    pub fn release(self, device: sdl_gpu::Device) {
        for texture in self.stages.textures().into_iter().chain(self.smaller) {
            device.release_texture(texture);
        }
    }
}

impl Gpu {
    /// The pipeline that stretches the frame, made when first asked for.
    fn stretch_pipeline(&mut self) -> Result<Pipeline, String> {
        if self.stretch.is_none() {
            // The same pipeline as the video's planes (the whole target, no blending), one
            // uniform (the picture's size).
            self.stretch = self.make_plane_pipeline(STRETCH_FRAG, super::COLOUR_FORMAT, 1)?;
        }
        Ok(self.stretch)
    }

    /// The targets for stretched pictures of `size`, made when there are none or the size
    /// changed.
    fn stretched_for(&mut self, size: (u32, u32)) -> Result<(), String> {
        if self.stretched.as_ref().is_some_and(|s| s.size == size) {
            return Ok(());
        }
        if let Some(old) = self.stretched.take() {
            old.release(self.device);
        }
        let target = self.make_texture(size.0, size.1, TextureUsage::COLOUR_TARGET)?;
        let transfer = match self.make_transfer(TransferUsage::Download, size.0 * size.1 * 4) {
            Ok(transfer) => transfer,
            Err(why) => {
                self.device.release_texture(target);
                return Err(why);
            }
        };
        self.stretched = Some(Stretched {
            size,
            target,
            transfer,
        });
        Ok(())
    }

    /// The two textures of the mirror's picture at `size`, made when there are none or the size
    /// changed.
    fn mirror_for(&mut self, size: (u32, u32)) -> Result<(), String> {
        if self.mirror.as_ref().is_some_and(|m| m.size == size) {
            return Ok(());
        }
        if let Some(old) = self.mirror.take() {
            old.release(self.device);
        }
        let usage = TextureUsage::COLOUR_TARGET | TextureUsage::SAMPLER;
        let first = self.make_texture(size.0, size.1, usage)?;
        let second = match self.make_texture(size.0, size.1, usage) {
            Ok(texture) => texture,
            Err(why) => {
                self.device.release_texture(first);
                return Err(why);
            }
        };
        self.mirror = Some(MirrorPicture {
            size,
            stages: MirrorStages::new(first, second),
            smaller: Vec::new(),
        });
        Ok(())
    }

    /// The textures for the mirror's smaller levels, made when there are none.
    fn mirror_levels(&mut self) -> Result<(), String> {
        let Some(mirror) = self.mirror.as_ref().filter(|m| m.smaller.is_empty()) else {
            return Ok(());
        };
        let size = (mirror.size.0 as usize, mirror.size.1 as usize);
        let usage = TextureUsage::COLOUR_TARGET | TextureUsage::SAMPLER;
        let mut made = Vec::new();
        for level in 1..texture_levels::level_count(size.0, size.1) {
            let side = |full| texture_levels::side_at(full, level) as u32;
            match self.make_texture(side(size.0), side(size.1), usage) {
                Ok(texture) => made.push(texture),
                Err(why) => {
                    for texture in made {
                        self.device.release_texture(texture);
                    }
                    return Err(why);
                }
            }
        }
        if let Some(mirror) = self.mirror.as_mut() {
            mirror.smaller = made;
        }
        Ok(())
    }

    /// The pipeline that makes a smaller level from the one above, made when first asked for.
    fn mip_down_pipeline(&mut self) -> Result<Pipeline, String> {
        if self.mip_down.is_none() {
            self.mip_down = self.make_plane_pipeline(MIP_DOWN_FRAG, super::COLOUR_FORMAT, 0)?;
        }
        Ok(self.mip_down)
    }

    /// The frame's end, ready to be stretched to `size`: whether it can be (`false`, with nothing
    /// done, when the frame is not `screen` pixels: the caller's picture is of another size than
    /// the card's).
    fn finish_for_stretch(
        &mut self,
        rows: Option<Vec<bool>>,
        canvas: &mut [u8],
        screen: (u32, u32),
        size: (u32, u32),
    ) -> Result<bool, String> {
        if screen != (self.width, self.height) || size.0 == 0 || size.1 == 0 {
            return Ok(false);
        }
        self.finish_frame(rows, canvas)?;
        // The frame comes as its own picture: the larger 3D of the frame so far is dropped.
        self.frame_high = None;
        self.high_shown = false;
        Ok(true)
    }

    /// The frame (`self.colour`) stretched into `target` of `size` pixels, each pixel the
    /// frame's at its place scaled down in whole numbers, its alpha full, in `buffer`.
    fn stretch_into(
        &mut self,
        buffer: &sdl_gpu::CommandBuffer,
        target: Texture,
        size: (u32, u32),
    ) -> Result<(), String> {
        let pipeline = self.stretch_pipeline()?;
        let pass = buffer.begin_plain_pass(target);
        buffer.push_fragment_uniform(0, &[size.0, size.1, 0, 0, 0, 0, 0, 0]);
        pass.set_viewport(size.0 as f32, size.1 as f32);
        pass.bind_pipeline(pipeline);
        pass.bind_fragment_sampler(self.colour, self.nearest);
        pass.draw(3, 0);
        pass.end();
        Ok(())
    }

    /// The frame's end, then its picture stretched to `size` pixels (each pixel the frame's at
    /// its place scaled down in whole numbers) and brought back as BGRA bytes, rows top first
    /// (the card's work so far is waited for). The canvas is left as `finish_frame` leaves it.
    /// `None`, with nothing done, when the frame is not `screen` pixels.
    pub fn read_stretched(
        &mut self,
        rows: Option<Vec<bool>>,
        canvas: &mut [u8],
        screen: (u32, u32),
        size: (u32, u32),
    ) -> Result<Option<Vec<u8>>, String> {
        if !self.finish_for_stretch(rows, canvas, screen, size)? {
            return Ok(None);
        }
        self.stretched_for(size)?;
        let Some(stretched) = self.stretched.as_ref() else {
            return Err("no stretched picture".into());
        };
        let (target, transfer) = (stretched.target, stretched.transfer);
        let buffer = self.device.acquire_command_buffer()?;
        self.stretch_into(&buffer, target, size)?;
        let copy = buffer.begin_copy_pass();
        copy.download_texture(target, size.0, size.1, transfer);
        copy.end();
        buffer.submit_and_wait(self.device)?;
        let mut picture = vec![0u8; (size.0 * size.1 * 4) as usize];
        self.device.read_transfer(transfer, &mut picture)?;
        Ok(Some(picture))
    }

    /// The frame's end, then the mirror's picture taken from it: stretched into a texture of the
    /// card's own, nothing brought back and nothing waited for. `false`, with nothing done, when
    /// the card cannot keep it: the frame is not `screen` pixels or a check draws the frame
    /// twice (the caller reads the picture back as `read_stretched` does).
    pub fn stretch_for_mirror(
        &mut self,
        rows: Option<Vec<bool>>,
        canvas: &mut [u8],
        screen: (u32, u32),
        size: (u32, u32),
    ) -> Result<bool, String> {
        if self.check.is_some() || !self.finish_for_stretch(rows, canvas, screen, size)? {
            return Ok(false);
        }
        self.mirror_for(size)?;
        let Some(mirror) = self.mirror.as_mut() else {
            return Err("no mirror picture".into());
        };
        let target = mirror.stages.capture();
        let buffer = self.device.acquire_command_buffer()?;
        self.stretch_into(&buffer, target, size)?;
        buffer.submit()?;
        Ok(true)
    }

    /// The mirror's copy: the picture last captured is the one a load takes from now on.
    pub fn promote_mirror(&mut self) {
        if let Some(mirror) = self.mirror.as_mut() {
            mirror.stages.copy();
        }
    }

    /// The mirror's copy loaded into the picture of the video texture `video` (`size` pixels),
    /// on the card, with its smaller levels when the textures have them. `false`, with nothing
    /// done, when there is no copy yet or the picture is of another size.
    pub fn load_mirror_picture(
        &mut self,
        video: TextureId,
        size: (u32, u32),
    ) -> Result<bool, String> {
        // Whatever the game wrote to textures before is taken in first: the load is the last word
        // on this one's picture, and a note of an earlier write must not bring its bytes up over it.
        self.take_changes();
        let Some(mirror) = self.mirror.as_ref().filter(|m| m.size == size) else {
            return Ok(false);
        };
        let Some(source) = mirror.stages.loaded() else {
            return Ok(false);
        };
        let levels = if self.mip_levels {
            texture_levels::level_count(size.0 as usize, size.1 as usize) as u32
        } else {
            1
        };
        let size_held = (size.0 as usize, size.1 as usize);
        let usable =
            self.flusher.textures.get(&video).is_some_and(|t| {
                t.gpu.blit_target && t.size == size_held && t.gpu.levels == levels
            });
        if !usable {
            let texture = self.make_picture_texture_for(
                size.0,
                size.1,
                TextureUsage::SAMPLER | TextureUsage::COLOUR_TARGET,
            )?;
            let made = CachedTexture {
                texture,
                levels,
                blit_target: true,
            };
            if let Some(old) = self
                .flusher
                .textures
                .insert(video, Held::fresh(size_held, made))
            {
                self.device.release_texture(old.gpu.texture);
            }
        }
        let Some(target) = self.flusher.textures.get(&video).map(|t| t.gpu.texture) else {
            return Err("no texture for the mirror".into());
        };
        let buffer = self.device.acquire_command_buffer()?;
        buffer.blit(source, size, target, size, false);
        if levels > 1 {
            self.make_smaller_levels(&buffer, source, target)?;
        }
        buffer.submit()?;
        if let Some(cached) = self.flusher.textures.get_mut(&video) {
            cached.stale = false;
        }
        Ok(true)
    }

    /// The smaller levels of `source` (the mirror's picture) made in `buffer`, each from the one
    /// above, and put into the levels of `target`.
    fn make_smaller_levels(
        &mut self,
        buffer: &sdl_gpu::CommandBuffer,
        source: Texture,
        target: Texture,
    ) -> Result<(), String> {
        self.mirror_levels()?;
        let pipeline = self.mip_down_pipeline()?;
        let Some(mirror) = self.mirror.as_ref() else {
            return Err("no mirror picture".into());
        };
        let mut above = source;
        for (n, &level) in mirror.smaller.iter().enumerate() {
            let size = (
                texture_levels::side_at(mirror.size.0 as usize, n + 1) as u32,
                texture_levels::side_at(mirror.size.1 as usize, n + 1) as u32,
            );
            let pass = buffer.begin_plain_pass(level);
            pass.set_viewport(size.0 as f32, size.1 as f32);
            pass.bind_pipeline(pipeline);
            pass.bind_fragment_sampler(above, self.nearest);
            pass.draw(3, 0);
            pass.end();
            buffer.blit_into_level(level, size, target, n as u32 + 1, size, false);
            above = level;
        }
        Ok(())
    }
}

impl MirrorBackend for Gpu {
    fn capture_mirror(&mut self, target: &Target, canvas: &mut [u8], size: (u32, u32)) -> bool {
        let rows = crate::render::canvas_rows::written_rows(target, canvas);
        let screen = (target.width as u32, target.height as u32);
        match self.stretch_for_mirror(Some(rows), canvas, screen, size) {
            Ok(kept) => kept,
            Err(why) => {
                log(&format!("render: the mirror's picture was not kept: {why}"));
                false
            }
        }
    }

    fn copy_mirror(&mut self) {
        self.promote_mirror();
    }

    fn load_mirror(&mut self, video: TextureId, size: (u32, u32)) -> bool {
        match self.load_mirror_picture(video, size) {
            Ok(loaded) => loaded,
            Err(why) => {
                log(&format!(
                    "render: the mirror's picture was not loaded: {why}"
                ));
                false
            }
        }
    }
}
