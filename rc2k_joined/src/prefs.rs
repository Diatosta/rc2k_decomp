//! What the stages' preferences (`LOCALDAT`) need of one race: the object kinds of every stage
//! in slots of one table, and the pictures of every stage loaded at once.
//!
//! A face names a texture by a byte, an entry of its stage's own texture table, so the builder
//! works with the stages' own tables (`entries`) and puts the textures its faces read in one table
//! at the end. What cannot differ along the route is here: the object markers carry one slot table
//! (a marker's slot is a byte of the course, and the object models are loaded once, at the race's
//! load), and every picture any stage's textures or models need is loaded at the race's load,
//! after the first stage's own picture lists.

use super::BuildError;
use super::course::{
    CourseImage, EXTRA_SLOTS, FIRST_OBJECT, LAST_OBJECT, dword, is_geometry, is_object,
};
use crate::game::PREFS_SIZE;
use std::collections::{HashMap, HashSet};

/// The texture numbers (picture and place), a dword each.
pub(crate) const TEXTURES_AT: usize = 0x100;
/// Each texture's eight animation frames (texture numbers), a byte each.
pub(crate) const FRAMES_AT: usize = 0x6D0;
/// Each texture's animation speed, a byte.
pub(crate) const SPEEDS_AT: usize = 0xF98;
/// The object slots' kinds, a dword each.
const SLOT_KINDS_AT: usize = 0x500;
/// The three picture lists (a picture for each of 192 kinds), a dword each.
const PICTURES_AT: usize = 0x18C8;
/// Each texture's tint, a dword.
pub(crate) const TINTS_AT: usize = 0x1BCC;
/// The textures a stage has.
pub const TEXTURES: usize = 256;
/// The frames of an animated texture.
pub(crate) const FRAMES: usize = 8;
/// The slot the sky's object has in a stage's own table.
const SKY_SLOT: usize = 1;
/// The slots a stage's own table reaches: the markers' slots are 2 ..= 0x37.
const TABLE_SLOTS: usize = LAST_OBJECT as usize + 1;
/// The kinds the extra pictures are loaded as (the engine's texture numbers 0x140 .. 0x200 are
/// the game's own for nothing else): the first, and how many there are.
pub const EXTRA_FIRST_KIND: u32 = 0x140;
pub const EXTRA_KINDS: usize = 0xC0;

/// Whether `kind` is one of the `extras` pictures' kinds of a race (the first `extras` of
/// `EXTRA_FIRST_KIND ..`). Only such a kind's picture can be a texture fade's sheet: the pictures
/// of every other kind (the stage's own, the front end's) are read from their files whatever
/// their number.
pub fn is_extra_kind(kind: u32, extras: usize) -> bool {
    kind.checked_sub(EXTRA_FIRST_KIND)
        .is_some_and(|n| (n as usize) < extras.min(EXTRA_KINDS))
}

/// The entries of the three picture lists the game loads pictures for: 52 of the first list, 48 of
/// the second and 7 of the third.
const PICTURE_ENTRIES: usize = 52 + 48 + 7;
const FIRST_LIST: usize = 52;
const SECOND_LIST: usize = 48;

/// Which of the three picture lists a picture is kept in, as the game loads it: the first list's
/// pictures are the objects' skins, the second's the faces', the third's the sky's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PictureList {
    Objects,
    Faces,
    Sky,
}

impl PictureList {
    /// The list an entry of the three lists (in order) belongs to.
    fn of_entry(entry: usize) -> Self {
        if entry < FIRST_LIST {
            Self::Objects
        } else if entry < FIRST_LIST + SECOND_LIST {
            Self::Faces
        } else {
            Self::Sky
        }
    }
}

/// A picture loaded beyond the first stage's lists, as the kind of list it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtraPicture {
    pub picture: u32,
    pub list: PictureList,
}

/// What the plan counted, for the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    /// Pictures in the first stage's lists, and the pictures loaded beyond them.
    pub pictures_held: usize,
    pub pictures_extra: usize,
    /// Object kinds in the table, and how many of them are in slots beyond the stage table's.
    pub kinds: usize,
    pub slots_beyond: usize,
    /// The object kinds that found no slot, and the markers of them that are taken away.
    pub kinds_left_out: usize,
    pub markers_left_out: usize,
    /// Each kind left out with how many markers of it are taken away, the most markers first.
    pub left_out: Vec<(u32, usize)>,
    /// How many texture entries each stage's faces use (stage number, entries).
    pub textures_used: Vec<(u32, usize)>,
}

