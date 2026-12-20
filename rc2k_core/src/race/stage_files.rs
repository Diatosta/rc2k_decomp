//! The stage's data files parsed: the preferences (`localdat`) and the course info (the texture
//! and mark info files), and the texture infos made from them.

use crate::Invalid;
use crate::race::extended_course::{ExtraTexture, Extras, SKIN_KINDS};
use crate::race::stage::{self, Swap, TextureInfo};

/// The preferences' size: what the stage's `localdat` fills.
pub const PREFS_SIZE: usize = 0x206C;
/// The object slots' kinds, as dwords (a slot's number from 0).
pub const SLOT_KINDS_AT: usize = 0x500;
/// The 256 texture kinds, as dwords.
pub const TEXTURE_KINDS_AT: usize = 0x100;
/// How many texture kinds there are.
pub(crate) const TEXTURE_KINDS: usize = 256;
/// The stage's precipitation range: the low and the high end of the noise scale the rain and snow
/// amount is read from (two dwords).
pub const PRECIPITATION_RANGE_AT: usize = 0x690;
/// The car light table's three dwords.
pub const CAR_LIGHT_TABLE_AT: usize = 0x18B0;
/// The first of the three picture lists (0x40 dwords each), as dwords.
pub const PICTURE_LISTS_A_AT: usize = 0x18C8;
/// The 0x40 swapped picture kinds, as dwords.
pub const PICTURE_LISTS_B_AT: usize = 0x19C8;
/// The slots of the table of objects (slot 0 is none).
const OBJECT_TABLE_SLOTS: std::ops::RangeInclusive<usize> = 1..=0x37;
/// The picture lists' places the stage loads: the first of list A, of list B (the swapped one) and
/// of list C, and how many of each (the others are not read).
pub const LOADED_PICTURES: [(usize, usize); 3] = [
    (PICTURE_LISTS_A_AT, 0x34),
    (PICTURE_LISTS_B_AT, 0x30),
    (PICTURE_LISTS_B_AT + 0x100, 8),
];
/// The side of the textures the pictures of list A are drawn on (the stage's largest), and of
/// list B's (half that).
pub const LIST_A_SIDE: u32 = 256;
pub const LIST_B_SIDE: u32 = 128;

/// Which of the stage's lists a picture is to be in, by its size (`picture_list`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureList {
    /// No larger than `LIST_B_SIDE` either way: list B's textures are its size. In a texture of
    /// list A it would fill only a corner (a texture is never made larger than its picture).
    Small,
    /// Larger: list A's textures are its size, list B's half (the picture halved).
    Large,
}

/// The list a picture of `size` (width, height) is drawn right in. A picture that cannot be read
/// (`None`) is drawn as the game draws one, a `LIST_A_SIDE` square: large.
pub fn picture_list(size: Option<(u32, u32)>) -> PictureList {
    match size {
        Some((width, height)) if width <= LIST_B_SIDE && height <= LIST_B_SIDE => {
            PictureList::Small
        }
        _ => PictureList::Large,
    }
}

/// The animation frames' table: eight bytes a texture, each a texture (0 .. 255).
pub const FRAMES_AT: usize = 0x6D0;
/// The speeds' table: a byte a texture.
pub const SPEEDS_AT: usize = 0xF98;
/// The tints' table: a dword a texture.
pub const TINTS_AT: usize = 0x1BCC;
/// The grid's reach at each draw distance level: five dwords (`race::view::grid_reach` of the level's
/// is the reach a view takes).
pub const REACH_BY_LEVEL_AT: usize = 0x1FD4;
/// The draw distance levels.
pub const LEVELS: usize = 5;

/// The stage's preferences: `PREFS_SIZE` bytes, the files laid over what was there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagePrefsFile {
    bytes: Vec<u8>,
}

