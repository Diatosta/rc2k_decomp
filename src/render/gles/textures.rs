//! The game's textures on the GPU: the layered arrays by size, their levels, and the uploads.

use super::*;

impl Gpu {
    /// A new array of `capacity` layers of `size`, bound on the active unit.
    pub(super) fn make_array(
        &self,
        (width, height): (usize, usize),
        capacity: i32,
    ) -> TextureArray {
        let gl = &self.gl;
        let name = gl.gen_texture();
        gl.bind_texture(TEXTURE_2D_ARRAY, name);
        gl.tex_image_3d_empty(0x8058, width as i32, height as i32, capacity);
        // One level, which the sampler objects' filters read alone, until a batch asks for more.
        gl.tex_parameter(TEXTURE_2D_ARRAY, 0x813D, 0);
        let mut array = TextureArray {
            name,
            capacity,
            next: 0,
            free: Vec::new(),
            levelled: false,
        };
        if self.mip_levels {
            self.allocate_levels(&mut array, (width, height));
        }
        array
    }

    /// The smaller levels of the bound array of `size` made room for (the layers' own are
    /// uploaded with each texture, or made at once by `level_arrays`).
    pub(super) fn allocate_levels(
        &self,
        array: &mut TextureArray,
        (width, height): (usize, usize),
    ) {
        let gl = &self.gl;
        let count = texture_levels::level_count(width, height);
        for level in 1..count {
            gl.tex_image_3d_level_empty(
                level as i32,
                0x8058,
                texture_levels::side_at(width, level) as i32,
                texture_levels::side_at(height, level) as i32,
                array.capacity,
            );
        }
        gl.tex_parameter(TEXTURE_2D_ARRAY, 0x813D, count as i32 - 1);
        array.levelled = true;
    }

    /// Every array given its smaller levels, made from the layers it holds: the first time a
    /// batch asks for mipmapping.
    pub(super) fn level_arrays(&mut self) {
        self.mip_levels = true;
        self.level_bigs();
        let sizes: Vec<_> = self.arrays.keys().copied().collect();
        for size in sizes {
            let Some(mut array) = self.arrays.remove(&size) else {
                continue;
            };
            self.gl.bind_texture(TEXTURE_2D_ARRAY, array.name);
            if !array.levelled {
                self.allocate_levels(&mut array, size);
                self.gl.generate_mipmap_array();
            }
            self.arrays.insert(size, array);
        }
    }

    /// A layer of the array of `size` for a new texture: one given back, a new one, or (the
    /// array full) one of a new array twice its size, the old one's layers copied into it.
    pub(super) fn new_layer(&mut self, size: (usize, usize)) -> i32 {
        if !self.arrays.contains_key(&size) {
            let array = self.make_array(size, FIRST_LAYERS);
            self.arrays.insert(size, array);
        }
        let full = self
            .arrays
            .get(&size)
            .is_some_and(|a| a.free.is_empty() && a.next == a.capacity);
        if full {
            self.grow(size);
        }
        let Some(array) = self.arrays.get_mut(&size) else {
            unreachable!("made above");
        };
        array.free.pop().unwrap_or_else(|| {
            array.next += 1;
            array.next - 1
        })
    }

    /// The array of `size` twice as big, its textures kept.
    pub(super) fn grow(&mut self, size: (usize, usize)) {
        let Some(old) = self.arrays.remove(&size) else {
            return;
        };
        let started = std::time::Instant::now();
        let mut bigger = self.make_array(size, old.capacity * 2);
        if KEEPS_PICTURES {
            self.send_again(&bigger, size);
        } else {
            self.copy_layers(&old, &bigger, size);
        }
        self.gl.delete_texture(old.name);
        (bigger.next, bigger.free) = (old.next, old.free);
        log(&format!(
            "render: the array of {} x {} grew from {} to {} layers in {:.1} ms",
            size.0,
            size.1,
            old.capacity,
            bigger.capacity,
            started.elapsed().as_secs_f64() * 1000.0
        ));
        self.arrays.insert(size, bigger);
    }

    /// The kept pictures of the textures of `size` into their layers of `array`. (The mirror's have
    /// none: they are drawn anew before they are next seen.)
    fn send_again(&self, array: &TextureArray, size: (usize, usize)) {
        for texture in self.textures.values() {
            if (texture.width, texture.height) == size
                && let Some(picture) = &texture.picture
            {
                self.fill_layer(array, texture.layer, size, picture);
            }
        }
    }