/// The stage's preferences: its 0x206C bytes.
#[derive(Clone, Copy)]
pub(crate) struct Table<'a> {
    pub(crate) bytes: &'a [u8],
}

impl Table<'_> {
    fn dword(&self, at: usize) -> u32 {
        dword(self.bytes, at)
    }

    /// The number (picture and place) of texture `t`.
    pub(crate) fn number(&self, t: usize) -> u32 {
        self.dword(TEXTURES_AT + 4 * t)
    }

    /// The tint of texture `t`.
    pub(crate) fn tint(&self, t: usize) -> u32 {
        self.dword(TINTS_AT + 4 * t)
    }

    /// The animation speed of texture `t`.
    pub(crate) fn speed(&self, t: usize) -> u8 {
        self.bytes[SPEEDS_AT + t]
    }

    /// The texture entries texture `t` shows in turn (none for a texture that is not animated).
    pub(crate) fn frames(&self, t: usize) -> [u8; FRAMES] {
        let mut frames = [0; FRAMES];
        if self.speed(t) != 0 {
            frames
                .copy_from_slice(&self.bytes[FRAMES_AT + FRAMES * t..FRAMES_AT + FRAMES * (t + 1)]);
        }
        frames
    }

    fn slot_kind(&self, slot: usize) -> u32 {
        self.dword(SLOT_KINDS_AT + 4 * slot)
    }

    fn picture_entry(&self, entry: usize) -> u32 {
        self.dword(entry_at(entry))
    }
}

/// Where an entry of the lists is in the preferences.
fn entry_at(entry: usize) -> usize {
    match entry {
        0..FIRST_LIST => PICTURES_AT + 4 * entry,
        _ if entry < FIRST_LIST + SECOND_LIST => PICTURES_AT + 0x100 + 4 * (entry - FIRST_LIST),
        _ => PICTURES_AT + 0x200 + 4 * (entry - FIRST_LIST - SECOND_LIST),
    }
}

/// The texture entries a stage's faces use, with the frames of the animated ones.
pub(crate) fn texture_uses(image: &CourseImage, prefs: &Table) -> Vec<bool> {
    let mut used = vec![false; TEXTURES];
    for face in image.faces.iter().filter(|f| is_geometry(f)) {
        for t in [face[1], face[0x21]] {
            used[usize::from(t)] = true;
        }
    }
    used[0] = false;
    // A frame may be animated in its turn.
    let mut pending: Vec<usize> = (1..TEXTURES).filter(|&t| used[t]).collect();
    while let Some(t) = pending.pop() {
        for frame in prefs.frames(t) {
            let frame = usize::from(frame);
            if frame != 0 && !used[frame] {
                used[frame] = true;
                pending.push(frame);
            }
        }
    }
    used
}

/// The object kinds the stages' slot tables name, each once, in order: the kinds whose models the
/// roads may need the reach of (`build_rally`'s `model_reaches`). A file that is not a stage's
/// preferences names none.
pub fn object_kinds(files: &[super::StageFiles]) -> Vec<u32> {
    let mut kinds: Vec<u32> = files
        .iter()
        .filter(|f| f.prefs.len() == PREFS_SIZE)
        .flat_map(|f| {
            let table = Table { bytes: &f.prefs };
            (usize::from(FIRST_OBJECT)..TABLE_SLOTS).map(move |slot| table.slot_kind(slot))
        })
        .filter(|&kind| kind != 0)
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
}

/// Where each kind the stages draw is among the object slots.
struct Kinds {
    /// The slot of each kind that has one.
    slot_for: HashMap<u32, usize>,
    /// The slot each stage's sky is drawn from.
    sky_slots: Vec<usize>,
    /// The kinds that found no slot (the markers of these are taken away), and how many markers
    /// that is.
    left_out: Vec<(u32, usize)>,
    markers_left_out: usize,
    /// The slots no kind took, in the order a kind takes them.
    free: Vec<usize>,
}

/// The slots after the stage table's own: the markers may name them (`course::is_object`).
fn beyond_slots() -> impl Iterator<Item = usize> {
    EXTRA_SLOTS.into_iter().flatten().map(usize::from)
}

