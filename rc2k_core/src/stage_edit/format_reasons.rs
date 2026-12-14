//! Which format a stage's course is saved in, and why: the game's own course format whenever the
//! stage can be written in it, the extended one (`extended_course`) only when something in the
//! stage cannot. The reasons are listed so that a modder who wants the game's format can see what
//! forces the other and take it out.

use super::image::{CourseImage, FaceBytes, is_drawn};
use super::placement::{MIRROR_AT, PLACE_AT};
use crate::race::extended_course::{ExtraTexture, Extras, texture_kind_is_game};
use crate::race::faces::{BYTE_TEXTURES, second_texture_of, texture_of};

/// What in a stage needs the extended format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Faces use textures from 256 on (a face of the game's format names its texture with a byte).
    /// `numbers`: those textures.
    TextureNumber,
    /// Lines (a mod's edit list) name textures from 256 on that no face uses yet. `numbers`: them.
    TextureNamedByLine,
    /// A carried texture has a place (the window its picture wraps in). `numbers`: those textures.
    TexturePlace,
    /// A carried texture repeats mirrored. `numbers`: those textures.
    TextureMirror,
    /// A carried texture has an info record of its own beyond a place and a mirrored repeat (its
    /// kind has none in the game's texture info). `numbers`: those textures.
    TextureOwnRecord,
    /// A carried texture is of a picture of the stage's own, not of the game's. `numbers`: them.
    TextureOwnPicture,
    /// A carried texture animates (and brings the textures it shows in turn). `numbers`: them.
    TextureAnimated,
    /// A carried texture has a tint. `numbers`: them.
    TextureTinted,
    /// Faces carry picture corners of their own. `faces`: those faces.
    FacePicture,
    /// The stage sets slots of its table of objects. `numbers`: the slots.
    ObjectSlot,
    /// The stage puts pictures in places of its picture lists. `numbers`: the kinds they are for.
    Skin,
}

/// One reason, with where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reason {
    pub cause: Cause,
    /// The numbers of the faces that use the textures (none for the other causes), rising.
    pub faces: Vec<u32>,
    /// What the cause names (see `Cause`), rising, each once.
    pub numbers: Vec<u32>,
}

impl Reason {
    /// The reason in words, with how many of what.
    pub fn words(&self) -> String {
        let n = self.numbers.len();
        let s = if n == 1 { "" } else { "s" };
        match self.cause {
            Cause::TextureNumber => format!(
                "{} face(s) use {n} texture{s} numbered {BYTE_TEXTURES} or more (a face of the game's format has a byte for its texture)",
                self.faces.len()
            ),
            Cause::TextureNamedByLine => {
                format!("lines name {n} texture{s} numbered {BYTE_TEXTURES} or more")
            }
            Cause::TexturePlace => format!("{n} texture{s} with a place in their picture"),
            Cause::TextureMirror => format!("{n} texture{s} with a mirrored repeat"),
            Cause::TextureOwnRecord => format!("{n} texture{s} with an info record of their own"),
            Cause::TextureOwnPicture => format!("{n} texture{s} of a picture of the stage's own"),
            Cause::TextureAnimated => format!("{n} animated texture{s}"),
            Cause::TextureTinted => format!("{n} tinted texture{s}"),
            Cause::FacePicture => {
                let n = self.faces.len();
                let s = if n == 1 { "" } else { "s" };
                format!("{n} face{s} with picture corners of their own")
            }
            Cause::ObjectSlot => format!("{n} object slot{s} set by the stage"),
            Cause::Skin => format!("{n} picture{s} put in the picture lists"),
        }
    }

    /// What to do to take the reason away.
    pub fn to_drop(&self) -> &'static str {
        match self.cause {
            Cause::TextureNumber => {
                "give these faces a texture of the game's first 256 (or a texture of the stage that is among them)"
            }
            Cause::TextureNamedByLine => "take the textures out of the lines' looks",
            Cause::TexturePlace => "remove the textures' place, or use a game texture",
            Cause::TextureMirror => "remove the textures' mirrored repeat, or use a game texture",
            Cause::TextureOwnRecord => "use a texture the game has a record for",
            Cause::TextureOwnPicture => "use a picture of the game",
            Cause::TextureAnimated => "use textures that do not animate",
            Cause::TextureTinted => "use textures without a tint",
            Cause::FacePicture => {
                "take the faces' own picture corners away (they then lay their texture's picture as its record says)"
            }
            Cause::ObjectSlot => "put the objects back to the stage's own slots",
            Cause::Skin => "take the added objects' pictures out",
        }
    }
}

