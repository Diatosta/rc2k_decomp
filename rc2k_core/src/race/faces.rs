//! The course's faces as the frame draws them: a 0x40-byte face record (kind and flags, object,
//! switches, four scene points, lights, and the second triangle's kind and object); its
//! corners, switches, texture
//! coordinates, normals, hide masks, gathering, depths and materials.

use crate::Invalid;
use crate::scene::polygon_mode::PolygonMode;

/// A face record's size.
pub const FACE_BYTES: usize = 0x40;
/// How many textures a stage can have: a face's texture number is a byte, and the four high bits of
/// each of a drawn face's two numbers go in `HIGH_TEXTURES_AT`, so the numbers run to 0xFFF; the
/// texture tables take `MOST_TEXTURES` (the game's texture slots).
pub const MOST_TEXTURES: usize = 1024;
/// How many textures a stage without the extended format has (the numbers that fit a byte).
pub const BYTE_TEXTURES: usize = 256;
/// Where a drawn face keeps the high four bits of its texture number (low nibble) and of its
/// second texture's (high nibble). None of the 1.03 million drawn faces of the game's stages uses
/// the byte; a marker face keeps its check there, so only drawn faces are read that way.
pub const HIGH_TEXTURES_AT: usize = 0x26;

/// A corner that is not there (a triangle's fourth).
pub const NO_CORNER: u32 = u32::MAX;
/// The kind byte of the faces whose lights `reset_lights` clears (and of the lit ones).
pub const LIT_KIND: u8 = 0xFF;

/// The faces the course memory's count may give.
pub const MOST_FACES: u32 = 0x10_0000;

/// The faces a course held in memory has room for (0x40 bytes each, 32 MB): a course file's room is
/// smaller (`loading::FIRST_PART`).
pub const ROOM_FACES: usize = 0x8_0000;

/// Refuses a face count of none (a loop over it would count round) or 0x100000 or more.
pub fn check_face_count(count: u32) -> Result<(), Invalid> {
    if count == 0 || count >= MOST_FACES {
        return Err(Invalid(
            "no faces, or 0x100000 or more: the original counts round",
        ));
    }
    Ok(())
}

/// Where the course layout puts the course's parts: from the course memory + 0x100, the 0x20-byte
/// records, the faces, the points, what follows and its offset from the memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CourseLayout {
    pub records: u32,
    pub faces: u32,
    pub points: u32,
    pub after: u32,
    pub after_offset: u32,
}

impl CourseLayout {
    /// The header's size before the records.
    pub const HEADER: u32 = 0x100;

    /// Lays out from the memory's address and the three counts (products wrap).
    pub fn of(memory: u32, records: u32, faces: u32, points: u32) -> Self {
        let first = memory.wrapping_add(Self::HEADER);
        let face_at = first.wrapping_add(records.wrapping_mul(0x20));
        let point_at = face_at.wrapping_add(faces.wrapping_mul(FACE_BYTES as u32));
        let after = point_at.wrapping_add(points.wrapping_mul(12));
        Self {
            records: first,
            faces: face_at,
            points: point_at,
            after,
            after_offset: after.wrapping_sub(memory),
        }
    }

    /// The five dwords as the course memory keeps them.
    pub fn dwords(&self) -> [u32; 5] {
        [
            self.records,
            self.faces,
            self.points,
            self.after,
            self.after_offset,
        ]
    }
}

/// A drawn face's texture number: its byte and the high bits. A face that is not drawn (its
/// "texture" is the scene object it shows) has the byte alone.
pub fn texture_of(face: &[u8; FACE_BYTES]) -> u16 {
    if takes_normals(face[0]) {
        u16::from(face[1]) | u16::from(face[HIGH_TEXTURES_AT] & 0xF) << 8
    } else {
        u16::from(face[1])
    }
}

/// A drawn face's second texture number (as `texture_of`).
pub fn second_texture_of(face: &[u8; FACE_BYTES]) -> u16 {
    if takes_normals(face[0]) {
        u16::from(face[0x21]) | u16::from(face[HIGH_TEXTURES_AT] >> 4) << 8
    } else {
        u16::from(face[0x21])
    }
}

/// A drawn face's two texture numbers put in its bytes. Refused: a number of `MOST_TEXTURES` or
/// more.
pub fn set_textures(face: &mut [u8; FACE_BYTES], first: u16, second: u16) -> Result<(), Invalid> {
    if usize::from(first) >= MOST_TEXTURES || usize::from(second) >= MOST_TEXTURES {
        return Err(Invalid("a texture number past the most a stage can have"));
    }
    store_textures(face, first, second);
    Ok(())
}

/// The byte that holds the high four bits of two texture numbers (below 0x1000).
pub fn high_textures_byte(first: u16, second: u16) -> u8 {
    ((first >> 8) & 0xF) as u8 | (((second >> 8) & 0xF) as u8) << 4
}