/// The kinds of every stage in one table of slots: the first stage's keep their own slots (its
/// sky in slot 1), the others take free ones, those beyond the stage table's last when the table
/// is full. When there are more kinds than slots the rest go without (see `Kinds::left_out`): the
/// kinds are ranked by the stages' skies first (a stage's sky is drawn from its slot), then by
/// how many markers name them in all the stages (most first), then by the kind's number, and the
/// kinds beyond the free slots are the least ranked.
fn choose_kinds(images: &[CourseImage], tables: &[Table]) -> Kinds {
    // What each stage's markers use, by slot, and how many markers each kind has in all.
    let mut stage_slots: Vec<Vec<usize>> = Vec::new();
    let mut markers: HashMap<u32, usize> = HashMap::new();
    for (image, table) in images.iter().zip(tables) {
        let mut slots: Vec<usize> = Vec::new();
        for face in image.faces.iter().filter(|f| is_object(f)) {
            let slot = usize::from(face[1]);
            slots.push(slot);
            let kind = table.slot_kind(slot);
            if kind != 0 {
                *markers.entry(kind).or_default() += 1;
            }
        }
        slots.sort_unstable();
        slots.dedup();
        stage_slots.push(slots);
    }
    let mut slot_for: HashMap<u32, usize> = HashMap::new();
    let mut taken = vec![false; 0x100];
    taken[0] = true;
    taken[SKY_SLOT] = true;
    for &slot in &stage_slots[0] {
        let kind = tables[0].slot_kind(slot);
        if kind != 0 && !slot_for.contains_key(&kind) {
            slot_for.insert(kind, slot);
            taken[slot] = true;
        }
    }
    let first_sky = tables[0].slot_kind(SKY_SLOT);
    if first_sky != 0 {
        slot_for.entry(first_sky).or_insert(SKY_SLOT);
    }
    // The kinds the other stages want that have no slot yet, in the order the stages meet them:
    // each stage's markers by slot, then its sky.
    let skies: HashSet<u32> = tables
        .iter()
        .map(|t| t.slot_kind(SKY_SLOT))
        .filter(|&k| k != 0)
        .collect();
    let mut wanted: Vec<u32> = Vec::new();
    for (slots, table) in stage_slots.iter().zip(tables) {
        let own = slots.iter().map(|&slot| table.slot_kind(slot));
        for kind in own.chain(Some(table.slot_kind(SKY_SLOT))) {
            if kind != 0 && !slot_for.contains_key(&kind) && !wanted.contains(&kind) {
                wanted.push(kind);
            }
        }
    }
    let free: Vec<usize> = (FIRST_OBJECT as usize..TABLE_SLOTS)
        .filter(|&s| !taken[s])
        .chain(beyond_slots())
        .collect();
    let mut left_out = Vec::new();
    let mut markers_left_out = 0;
    if wanted.len() > free.len() {
        let mut ranked = wanted.clone();
        ranked.sort_by_key(|k| {
            (
                !skies.contains(k),
                std::cmp::Reverse(markers.get(k).copied().unwrap_or(0)),
                *k,
            )
        });
        let gone = ranked.split_off(free.len());
        left_out = gone
            .iter()
            .map(|k| (*k, markers.get(k).copied().unwrap_or(0)))
            .collect();
        markers_left_out = left_out.iter().map(|k| k.1).sum();
        wanted.retain(|k| !gone.contains(k));
    }
    for (&kind, &slot) in wanted.iter().zip(&free) {
        slot_for.insert(kind, slot);
    }
    let free = free.iter().copied().skip(wanted.len()).collect();
    let sky_slots = tables
        .iter()
        .map(|table| match slot_for.get(&table.slot_kind(SKY_SLOT)) {
            Some(&slot) if table.slot_kind(SKY_SLOT) != 0 => slot,
            _ => SKY_SLOT,
        })
        .collect();
    Kinds {
        slot_for,
        sky_slots,
        left_out,
        markers_left_out,
        free,
    }
}

/// What the stages need of one race's preferences.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The first stage's preferences, with the kinds of the slots its table reaches.
    pub base: Vec<u8>,
    /// The kinds of the slots beyond that table: (slot, kind).
    pub extra_slots: Vec<(u32, u32)>,
    /// The slot each stage's sky is drawn from.
    pub sky_slots: Vec<u32>,
    /// The pictures loaded beyond the first stage's lists, in kinds `EXTRA_FIRST_KIND` on.
    pub extra_pictures: Vec<ExtraPicture>,
    /// The texture entries each stage's faces use.
    pub used: Vec<Vec<bool>>,
    /// Every picture the race loads: the first stage's lists' and the extra ones.
    pub pictures: HashSet<u32>,
    pub report: MergeReport,
    /// The slot each kind of the stages has.
    slot_of: HashMap<u32, usize>,
    /// The slots no kind has yet (an object put on the course takes one).
    free_slots: Vec<usize>,
}

