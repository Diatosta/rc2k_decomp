//! The scene's textures: which are needed at which level, which slot shows which, and the
//! texture a polygon's word names.
//!
//! A level is an index into the table of what a texture of each level takes; -1 is "not
//! needed". The tables are 0x400 entries, one a texture (or a slot); a texture's place is
//! one of 0xFA0.

use crate::Invalid;

/// Textures, and texture slots.
pub const SLOTS: u32 = 0x400;
/// Places a texture of the game's own pictures, or of a stage's, can have.
pub const GAME_PLACES: u32 = 0xFA0;
/// Places a texture can have: the game's, then those of the pictures that are parts of the cars mods
/// add (a picture's place is its number).
pub const PLACES: u32 = crate::mods::added::LAST_NUMBER + 1;
/// The levels the sizes' table has.
pub const LEVELS: u32 = 13;
/// "Not needed", "not loaded", "no place".
pub const NONE: u32 = u32::MAX;
/// The polygon texture for a word that names no loaded texture.
pub const NO_TEXTURE: u32 = 0xFFFF_FC43;

/// What a polygon's texture word names: no texture, a texture place (the word's top bit set, the
/// place under it) or a kind's first texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Nothing,
    Place(u32),
    Kind(u32),
}

impl Page {
    /// The places a texture word's place may name, and the kinds it may name.
    pub const PLACES: u32 = PLACES;
    pub const KINDS: u32 = 0x400;
    /// The word's top bit: it names a place.
    const PLACE_BIT: u32 = 0x8000_0000;

    /// What `word` names (`NONE` names nothing).
    pub fn of(word: u32) -> Page {
        if word == NONE {
            Page::Nothing
        } else if word >= Self::PLACE_BIT {
            Page::Place(word & !Self::PLACE_BIT)
        } else {
            Page::Kind(word)
        }
    }
}

/// Whether a texture of this size gets no mip levels (0x80 ..= 0xFF, and 0x140 on, unsigned).
pub fn no_mips_for(size: u32) -> bool {
    NO_MIPS_SIZES.contains(&size) || size >= LARGEST_MIPPED
}

/// The sizes (in the textures' size codes) that have no mip levels, and the first of the larger
/// ones that has none either.
const NO_MIPS_SIZES: std::ops::Range<u32> = 0x80..0x100;
const LARGEST_MIPPED: u32 = 0x140;

/// The slot's loaded texture forgotten, so that it is loaded again. Refuses a slot past
/// the table.
pub fn forget_slot_texture(loaded: &mut [u32], slot: u32) -> Result<(), Invalid> {
    let entry = loaded
        .get_mut(slot as usize)
        .ok_or(Invalid("a texture slot past 0x3FF"))?;
    *entry = NONE;
    Ok(())
}

/// The three tables of what the textures need: each one's tag (which set of kinds it belongs
/// to) and its level in system and in video memory.
pub struct Needs<'a> {
    pub tags: &'a [u32],
    pub system: &'a mut [u32],
    pub video: &'a mut [u32],
}

impl Needs<'_> {
    /// Every texture of the tag needed at `level` at least (above its level, unsigned, so "not
    /// needed" is never raised); whether any entry changed.
    pub fn raise(&mut self, level: u32, tag: u32) -> bool {
        let mut changed = false;
        for (n, &t) in self.tags.iter().enumerate() {
            if t != tag {
                continue;
            }
            for table in [&mut *self.system, &mut *self.video] {
                if level > table[n] {
                    table[n] = level;
                    changed = true;
                }
            }
        }
        changed
    }
}

/// The levels in both memories and the tags, all written.
pub struct LevelTables<'a> {
    pub tags: &'a mut [u32],
    pub system: &'a mut [u32],
    pub video: &'a mut [u32],
}

impl LevelTables<'_> {
    /// `count` slots from `first` get `level` in both tables and the tag. Refuses no slots or
    /// slots past the tables, before writing.
    pub fn set_run(&mut self, first: u32, count: u32, level: u32, tag: u32) -> Result<(), Invalid> {
        if count == 0 || first >= SLOTS || count > SLOTS - first {
            return Err(Invalid("no texture slots, or past 0x400"));
        }
        let run = first as usize..(first + count) as usize;
        self.system[run.clone()].fill(level);
        self.video[run.clone()].fill(level);
        self.tags[run].fill(tag);
        Ok(())
    }
}

/// The totals: k and textures in each memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeedTotals {
    pub video_k: u32,
    pub system_k: u32,
    pub video_textures: u32,
    pub system_textures: u32,
}

impl NeedTotals {
    /// In the order video k, system k, video textures, system textures.
    pub fn to_array(self) -> [u32; 4] {
        [
            self.video_k,
            self.system_k,
            self.video_textures,
            self.system_textures,
        ]
    }
}