/// The two texture numbers (below 0x1000) put in a face's bytes; a face that is not drawn keeps
/// the high bits' byte as it is.
pub fn store_textures(face: &mut [u8; FACE_BYTES], first: u16, second: u16) {
    face[1] = first as u8;
    face[0x21] = second as u8;
    if takes_normals(face[0]) {
        face[HIGH_TEXTURES_AT] = high_textures_byte(first, second);
    }
}

/// Every drawn face's high texture bits cleared: a course file of the plain format has none, and
/// what such a file keeps in the byte is not read as them.
pub fn clear_high_textures(faces: &mut [u8]) {
    for face in faces.as_chunks_mut::<FACE_BYTES>().0 {
        if takes_normals(face[0]) {
            face[HIGH_TEXTURES_AT] = 0;
        }
    }
}

/// The faces whose normals are stored: kinds below 0x10.
pub fn takes_normals(kind: u8) -> bool {
    kind < 0x10
}

/// Whether two of the face's points (the fourth only when `quad`, asked only when the first three
/// have none alike) are the same in their low twelve bits.
pub fn repeated_points(points: [u32; 4], quad: impl FnOnce() -> bool) -> bool {
    let same = |x: usize, y: usize| (points[x] ^ points[y]) & 0xFFF == 0;
    same(0, 1) || same(0, 2) || same(1, 2) || (quad() && (same(0, 3) || same(1, 3) || same(2, 3)))
}

/// The switches word's bit for a face with repeated points.
pub const REPEATED: u16 = 0x200;

/// The switches word with `REPEATED` set or cleared.
pub fn with_repeated(word: u16, repeated: bool) -> u16 {
    if repeated {
        word | REPEATED
    } else {
        word & !REPEATED
    }
}

/// The two triangles' normal points (points 0, 1, 2 and 3, 2, 1) and where each normal's three
/// floats go in the record (`[usize; 3]` points, `[u32; 3]` record offsets).
pub const NORMAL_TRIANGLES: [([usize; 3], [u32; 3]); 2] = [
    ([0, 1, 2], [0x18, 0x30, 0x38]),
    ([3, 2, 1], [0x1C, 0x34, 0x3C]),
];

/// Whether a triangle's normal is made: all three points below the scene's point count.
pub fn normal_made(points: [u32; 3], count: u32) -> bool {
    points.iter().all(|&p| p < count)
}

/// A face of kind 0xFF gets its lights (the lit normals and the light marks) 0; others stay.
pub fn reset_lights(face: &mut [u8; FACE_BYTES]) {
    if face[0] == LIT_KIND {
        face[0x30..0x3C].fill(0);
        face[0x11..0x14].fill(0);
    }
}

/// The face's four points as corners, the fourth `NO_CORNER` for a triangle.
pub fn corners(points: [u32; 4]) -> [u32; 4] {
    let mut c = points;
    if c[3] == c[2] {
        c[3] = NO_CORNER;
    }
    c
}

/// Whether each of the face's two textures is animated.
pub fn switches(textures: [u32; 2]) -> [bool; 2] {
    textures.map(|t| t != 0)
}

/// A triangle's texture as `texture_coordinates` reads it (its 0x40-byte record).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureInfo {
    /// The size word.
    pub size: u32,
    /// Signed: 0 plain, above 0 mapped from the scene's x and z.
    pub mapping: i8,
    /// The picture's own place: the two dwords of the record that hold the least and the most of u
    /// (u16 each), then of v; 0 for a picture that repeats its whole page.
    pub place: [u32; 2],
    /// The record's dword at byte `0x38`: which axes the picture repeats mirrored on
    /// (`MIRROR_ACROSS`, `MIRROR_UP_DOWN`).
    pub mirror: u32,
    /// The record's dword at byte `0x3C`: the cosine and sine (`ROTATION_ONE` is 1) a picture laid
    /// from the world is turned by when the record asks for it (`ROTATED`); not used otherwise.
    pub rotation: u32,
}

/// The bit of a record's dword at byte `0x38` that asks for the mirrored repeat along the
/// picture's u (across: each copy flipped sideways against its neighbour).
pub const MIRROR_ACROSS: u32 = 1;

/// The bit that asks for the mirrored repeat along the picture's v (up and down).
pub const MIRROR_UP_DOWN: u32 = 2;

/// The bit that asks for a picture laid from the world to be turned: its right runs along the
/// direction whose cosine and sine the record's dword at `0x3C` holds (two i16, the cosine first,
/// `ROTATION_ONE` for 1), so a picture can lie along a road of any direction. With no turn the
/// picture's right is the world's x (and its down the world's z); a record that turns has the
/// picture's down at a right angle to its right, or the other way (`FLIPPED`). The game's own
/// records never have these bits.
pub const ROTATED: u32 = 4;

/// The bit that flips the down of a turned picture (see `ROTATED`).
pub const FLIPPED: u32 = 8;

/// The value of 1 in a record's cosine and sine.
pub const ROTATION_ONE: i64 = 1 << 14;

/// The picture corner (0 .. 3) that face corner `k` takes its place in the picture from, for each
/// of the eight orders (the type byte's low three bits): the game's table of the corner offsets in
/// a texture's record, divided by four.
pub const PICTURE_CORNER: [u8; 32] = [
    0, 1, 2, 3, 1, 0, 3, 2, 2, 3, 0, 1, 3, 2, 1, 0, 2, 0, 3, 1, 3, 1, 2, 0, 0, 2, 1, 3, 1, 3, 0, 2,
];

