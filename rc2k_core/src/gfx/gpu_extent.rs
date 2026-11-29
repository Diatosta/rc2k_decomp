//! What a graphics API call may touch on the GPU's side: the rules the safe wrappers apply
//! before a call reads or writes a texture or a vertex buffer, as the slices the caller holds
//! are checked on the CPU's side. A refused call carries the reason.

use std::collections::HashMap;
use std::fmt;

/// Why a call was refused: it would have gone past what the GPU holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtentRefused(pub String);

impl fmt::Display for ExtentRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A width and a height in pixels.
pub type PixelSize = (i64, i64);

/// Whether the rectangle of `size` at `at` lies inside a picture of `picture` pixels.
pub fn rectangle_inside(
    at: PixelSize,
    size: PixelSize,
    picture: PixelSize,
) -> Result<(), ExtentRefused> {
    let inside = |at: i64, size: i64, whole: i64| {
        at >= 0 && size >= 0 && at.checked_add(size).is_some_and(|end| end <= whole)
    };
    if inside(at.0, size.0, picture.0) && inside(at.1, size.1, picture.1) {
        Ok(())
    } else {
        Err(ExtentRefused(format!(
            "a {} x {} region at ({}, {}) is not inside a {} x {} texture",
            size.0, size.1, at.0, at.1, picture.0, picture.1
        )))
    }
}

/// The size of mipmap level `level` of a texture of `size`: each level halves, to one pixel.
pub fn level_size(size: PixelSize, level: u32) -> PixelSize {
    let halved = |side: i64| (side >> level.min(62)).max(1);
    (halved(size.0), halved(size.1))
}

/// The bytes of one component of an OpenGL vertex attribute of type `kind`.
fn component_bytes(kind: u32) -> Option<usize> {
    match kind {
        0x1400 | 0x1401 => Some(1), // BYTE, UNSIGNED_BYTE
        0x1402 | 0x1403 => Some(2), // SHORT, UNSIGNED_SHORT
        0x1404..=0x1406 => Some(4), // INT, UNSIGNED_INT, FLOAT
        _ => None,
    }
}

/// How many texture units the record follows.
const TEXTURE_UNITS: usize = 32;
/// The first texture unit's number.
const TEXTURE0: u32 = 0x84C0;
const TEXTURE_2D: u32 = 0x0DE1;
const ARRAY_BUFFER: u32 = 0x8892;
/// How many attributes of one vertex array the record follows (the GL guarantees 16).
const MAX_ATTRIBUTES: usize = 16;

/// A vertex attribute read from a buffer: where it starts and how far apart its vertices are.
#[derive(Clone, Copy, Debug)]
struct Attribute {
    buffer: u32,
    offset: usize,
    bytes: usize,
    stride: usize,
}

/// What an OpenGL context holds that a call can go past: the size of each 2D texture and
/// array buffer the wrapper saw sized, which texture is bound on each unit, and the attributes
/// of each vertex array. The GL's own state is the truth; this follows the calls that change it.
#[derive(Debug, Default)]
pub struct GlExtent {
    texture_sizes: HashMap<u32, PixelSize>,
    bound_textures: [u32; TEXTURE_UNITS],
    active_unit: usize,
    buffer_bytes: HashMap<u32, usize>,
    array_buffer: u32,
    vertex_array: u32,
    attributes: HashMap<u32, Vec<Attribute>>,
    /// How many vertices the bound vertex array's attributes hold; `None` after a change.
    vertices_held: Option<usize>,
}

impl GlExtent {
    pub fn new() -> GlExtent {
        GlExtent::default()
    }

    /// `glActiveTexture`.
    pub fn active_texture(&mut self, unit: u32) {
        // A unit past the record's is followed as none: nothing is bound there.
        self.active_unit = unit
            .checked_sub(TEXTURE0)
            .map_or(TEXTURE_UNITS, |n| n as usize);
    }

    /// `glBindTexture`.
    pub fn bind_texture(&mut self, target: u32, name: u32) {
        if target == TEXTURE_2D
            && let Some(bound) = self.bound_textures.get_mut(self.active_unit)
        {
            *bound = name;
        }
    }

    /// `glTexImage2D` of the 2D texture bound on the active unit: it now has `size`.
    pub fn texture_sized(&mut self, size: PixelSize) {
        if let Some(&name) = self.bound_textures.get(self.active_unit)
            && name != 0
        {
            self.texture_sizes.insert(name, size);
        }
    }

    /// `glDeleteTextures`.
    pub fn delete_texture(&mut self, name: u32) {
        self.texture_sizes.remove(&name);
        for bound in &mut self.bound_textures {
            if *bound == name {
                *bound = 0;
            }
        }
    }