/// The needed textures counted and their levels' sizes (`size_of`, asked per needed level)
/// added, system and video memory taken texture by texture; and the last number looked at.
/// Refuses a level past the sizes' table.
pub fn count_needs(
    system: &[u32],
    video: &[u32],
    size_of: impl Fn(usize) -> u32,
) -> Result<(NeedTotals, u32), Invalid> {
    let mut t = NeedTotals::default();
    let mut last = 0;
    for (&s, &v) in system.iter().zip(video) {
        for (level, system) in [(s, true), (v, false)] {
            last = level;
            if level == NONE {
                continue;
            }
            if level >= LEVELS {
                return Err(Invalid("a texture's level past the sizes' table"));
            }
            last = size_of(level as usize);
            if system {
                t.system_textures += 1;
                t.system_k = t.system_k.wrapping_add(last);
            } else {
                t.video_textures += 1;
                t.video_k = t.video_k.wrapping_add(last);
            }
        }
    }
    Ok((t, last))
}

/// Each place's slot (`places` and, for the places after them, `more_places`; all -1 first): for
/// the slots from the last down, the texture it wants, if a texture, has a place, and that place,
/// if one, gets the slot (so of two slots the lower stays). Gives the last number looked at.
pub fn map_places(
    wanted: &[u32],
    texture_place: &[u32],
    places: &mut [u32],
    more_places: &mut [u32],
) -> u32 {
    places.fill(NONE);
    more_places.fill(NONE);
    let mut last = NONE;
    for (slot, &w) in wanted.iter().enumerate().rev() {
        last = w;
        if w >= SLOTS {
            continue;
        }
        last = texture_place[w as usize];
        let place = last as usize;
        let found = match place.checked_sub(places.len()) {
            None => places.get_mut(place),
            Some(more) => more_places.get_mut(more),
        };
        if let Some(p) = found {
            *p = slot as u32;
        }
    }
    last
}

/// What `look_up` gives: the polygon's texture and the number looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookUp {
    pub texture: u32,
    pub last_number: u32,
}

/// The slot a texture word names: -1 none; with the top bit a place (`place_slot`, below `PLACES`);
/// else a kind's first slot (`first_slot`, below 0x400); a slot not below the slots
/// loaded (`slot_count`, read only then) none.
pub fn look_up(
    word: u32,
    place_slot: impl FnOnce(usize) -> u32,
    first_slot: impl FnOnce(usize) -> u32,
    slot_count: impl FnOnce() -> u32,
) -> LookUp {
    let none = |last_number| LookUp {
        texture: NO_TEXTURE,
        last_number,
    };
    if word == NONE {
        return none(word);
    }
    let slot = if (word as i32) < 0 {
        let place = word & 0x7FFF_FFFF;
        if place >= PLACES {
            return none(place);
        }
        place_slot(place as usize)
    } else {
        if word >= SLOTS {
            return none(word);
        }
        first_slot(word as usize)
    };
    let count = slot_count();
    if slot >= count || count == 0 {
        return none(slot);
    }
    LookUp {
        texture: slot,
        last_number: slot,
    }
}

/// Each slot wants the texture of the kind it is the first slot of (`wanted` all -1 first;
/// the kinds from the last down, so of two kinds with one slot the lower one's stays).
/// Refuses a first slot past the table, before writing.
pub fn assign_kind_textures(
    first_slots: &[u32],
    first_textures: &[u32],
    wanted: &mut [u32],
) -> Result<(), Invalid> {
    if first_slots
        .iter()
        .any(|&s| s != NONE && s as usize >= wanted.len())
    {
        return Err(Invalid("a kind's first slot past the slots' table"));
    }
    wanted.fill(NONE);
    for (kind, &slot) in first_slots.iter().enumerate().rev() {
        if slot != NONE {
            wanted[slot as usize] = first_textures[kind];
        }
    }
    Ok(())
}

/// The menu textures' wants (slot, texture): the menu kind's eight slots from its first slot,
/// each of its own numbers that is not -1 plus the kind's first texture. Refuses a slot
/// past the table.
pub fn menu_textures(
    own: [u32; 8],
    first_slot: u32,
    first_texture: u32,
) -> Result<Vec<(u32, u32)>, Invalid> {
    let wanted: Vec<(u32, u32)> = (0..8u32)
        .filter(|&n| own[n as usize] != NONE)
        .map(|n| {
            (
                first_slot.wrapping_add(n),
                own[n as usize].wrapping_add(first_texture),
            )
        })
        .collect();
    if wanted.iter().any(|&(slot, _)| slot >= SLOTS) {
        return Err(Invalid("the menu's texture slots lie past the table"));
    }
    Ok(wanted)
}

/// The folders textures' pictures are read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFolder {
    /// `files\a\`: below 900, and 902 ..= 999.
    A,
    /// `files\m\`: 900 and 901.
    M,
    /// `files\b\`: 1000 ..= 1999.
    B,
    /// `files\g\frnt\`: 2000 ..= 2999.
    Front,
    /// `files\s\extr\`: 3000 on.
    Extra,
}

/// A texture's picture's folder by its number.
pub fn picture_folder(number: u32) -> PictureFolder {
    match number {
        0..900 | 902..1000 => PictureFolder::A,
        900..902 => PictureFolder::M,
        1000..2000 => PictureFolder::B,
        2000..3000 => PictureFolder::Front,
        _ => PictureFolder::Extra,
    }
}

