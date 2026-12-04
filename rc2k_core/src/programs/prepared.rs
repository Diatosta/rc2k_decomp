//! A course a program built, made ready for the loaders: the course file as the extended format
//! holds it (the texture table past the first 256 in its container), the preferences the race
//! loads and the parts beside them.

use super::Refusal;
use super::output::CourseResult;
use crate::race::extended_course::{self, ExtraTexture, Extras, Traits};
use crate::race::faces::BYTE_TEXTURES;
use crate::race::stage_files::PREFS_SIZE;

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
    /// Makes the result ready. Refused: textures or pictures the container cannot hold, which the
    /// result's own checks let through only if the two disagree.
    pub fn new(result: CourseResult) -> Result<Prepared, Refusal> {
        let table = result.parts.textures.as_deref().unwrap_or(&[]);
        let textures = table
            .iter()
            .skip(BYTE_TEXTURES)
            .map(|t| ExtraTexture {
                kind: t.kind,
                record: None,
                traits: Traits {
                    tint: t.tint,
                    speed: t.speed,
                    frames: t.frames,
                },
            })
            .collect();
        let extras = Extras {
            textures,
            pictures: Vec::new(),
        };
        // A course that is a container already has its textures (the result's check refuses one
        // that has a table in the result as well).
        let file = if extended_course::is_extended(&result.course) {
            result.course.clone()
        } else {
            extended_course::join(&result.course, &extras)
                .map_err(|e| Refusal::new(format!("has a course the game cannot hold: {}", e.0)))?
        };
        // The first bank's preferences are the course's when the result names none of its own.
        let prefs = match &result.parts.prefs {
            Some(prefs) => prefs.clone(),
            None => result.banks[0].prefs.clone(),
        };
        debug_assert_eq!(prefs.len(), PREFS_SIZE);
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

    fn result(textures: Option<Vec<TextureEntry>>, prefs: Option<Vec<u8>>) -> CourseResult {
        CourseResult {
            course: vec![7; 0x100],
            summary: CourseSummary {
                faces: 0,
                points: 0,
                records: 0,
                checks_forward: 0,
                checks_backward: 0,
            },
            banks: vec![Bank {
                sky_slot: 1,
                prefs: vec![3; PREFS_SIZE],
            }],
            sections: Vec::new(),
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
        assert_eq!(prepared.prefs, vec![3; PREFS_SIZE]);
        let own = Prepared::new(result(None, Some(vec![9; PREFS_SIZE]))).unwrap();
        assert_eq!(own.prefs, vec![9; PREFS_SIZE]);
    }
}
