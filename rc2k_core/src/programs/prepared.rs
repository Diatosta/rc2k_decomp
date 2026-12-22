//! A course a program built, made ready for the loaders: the course file as the extended format
//! holds it (the texture table past the first 256 in its container), the preferences the race
//! loads and the parts beside them.

use super::Refusal;
use super::output::CourseResult;
use crate::race::extended_course::{self, ExtraTexture, Extras, FacePicture, Traits};
use crate::race::faces::BYTE_TEXTURES;
use crate::race::sections::{Blend, Look, Section};
use crate::race::stage_files::{PREFS_SIZE, StagePrefsFile};

/// How far along a stretch of the course (of its checkpoints) a look holds before it changes into
/// the next one's, which it reaches at the next stretch's first checkpoint.
const LOOK_HOLDS: f64 = 0.75;

/// The kinds the pictures a course loads beyond the stage's lists are loaded as (the engine's
/// texture kinds 0x140 .. 0x200 are the game's own for nothing else): the first, and how many.
pub const EXTRA_FIRST_KIND: u32 = 0x140;
pub const EXTRA_KINDS: usize = 0xC0;

/// Whether `kind` is one of the first `extras` extra pictures' kinds. Only such a kind's picture
/// can be a fade sheet: every other kind's picture is read from its file whatever its number.
pub fn is_extra_kind(kind: u32, extras: usize) -> bool {
    kind.checked_sub(EXTRA_FIRST_KIND)
        .is_some_and(|n| (n as usize) < extras.min(EXTRA_KINDS))
}

/// The first object slot of the car blocks, and the slots a block has.
const CAR_BLOCK_FIRST: u32 = 0x50;
const CAR_BLOCK_SLOTS: u32 = 0x14;

/// A built course for a race.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    /// The course in the extended format: always a container, so that the textures' high bits in
    /// its faces are read as they are.
    pub file: Vec<u8>,
    /// The stage preferences the race loads in place of the stage's own files.
    pub prefs: Vec<u8>,
    /// The checked result, whose parts the loaders read.
    pub result: CourseResult,
}

impl Prepared {
    /// The most cars a race on this course may hold: the object slots the course adds beyond the
    /// stage table's may be in the blocks of cars, and a block is free only when its car is not
    /// in the race (`None`: no slot of a car block is used).
    pub fn most_cars(&self) -> Option<u32> {
        self.result
            .parts
            .slots
            .iter()
            .filter_map(|&(slot, _)| slot.checked_sub(CAR_BLOCK_FIRST))
            .map(|n| n / CAR_BLOCK_SLOTS)
            .min()
    }

    /// The course's sections for the race (`race::sections::offer`): each stretch of the result
    /// with its bank's look, changing into the next stretch's look over the last quarter of the
    /// stretch. The first section starts at checkpoint 0.
    pub fn sections(&self) -> Vec<Section> {
        let result = &self.result;
        result
            .sections
            .iter()
            .enumerate()
            .map(|(n, section)| {
                let bank = &result.banks[section.bank as usize];
                let start = if n == 0 { 0 } else { section.first };
                let blend = n.checked_sub(1).and_then(|before| {
                    let b = &result.sections[before];
                    let held = b.first + (f64::from(b.last - b.first) * LOOK_HOLDS).ceil() as u32;
                    (held < start).then_some(Blend {
                        from: held.max(b.first),
                        to: start,
                    })
                });
                Section {
                    name: None,
                    start,
                    blend,
                    look: Look {
                        prefs: bank.prefs.clone(),
                        sky_slot: bank.sky_slot,
                    },
                }
            })
            .collect()
    }