/// What `texture_coordinates` works out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coordinates {
    /// The size word with bit 31 set.
    pub size: u32,
    /// The mapping, sign-extended.
    pub mapping: u32,
    /// 1 when the mapping is 0.
    pub plain: bool,
    /// The four corners' u, v.
    pub uv: [u32; 8],
    /// The place the coordinates wrap in, when the picture has one of its own.
    pub window: Option<Window>,
}

/// The part of a texture page a picture wraps in, as the vertices' coordinates (a page is 0 to 1):
/// the least u, the least v, then the first u and v past the place (`draw_calls::texture_window`),
/// each as the bits of its float (the draw's states hold them so).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window(pub [u32; 4]);

impl Window {
    /// The window from a record's two place dwords (the least and the most of u as a u16 each, then
    /// of v, 8.8 pixels), for a texture whose size word is `size`: the coordinates of a picture of
    /// the sizes 0x190 .. 0x31F run twice as far, unless they come from the world
    /// (`from_world`); `mirror` (the record's dword at `0x38`) marks the window for the mirrored
    /// repeat on the axes it names (`draw_calls::texture_window::MIRROR_U_BIT`, `MIRROR_V_BIT`).
    /// `None` for a record with no place of its own: the most is not above the least
    /// on both axes.
    pub fn of_place(place: [u32; 2], size: u32, from_world: bool, mirror: u32) -> Option<Window> {
        let half = |word: u32, n: u32| (word >> (16 * n)) & 0xFFFF;
        let (u0, v0) = (half(place[0], 0), half(place[0], 1));
        let (u1, v1) = (half(place[1], 0), half(place[1], 1));
        if u1 <= u0 || v1 <= v0 {
            return None;
        }
        let scale = if (0x190..0x320).contains(&size) && !from_world {
            2.0 / 65536.0
        } else {
            1.0 / 65536.0
        };
        let at = |n: u32| n as f32 * scale;
        let mut bits = [at(u0), at(v0), at(u1 + 1), at(v1 + 1)].map(f32::to_bits);
        if mirror & MIRROR_ACROSS != 0 {
            bits[2] |= crate::draw_calls::texture_window::MIRROR_U_BIT;
        }
        if mirror & MIRROR_UP_DOWN != 0 {
            bits[3] |= crate::draw_calls::texture_window::MIRROR_V_BIT;
        }
        Some(Window(bits))
    }
}

/// The four corners' u, v from the texture's corner pairs (`pairs`, u16 << 8, doubled for sizes
/// 0x190 .. 0x31F); with a mapping above 0 the corners' scene x and z (`corner_xz(k)`) shifted by
/// (mapping & 3) + 2 instead, less the first corner's top byte.
pub fn texture_coordinates(
    info: TextureInfo,
    pairs: [(u16, u16); 4],
    mut corner_xz: impl FnMut(usize) -> (u32, u32),
) -> Coordinates {
    let mut uv = [0u32; 8];
    for (k, (u, v)) in pairs.into_iter().enumerate() {
        uv[2 * k] = (u as u32) << 8;
        uv[2 * k + 1] = (v as u32) << 8;
    }
    if (0x190..0x320).contains(&info.size) {
        for v in &mut uv {
            *v <<= 1;
        }
    }
    if info.mapping > 0 {
        let shift = (info.mapping as u32 & 3) + 2;
        let turn = (info.mirror & ROTATED != 0).then(|| {
            let half = |n: u32| i64::from((info.rotation >> (16 * n)) as u16 as i16);
            (half(0), half(1), info.mirror & FLIPPED != 0)
        });
        for k in 0..4 {
            let (x, z) = corner_xz(k);
            if let Some((cos, sin, flipped)) = turn {
                // The corner's place turned, in whole numbers (the coordinates then wrap as they do
                // unturned: modulo 2^32 of the same real number).
                let (x, z) = (i64::from(x as i32), i64::from(z as i32));
                let along = (x * cos + z * sin) << shift >> 14;
                let across = (z * cos - x * sin) << shift >> 14;
                uv[2 * k] = along as u32;
                uv[2 * k + 1] = (if flipped { -across } else { across }) as u32;
            } else {
                uv[2 * k] = x << shift;
                uv[2 * k + 1] = z << shift;
            }
        }
        let (du, dv) = (uv[0] & 0xFF00_0000, uv[1] & 0xFF00_0000);
        for k in 0..4 {
            uv[2 * k] = uv[2 * k].wrapping_sub(du);
            uv[2 * k + 1] = uv[2 * k + 1].wrapping_sub(dv);
        }
    }
    Coordinates {
        size: info.size | 0x8000_0000,
        mapping: info.mapping as i32 as u32,
        plain: info.mapping == 0,
        uv,
        window: Window::of_place(info.place, info.size, info.mapping > 0, info.mirror),
    }
}

