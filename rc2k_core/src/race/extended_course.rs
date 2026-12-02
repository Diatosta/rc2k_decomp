//! The extended course file: a stage with more than 256 textures.
//!
//! A face's texture is a byte in the game's own course file, and the stage's texture table lists
//! 256 kinds. A stage that needs more is kept in this container instead (the same file name, told
//! apart by its first four bytes):
//!
//! ```text
//! "RC2X"  version (u32 = 1)  section count (u32)  then each section: tag (4 bytes), length (u32), bytes
//! "COUR"  the course, in the game's own layout; each drawn face's byte `HIGH_TEXTURES_AT` holds the
//!         high four bits of its two texture numbers (`faces::set_textures`)
//! "TKND"  (optional) the kinds of textures 256 and on, dwords in order (as the stage's `localdat`
//!         lists the first 256)
//! ```
//!
//! The course is the game's own layout so that everything that reads a face finds its texture in
//! the face; the byte it uses is one that none of the game's drawn faces uses. A course whose
//! textures fit a byte is kept in the plain format, which this container never replaces.

use super::faces::{BYTE_TEXTURES, MOST_TEXTURES};
use crate::Invalid;

/// The container's first four bytes.
pub const MAGIC: [u8; 4] = *b"RC2X";
/// The container's version.
pub const VERSION: u32 = 1;
/// The course section's tag.
const COURSE: [u8; 4] = *b"COUR";
/// The extra texture kinds' tag.
const KINDS: [u8; 4] = *b"TKND";
/// The bytes before the first section.
const HEAD: usize = 12;
/// The most extra textures.
pub const MOST_EXTRA: usize = MOST_TEXTURES - BYTE_TEXTURES;

/// What a course file holds: the course in the game's layout and the kinds of the textures past
/// the first 256 (none for a plain file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts<'a> {
    pub course: &'a [u8],
    pub extra_kinds: Vec<u32>,
    /// Whether the file was a container.
    pub extended: bool,
}

/// Whether `file` is a container.
pub fn is_extended(file: &[u8]) -> bool {
    file.starts_with(&MAGIC)
}

fn dword(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// A course file taken apart: a plain one is all course. Refused: a container of another version, a
/// section cut short, one met twice or not known, no course, or more extra kinds than a stage has
/// room for.
pub fn split(file: &[u8]) -> Result<Parts<'_>, Invalid> {
    if !is_extended(file) {
        return Ok(Parts {
            course: file,
            extra_kinds: Vec::new(),
            extended: false,
        });
    }
    if dword(file, 4) != Some(VERSION) {
        return Err(Invalid(
            "an extended course of a version this program does not know",
        ));
    }
    let count = dword(file, 8).ok_or(Invalid("an extended course cut short in its head"))?;
    let (mut at, mut course, mut kinds) = (HEAD, None, None);
    for _ in 0..count {
        let tag: [u8; 4] = file
            .get(at..at + 4)
            .and_then(|t| t.try_into().ok())
            .ok_or(Invalid("an extended course cut short in a section's tag"))?;
        let length = dword(file, at + 4).ok_or(Invalid(
            "an extended course cut short in a section's length",
        ))? as usize;
        let body = file
            .get(at + 8..)
            .and_then(|rest| rest.get(..length))
            .ok_or(Invalid("an extended course's section runs past its end"))?;
        at += 8 + length;
        let slot = match tag {
            COURSE => &mut course,
            KINDS => &mut kinds,
            _ => {
                return Err(Invalid(
                    "an extended course with a section this program does not know",
                ));
            }
        };
        if slot.replace(body).is_some() {
            return Err(Invalid("an extended course with a section twice"));
        }
    }
    if at != file.len() {
        return Err(Invalid(
            "an extended course with bytes after its last section",
        ));
    }
    let course = course.ok_or(Invalid("an extended course without its course section"))?;
    let extra_kinds = match kinds {
        None => Vec::new(),
        Some(body) => {
            let n = dword(body, 0).ok_or(Invalid("the extended course's kinds are cut short"))?
                as usize;
            if n > MOST_EXTRA {
                return Err(Invalid(
                    "an extended course with more textures than a stage can have",
                ));
            }
            if body.len() != 4 + 4 * n {
                return Err(Invalid(
                    "the extended course's kinds do not fill their section",
                ));
            }
            body[4..]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes(*c))
                .collect()
        }
    };
    Ok(Parts {
        course,
        extra_kinds,
        extended: true,
    })
}