impl StagePrefsFile {
    /// The preferences held now (`PREFS_SIZE` bytes).
    pub fn from_held(held: &[u8]) -> Result<Self, Invalid> {
        if held.len() != PREFS_SIZE {
            return Err(Invalid("preferences of the wrong size"));
        }
        Ok(Self {
            bytes: held.to_vec(),
        })
    }

    /// A file's first bytes laid over the start (all of them, or `PREFS_SIZE`); what the file
    /// does not reach is kept.
    pub fn overlay(&mut self, file: &[u8]) {
        let n = file.len().min(PREFS_SIZE);
        self.bytes[..n].copy_from_slice(&file[..n]);
    }

    /// The bytes, in file order.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn dword(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.bytes[at..at + 4].try_into().expect("four bytes"))
    }

    fn set_dword(&mut self, at: usize, value: u32) {
        self.bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// The kind of texture `n` (below `TEXTURE_KINDS`).
    pub(crate) fn texture_kind(&self, n: usize) -> u32 {
        self.dword(TEXTURE_KINDS_AT + 4 * n)
    }

    /// The grid's reach at each draw distance level, as the file has them.
    pub fn reach_by_level(&self) -> [u32; LEVELS] {
        std::array::from_fn(|n| self.dword(REACH_BY_LEVEL_AT + 4 * n))
    }

    /// The texture kinds, in order.
    pub fn texture_kinds(&self) -> [u32; TEXTURE_KINDS] {
        std::array::from_fn(|n| self.texture_kind(n))
    }

    /// How texture `n` (below `TEXTURE_KINDS`) is drawn: its tint, speed and the eight frames of its
    /// animation (as the stage's textures).
    pub fn texture_traits(&self, n: usize) -> (u32, u8, [u8; 8]) {
        let frames = std::array::from_fn(|k| self.bytes[FRAMES_AT + 8 * n + k]);
        (
            self.dword(TINTS_AT + 4 * n),
            self.bytes[SPEEDS_AT + n],
            frames,
        )
    }

    /// The pictures the stage loads (the places of its three lists that are read, those that are not
    /// free).
    pub fn pictures(&self) -> Vec<u32> {
        LOADED_PICTURES
            .iter()
            .flat_map(|&(at, count)| (0..count).map(move |n| at + 4 * n))
            .map(|at| self.dword(at))
            .filter(|&p| p != 0 && p != u32::MAX)
            .collect()
    }

    /// The pictures `wanted` (each with its size: `picture_list`) listed in free places of the
    /// lists that draw them at their size: a small picture in list B, a large one in list A, else in
    /// list B (drawn at half its size there, as the game's stages draw some). Those the stage loads
    /// already are not listed again; list C is the cars'. Refused: no free place left in the lists
    /// the picture can be in.
    pub fn add_pictures(&mut self, wanted: &[(u32, Option<(u32, u32)>)]) -> Result<(), Invalid> {
        for &(picture, size) in wanted {
            if self.pictures().contains(&picture) {
                continue;
            }
            let (lists, full) = match picture_list(size) {
                PictureList::Small => (
                    &LOADED_PICTURES[1..2],
                    "the stage's list of 128 x 128 pictures has no free place",
                ),
                PictureList::Large => (
                    &LOADED_PICTURES[..2],
                    "the stage's picture lists have no free place",
                ),
            };
            let free = lists
                .iter()
                .flat_map(|&(at, count)| (0..count).map(move |n| at + 4 * n))
                .find(|&at| matches!(self.dword(at), 0 | u32::MAX))
                .ok_or(Invalid(full))?;
            self.set_dword(free, picture);
        }
        Ok(())
    }

    /// The kind of object slot `slot` (0 for none), or `None` for a slot the table has no place for.
    pub fn slot_kind(&self, slot: u8) -> Option<u32> {
        OBJECT_TABLE_SLOTS
            .contains(&usize::from(slot))
            .then(|| self.dword(SLOT_KINDS_AT + 4 * usize::from(slot)))
    }

    /// Slot `slot` made to hold object kind `kind`. Refused: a slot the table has no place for.
    pub fn set_slot_kind(&mut self, slot: u8, kind: u32) -> Result<(), Invalid> {
        if !OBJECT_TABLE_SLOTS.contains(&usize::from(slot)) {
            return Err(Invalid("an object slot the stage's table has no place for"));
        }
        self.set_dword(SLOT_KINDS_AT + 4 * usize::from(slot), kind);
        Ok(())
    }

    /// Where the picture of texture kind `kind` is in the picture lists, if the stage's lists give
    /// that kind a place (`extended_course::SKIN_KINDS`).
    fn skin_at(kind: u16) -> Option<usize> {
        let (list, range) = SKIN_KINDS
            .iter()
            .enumerate()
            .find(|(_, r)| r.contains(&kind))?;
        let first = [
            PICTURE_LISTS_A_AT,
            PICTURE_LISTS_B_AT,
            PICTURE_LISTS_B_AT + 0x100,
        ][list];
        Some(first + 4 * usize::from(kind - range.start))
    }

    /// The picture the lists give texture kind `kind` (0 for none), or `None` for a kind they give
    /// no place.
    pub fn skin(&self, kind: u16) -> Option<u32> {
        let at = Self::skin_at(kind)?;
        Some(match self.dword(at) {
            u32::MAX => 0,
            picture => picture,
        })
    }

    /// `picture` put in the place the lists give texture kind `kind`, if the place is free (0 or
    /// -1): a place that holds a picture keeps it, and `false` says so. Refused: a kind the lists give
    /// no place.
    pub fn put_skin(&mut self, kind: u16, picture: u32) -> Result<bool, Invalid> {
        let at =
            Self::skin_at(kind).ok_or(Invalid("a texture kind the picture lists give no place"))?;
        if !matches!(self.dword(at), 0 | u32::MAX) {
            return Ok(false);
        }
        self.set_dword(at, picture);
        Ok(true)
    }

    /// The object slots and skins of an extended course put in the preferences: each slot made to
    /// hold its kind, each skin put in its place of the picture lists when the place is free (a
    /// stage that has a picture there draws the object with its own). Refused: a slot or a kind of
    /// texture the lists have no place for.
    pub fn add_objects(&mut self, extras: &Extras) -> Result<(), Invalid> {
        for &(slot, kind) in &extras.object_slots {
            self.set_slot_kind(slot, kind)?;
        }
        for &(kind, picture) in &extras.skins {
            self.put_skin(kind, picture)?;
        }
        Ok(())
    }

    /// Place `n` of the swapped picture list (below `stage::SWAPPED_PLACES`).
    pub fn swapped(&self, n: u32) -> u32 {
        self.dword(PICTURE_LISTS_B_AT + 4 * n as usize)
    }

    /// For the stages that swap a texture kind (`stage::TEXTURE_SWAPS`): the first of the first
    /// 0xFF kinds that is the old one becomes the new one, which goes >> 4 into the swapped
    /// list's first free place unless it is listed (the test is made before the shift: kept).
    pub fn swap_stage_texture(&mut self, stage_number: u32) -> Swap {
        let ((_, new), swap) = stage::swap_texture(
            stage_number,
            |n| self.texture_kind(n as usize),
            |n| self.swapped(n),
        );
        let kind = match swap {
            Swap::NotThisStage | Swap::NotFound => return swap,
            Swap::Listed { kind, .. } | Swap::Full { kind } => kind,
            Swap::Added { kind, at } => {
                self.set_dword(PICTURE_LISTS_B_AT + 4 * at as usize, new >> 4);
                kind
            }
        };
        self.set_dword(TEXTURE_KINDS_AT + 4 * kind as usize, new);
        swap
    }

    /// For the tweaked stages (`stage::stage_tweaked`): the car light table is 0xFF, 0xFF, 0xFF.
    pub fn tweak_stage(&mut self, stage_number: u32) {
        if stage::stage_tweaked(stage_number) {
            for k in 0..3 {
                self.set_dword(CAR_LIGHT_TABLE_AT + 4 * k, 0xFF);
            }
        }
    }

    /// Without precipitation the range is 0 .. 0: no rain or snow amount, and no screen picture for
    /// the windscreen's drops and flakes.
    pub fn clear_precipitation_range(&mut self, no_precipitation: bool) {
        if no_precipitation {
            self.set_dword(PRECIPITATION_RANGE_AT, 0);
            self.set_dword(PRECIPITATION_RANGE_AT + 4, 0);
        }
    }
}