impl Plan {
    /// The plan of a race as a finished build states it: its preferences `base` (which hold the
    /// slots of the stage table and the pictures of the first stage's lists), the slots beyond that
    /// table and the pictures loaded beyond the lists. What the objects put on a finished course
    /// need of it (`slot_for_kind`, `add_picture`, `put_skin`) is all it holds; the stages' own
    /// counts (`used`, the skies, the report) are not known any more.
    pub fn reopened(
        base: Vec<u8>,
        extra_slots: Vec<(u32, u32)>,
        extra_pictures: Vec<ExtraPicture>,
    ) -> Plan {
        let table = Table { bytes: &base };
        let mut slot_of: HashMap<u32, usize> = HashMap::new();
        let mut free_slots: Vec<usize> = Vec::new();
        // The sky's slot is the sky's, whatever it holds.
        let sky = table.slot_kind(SKY_SLOT);
        if sky != 0 {
            slot_of.insert(sky, SKY_SLOT);
        }
        for slot in usize::from(FIRST_OBJECT)..TABLE_SLOTS {
            match table.slot_kind(slot) {
                0 => free_slots.push(slot),
                kind => {
                    slot_of.entry(kind).or_insert(slot);
                }
            }
        }
        for &(slot, kind) in &extra_slots {
            slot_of.entry(kind).or_insert(slot as usize);
        }
        free_slots.extend(
            beyond_slots().filter(|slot| !extra_slots.iter().any(|&(s, _)| s as usize == *slot)),
        );
        let mut pictures: HashSet<u32> = (0..PICTURE_ENTRIES)
            .map(|e| table.picture_entry(e))
            .filter(|&p| p != 0 && p != u32::MAX)
            .collect();
        pictures.extend(extra_pictures.iter().map(|e| e.picture));
        Plan {
            base,
            extra_slots,
            sky_slots: Vec::new(),
            extra_pictures,
            used: Vec::new(),
            pictures,
            report: MergeReport::default(),
            slot_of,
            free_slots,
        }
    }

    /// The slot that holds object kind `kind`: the one it has, or a free one it is put in. `None`
    /// when every slot of the table and beyond it is a kind's.
    pub fn slot_for_kind(&mut self, kind: u32) -> Option<u8> {
        if let Some(&slot) = self.slot_of.get(&kind) {
            return u8::try_from(slot).ok();
        }
        if self.free_slots.is_empty() {
            return None;
        }
        let slot = self.free_slots.remove(0);
        if slot < TABLE_SLOTS {
            let at = SLOT_KINDS_AT + 4 * slot;
            self.base[at..at + 4].copy_from_slice(&kind.to_le_bytes());
        } else {
            self.extra_slots.push((slot as u32, kind));
            self.extra_slots.sort_unstable();
        }
        self.slot_of.insert(kind, slot);
        u8::try_from(slot).ok()
    }

    /// Picture `picture` loaded with the course, as an object's picture, unless it is loaded already;
    /// whether it is loaded now (`false`: the course has no room for more extra pictures).
    pub fn add_picture(&mut self, picture: u32) -> bool {
        if self.pictures.contains(&picture) {
            return true;
        }
        if self.extra_pictures.len() >= EXTRA_KINDS {
            return false;
        }
        self.extra_pictures.push(ExtraPicture {
            picture,
            list: PictureList::Objects,
        });
        self.pictures.insert(picture);
        true
    }

    /// Picture `picture` put in the first stage's picture lists at the place of texture kind `kind`,
    /// when the place is empty; whether it was put (a place with a picture keeps it). A kind the
    /// lists give no place is not put.
    pub fn put_skin(&mut self, kind: u32, picture: u32) -> bool {
        let entry = if kind < FIRST_LIST as u32 {
            kind as usize
        } else if (0x40..0x40 + SECOND_LIST as u32).contains(&kind) {
            FIRST_LIST + (kind - 0x40) as usize
        } else if (0x80..0x87).contains(&kind) {
            FIRST_LIST + SECOND_LIST + (kind - 0x80) as usize
        } else {
            return false;
        };
        let at = entry_at(entry);
        let have = u32::from_le_bytes([
            self.base[at],
            self.base[at + 1],
            self.base[at + 2],
            self.base[at + 3],
        ]);
        if have != 0 && have != u32::MAX {
            return false;
        }
        self.base[at..at + 4].copy_from_slice(&picture.to_le_bytes());
        self.pictures.insert(picture);
        true
    }