/// The container of `course` (whose drawn faces carry their high texture bits) and the kinds of the
/// textures past the first 256. Refused: more kinds than a stage has room for.
pub fn join(course: &[u8], extra_kinds: &[u32]) -> Result<Vec<u8>, Invalid> {
    if extra_kinds.len() > MOST_EXTRA {
        return Err(Invalid("more textures than a stage can have"));
    }
    let mut file = Vec::with_capacity(HEAD + 2 * 8 + course.len() + 4 + 4 * extra_kinds.len());
    file.extend_from_slice(&MAGIC);
    file.extend_from_slice(&VERSION.to_le_bytes());
    file.extend_from_slice(&if extra_kinds.is_empty() { 1u32 } else { 2 }.to_le_bytes());
    file.extend_from_slice(&COURSE);
    file.extend_from_slice(&(course.len() as u32).to_le_bytes());
    file.extend_from_slice(course);
    if !extra_kinds.is_empty() {
        file.extend_from_slice(&KINDS);
        file.extend_from_slice(&(4 + 4 * extra_kinds.len() as u32).to_le_bytes());
        file.extend_from_slice(&(extra_kinds.len() as u32).to_le_bytes());
        for kind in extra_kinds {
            file.extend_from_slice(&kind.to_le_bytes());
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_container_comes_apart_as_it_was_joined() {
        let course = [7u8, 8, 9, 10, 11];
        let file = join(&course, &[0x2F82, 0x1000, 5]).unwrap();
        assert!(is_extended(&file));
        let parts = split(&file).unwrap();
        assert_eq!(parts.course, course);
        assert_eq!(parts.extra_kinds, [0x2F82, 0x1000, 5]);
        assert!(parts.extended);
        let plain_join = join(&course, &[]).unwrap();
        let without = split(&plain_join).unwrap();
        assert_eq!(
            (without.course, without.extra_kinds.len()),
            (&course[..], 0)
        );
    }

    #[test]
    fn a_plain_file_is_all_course() {
        let plain = [0u8, 1, 2, 3, 4, 5];
        let parts = split(&plain).unwrap();
        assert_eq!((parts.course, parts.extended), (&plain[..], false));
        assert!(parts.extra_kinds.is_empty());
    }

    #[test]
    fn a_bad_container_is_refused() {
        let good = join(&[1, 2, 3], &[9]).unwrap();
        // Every cut of it is refused.
        for len in 4..good.len() {
            assert!(split(&good[..len]).is_err(), "cut at {len}");
        }
        let mut other_version = good.clone();
        other_version[4] = 2;
        assert!(split(&other_version).is_err());
        let mut unknown = good.clone();
        unknown[HEAD..HEAD + 4].copy_from_slice(b"XXXX");
        assert!(split(&unknown).is_err());
        let mut twice = good.clone();
        twice[HEAD + 8 + 3..][..4].copy_from_slice(b"COUR");
        assert!(split(&twice).is_err());
        let mut after = good.clone();
        after.push(0);
        assert!(split(&after).is_err());
        // Kinds that do not fill their section.
        let mut short = join(&[1], &[9, 9]).unwrap();
        let at = short.len() - 12;
        short[at..at + 4].copy_from_slice(&3u32.to_le_bytes());
        assert!(split(&short).is_err());
        assert!(join(&[1], &vec![1; MOST_EXTRA + 1]).is_err());
    }
}