    /// Whether `glTexSubImage2D` of `size` at `at` stays inside the bound 2D texture.
    pub fn sub_image_allowed(&self, at: PixelSize, size: PixelSize) -> Result<(), ExtentRefused> {
        let texture = self
            .bound_textures
            .get(self.active_unit)
            .and_then(|name| self.texture_sizes.get(name))
            .ok_or_else(|| {
                ExtentRefused("no sized 2D texture is bound to take a picture".into())
            })?;
        rectangle_inside(at, size, *texture)
    }

    /// `glBindBuffer`.
    pub fn bind_buffer(&mut self, target: u32, name: u32) {
        if target == ARRAY_BUFFER {
            self.array_buffer = name;
        }
    }

    /// `glBufferData` on `target`: the bound buffer now holds `bytes`.
    pub fn buffer_sized(&mut self, target: u32, bytes: usize) {
        if target == ARRAY_BUFFER && self.array_buffer != 0 {
            self.buffer_bytes.insert(self.array_buffer, bytes);
            self.vertices_held = None;
        }
    }

    /// `glDeleteBuffers`.
    pub fn delete_buffer(&mut self, name: u32) {
        self.buffer_bytes.remove(&name);
        if self.array_buffer == name {
            self.array_buffer = 0;
        }
        self.vertices_held = None;
    }

    /// `glBindVertexArray`.
    pub fn bind_vertex_array(&mut self, name: u32) {
        if self.vertex_array != name {
            self.vertex_array = name;
            self.vertices_held = None;
        }
    }

    /// `glDeleteVertexArrays`.
    pub fn delete_vertex_array(&mut self, name: u32) {
        self.attributes.remove(&name);
        if self.vertex_array == name {
            self.vertex_array = 0;
        }
        self.vertices_held = None;
    }

    /// `glVertexAttribPointer` of attribute `index`: `count` components of type `kind` read
    /// from the bound array buffer at byte `offset`, `stride` bytes apart (0: packed).
    pub fn attribute(
        &mut self,
        index: u32,
        count: i32,
        kind: u32,
        stride: i32,
        offset: usize,
    ) -> Result<(), ExtentRefused> {
        let refused = |why: &str| Err(ExtentRefused(format!("vertex attribute {index}: {why}")));
        if self.array_buffer == 0 {
            return refused("no array buffer is bound");
        }
        let Some(component) = component_bytes(kind) else {
            return refused("a type with no known size");
        };
        let (Ok(count), Ok(stride)) = (usize::try_from(count), usize::try_from(stride)) else {
            return refused("a negative count or stride");
        };
        if !(1..=4).contains(&count) {
            return refused("not one to four components");
        }
        let bytes = count * component;
        let attribute = Attribute {
            buffer: self.array_buffer,
            offset,
            bytes,
            stride: if stride == 0 { bytes } else { stride },
        };
        let attributes = self.attributes.entry(self.vertex_array).or_default();
        let slot = index as usize;
        if slot >= MAX_ATTRIBUTES {
            return refused("past the attributes the record follows");
        }
        if attributes.len() <= slot {
            // An attribute never set holds no buffer: nothing is read through it.
            attributes.resize(
                slot + 1,
                Attribute {
                    buffer: 0,
                    offset: 0,
                    bytes: 0,
                    stride: 0,
                },
            );
        }
        attributes[slot] = attribute;
        self.vertices_held = None;
        Ok(())
    }

    /// Whether `glDrawArrays` of `count` vertices from `first` reads inside the buffers the
    /// bound vertex array's attributes come from.
    pub fn draw_allowed(&mut self, first: i32, count: i32) -> Result<(), ExtentRefused> {
        let (Ok(first), Ok(count)) = (usize::try_from(first), usize::try_from(count)) else {
            return Err(ExtentRefused(
                "a draw with a negative first or count".into(),
            ));
        };
        let held = match self.vertices_held {
            Some(held) => held,
            None => {
                let held = self.vertices_in_buffers();
                self.vertices_held = Some(held);
                held
            }
        };
        if first.checked_add(count).is_some_and(|end| end <= held) {
            Ok(())
        } else {
            Err(ExtentRefused(format!(
                "a draw of {count} vertices from {first} when the buffers hold {held}"
            )))
        }
    }