/// The slots in use; refuses none and more than the table has.
pub fn slots_in_use(count: u32) -> Result<u32, Invalid> {
    if count == 0 || count > SLOTS {
        return Err(Invalid("no texture slots, or more than the table has"));
    }
    Ok(count)
}

/// The texture a slot is to load: the one it wants, unless it wants none or holds it
/// already. Refuses a slot past the table.
pub fn slot_load(
    slot: u32,
    wanted: impl FnOnce() -> u32,
    loaded: impl FnOnce() -> u32,
) -> Result<Option<u32>, Invalid> {
    if slot >= SLOTS {
        return Err(Invalid("a texture slot past the table"));
    }
    let w = wanted();
    Ok((w != NONE && w != loaded()).then_some(w))
}

/// What `try_allocate` asks of the texture allocation for one texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub texture: u32,
    pub video: bool,
    pub level: u32,
    pub pixel_kind: u32,
    pub mips: u32,
}

/// What `try_allocate` calls: the log (a text, with a line's end or not; a number) and the
/// allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Text(&'static std::ffi::CStr, bool),
    Number(u32),
    /// Answers with the texture's first slot (video) or first texture (system), or None
    /// when refused.
    Allocate(Ask),
}

/// The textures that get pixel kind 3 (by their number), the rest 2.
pub fn pixel_kind(texture: u32) -> u32 {
    let three = (0xDC..0xE2).contains(&texture)
        || matches!(
            texture,
            0xC6 | 0xC7
                | 0xC0
                | 0xC1
                | 0xC2
                | 0xD3
                | 0xC4
                | 0xC5
                | 0xC9
                | 0xD4
                | 0xCA
                | 0x257
                | crate::scene::texture_levels::TYRE_TITLE_TEXTURE
                | 0x3F1
                | 0x3F2
        );
    if three { 3 } else { 2 }
}

/// Whether the textures' memory was had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    Had,
    NotHad,
}

/// The tables `try_allocate` reads and writes.
pub trait TextureMemory {
    /// The level a texture is needed at in video memory (`video`) or system memory; `NONE` for
    /// not needed.
    fn level(&self, video: bool, texture: u32) -> u32;
    /// What a texture of a level takes.
    fn size(&self, level: u32) -> u32;
    /// The mip levels' setting, and a level's entry (`level_mips`).
    fn mips(&self) -> u32;
    fn level_mips(&self, level: u32) -> u32;
    /// Each kind's first slot and first texture set to -1.
    fn forget_kinds(&mut self);
    /// A video texture's first slot.
    fn set_first_slot(&mut self, texture: u32, slot: u32);
    /// A system texture's first texture and the texture at that number, the second first (the
    /// order matters).
    fn set_first_texture(&mut self, texture: u32, first: u32) -> Result<(), Invalid>;
}

/// The memory asked for summed for the log (refusing a level past the sizes' table before
/// anything is written); each kind's first slot and texture forgotten; then each texture
/// needed in video memory (its level held to 0 ..= 7 and added to both sums again, no mip
/// levels for `no_mips_for` sizes but 0x100 ..= 0x13F) and in system memory asked for; the
/// first refusal ends it with "NO -". Whether all the memory was had.
pub fn try_allocate(
    m: &mut impl TextureMemory,
    call: &mut impl FnMut(Call) -> Option<u32>,
) -> Result<Memory, Invalid> {
    let mut asked = [0u32; 2];
    for n in 0..SLOTS {
        for (sum, video) in [(0, true), (1, false)] {
            let level = m.level(video, n);
            if level == NONE {
                continue;
            }
            if level >= LEVELS {
                return Err(Invalid("a texture's level past the sizes' table"));
            }
            asked[sum] = asked[sum].wrapping_add(m.size(level));
        }
    }
    m.forget_kinds();
    call(Call::Text(c"VMEMREQ", false));
    call(Call::Number(asked[0]));
    call(Call::Text(c"SMEMREQ", false));
    call(Call::Number(asked[1]));
    let mips = m.mips();
    for texture in 0..SLOTS {
        for video in [true, false] {
            let level = m.level(video, texture);
            if level == NONE {
                continue;
            }
            let level = (level as i32).clamp(0, 7) as u32;
            let mut ask = Ask {
                texture,
                video,
                level,
                pixel_kind: pixel_kind(texture),
                mips: mips.wrapping_mul(m.level_mips(level)),
            };
            if video && texture >= 0x80 && !(0x100..0x140).contains(&texture) {
                ask.mips = 0;
            }
            let Some(given) = call(Call::Allocate(ask)) else {
                call(Call::Text(c"NO -", false));
                return Ok(Memory::NotHad);
            };
            if video {
                m.set_first_slot(texture, given);
            } else {
                m.set_first_texture(texture, given)?;
            }
        }
    }
    call(Call::Text(c"YES -", true));
    Ok(Memory::Had)
}

#[cfg(test)]
mod tests;