/// The scene point records' mask (0x1000 records).
pub(crate) const POINT_RECORD_MASK: u32 = 0xFFF;

/// The four new points after the last (all marked unmade) and, for each corner that is there,
/// the point it is copied from and the new one it then names.
pub fn new_points(count: u32, corners: [u32; 4]) -> ([u32; 4], Vec<(u32, u32)>) {
    let marked = [0, 1, 2, 3].map(|k| count.wrapping_add(k) & POINT_RECORD_MASK);
    let copies = (0..4u32)
        .take_while(|&k| !(k == 3 && corners[3] == NO_CORNER))
        .map(|k| (corners[k as usize], count.wrapping_add(k)))
        .collect();
    (marked, copies)
}

/// The mask from the face's switches word: bits 1 and 3 flipped when any is set, or'd with bits
/// 4 and 5 likewise.
pub fn hide_mask(word: u16) -> u32 {
    let word = word as u32;
    let flip = |bits: u32| {
        if word & bits != 0 {
            (word & bits) ^ bits
        } else {
            0
        }
    };
    flip(0xA) | flip(0x30)
}

/// Which list a gathered face goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gathered {
    /// Not gathered (a kind other than 0xFF or below 0x10).
    No,
    /// A lit face (kind 0xFF): its object, the second tables.
    Lit,
    /// A plain face (kind below 0x10): its object, or the second triangle's object when that is 0.
    Plain,
}

/// How a face of `kind` is gathered (before its hidden test).
pub fn gathered(kind: u8) -> Gathered {
    if kind == LIT_KIND {
        Gathered::Lit
    } else if kind < 0x10 {
        Gathered::Plain
    } else {
        Gathered::No
    }
}

/// A gathered face's object: its first object (the texture, for a plain face), for a plain face
/// the second triangle's when the first is 0.
pub fn face_object(how: Gathered, first: u16, second: impl FnOnce() -> u16) -> u32 {
    if how == Gathered::Plain && first == 0 {
        second() as u32
    } else {
        first as u32
    }
}

/// The lamps' object.
pub const LAMP_OBJECT: u32 = 0x3B;
/// The most lamps.
pub(crate) const MOST_LAMPS: u32 = 16;
/// A lamp's third dword: its colour.
pub const LAMP_COLOUR: u32 = 0x00FF_FFFF;

/// Whether a lit face of `object` becomes a lamp with `lamps` made.
pub fn takes_lamp(object: u32, lamps: u32) -> bool {
    object == LAMP_OBJECT && lamps != MOST_LAMPS
}

/// Whether the depth test goes off for a face: no texture animation and the added second
/// texture's polygon mode.
pub fn depth_test_off(animation: u32, mode: u32) -> bool {
    animation == 0 && mode == PolygonMode::Added.word()
}

/// Whether depth writing goes back on after a face: when it was turned off (a fixed bug: see
/// "Course faces drawn with the last face's depth setting" in `wiki/Fixed-bugs.md`).
pub fn depth_test_on(turned_off: bool) -> bool {
    turned_off
}

/// Whether a face's corners take the lamps' light (asked with the lamps wanted): not a plain
/// mode-4 face.
pub fn corners_lit(animation: u32, mode: u32) -> bool {
    !depth_test_off(animation, mode)
}

/// The switch bits the view hides (asked only with the shown view's hide entry 0 and the scene
/// set up): Some(bits) when hidden by them, None to go on to the depth test.
pub fn hidden_by_switches(
    view_shows: u32,
    scene_set_up: bool,
    bits: impl FnOnce() -> u32,
) -> (Option<u32>, bool) {
    if view_shows == 0 && scene_set_up {
        let b = bits();
        (Some(b), b != 0)
    } else {
        (None, false)
    }
}

/// Hidden by depth: the depth (whole) below |x|. On a view wider than 4:3 (`widening` above 1,
/// `scene::view_window::side_widening`) the cone to the sides is as much wider: the depth times
/// `widening` below |x|.
pub fn hidden_by_depth(depth: u32, x: u32, widening: f32) -> bool {
    if widening > 1.0 {
        return f64::from(depth as i32) * f64::from(widening) < f64::from(x as i32);
    }
    (depth.wrapping_sub(x) as i32) < 0
}

/// How a face is keyed for the depth order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepthBy {
    /// Kind 0x10 or more: its first point's depth.
    First,
    /// Its object's flags bit 1: the deepest of its four points.
    Deepest,
    /// Else the four points' sum over four.
    Average,
}

/// How a face is keyed (the object's flags asked only below 0x10).
pub fn depth_by(kind: u8, object_flags: impl FnOnce() -> u8) -> DepthBy {
    if kind >= 0x10 {
        DepthBy::First
    } else if object_flags() & 2 != 0 {
        DepthBy::Deepest
    } else {
        DepthBy::Average
    }
}

/// The deeper of two whole depths (signed; the later of equals).
pub fn deeper(key: u32, depth: u32) -> u32 {
    if (depth.wrapping_sub(key) as i32) >= 0 {
        depth
    } else {
        key
    }
}