    /// Every slot with the object kind it holds, kind 0 (empty) left out.
    fn slot_kinds(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let base = (0..TABLE_SLOTS).map(|slot| {
            let at = SLOT_KINDS_AT + 4 * slot;
            let kind = u32::from_le_bytes([
                self.base[at],
                self.base[at + 1],
                self.base[at + 2],
                self.base[at + 3],
            ]);
            (slot as u32, kind)
        });
        base.chain(self.extra_slots.iter().copied())
            .filter(|&(_, kind)| kind != 0)
    }

    /// The object slots whose kind `wanted` accepts (the slots the markers of the stages name).
    pub fn slots_of(&self, wanted: impl Fn(u32) -> bool) -> std::collections::HashSet<u8> {
        self.slot_kinds()
            .filter(|&(_, kind)| wanted(kind))
            .map(|(slot, _)| slot as u8)
            .collect()
    }

    /// The kind of the objects a slot holds.
    pub fn kind_of(&self, slot: u8) -> Option<u32> {
        self.slot_kinds()
            .find(|&(s, _)| s == u32::from(slot))
            .map(|(_, kind)| kind)
    }
}

/// The pictures to load beyond the first stage's lists: those of the other stages' lists, and
/// those of the textures their faces use, each as the list kind it is in a stage that has it
/// (the faces' alone as a face picture). Refused: more than the extra kinds hold.
fn extra_pictures(
    tables: &[Table],
    used: &[Vec<bool>],
) -> Result<(Vec<ExtraPicture>, HashSet<u32>, usize), BuildError> {
    let held: HashSet<u32> = (0..PICTURE_ENTRIES)
        .map(|e| tables[0].picture_entry(e))
        .filter(|&p| p != 0)
        .collect();
    let mut seen = held.clone();
    let mut extra = Vec::new();
    for (stage, table) in tables.iter().enumerate().skip(1) {
        for entry in 0..PICTURE_ENTRIES {
            let picture = table.picture_entry(entry);
            if picture != 0 && seen.insert(picture) {
                extra.push(ExtraPicture {
                    picture,
                    list: PictureList::of_entry(entry),
                });
            }
        }
        for t in (1..TEXTURES).filter(|&t| used[stage][t]) {
            let picture = table.number(t) >> 4;
            if table.number(t) != 0 && picture != 0 && seen.insert(picture) {
                extra.push(ExtraPicture {
                    picture,
                    list: PictureList::Faces,
                });
            }
        }
    }
    // The first stage's own textures that its lists do not hold.
    for t in (1..TEXTURES).filter(|&t| used[0][t]) {
        let picture = tables[0].number(t) >> 4;
        if tables[0].number(t) != 0 && picture != 0 && seen.insert(picture) {
            extra.push(ExtraPicture {
                picture,
                list: PictureList::Faces,
            });
        }
    }
    if extra.len() > EXTRA_KINDS {
        return Err(BuildError::new(format!(
            "{} pictures beyond the first stage's lists: room for {EXTRA_KINDS}",
            extra.len()
        )));
    }
    Ok((extra, seen, held.len()))
}