/// The course info's size.
pub const INFO_SIZE: usize = 0x40_0000;
/// Where `files\a\textinfo` goes, and how much of it.
pub const TEXTURE_INFO_A: (usize, usize) = (0, 0x1F_4000);
/// Where `files\m\markinfo` goes, and how much of it.
pub const MARK_INFO: (usize, usize) = (0x1C_2000, 0x8000);
/// Where `files\b\textinfo` goes, and how much of it.
pub const TEXTURE_INFO_B: (usize, usize) = (0x1F_4000, 0x1F_4000);
/// Where the three line feeds go.
pub(crate) const LINE_FEEDS_AT: usize = 0x5_BD21;
/// The tail's source and its destination (0x800 bytes), copied last.
pub const TAIL: (usize, usize, usize) = (0x17_E800, 0x17_F000, 0x800);
/// The bytes of a texture kind's record in the info.
pub const KIND_RECORD: usize = 0x80;

/// The course info: `INFO_SIZE` bytes, zero where no file reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseInfo {
    bytes: Vec<u8>,
}

impl Default for CourseInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl CourseInfo {
    pub fn new() -> Self {
        Self {
            bytes: vec![0; INFO_SIZE],
        }
    }

    /// A file's first bytes (at most `part.1`) laid at `part.0`; what the file does not reach
    /// stays as it was. Refused: a part outside the info.
    pub fn lay_file(&mut self, part: (usize, usize), file: &[u8]) -> Result<(), Invalid> {
        let (at, room) = part;
        if at.checked_add(room).is_none_or(|end| end > INFO_SIZE) {
            return Err(Invalid("a file read outside the course info"));
        }
        let n = file.len().min(room);
        self.bytes[at..at + n].copy_from_slice(&file[..n]);
        Ok(())
    }