/// What a carried texture has that makes a cause.
type Has = fn(&ExtraTexture) -> bool;

/// Whether a stage whose faces name `used` textures (one more than the highest number) and whose
/// extras are `extras` needs the extended format: it is the only way to carry textures from 256 on
/// and the tables of objects and pictures.
pub fn needs_extended(used: usize, extras: &Extras) -> bool {
    used > BYTE_TEXTURES
        || !extras.object_slots.is_empty()
        || !extras.skins.is_empty()
        || !extras.face_pictures.is_empty()
}

/// Why the course of `image` (the faces `keep` is true of; `named`: one more than the highest
/// texture the stage's lines name) with `extras` is saved in the extended format: empty when the
/// game's own format holds it.
pub fn of(
    image: &CourseImage,
    keep: impl Fn(usize, &FaceBytes) -> bool,
    extras: &Extras,
    named: usize,
) -> Vec<Reason> {
    let kept: Vec<(u32, [u16; 2])> = image
        .faces
        .iter()
        .enumerate()
        .filter(|&(n, face)| keep(n, face) && is_drawn(face))
        .map(|(n, face)| (n as u32, [texture_of(face), second_texture_of(face)]))
        .collect();
    let used = kept
        .iter()
        .flat_map(|(_, t)| t)
        .map(|&t| usize::from(t) + 1)
        .max()
        .unwrap_or(0)
        .max(named);
    let with_pictures: Vec<u32> = image
        .pictures
        .keys()
        .copied()
        .filter(|&n| {
            image
                .faces
                .get(n as usize)
                .is_some_and(|f| keep(n as usize, f) && is_drawn(f))
        })
        .collect();
    if !needs_extended(used, extras) && with_pictures.is_empty() {
        return Vec::new();
    }
    let mut reasons = Vec::new();
    let beyond = |t: u16| usize::from(t) >= BYTE_TEXTURES;
    let faces_using = |wanted: &dyn Fn(u16) -> bool| -> Vec<u32> {
        kept.iter()
            .filter(|(_, t)| t.iter().any(|&t| wanted(t)))
            .map(|&(n, _)| n)
            .collect()
    };
    let mut numbers: Vec<u32> = kept
        .iter()
        .flat_map(|(_, t)| t)
        .filter(|&&t| beyond(t))
        .map(|&t| u32::from(t))
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    if !numbers.is_empty() {
        reasons.push(Reason {
            cause: Cause::TextureNumber,
            faces: faces_using(&beyond),
            numbers,
        });
    }
    let by_lines: Vec<u32> = (BYTE_TEXTURES..named)
        .map(|t| t as u32)
        .filter(|t| {
            !kept
                .iter()
                .any(|(_, ts)| ts.iter().any(|&u| u32::from(u) == *t))
        })
        .collect();
    if !by_lines.is_empty() {
        reasons.push(Reason {
            cause: Cause::TextureNamedByLine,
            faces: Vec::new(),
            numbers: by_lines,
        });
    }
    // The textures the file carries: those up to the highest used, with the frames of animations.
    let carried = extras.first(extras.reach(used));
    let texture_causes: [(Cause, Has); 6] = [
        (Cause::TexturePlace, |t| {
            t.record
                .as_deref()
                .is_some_and(|r| r[PLACE_AT..MIRROR_AT] != [0; 8])
        }),
        (Cause::TextureMirror, |t| {
            t.record
                .as_deref()
                .is_some_and(|r| r[MIRROR_AT..MIRROR_AT + 4] != [0; 4])
        }),
        (Cause::TextureOwnRecord, |t| {
            t.record
                .as_deref()
                .is_some_and(|r| r[PLACE_AT..MIRROR_AT + 4] == [0; 12])
        }),
        (Cause::TextureOwnPicture, |t| !texture_kind_is_game(t.kind)),
        (Cause::TextureAnimated, |t| t.traits.speed != 0),
        (Cause::TextureTinted, |t| t.traits.tint != 0),
    ];
    for (cause, has) in texture_causes {
        let numbers: Vec<u32> = carried
            .textures
            .iter()
            .enumerate()
            .filter(|(_, t)| has(t))
            .map(|(i, _)| (BYTE_TEXTURES + i) as u32)
            .collect();
        if numbers.is_empty() {
            continue;
        }
        let faces = faces_using(&|t| numbers.contains(&u32::from(t)));
        reasons.push(Reason {
            cause,
            faces,
            numbers,
        });
    }
    if !with_pictures.is_empty() {
        reasons.push(Reason {
            cause: Cause::FacePicture,
            faces: with_pictures,
            numbers: Vec::new(),
        });
    }
    if !extras.object_slots.is_empty() {
        let mut numbers: Vec<u32> = extras
            .object_slots
            .iter()
            .map(|&(s, _)| u32::from(s))
            .collect();
        numbers.sort_unstable();
        reasons.push(Reason {
            cause: Cause::ObjectSlot,
            faces: Vec::new(),
            numbers,
        });
    }
    if !extras.skins.is_empty() {
        let mut numbers: Vec<u32> = extras.skins.iter().map(|&(k, _)| u32::from(k)).collect();
        numbers.sort_unstable();
        reasons.push(Reason {
            cause: Cause::Skin,
            faces: Vec::new(),
            numbers,
        });
    }
    reasons
}