/// Plans the race's preferences from the stages': numbers each stage's object markers by the
/// one table of slots (the textures stay as they are: each stage keeps its own table, see
/// `entries`). `numbers` are the stages' numbers, for the report. Refused: preferences of the wrong
/// size, no stages, or more kinds or pictures than fit.
pub fn plan(
    images: &mut [CourseImage],
    prefs: &[Vec<u8>],
    numbers: &[u32],
) -> Result<Plan, BuildError> {
    if images.is_empty() || images.len() != prefs.len() || images.len() != numbers.len() {
        return Err(BuildError::new("no stages to merge"));
    }
    if prefs.iter().any(|p| p.len() != PREFS_SIZE) {
        return Err(BuildError::new("preferences of the wrong size"));
    }
    let tables: Vec<Table> = prefs.iter().map(|p| Table { bytes: p }).collect();
    let kinds = choose_kinds(images, &tables);
    let used: Vec<Vec<bool>> = images
        .iter()
        .zip(&tables)
        .map(|(image, table)| texture_uses(image, table))
        .collect();
    let (extra_pictures, pictures, held) = extra_pictures(&tables, &used)?;
    // The markers' slots, by the kind each stage's slot holds (a marker of a slot with no kind
    // shows nothing: it is taken away).
    for (image, table) in images.iter_mut().zip(&tables) {
        image.retain_faces(|_, f| {
            !is_object(f)
                || kinds
                    .slot_for
                    .contains_key(&table.slot_kind(usize::from(f[1])))
        });
        for face in image.faces.iter_mut().filter(|f| is_object(f)) {
            let kind = table.slot_kind(usize::from(face[1]));
            face[1] = kinds.slot_for[&kind] as u8;
        }
    }
    let mut base = prefs[0].clone();
    let mut extra_slots = Vec::new();
    for (&kind, &slot) in &kinds.slot_for {
        if slot < TABLE_SLOTS {
            base[SLOT_KINDS_AT + 4 * slot..SLOT_KINDS_AT + 4 * slot + 4]
                .copy_from_slice(&kind.to_le_bytes());
        } else {
            extra_slots.push((slot as u32, kind));
        }
    }
    extra_slots.sort_unstable();
    let report = MergeReport {
        pictures_held: held,
        pictures_extra: extra_pictures.len(),
        kinds: kinds.slot_for.len(),
        slots_beyond: extra_slots.len(),
        kinds_left_out: kinds.left_out.len(),
        left_out: {
            let mut gone = kinds.left_out.clone();
            gone.sort_by_key(|&(kind, markers)| (std::cmp::Reverse(markers), kind));
            gone
        },
        markers_left_out: kinds.markers_left_out,
        textures_used: numbers
            .iter()
            .zip(&used)
            .map(|(&n, u)| (n, u.iter().filter(|&&b| b).count()))
            .collect(),
    };
    Ok(Plan {
        base,
        extra_slots,
        sky_slots: kinds.sky_slots.iter().map(|&s| s as u32).collect(),
        extra_pictures,
        used,
        pictures,
        report,
        slot_of: kinds.slot_for,
        free_slots: kinds.free,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_extra_pictures_kinds_are_extra() {
        assert!(!is_extra_kind(0x13F, 5));
        assert!(is_extra_kind(EXTRA_FIRST_KIND, 5));
        assert!(is_extra_kind(EXTRA_FIRST_KIND + 4, 5));
        assert!(!is_extra_kind(EXTRA_FIRST_KIND + 5, 5));
        // The front end's kinds, whatever the race holds.
        assert!(!is_extra_kind(0x258, EXTRA_KINDS));
        assert!(!is_extra_kind(0x2BC, EXTRA_KINDS));
        assert!(!is_extra_kind(EXTRA_FIRST_KIND, 0));
    }

    use super::*;
    use crate::course::tests::straight;
    use crate::course::{FACE, MARKER, is_extra_slot, set_dword as put};

    /// A stage image of `straight` with its faces' texture and its tree slot given, and the
    /// preferences that go with it: texture `texture` is picture `picture`, which is in the second
    /// list's first entry, slot 5 is object kind `kind`, the sky (slot 1) is kind `sky`, and
    /// `picture + 1000` is in the first list's first entry.
    fn stage(texture: u8, picture: u32, kind: u32, sky: u32) -> (CourseImage, Vec<u8>) {
        let mut image = straight(30, 0, 0);
        for face in image.faces.iter_mut().filter(|f| is_geometry(f)) {
            face[1] = texture;
        }
        let mut prefs = vec![0u8; PREFS_SIZE];
        put(&mut prefs, TEXTURES_AT + 4 * texture as usize, picture << 4);
        put(&mut prefs, SLOT_KINDS_AT + 4 * 5, kind);
        put(&mut prefs, SLOT_KINDS_AT + 4 * SKY_SLOT, sky);
        put(&mut prefs, entry_at(0), picture + 1000);
        put(&mut prefs, entry_at(FIRST_LIST), picture);
        (image, prefs)
    }

    fn marker_slots(image: &CourseImage) -> Vec<u8> {
        image
            .faces
            .iter()
            .filter(|f| is_object(f))
            .map(|f| f[1])
            .collect()
    }

    #[test]
    fn every_stages_pictures_are_loaded_beyond_the_first_stages_lists() {
        let (a, pa) = stage(3, 200, 6, 0);
        let (b, pb) = stage(3, 300, 7, 0);
        let mut images = [a, b];
        let plan = plan(&mut images, &[pa, pb], &[41, 42]).unwrap();
        // The first stage's list entries are held; the second stage's (an object skin in the first
        // list, and its texture's picture in the second) are extra.
        let pictures: Vec<(u32, PictureList)> = plan
            .extra_pictures
            .iter()
            .map(|e| (e.picture, e.list))
            .collect();
        assert_eq!(
            pictures,
            [(1300, PictureList::Objects), (300, PictureList::Faces)]
        );
        assert_eq!(plan.report.pictures_held, 2);
        assert_eq!(plan.report.pictures_extra, 2);
        // The textures are not renumbered: each stage's faces keep their entry.
        for image in &images {
            assert!(
                image
                    .faces
                    .iter()
                    .filter(|f| is_geometry(f))
                    .all(|f| f[1] == 3)
            );
        }
    }

    #[test]
    fn a_picture_both_stages_have_is_loaded_once() {
        let (a, pa) = stage(3, 200, 6, 0);
        let (b, pb) = stage(4, 200, 7, 0);
        let mut images = [a, b];
        let plan = plan(&mut images, &[pa, pb], &[41, 42]).unwrap();
        assert!(plan.extra_pictures.is_empty());
    }

    #[test]
    fn the_kinds_of_every_stage_are_in_slots_and_the_markers_name_them() {
        let (a, pa) = stage(3, 200, 6, 90);
        let (b, pb) = stage(3, 300, 7, 91);
        let (c, pc) = stage(3, 400, 6, 90);
        let mut images = [a, b, c];
        let plan = plan(&mut images, &[pa, pb, pc], &[41, 42, 43]).unwrap();
        // Kinds 6 and 7 and the two skies are four kinds; the first stage's keep their slots.
        assert_eq!(plan.report.kinds, 4);
        assert_eq!(plan.report.slots_beyond, 0);
        assert_eq!(marker_slots(&images[0]), [5]);
        assert_eq!(dword(&plan.base, SLOT_KINDS_AT + 4 * 5), 6);
        assert_eq!(plan.sky_slots[0], 1);
        assert_eq!(dword(&plan.base, SLOT_KINDS_AT + 4 * SKY_SLOT), 90);
        // The second stage's kind 7 is in a free slot of the table, as its sky; the third stage's
        // kind 6 and sky are the first stage's.
        let slot7 = marker_slots(&images[1])[0];
        assert_ne!(slot7, 5);
        assert_eq!(dword(&plan.base, SLOT_KINDS_AT + 4 * usize::from(slot7)), 7);
        assert_ne!(plan.sky_slots[1], 1);
        assert_eq!(
            dword(&plan.base, SLOT_KINDS_AT + 4 * plan.sky_slots[1] as usize),
            91
        );
        assert_eq!(marker_slots(&images[2]), [5]);
        assert_eq!(plan.sky_slots[2], 1);
    }

    /// Two stages that use every slot of the table: the first's slot `n` holds kind `100 + n`; the
    /// second's holds the same kind, but the first `new` slots a kind of their own (`200 + n`).
    fn full_stages(new: usize) -> ([CourseImage; 2], [Vec<u8>; 2]) {
        let (mut a, mut pa) = stage(3, 200, 6, 0);
        let (mut b, mut pb) = stage(3, 300, 6, 0);
        for (n, slot) in (2..=LAST_OBJECT as usize).enumerate() {
            put(&mut pa, SLOT_KINDS_AT + 4 * slot, 100 + slot as u32);
            let own = if n < new { 200 } else { 100 };
            put(&mut pb, SLOT_KINDS_AT + 4 * slot, own + slot as u32);
            let mut marker = [0u8; FACE];
            marker[0] = MARKER;
            marker[1] = slot as u8;
            a.faces.push(marker);
            b.faces.push(marker);
        }
        ([a, b], [pa, pb])
    }

    #[test]
    fn kinds_past_the_stage_table_go_to_the_slots_beyond_it() {
        let (mut images, prefs) = full_stages(10);
        let plan = plan(&mut images, &prefs, &[41, 42]).unwrap();
        assert_eq!(plan.report.slots_beyond, 10);
        assert_eq!(plan.extra_slots.len(), 10);
        for (slot, kind) in &plan.extra_slots {
            assert!(is_extra_slot(*slot as u8));
            assert!((200..300).contains(kind));
        }
        // Every marker of the second stage names a slot of its kind.
        for face in images[1].faces.iter().filter(|f| is_object(f)) {
            let slot = usize::from(face[1]);
            let kind = if slot < TABLE_SLOTS {
                dword(&plan.base, SLOT_KINDS_AT + 4 * slot)
            } else {
                plan.extra_slots
                    .iter()
                    .find(|(s, _)| *s as usize == slot)
                    .unwrap()
                    .1
            };
            assert!(kind == 6 || kind >= 100, "{kind}");
        }
    }

    #[test]
    fn kinds_beyond_the_slots_are_left_out_with_their_markers() {
        let (mut images, prefs) = full_stages(beyond_slots().count() + 1);
        let plan = plan(&mut images, &prefs, &[41, 42]).unwrap();
        assert_eq!(plan.report.kinds_left_out, 1);
        assert_eq!(plan.report.markers_left_out, 1);
        assert_eq!(plan.report.slots_beyond, beyond_slots().count());
    }

    #[test]
    fn a_marker_of_a_slot_with_no_kind_is_taken_away() {
        let (a, pa) = stage(3, 200, 6, 0);
        let (b, mut pb) = stage(3, 300, 0, 0);
        put(&mut pb, SLOT_KINDS_AT + 4 * 5, 0);
        let mut images = [a, b];
        plan(&mut images, &[pa, pb], &[41, 42]).unwrap();
        assert!(marker_slots(&images[1]).is_empty());
    }

    #[test]
    fn the_textures_a_stage_uses_include_its_animations_frames() {
        let (a, mut pa) = stage(3, 200, 6, 0);
        pa[SPEEDS_AT + 3] = 2;
        pa[FRAMES_AT + FRAMES * 3] = 9;
        pa[FRAMES_AT + FRAMES * 3 + 1] = 10;
        pa[SPEEDS_AT + 10] = 2;
        pa[FRAMES_AT + FRAMES * 10] = 11;
        let used = texture_uses(&a, &Table { bytes: &pa });
        let entries: Vec<usize> = (0..TEXTURES).filter(|&t| used[t]).collect();
        assert_eq!(entries, [3, 9, 10, 11]);
    }

    #[test]
    fn an_object_kind_picture_is_in_a_list_by_its_entry() {
        assert_eq!(PictureList::of_entry(0), PictureList::Objects);
        assert_eq!(PictureList::of_entry(51), PictureList::Objects);
        assert_eq!(PictureList::of_entry(52), PictureList::Faces);
        assert_eq!(PictureList::of_entry(99), PictureList::Faces);
        assert_eq!(PictureList::of_entry(100), PictureList::Sky);
        assert_eq!(entry_at(0), PICTURES_AT);
        assert_eq!(entry_at(52), PICTURES_AT + 0x100);
        assert_eq!(entry_at(100), PICTURES_AT + 0x200);
    }

    #[test]
    fn a_reopened_plan_holds_the_slots_and_pictures_of_the_race_it_was_made_from() {
        let (a, pa) = stage(3, 200, 6, 0);
        let (b, pb) = stage(3, 300, 7, 0);
        let mut images = [a, b];
        let mut made = plan(&mut images, &[pa, pb], &[41, 42]).unwrap();
        let mut again = Plan::reopened(
            made.base.clone(),
            made.extra_slots.clone(),
            made.extra_pictures.clone(),
        );
        // The kinds the stages have keep their slots; a kind none has takes the same free slot in
        // both, and the pictures loaded are the same.
        for kind in [6, 7] {
            assert_eq!(again.slot_for_kind(kind), made.slot_for_kind(kind));
        }
        assert_eq!(again.slot_for_kind(88), made.slot_for_kind(88));
        assert_eq!(again.base, made.base);
        assert_eq!(again.pictures, made.pictures);
        assert!(again.add_picture(1300), "a picture the race loads already");
        assert_eq!(again.extra_pictures.len(), made.extra_pictures.len());
        assert!(again.add_picture(4000));
        assert_eq!(again.extra_pictures.len(), made.extra_pictures.len() + 1);
    }
}