    /// The finish of the texture info: three line feeds at `LINE_FEEDS_AT`, then the tail copied
    /// (the quirks of the data files, kept).
    pub fn finish_texture_info(&mut self) {
        self.bytes[LINE_FEEDS_AT..LINE_FEEDS_AT + 3].fill(0x0A);
        let (from, to, len) = TAIL;
        self.bytes.copy_within(from..from + len, to);
    }

    /// The bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    #[cfg(test)]
    /// The record of texture kind `kind` (`None` past the info).
    pub(crate) fn kind_record(&self, kind: u32) -> Option<&[u8]> {
        let at = (kind as usize).checked_mul(KIND_RECORD)?;
        self.bytes.get(at..at.checked_add(KIND_RECORD)?)
    }
}

/// The info of a texture of kind `kind` from the kind's record `rec` (`KIND_RECORD` bytes).
fn info_of(kind: u32, rec: &[u8]) -> Result<TextureInfo, Invalid> {
    if rec.len() < KIND_RECORD {
        return Err(Invalid("a texture kind's record cut short"));
    }
    let dword = |o: u32| {
        let o = o as usize;
        u32::from_le_bytes(rec[o..o + 4].try_into().expect("four bytes"))
    };
    Ok(stage::texture_info(kind, dword, |o| rec[o as usize]))
}