/// The format line: "Original format" or "Extended format: N reason(s)".
pub fn summary(reasons: &[Reason]) -> String {
    match reasons.len() {
        0 => "Original format".to_owned(),
        n => format!(
            "Extended format: {n} reason{}",
            if n == 1 { "" } else { "s" }
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::extended_course::{self, Traits};
    use crate::race::faces::store_textures;
    use crate::stage_edit::image::tests::straight;
    use crate::stage_edit::placement::MirrorAxis;

    fn all(_: usize, _: &FaceBytes) -> bool {
        true
    }

    fn with_extra(count: usize, change: impl Fn(usize, &mut ExtraTexture)) -> Extras {
        let mut extras = Extras::default();
        for n in 0..count {
            let mut texture = ExtraTexture {
                kind: 0x100 + n as u32,
                ..ExtraTexture::default()
            };
            change(n, &mut texture);
            extras.textures.push(texture);
        }
        extras
    }

    fn causes(reasons: &[Reason]) -> Vec<Cause> {
        reasons.iter().map(|r| r.cause).collect()
    }

    #[test]
    fn a_stage_with_nothing_special_is_original_and_round_trips_byte_for_byte() {
        let image = straight(6, 0, 0);
        let original = image.pack();
        let (parsed, extras) = CourseImage::parse_file(&original).unwrap();
        assert!(of(&parsed, all, &extras, 0).is_empty());
        assert_eq!(summary(&[]), "Original format");
        assert_eq!(parsed.to_file(&extras).unwrap(), original);
        // Table entries nothing uses are not a reason either.
        let spare = with_extra(3, |_, _| {});
        assert!(of(&parsed, all, &spare, 0).is_empty());
        assert_eq!(parsed.to_file(&spare).unwrap(), original);
    }

    #[test]
    fn a_texture_past_a_byte_on_faces_is_a_reason_with_the_faces() {
        let mut image = straight(4, 0, 0);
        store_textures(&mut image.faces[1], 300, 3);
        store_textures(&mut image.faces[3], 5, 257);
        let extras = with_extra(45, |_, _| {});
        let reasons = of(&image, all, &extras, 0);
        assert_eq!(
            reasons,
            [Reason {
                cause: Cause::TextureNumber,
                faces: vec![1, 3],
                numbers: vec![257, 300]
            }]
        );
        assert_eq!(summary(&reasons), "Extended format: 1 reason");
        assert!(extended_course::is_extended(
            &image.to_file(&extras).unwrap()
        ));
        // A face taken away takes its reason away.
        let reasons = of(&image, |n, _| n != 1, &extras, 0);
        assert_eq!(reasons[0].faces, [3]);
    }

    #[test]
    fn textures_named_by_lines_only_are_a_reason() {
        let image = straight(2, 0, 0);
        let extras = with_extra(3, |_, _| {});
        let reasons = of(&image, all, &extras, 258);
        assert_eq!(causes(&reasons), [Cause::TextureNamedByLine]);
        assert_eq!(reasons[0].numbers, [256, 257]);
    }

    #[test]
    fn each_trait_of_a_carried_texture_is_its_own_reason() {
        let mut image = straight(3, 0, 0);
        for (face, texture) in [(0, 256), (1, 257), (2, 258)] {
            store_textures(&mut image.faces[face], texture, 0);
        }
        let mut extras = with_extra(3, |n, t| match n {
            0 => {
                let mut record = Box::new([0u8; extended_course::RECORD_BYTES]);
                record[PLACE_AT..PLACE_AT + 8].copy_from_slice(&[0, 0, 0, 0, 0, 32, 0, 32]);
                record[MIRROR_AT] = 1 << MirrorAxis::Across as u8;
                t.record = Some(record);
            }
            1 => {
                t.record = Some(Box::new([1u8; extended_course::RECORD_BYTES]));
                t.record.as_mut().unwrap()[PLACE_AT..MIRROR_AT + 4].fill(0);
                t.traits = Traits {
                    tint: 5,
                    speed: 2,
                    frames: [256; 8],
                };
            }
            _ => t.kind = 0x7000_0000,
        });
        extras.textures[2].kind = crate::race::extended_course::LAST_GAME_KIND + 1;
        let reasons = of(&image, all, &extras, 0);
        let find = |c: Cause| reasons.iter().find(|r| r.cause == c).unwrap();
        assert_eq!(find(Cause::TexturePlace).numbers, [256]);
        assert_eq!(find(Cause::TexturePlace).faces, [0]);
        assert_eq!(find(Cause::TextureMirror).numbers, [256]);
        assert_eq!(find(Cause::TextureOwnRecord).numbers, [257]);
        assert_eq!(find(Cause::TextureAnimated).numbers, [257]);
        assert_eq!(find(Cause::TextureTinted).faces, [1]);
        assert_eq!(find(Cause::TextureOwnPicture).numbers, [258]);
        for r in &reasons {
            assert!(!r.words().is_empty() && !r.to_drop().is_empty());
        }
    }

    #[test]
    fn object_slots_and_skins_are_reasons_and_the_switch_goes_both_ways() {
        let image = straight(2, 0, 0);
        let mut extras = Extras::default();
        assert!(of(&image, all, &extras, 0).is_empty());
        extras.object_slots.push((9, 100));
        extras.skins.push((3, 20));
        let reasons = of(&image, all, &extras, 0);
        assert_eq!(causes(&reasons), [Cause::ObjectSlot, Cause::Skin]);
        assert_eq!(reasons[0].numbers, [9]);
        assert_eq!(summary(&reasons), "Extended format: 2 reasons");
        assert!(extended_course::is_extended(
            &image.to_file(&extras).unwrap()
        ));
        // Taking them out: the game's format again, the same bytes as before.
        extras.object_slots.clear();
        extras.skins.clear();
        assert!(of(&image, all, &extras, 0).is_empty());
        assert_eq!(image.to_file(&extras).unwrap(), image.pack());
        // A texture past a byte added then taken off the faces.
        let mut image = image;
        let textured = with_extra(1, |_, _| {});
        store_textures(&mut image.faces[0], 256, 0);
        assert!(!of(&image, all, &textured, 0).is_empty());
        assert!(extended_course::is_extended(
            &image.to_file(&textured).unwrap()
        ));
        store_textures(&mut image.faces[0], 3, 0);
        assert!(of(&image, all, &textured, 0).is_empty());
        assert!(!extended_course::is_extended(
            &image.to_file(&textured).unwrap()
        ));
    }

    #[test]
    fn the_reasons_agree_with_the_file_that_is_written() {
        let mut image = straight(2, 0, 0);
        for extra_texture in [false, true] {
            for slot in [false, true] {
                let mut extras = with_extra(2, |_, _| {});
                if slot {
                    extras.object_slots.push((9, 100));
                }
                store_textures(&mut image.faces[0], if extra_texture { 256 } else { 2 }, 0);
                let file = image.to_file(&extras).unwrap();
                assert_eq!(
                    extended_course::is_extended(&file),
                    !of(&image, all, &extras, 0).is_empty()
                );
            }
        }
    }
}