    /// `old`'s layers copied by the GPU into `bigger`, both of `size`.
    fn copy_layers(&self, old: &TextureArray, bigger: &TextureArray, size: (usize, usize)) {
        let gl = &self.gl;
        gl.bind_texture(TEXTURE_2D_ARRAY, bigger.name);
        gl.bind_framebuffer(READ_FRAMEBUFFER, self.copy_framebuffer);
        for layer in 0..old.next {
            gl.framebuffer_texture_layer(READ_FRAMEBUFFER, old.name, layer);
            gl.copy_into_layer(layer, size.0 as i32, size.1 as i32);
        }
        gl.bind_framebuffer(READ_FRAMEBUFFER, 0);
        if bigger.levelled {
            // Only level 0 was copied.
            gl.generate_mipmap_array();
        }
    }

    /// The two arrays a pass whose textures are of `class` reads, onto units `unit` and
    /// `unit + 1` (the active unit left at `unit + 1`): the game's textures by size, or a big
    /// picture's array with the game's copy's.
    pub(super) fn bind_arrays(&self, unit: u32, class: ArrayClass) {
        let name = |size| self.arrays.get(&size).map_or(0, |a| a.name);
        let (a, b) = match class {
            ArrayClass::Main => (name(MAIN_SIZES[0]), name(MAIN_SIZES[1])),
            ArrayClass::Sized(width, height) => (name((width, height)), 0),
            ArrayClass::Big { texture, copy, .. } => (
                self.bigs
                    .get(&texture)
                    .and_then(big_pictures::BigState::array)
                    .unwrap_or(0),
                name(copy),
            ),
        };
        let gl = &self.gl;
        gl.active_texture(TEXTURE0 + unit);
        gl.bind_texture(TEXTURE_2D_ARRAY, a);
        gl.active_texture(TEXTURE0 + unit + 1);
        gl.bind_texture(TEXTURE_2D_ARRAY, b);
    }

    pub(super) fn bring_texture_up(&mut self, note: &TextureNote, bytes: &[u8]) {
        crate::render::COUNTERS
            .uploads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        crate::render::COUNTERS
            .upload_bytes
            .fetch_add(bytes.len() as u64, std::sync::atomic::Ordering::Relaxed);
        let size = (note.width, note.height);
        let known = self
            .textures
            .get(&note.pixels)
            .map(|t| ((t.width, t.height), t.layer));
        let layer = match known {
            Some((was, layer)) if was == size => layer,
            Some((was, layer)) => {
                self.give_back(was, layer);
                self.new_layer(size)
            }
            None => self.new_layer(size),
        };
        if let Some(array) = self.arrays.get(&size) {
            self.fill_layer(array, layer, size, bytes);
        }
        self.textures.insert(
            note.pixels,
            CachedTexture {
                layer,
                width: note.width,
                height: note.height,
                picture: KEEPS_PICTURES.then(|| bytes.to_vec()),
            },
        );
        self.copy_brought_up(note, bytes);
    }

    /// `bytes`, a whole picture of `size`, into layer `layer` of `array`, with its smaller levels when
    /// the array has them. The array is left bound.
    fn fill_layer(
        &self,
        array: &TextureArray,
        layer: i32,
        (width, height): (usize, usize),
        bytes: &[u8],
    ) {
        let gl = &self.gl;
        gl.bind_texture(TEXTURE_2D_ARRAY, array.name);
        gl.tex_sub_image_layer(layer, width as i32, height as i32, bytes);
        if array.levelled {
            let whole = width * height * 4;
            let lower =
                texture_levels::lower_levels(&bytes[..whole.min(bytes.len())], width, height);
            for (n, level) in lower.iter().enumerate() {
                gl.tex_sub_image_layer_level(
                    n as i32 + 1,
                    layer,
                    level.width as i32,
                    level.height as i32,
                    &level.pixels,
                );
            }
        }
    }

    /// The textures whose memory is gone let go of.
    pub(super) fn forget(&mut self, gone: &[crate::render::TextureId]) {
        self.forget_bigs(gone);
        for pixels in gone {
            if let Some(texture) = self.textures.remove(pixels) {
                self.give_back((texture.width, texture.height), texture.layer);
            }
        }
    }

    /// A layer of the array of `size` free again.
    pub(super) fn give_back(&mut self, size: (usize, usize), layer: i32) {
        if let Some(array) = self.arrays.get_mut(&size) {
            array.free.push(layer);
        }
    }
}