    /// How many vertices the bound vertex array's attributes can all read: the least of what
    /// each attribute's buffer holds (no limit with no attribute).
    fn vertices_in_buffers(&self) -> usize {
        let Some(attributes) = self.attributes.get(&self.vertex_array) else {
            return usize::MAX;
        };
        attributes
            .iter()
            .filter(|attribute| attribute.bytes != 0)
            .map(|attribute| {
                let buffer = self
                    .buffer_bytes
                    .get(&attribute.buffer)
                    .copied()
                    .unwrap_or(0);
                match buffer.checked_sub(attribute.offset + attribute.bytes) {
                    Some(room) => room / attribute.stride + 1,
                    None => 0,
                }
            })
            .min()
            .unwrap_or(usize::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_is_inside_only_when_its_end_is() {
        assert!(rectangle_inside((0, 0), (4, 4), (4, 4)).is_ok());
        assert!(rectangle_inside((2, 3), (2, 1), (4, 4)).is_ok());
        assert!(rectangle_inside((3, 0), (2, 1), (4, 4)).is_err());
        assert!(rectangle_inside((-1, 0), (1, 1), (4, 4)).is_err());
        assert!(rectangle_inside((0, 0), (-1, 1), (4, 4)).is_err());
        assert!(rectangle_inside((i64::MAX, 0), (2, 1), (4, 4)).is_err());
    }

    #[test]
    fn a_level_halves_down_to_one_pixel() {
        assert_eq!(level_size((256, 64), 0), (256, 64));
        assert_eq!(level_size((256, 64), 3), (32, 8));
        assert_eq!(level_size((256, 64), 7), (2, 1));
        assert_eq!(level_size((256, 64), 40), (1, 1));
    }

    #[test]
    fn a_sub_image_stays_inside_the_bound_texture() {
        let mut extent = GlExtent::new();
        assert!(extent.sub_image_allowed((0, 0), (1, 1)).is_err());
        extent.active_texture(TEXTURE0);
        extent.bind_texture(TEXTURE_2D, 7);
        extent.texture_sized((16, 8));
        assert!(extent.sub_image_allowed((0, 0), (16, 8)).is_ok());
        assert!(extent.sub_image_allowed((0, 1), (16, 8)).is_err());
        extent.active_texture(TEXTURE0 + 1);
        assert!(extent.sub_image_allowed((0, 0), (1, 1)).is_err());
        extent.active_texture(TEXTURE0);
        extent.delete_texture(7);
        assert!(extent.sub_image_allowed((0, 0), (1, 1)).is_err());
    }

    #[test]
    fn a_draw_stays_inside_every_attributes_buffer() {
        let mut extent = GlExtent::new();
        extent.bind_vertex_array(1);
        // No attribute: nothing is read.
        assert!(extent.draw_allowed(0, 3).is_ok());
        extent.bind_buffer(ARRAY_BUFFER, 5);
        assert!(extent.attribute(0, 4, 0x1406, 32, 0).is_ok());
        assert!(extent.attribute(3, 2, 0x1406, 32, 24).is_ok());
        // The buffer is sized after the attributes, as the game does.
        extent.buffer_sized(ARRAY_BUFFER, 96);
        assert!(extent.draw_allowed(0, 3).is_ok());
        assert!(extent.draw_allowed(1, 3).is_err());
        assert!(extent.draw_allowed(-1, 1).is_err());
        extent.buffer_sized(ARRAY_BUFFER, 128);
        assert!(extent.draw_allowed(1, 3).is_ok());
        assert!(extent.draw_allowed(i32::MAX, 2).is_err());
        // Another vertex array has its own attributes.
        extent.bind_vertex_array(2);
        assert!(extent.draw_allowed(0, 1000).is_ok());
        extent.bind_vertex_array(1);
        extent.delete_buffer(5);
        assert!(extent.draw_allowed(0, 1).is_err());
    }

    #[test]
    fn an_attribute_with_no_buffer_or_a_bad_shape_is_refused() {
        let mut extent = GlExtent::new();
        assert!(extent.attribute(0, 4, 0x1406, 0, 0).is_err());
        extent.bind_buffer(ARRAY_BUFFER, 1);
        assert!(extent.attribute(0, 5, 0x1406, 0, 0).is_err());
        assert!(extent.attribute(0, 4, 0x9999, 0, 0).is_err());
        assert!(extent.attribute(0, 4, 0x1406, -1, 0).is_err());
        assert!(extent.attribute(16, 4, 0x1406, 0, 0).is_err());
        // Packed: a stride of 0 is the attribute's own size.
        assert!(extent.attribute(0, 2, 0x1406, 0, 0).is_ok());
        extent.buffer_sized(ARRAY_BUFFER, 16);
        assert!(extent.draw_allowed(0, 2).is_ok());
        assert!(extent.draw_allowed(0, 3).is_err());
    }
}