/// The textures' infos (256 of a plain stage) from their kinds and the info's records (`record(kind)` is the
/// kind's `KIND_RECORD` bytes). Refused: a kind whose record the info does not hold.
pub fn texture_infos<R: AsRef<[u8]>>(
    kinds: &[u32],
    mut record: impl FnMut(u32) -> Option<R>,
) -> Result<Vec<TextureInfo>, Invalid> {
    let mut out = Vec::with_capacity(TEXTURE_KINDS);
    for &kind in kinds {
        let rec = record(kind).ok_or(Invalid("a texture kind past the course info"))?;
        out.push(info_of(kind, rec.as_ref())?);
    }
    Ok(out)
}

/// The infos of the textures an extended course adds: each from its own record when the course
/// gives one, else from the info's record of its kind (`record`, as `texture_infos`).
pub fn extra_texture_infos<R: AsRef<[u8]>>(
    textures: &[ExtraTexture],
    mut record: impl FnMut(u32) -> Option<R>,
) -> Result<Vec<TextureInfo>, Invalid> {
    textures
        .iter()
        .map(|texture| match &texture.record {
            Some(own) => info_of(texture.kind, &own[..]),
            None => {
                let rec =
                    record(texture.kind).ok_or(Invalid("a texture kind past the course info"))?;
                info_of(texture.kind, rec.as_ref())
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefs() -> StagePrefsFile {
        StagePrefsFile::from_held(&vec![0xAA; PREFS_SIZE]).unwrap()
    }

    #[test]
    fn pictures_are_listed_in_free_places_once() {
        let large = Some((LIST_A_SIDE, LIST_A_SIDE));
        let mut p = StagePrefsFile::from_held(&vec![0; PREFS_SIZE]).unwrap();
        p.set_dword(PICTURE_LISTS_A_AT, 0x49);
        p.set_dword(PICTURE_LISTS_A_AT + 4, u32::MAX);
        assert_eq!(p.pictures(), [0x49]);
        p.add_pictures(&[(0x49, large), (0x390, large), (0x391, None), (0x390, large)])
            .unwrap();
        assert_eq!(p.pictures(), [0x49, 0x390, 0x391]);
        // The place that held -1 is free; the place past the loaded ones is not looked at.
        assert_eq!(p.dword(PICTURE_LISTS_A_AT + 4), 0x390);
        let mut full = StagePrefsFile::from_held(&vec![0; PREFS_SIZE]).unwrap();
        for &(at, count) in &LOADED_PICTURES[..2] {
            for n in 0..count {
                full.set_dword(at + 4 * n, 1 + n as u32);
            }
        }
        assert!(full.add_pictures(&[(0x500, large)]).is_err());
        assert!(full.add_pictures(&[(1, large)]).is_ok());
    }

    /// A 128 x 128 picture goes in list B, whose textures are its size, even while list A has room
    /// (in a 256 x 256 texture of list A it filled a corner, and the faces showed the rest); a large
    /// one fills list A first, then list B.
    #[test]
    fn pictures_go_in_the_list_of_their_size() {
        let small = Some((LIST_B_SIDE, LIST_B_SIDE));
        let large = Some((LIST_A_SIDE, LIST_A_SIDE));
        let mut p = StagePrefsFile::from_held(&vec![0; PREFS_SIZE]).unwrap();
        p.add_pictures(&[(476, small), (174, large), (481, Some((64, 128)))])
            .unwrap();
        assert_eq!(p.dword(PICTURE_LISTS_B_AT), 476);
        assert_eq!(p.dword(PICTURE_LISTS_A_AT), 174);
        assert_eq!(p.dword(PICTURE_LISTS_B_AT + 4), 481);
        assert_eq!(
            picture_list(Some((LIST_A_SIDE, LIST_B_SIDE))),
            PictureList::Large
        );
        assert_eq!(picture_list(None), PictureList::Large);
        // With list B full, a small picture is refused (not put in list A, where it is drawn
        // wrong); a large one still has list A.
        let (b_at, b_count) = LOADED_PICTURES[1];
        let mut b_full = StagePrefsFile::from_held(&vec![0; PREFS_SIZE]).unwrap();
        for n in 0..b_count {
            b_full.set_dword(b_at + 4 * n, 2000 + n as u32);
        }
        let refused = b_full.add_pictures(&[(476, small)]).unwrap_err();
        assert!(refused.0.contains("128"), "{}", refused.0);
        b_full.add_pictures(&[(174, large)]).unwrap();
        assert_eq!(b_full.dword(PICTURE_LISTS_A_AT), 174);
        // With list A full, a large picture goes in list B.
        let (a_at, a_count) = LOADED_PICTURES[0];
        let mut a_full = StagePrefsFile::from_held(&vec![0; PREFS_SIZE]).unwrap();
        for n in 0..a_count {
            a_full.set_dword(a_at + 4 * n, 100 + n as u32);
        }
        a_full.add_pictures(&[(174, large)]).unwrap();
        assert_eq!(a_full.dword(PICTURE_LISTS_B_AT), 174);
    }

    #[test]
    fn objects_of_an_extended_course_fill_slots_and_free_picture_places() {
        let mut p = StagePrefsFile::from_held(&vec![0; PREFS_SIZE]).unwrap();
        p.set_slot_kind(9, 77).unwrap();
        p.set_dword(PICTURE_LISTS_B_AT + 4 * 5, 600);
        let extras = Extras {
            object_slots: vec![(3, 123), (9, 124)],
            skins: vec![(0x12, 311), (0x45, 322), (0x80 + 7, 333)],
            ..Extras::default()
        };
        p.add_objects(&extras).unwrap();
        assert_eq!((p.slot_kind(3), p.slot_kind(9)), (Some(123), Some(124)));
        // A free place takes its picture; the place that holds one keeps it.
        assert_eq!(p.skin(0x12), Some(311));
        assert_eq!(p.skin(0x45), Some(600));
        assert_eq!(p.skin(0x80 + 7), Some(333));
        // A place the lists do not have, and a slot the table does not have, are refused.
        assert_eq!(p.skin(0x35), None);
        assert!(p.put_skin(0x35, 1).is_err());
        assert!(p.set_slot_kind(0x38, 1).is_err());
        assert_eq!(p.slot_kind(0), None);
    }

    #[test]
    fn prefs_overlay_keeps_what_the_file_does_not_reach() {
        let mut p = prefs();
        p.overlay(&[1, 2, 3, 4, 5]);
        assert_eq!(&p.bytes()[..6], &[1, 2, 3, 4, 5, 0xAA]);
        p.overlay(&[]);
        assert_eq!(&p.bytes()[..6], &[1, 2, 3, 4, 5, 0xAA]);
        let long = vec![7u8; PREFS_SIZE + 100];
        p.overlay(&long);
        assert_eq!(p.bytes().len(), PREFS_SIZE);
        assert!(p.bytes().iter().all(|&b| b == 7));
        assert!(StagePrefsFile::from_held(&[0; 5]).is_err());
    }

    #[test]
    fn a_swap_is_the_swap_texture_one() {
        let mut p = StagePrefsFile::from_held(&vec![0; PREFS_SIZE]).unwrap();
        // Stage 0x20 swaps 0x2F82 for 0x2FD0; kind 9 is the old one.
        p.set_dword(TEXTURE_KINDS_AT + 4 * 9, 0x2F82);
        p.set_dword(PICTURE_LISTS_B_AT, 5);
        let swap = p.swap_stage_texture(0x20);
        assert_eq!(swap, Swap::Added { kind: 9, at: 1 });
        assert_eq!(p.texture_kind(9), 0x2FD0);
        assert_eq!(p.swapped(1), 0x2FD0 >> 4);
        // Not this stage, or no old kind: untouched.
        let before = p.clone();
        assert_eq!(p.swap_stage_texture(0x10), Swap::NotThisStage);
        assert_eq!(p.swap_stage_texture(0x20), Swap::NotFound);
        assert_eq!(p, before);
    }

    #[test]
    fn a_listed_new_kind_is_not_listed_again() {
        let mut p = StagePrefsFile::from_held(&vec![0; PREFS_SIZE]).unwrap();
        p.set_dword(TEXTURE_KINDS_AT, 0x2F82);
        p.set_dword(PICTURE_LISTS_B_AT + 8, 0x2FD0);
        assert_eq!(p.swap_stage_texture(0x22), Swap::Listed { kind: 0, at: 2 });
        assert_eq!(p.texture_kind(0), 0x2FD0);
        assert_eq!(p.swapped(0), 0);
    }

    #[test]
    fn tweaks_and_clears() {
        let mut p = prefs();
        p.tweak_stage(0x14);
        assert_eq!(p, prefs());
        p.tweak_stage(0x3E);
        assert_eq!(p.dword(CAR_LIGHT_TABLE_AT + 8), 0xFF);
        assert_eq!(p.dword(CAR_LIGHT_TABLE_AT + 12), 0xAAAA_AAAA);
        p.clear_precipitation_range(false);
        assert_eq!(p.dword(PRECIPITATION_RANGE_AT), 0xAAAA_AAAA);
        p.clear_precipitation_range(true);
        assert_eq!(
            (
                p.dword(PRECIPITATION_RANGE_AT),
                p.dword(PRECIPITATION_RANGE_AT + 4)
            ),
            (0, 0)
        );
        assert_eq!(p.dword(PRECIPITATION_RANGE_AT + 8), 0xAAAA_AAAA);
    }

    #[test]
    fn info_files_lay_in_order_with_the_quirks() {
        let mut info = CourseInfo::new();
        info.lay_file(TEXTURE_INFO_A, &vec![1; 0x1F_4000 + 50])
            .unwrap();
        info.lay_file(MARK_INFO, &[2; 10]).unwrap();
        info.lay_file(TEXTURE_INFO_B, &[3; 20]).unwrap();
        info.bytes[TAIL.0 + 5] = 9;
        info.finish_texture_info();
        let b = info.bytes();
        assert_eq!(b[0x1F_3FFF], 1);
        assert_eq!(b[0x1F_4000], 3);
        assert_eq!(b[0x1F_4000 + 20], 0);
        assert_eq!(b[0x1C_2000 + 9], 2);
        assert_eq!(b[0x1C_2000 + 10], 1);
        assert_eq!(b[LINE_FEEDS_AT - 1], 1);
        assert_eq!(&b[LINE_FEEDS_AT..LINE_FEEDS_AT + 3], &[0x0A; 3]);
        assert_eq!(b[LINE_FEEDS_AT + 3], 1);
        assert_eq!(b[TAIL.1 + 5], 9);
        assert!(info.lay_file((INFO_SIZE - 4, 8), &[]).is_err());
        assert!(info.lay_file((usize::MAX, 8), &[]).is_err());
    }

    #[test]
    fn texture_infos_follow_the_kinds_and_refuse_past_the_info() {
        let mut info = CourseInfo::new();
        for (k, b) in info.bytes.iter_mut().enumerate() {
            *b = k as u8;
        }
        let mut kinds = [0u32; TEXTURE_KINDS];
        kinds[1] = 0x25;
        let all = texture_infos(&kinds, |k| info.kind_record(k)).unwrap();
        assert_eq!(all.len(), TEXTURE_KINDS);
        let rec = info.kind_record(0x25).unwrap();
        let want = stage::texture_info(
            0x25,
            |o| u32::from_le_bytes(rec[o as usize..o as usize + 4].try_into().unwrap()),
            |o| rec[o as usize],
        );
        assert_eq!(all[1], want);
        assert_eq!(all[0].row, 0);
        kinds[7] = (INFO_SIZE / KIND_RECORD) as u32;
        assert!(texture_infos(&kinds, |k| info.kind_record(k)).is_err());
        assert!(info.kind_record(u32::MAX).is_none());
        assert!(
            info.kind_record((INFO_SIZE / KIND_RECORD) as u32 - 1)
                .is_some()
        );
    }
}