/// The average's key: the four depths' sum over four (arithmetic shift).
pub fn average_key(sum: i32) -> u32 {
    (sum >> 2) as u32
}

/// A face's depth key: the depth + 0x2000000, logical >> 10.
pub fn depth_key(depth: u32) -> u32 {
    depth.wrapping_add(0x200_0000) >> 10
}

/// The depth entries' room.
pub(crate) const MOST_DEPTH_ENTRIES: u32 = 0x1000;

/// Refused past the room.
pub fn depth_entry_room(count: u32) -> Result<(), Invalid> {
    if count >= MOST_DEPTH_ENTRIES {
        return Err(Invalid("a depth entry past the 0x1000"));
    }
    Ok(())
}

/// A triangle's kind's material bits: the low three and bit 3.
pub fn material_bits(kind: u8) -> (u32, u32) {
    ((kind & 7) as u32, (kind & 8) as u32)
}

/// The animation frame's place in `face_places` (8 frames an object) from the clock (& 7).
pub fn frame_place(object: u32, frame: u32) -> (u32, u32) {
    let f = frame & 7;
    (f, f + object * 8)
}

/// A course face, its fields by name. The same bytes mean different things for different kinds
/// (a checkpoint face's fourth dword is its next link, the fourth point's dword shares its high bytes
/// with the lights), so the record stays its bytes and each reading is a method.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Face(pub [u8; FACE_BYTES]);

impl Default for Face {
    fn default() -> Self {
        Self([0; FACE_BYTES])
    }
}

impl Face {
    fn word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.0[at], self.0[at + 1]])
    }

    fn dword(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.0[at..at + 4].try_into().unwrap_or_default())
    }

    /// The dword at byte `at`, for code that takes the field's offset from a table.
    pub fn dword_at(&self, at: u32) -> u32 {
        self.0
            .get(at as usize..)
            .and_then(|rest| rest.first_chunk())
            .map_or(0, |b| u32::from_le_bytes(*b))
    }

    /// The kind and flags (`LIT_KIND` for the lit faces and the cameras).
    pub fn kind(&self) -> u8 {
        self.0[0]
    }

    /// The object.
    pub fn object(&self) -> u8 {
        self.0[1]
    }

    /// A drawn face's texture (`texture_of`).
    pub fn texture(&self) -> u16 {
        texture_of(&self.0)
    }

    /// A drawn face's second texture (`second_texture_of`).
    pub fn second_texture(&self) -> u16 {
        second_texture_of(&self.0)
    }

    /// The switches word (`REPEATED`, `EXTRA_LIGHTS`, 0x1000 for a wheel's surface 5).
    pub fn switches(&self) -> u16 {
        self.word(2)
    }

    pub fn set_switches(&mut self, word: u16) {
        self.0[2..4].copy_from_slice(&word.to_le_bytes());
    }

    /// Point `n` (0 ..= 3) of the scene points.
    pub fn point(&self, n: usize) -> u32 {
        self.dword(4 + 4 * (n & 3))
    }

    /// Triangle `t`'s (0, 1) normal as stored (`NORMAL_TRIANGLES`): x, y, z, floats' bits.
    pub fn normal(&self, t: usize) -> [u32; 3] {
        NORMAL_TRIANGLES[t & 1].1.map(|at| self.dword(at as usize))
    }

    /// A checkpoint face's next link: the next checkpoint face in its chain.
    pub fn next_link(&self) -> u32 {
        self.dword(0xC)
    }

    /// A sound spot face's sound (point 1's low byte).
    pub fn sound(&self) -> u8 {
        self.0[8]
    }

    /// A checkpoint face's two bend bytes (point 1's high bytes): the computer driver's
    /// bends.
    pub fn bends(&self) -> (u8, u8) {
        (self.0[0xA], self.0[0xB])
    }

    /// `physics::touch_face`'s marks: byte 9 zeroed when `clear_9`, then the mark, the touch
    /// byte zeroed and the angle.
    pub fn touch(&mut self, mark: u8, angle: u8, clear_9: bool) {
        if clear_9 {
            self.0[9] = 0;
        }
        self.0[0x11] = mark;
        self.0[0x13] = 0;
        self.0[0x12] = angle;
    }

    /// The mark a touch leaves (0 untouched).
    pub fn mark(&self) -> u8 {
        self.0[0x11]
    }

    pub fn set_mark(&mut self, mark: u8) {
        self.0[0x11] = mark;
    }

    /// Corner `k`'s (0 ..= 3) colour, an index of the light table.
    pub fn corner_light(&self, k: usize) -> u8 {
        self.0[0x14 + (k & 3)]
    }

    /// Corner `k`'s fog byte.
    pub fn corner_fog(&self, k: usize) -> u8 {
        self.0[0x22 + (k & 3)]
    }

    /// Corner `k`'s colour on a two-sided face's back.
    pub fn back_light(&self, k: usize) -> u8 {
        self.0[0x28 + (k & 3)]
    }

    /// Corner `k`'s fog byte on the back.
    pub fn back_fog(&self, k: usize) -> u8 {
        self.0[0x2C + (k & 3)]
    }

    /// The second triangle's kind and flags (as the kind byte is for the first).
    pub fn second_kind(&self) -> u8 {
        self.0[0x20]
    }

    /// The second triangle's object.
    pub fn second_object(&self) -> u8 {
        self.0[0x21]
    }

    /// A checkpoint face's check: (0 and 1 are none).
    pub fn check(&self) -> u8 {
        self.0[0x26]
    }

    /// The extra lights' first lamp indices and second (shared with the back colours and fog).
    pub fn lamps(&self, k: usize) -> (u8, u8) {
        (self.0[0x28 + (k & 3)], self.0[0x2C + (k & 3)])
    }

    /// A checkpoint face's map place (x, y); a map anchor when not both 0.
    pub fn map_place(&self) -> (u16, u16) {
        (self.word(0x2C), self.word(0x2E))
    }
}