    /// Makes the result ready. Refused: textures or pictures the container cannot hold, which the
    /// result's own checks let through only if the two disagree.
    pub fn new(result: CourseResult) -> Result<Prepared, Refusal> {
        let table = result.parts.textures.as_deref().unwrap_or(&[]);
        let textures: Vec<ExtraTexture> = table
            .iter()
            .enumerate()
            .skip(BYTE_TEXTURES)
            .map(|(at, t)| ExtraTexture {
                kind: t.kind,
                // An entry of the course's own that lays its kind's picture another way.
                record: result
                    .parts
                    .texture_records
                    .iter()
                    .find(|r| r.entry as usize == at)
                    .map(|r| Box::new(r.record)),
                traits: Traits {
                    tint: t.tint,
                    speed: t.speed,
                    frames: t.frames,
                },
            })
            .collect();
        let mut extras = Extras {
            textures,
            face_pictures: result
                .parts
                .face_pictures
                .iter()
                .map(|p| FacePicture {
                    face: p.face,
                    corners: p.corners,
                })
                .collect(),
            ..Extras::default()
        };
        // The pictures of the table's kinds past the first 256 are loaded with the stage, except
        // those the result loads itself as its extra pictures (kinds `EXTRA_FIRST_KIND` on): they
        // need no place in the stage's lists, of which a course may have few free.
        extras.pictures = extras
            .pictures_of_kinds()
            .into_iter()
            .filter(|p| result.parts.pictures.iter().all(|e| e.picture != *p))
            .collect();
        // The first bank's preferences are the course's when the result names none of its own.
        let prefs = match &result.parts.prefs {
            Some(prefs) => prefs.clone(),
            None => result.banks[0].prefs.clone(),
        };
        debug_assert_eq!(prefs.len(), PREFS_SIZE);
        // The race lists the pictures the preferences do not list yet in the lists' free places:
        // refuse here, with the reason, a course those places cannot hold. The pictures' sizes,
        // which choose the list, are their files' and only the race reads them: here each may be
        // in either list (as a large one).
        let any_list: Vec<(u32, Option<(u32, u32)>)> =
            extras.pictures.iter().map(|&p| (p, None)).collect();
        StagePrefsFile::from_held(&prefs)
            .and_then(|mut lists| lists.add_pictures(&any_list))
            .map_err(|e| {
                Refusal::new(format!(
                    "has pictures the stage's lists cannot hold: {}",
                    e.0
                ))
            })?;
        // A course that is a container already has its textures (the result's check refuses one
        // that has a table in the result as well).
        let file = if extended_course::is_extended(&result.course) {
            if !result.parts.face_pictures.is_empty() {
                return Err(Refusal::new(
                    "gives faces picture corners beside a course in the extended format, which carries its own",
                ));
            }
            result.course.clone()
        } else {
            extended_course::join(&result.course, &extras)
                .map_err(|e| Refusal::new(format!("has a course the game cannot hold: {}", e.0)))?
        };
        Ok(Prepared {
            file,
            prefs,
            result,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::course::CourseSummary;
    use crate::programs::output::Bank;
    use rc2k_program::built::{Parts, TextureEntry};

    /// Preferences of nonzero bytes whose two picture lists are all free.
    fn bank_prefs() -> Vec<u8> {
        let mut prefs = vec![3; PREFS_SIZE];
        for &(at, count) in &crate::race::stage_files::LOADED_PICTURES[..2] {
            prefs[at..at + 4 * count].fill(0);
        }
        prefs
    }

    fn result(textures: Option<Vec<TextureEntry>>, prefs: Option<Vec<u8>>) -> CourseResult {
        CourseResult {
            course: vec![7; 0x100],
            summary: CourseSummary {
                faces: 0,
                points: 0,
                records: 0,
                checks_forward: 0,
                checks_backward: 0,
                farthest: 0,
            },
            banks: vec![Bank {
                sky_slot: 1,
                prefs: bank_prefs(),
            }],
            sections: vec![
                crate::programs::output::Section {
                    first: 0,
                    last: 100,
                    bank: 0,
                },
                crate::programs::output::Section {
                    first: 120,
                    last: 200,
                    bank: 0,
                },
            ],
            places: Vec::new(),
            report: String::new(),
            parts: Parts {
                textures,
                prefs,
                ..Parts::default()
            },
        }
    }

    fn table(n: usize) -> Vec<TextureEntry> {
        (0..n)
            .map(|k| TextureEntry {
                kind: if k == 0 { 0 } else { 0x1000 + k as u32 },
                tint: k as u32,
                speed: (k % 3) as u16,
                frames: [k as u16 % 256; 8],
            })
            .collect()
    }

    #[test]
    fn slots_in_car_blocks_limit_the_cars() {
        let mut r = result(None, None);
        assert_eq!(Prepared::new(r.clone()).unwrap().most_cars(), None);
        // Slot 0x4F is below the car blocks; 0xAB is in block 4, 0x64 in block 1.
        r.parts.slots = vec![(0x4F, 5), (0xAB, 6)];
        assert_eq!(Prepared::new(r.clone()).unwrap().most_cars(), Some(4));
        r.parts.slots.push((0x64, 7));
        assert_eq!(Prepared::new(r).unwrap().most_cars(), Some(1));
    }

    #[test]
    fn extra_kinds_are_the_first_pictures_beyond_the_lists() {
        assert!(is_extra_kind(0x140, 1));
        assert!(!is_extra_kind(0x141, 1));
        assert!(!is_extra_kind(0x13F, 5));
        assert!(is_extra_kind(0x140 + 0xBF, 0xC0 + 9));
        assert!(!is_extra_kind(0x140 + 0xC0, 0xC0 + 9));
    }

    #[test]
    fn the_sections_change_look_over_the_last_quarter_of_each_stretch() {
        let prepared = Prepared::new(result(None, None)).unwrap();
        let sections = prepared.sections();
        assert_eq!(sections.len(), 2);
        assert_eq!((sections[0].start, sections[0].blend), (0, None));
        assert_eq!(sections[1].start, 120);
        assert_eq!(sections[1].blend, Some(Blend { from: 75, to: 120 }));
        assert_eq!(sections[1].look.sky_slot, 1);
        assert!(
            crate::race::sections::Sections::new(sections, 200).is_ok(),
            "the table the race checks"
        );
    }

    #[test]
    fn the_textures_past_the_first_256_go_in_the_container() {
        let prepared = Prepared::new(result(Some(table(300)), None)).unwrap();
        let parts = extended_course::split(&prepared.file).unwrap();
        assert!(parts.extended);
        assert_eq!(parts.course, &[7; 0x100][..]);
        assert_eq!(parts.extras.textures.len(), 300 - BYTE_TEXTURES);
        let first = &parts.extras.textures[0];
        assert_eq!(first.kind, 0x1000 + 256);
        assert_eq!(first.traits.tint, 256);
        assert_eq!(first.traits.speed, (256 % 3) as u16);
    }

    /// A table of 256 plain entries and `pictures` more, each of its own picture.
    fn many(pictures: usize) -> Vec<TextureEntry> {
        (0..BYTE_TEXTURES + pictures)
            .map(|k| TextureEntry {
                kind: if k == 0 { 0 } else { (k as u32) << 4 },
                tint: 0,
                speed: 0,
                frames: [0; 8],
            })
            .collect()
    }

    #[test]
    fn pictures_the_result_loads_itself_are_not_listed_in_the_container() {
        let mut r = result(Some(many(59)), None);
        let held = |r: &CourseResult| {
            let prepared = Prepared::new(r.clone()).unwrap();
            extended_course::split(&prepared.file)
                .unwrap()
                .extras
                .pictures
                .len()
        };
        assert_eq!(held(&r), 59);
        // Textures 256 .. 315 name the pictures 256 .. 315: the result loads all but five.
        r.parts.pictures = (256..310)
            .map(|picture| rc2k_program::built::ExtraPicture { picture, list: 1 })
            .collect();
        assert_eq!(held(&r), 5);
    }

    #[test]
    fn pictures_the_lists_have_no_free_place_for_are_refused() {
        let mut r = result(Some(many(2)), None);
        assert!(Prepared::new(r.clone()).is_ok());
        r.banks[0].prefs = vec![3; PREFS_SIZE];
        let why = Prepared::new(r).unwrap_err();
        assert!(format!("{why}").contains("lists cannot hold"), "{why}");
    }

    #[test]
    fn a_table_of_256_or_less_gives_a_container_with_no_textures_and_the_banks_prefs() {
        let prepared = Prepared::new(result(Some(table(100)), None)).unwrap();
        assert!(extended_course::is_extended(&prepared.file));
        assert!(
            extended_course::split(&prepared.file)
                .unwrap()
                .extras
                .textures
                .is_empty()
        );
        assert_eq!(prepared.prefs, bank_prefs());
        let own = Prepared::new(result(None, Some(vec![9; PREFS_SIZE]))).unwrap();
        assert_eq!(own.prefs, vec![9; PREFS_SIZE]);
    }
}