/// A course record (0x20 bytes): its fields by name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Record(pub [u8; RECORD_BYTES]);

/// A course record's size.
pub(crate) const RECORD_BYTES: usize = 0x20;

impl Default for Record {
    fn default() -> Self {
        Self([0; RECORD_BYTES])
    }
}

impl Record {
    /// The first dword (its low four bits and bits 11 .. 14 the kind the records are
    /// grouped by).
    pub fn head(&self) -> u32 {
        u32::from_le_bytes(self.0[0..4].try_into().unwrap_or_default())
    }

    /// A scene point record's point number.
    pub fn number(&self) -> u32 {
        u32::from_le_bytes(self.0[4..8].try_into().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_and_record_fields() {
        let mut b = [0u8; FACE_BYTES];
        for (n, x) in b.iter_mut().enumerate() {
            *x = n as u8;
        }
        let mut f = Face(b);
        assert_eq!((f.kind(), f.object(), f.switches()), (0, 1, 0x0302));
        assert_eq!(f.point(0), 0x0706_0504);
        assert_eq!(f.point(3), 0x1312_1110);
        assert_eq!(f.next_link(), f.point(2));
        assert_eq!((f.mark(), f.second_object(), f.check()), (0x11, 0x21, 0x26));
        assert_eq!(f.lamps(1), (0x29, 0x2D));
        assert_eq!(f.map_place(), (0x2D2C, 0x2F2E));
        f.set_switches(0xBEEF);
        assert_eq!((f.0[2], f.0[3], f.0[4]), (0xEF, 0xBE, 4));
        let r = Record(b[..RECORD_BYTES].try_into().unwrap());
        assert_eq!((r.head(), r.number()), (0x0302_0100, 0x0706_0504));
    }

    #[test]
    fn lights_corners_switches() {
        let mut f = [0xAAu8; FACE_BYTES];
        let kept = f;
        reset_lights(&mut f);
        assert_eq!(f, kept);
        f[0] = 0xFF;
        reset_lights(&mut f);
        assert_eq!(f[0x10..0x15], [0xAA, 0, 0, 0, 0xAA]);
        assert_eq!(
            f[0x2F..0x3D],
            [0xAA, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xAA]
        );
        assert_eq!(corners([1, 2, 3, 3]), [1, 2, 3, NO_CORNER]);
        assert_eq!(corners([1, 2, 3, 4]), [1, 2, 3, 4]);
        assert_eq!(switches([0, 7]), [false, true]);
    }

    #[test]
    fn coordinates() {
        let pairs = [(1, 2), (3, 4), (0xFFFF, 0), (5, 6)];
        let c = texture_coordinates(
            TextureInfo {
                size: 0x200,
                mapping: 0,
                place: [0; 2],
                mirror: 0,
                rotation: 0,
            },
            pairs,
            |_| unreachable!(),
        );
        assert_eq!((c.size, c.mapping, c.plain), (0x8000_0200, 0, true));
        assert_eq!(
            c.uv,
            [0x200, 0x400, 0x600, 0x800, 0x1FF_FE00, 0, 0xA00, 0xC00]
        );
        let c = texture_coordinates(
            TextureInfo {
                size: 0x100,
                mapping: -1,
                place: [0; 2],
                mirror: 0,
                rotation: 0,
            },
            pairs,
            |_| unreachable!(),
        );
        assert_eq!((c.mapping, c.plain, c.uv[0]), (u32::MAX, false, 0x100));
        let c = texture_coordinates(
            TextureInfo {
                size: 0x100,
                mapping: 5,
                place: [0; 2],
                mirror: 0,
                rotation: 0,
            },
            pairs,
            |k| (0x0100_0000 * k as u32 + 0x0080_0001, 0x10 + k as u32),
        );
        // Shift 3: the first corner's top bytes (0x04, 0) taken off.
        assert_eq!(c.uv[0], 0x0000_0008);
        assert_eq!(c.uv[2], 0x0800_0008);
        assert_eq!((c.uv[1], c.uv[7]), (0x80, 0x98));
    }

    #[test]
    fn a_turned_world_picture_runs_along_its_direction() {
        let info = |mirror, rotation| TextureInfo {
            size: 0x100,
            mapping: 1,
            place: [0; 2],
            mirror,
            rotation,
        };
        // Corners one metre apart (65536 a metre) on the world's x and z; shift 3.
        let at = |k: usize| {
            (
                [0u32, 0x1_0000, 0, 0x1_0000][k],
                [0u32, 0, 0x1_0000, 0x1_0000][k],
            )
        };
        let uv = |mirror, rotation| texture_coordinates(info(mirror, rotation), [(0, 0); 4], at).uv;
        let plain = uv(0, 0);
        let one = ROTATION_ONE as i32;
        let rotation = |cos: i32, sin: i32| (cos as u16 as u32) | (sin as u16 as u32) << 16;
        // Without the bit the rotation is not used; a turn by 0 is the plain picture.
        assert_eq!(uv(0, rotation(0, one)), plain);
        assert_eq!(uv(ROTATED, rotation(one, 0)), plain);
        // A quarter turn: the picture's right runs along z, its down against x.
        let quarter = uv(ROTATED, rotation(0, one));
        assert_eq!((quarter[0], quarter[1]), (plain[0], plain[1]));
        assert_eq!((quarter[2], quarter[3]), (0, 0u32.wrapping_sub(0x8_0000)));
        assert_eq!((quarter[4], quarter[5]), (0x8_0000, 0));
        // Flipped: the down is the other way.
        let flipped = uv(ROTATED | FLIPPED, rotation(0, one));
        assert_eq!(flipped[3], 0x8_0000);
        // Half a turn along a diagonal: 45 degrees gives the right 0.7071 of x plus of z.
        let diagonal = ((ROTATION_ONE as f64) * std::f64::consts::FRAC_1_SQRT_2).round() as i32;
        let turned = uv(ROTATED, rotation(diagonal, diagonal));
        assert_eq!(
            turned[2],
            ((0x8_0000_i64 * i64::from(diagonal)) >> 14) as u32
        );
    }

    #[test]
    fn a_picture_with_a_place_of_its_own_wraps_in_it() {
        // u from 0x4000 to 0x7FFF, v from 0x2000 to 0x3FFF (8.8 pixels): the record's two dwords hold least u, least v, then most u, most v.
        let place = [0x4000 | 0x2000 << 16, 0x7FFF | 0x3FFF << 16];
        let info = |size, mapping| TextureInfo {
            size,
            mapping,
            place,
            mirror: 0,
            rotation: 0,
        };
        let c = texture_coordinates(info(0x100, 0), [(0, 0); 4], |_| unreachable!());
        assert_eq!(
            c.window,
            Some(Window([0.25, 0.125, 0.5, 0.25].map(f32::to_bits)))
        );
        // A picture of the doubled sizes doubles its window as it does its corners; one laid from
        // the world takes its window as it is.
        let c = texture_coordinates(info(0x200, 0), [(0, 0); 4], |_| unreachable!());
        assert_eq!(
            c.window,
            Some(Window([0.5, 0.25, 1.0, 0.5].map(f32::to_bits)))
        );
        let c = texture_coordinates(info(0x200, 2), [(0, 0); 4], |_| (0, 0));
        assert_eq!(
            c.window,
            Some(Window([0.25, 0.125, 0.5, 0.25].map(f32::to_bits)))
        );
        // No place, or one that is none.
        let plain = TextureInfo {
            size: 0x100,
            mapping: 0,
            place: [0; 2],
            mirror: 0,
            rotation: 0,
        };
        assert_eq!(
            texture_coordinates(plain, [(0, 0); 4], |_| unreachable!()).window,
            None
        );
        // The mirror bits of the record ride on the signs of the window's last two words.
        let bits = |mirror| {
            let info = TextureInfo {
                mirror,
                rotation: 0,
                ..info(0x100, 0)
            };
            texture_coordinates(info, [(0, 0); 4], |_| unreachable!())
                .window
                .map(|w| w.0.map(|word| word >> 31))
        };
        assert_eq!(bits(0), Some([0, 0, 0, 0]));
        assert_eq!(bits(MIRROR_ACROSS), Some([0, 0, 1, 0]));
        assert_eq!(bits(MIRROR_UP_DOWN), Some([0, 0, 0, 1]));
        assert_eq!(bits(MIRROR_ACROSS | MIRROR_UP_DOWN), Some([0, 0, 1, 1]));
    }

    #[test]
    fn new_points_and_masks() {
        let (marked, copies) = new_points(0xFFE, [7, 8, 9, NO_CORNER]);
        assert_eq!(marked, [0xFFE, 0xFFF, 0, 1]);
        assert_eq!(copies, [(7, 0xFFE), (8, 0xFFF), (9, 0x1000)]);
        assert_eq!(new_points(0, [1, 2, 3, 4]).1.len(), 4);
        assert_eq!(hide_mask(0), 0);
        assert_eq!(hide_mask(0x2), 0x8);
        assert_eq!(hide_mask(0xA | 0x10), 0x20);
        assert_eq!(hide_mask(0x8 | 0x30), 0x2);
    }

    #[test]
    fn layout_and_normals() {
        assert!(check_face_count(0).is_err() && check_face_count(MOST_FACES).is_err());
        assert!(check_face_count(1).is_ok());
        let l = CourseLayout::of(0x1000, 2, 3, 4);
        assert_eq!(l.dwords(), [0x1100, 0x1140, 0x1200, 0x1230, 0x230]);
        assert!(takes_normals(0xF) && !takes_normals(0x10));
        assert!(repeated_points([0x1005, 0x2005, 9, 7], || unreachable!()));
        assert!(!repeated_points([1, 2, 3, 0x1003], || false));
        assert!(repeated_points([1, 2, 3, 0x1003], || true));
        assert!(!repeated_points([1, 2, 3, 4], || true));
        assert_eq!(with_repeated(0x8001, true), 0x8201);
        assert_eq!(with_repeated(0xFFFF, false), 0xFDFF);
        assert!(normal_made([0, 1, 2], 3) && !normal_made([0, 3, 2], 3));
    }

    #[test]
    fn gathering_and_lamps() {
        assert_eq!(gathered(0xFF), Gathered::Lit);
        assert_eq!(gathered(0xF), Gathered::Plain);
        assert_eq!(gathered(0x10), Gathered::No);
        assert_eq!(face_object(Gathered::Lit, 0, || unreachable!()), 0);
        assert_eq!(face_object(Gathered::Plain, 0, || 9), 9);
        assert_eq!(face_object(Gathered::Plain, 4, || unreachable!()), 4);
        assert!(takes_lamp(0x3B, 15) && !takes_lamp(0x3B, 16) && !takes_lamp(0x3A, 0));
    }

    #[test]
    fn drawing_decisions() {
        assert!(depth_test_off(0, 4) && !depth_test_off(1, 4) && !depth_test_off(0, 3));
        assert!(!depth_test_on(false) && depth_test_on(true));
        assert!(corners_lit(0, 3) && !corners_lit(0, 4) && corners_lit(1, 4));
        assert_eq!(hidden_by_switches(0, true, || 4), (Some(4), true));
        assert_eq!(hidden_by_switches(0, true, || 0), (Some(0), false));
        assert_eq!(
            hidden_by_switches(1, true, || unreachable!()),
            (None, false)
        );
        assert!(hidden_by_depth(3, 4, 1.0) && !hidden_by_depth(4, 4, 1.0));
        assert!(!hidden_by_depth(0x8000_0000, 1, 1.0));
        assert!(hidden_by_depth(3, 4, 1.0) && !hidden_by_depth(3, 4, 2.0));
        assert!(hidden_by_depth(3, 7, 2.0) && hidden_by_depth(0x8000_0000, 1, 2.0));
        assert_eq!(depth_by(0x10, || unreachable!()), DepthBy::First);
        assert_eq!(depth_by(3, || 2), DepthBy::Deepest);
        assert_eq!(depth_by(3, || 1), DepthBy::Average);
        assert_eq!(deeper(5, 7), 7);
        assert_eq!(deeper(5, u32::MAX), 5);
        assert_eq!(average_key(-8), (-2i32) as u32);
        assert_eq!(depth_key(0x400), 0x8001);
        assert_eq!(depth_key(0xFE00_0000), 0);
        assert!(depth_entry_room(0xFFF).is_ok() && depth_entry_room(0x1000).is_err());
        assert_eq!(material_bits(0x1F), (7, 8));
        assert_eq!(frame_place(3, 0x1D), (5, 29));
    }

    #[test]
    fn texture_numbers_carry_their_high_bits_in_drawn_faces_only() {
        let mut face = [0u8; FACE_BYTES];
        set_textures(&mut face, 0x2A5, 0x3FF).unwrap();
        assert_eq!(
            (face[1], face[0x21], face[HIGH_TEXTURES_AT]),
            (0xA5, 0xFF, 0x32)
        );
        assert_eq!(texture_of(&face), 0x2A5);
        assert_eq!(second_texture_of(&face), 0x3FF);
        assert_eq!(
            (Face(face).texture(), Face(face).second_texture()),
            (0x2A5, 0x3FF)
        );
        // A byte's numbers set no high bits.
        set_textures(&mut face, 7, 0).unwrap();
        assert_eq!(face[HIGH_TEXTURES_AT], 0);
        assert!(set_textures(&mut face, 1024, 0).is_err());
        assert!(set_textures(&mut face, 0, 0xFFF).is_err());
        // A marker's byte is its check, not texture bits.
        let mut marker = [0u8; FACE_BYTES];
        marker[0] = 0xFF;
        marker[1] = 0x3E;
        marker[HIGH_TEXTURES_AT] = 2;
        assert_eq!((texture_of(&marker), second_texture_of(&marker)), (0x3E, 0));
        // A plain file's bytes are cleared in drawn faces and kept in the others.
        let mut both = [face, marker].concat();
        both[HIGH_TEXTURES_AT] = 0x11;
        clear_high_textures(&mut both);
        assert_eq!(
            (both[HIGH_TEXTURES_AT], both[FACE_BYTES + HIGH_TEXTURES_AT]),
            (0, 2)
        );
    }
}
