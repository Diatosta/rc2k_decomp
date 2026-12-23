//! The pictures of a mod's HUD: a PNG of the mod read as pixels, a line of text in a font of the
//! mod as pixels, and the pictures a program made and handed over (`MadePictures`).
//!
//! Every file here is a mod's: untrusted data. A picture's size is read from its header and
//! checked before anything is decoded, a font goes through `gfx::mod_font`, and what is wrong is
//! refused in words with the code the program is answered with. Nothing here reads a file: the
//! caller gives the bytes.

use crate::gfx::big_picture::{decode_png_unkeyed, size_of};
use crate::gfx::mod_font::ModFont;
use rc2k_program::api::HostError;
use rc2k_program::draw::TextBox;
use rc2k_program::limits::{
    MAX_DRAW_TEXT_CHARS, MAX_PICTURE_BYTES_HELD, MAX_PICTURE_FILE_BYTES, MAX_PICTURE_SIDE,
    MAX_PICTURE_UPLOAD_BYTES_PER_FRAME, MAX_PICTURES_HELD, MAX_TEXT_PIXELS_HEIGHT,
    MIN_TEXT_PIXELS_HEIGHT,
};
use rc2k_program::picture::BYTES_PER_PIXEL;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// Why a picture is not given or taken: the code the program sees, and the reason for the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureFailure {
    pub error: HostError,
    pub why: String,
}

impl PictureFailure {
    fn new(error: HostError, why: impl Into<String>) -> Self {
        Self {
            error,
            why: why.into(),
        }
    }
}

/// A picture as pixels: `width * height * 4` bytes of red, green, blue and alpha, rows from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub bytes: Arc<[u8]>,
}

/// Whether a picture of this size is one a HUD takes: each side from 1 to `MAX_PICTURE_SIDE`.
fn check_size(what: &str, width: u32, height: u32) -> Result<(), PictureFailure> {
    let side = 1..=MAX_PICTURE_SIDE;
    if side.contains(&width) && side.contains(&height) {
        return Ok(());
    }
    let error = if width == 0 || height == 0 {
        HostError::BadArgument
    } else {
        HostError::TooBig
    };
    Err(PictureFailure::new(
        error,
        format!(
            "{what} is {width} by {height} pixels (a picture is 1 to {MAX_PICTURE_SIDE} pixels a side)"
        ),
    ))
}

/// The PNG `file` (named `name` in the reasons) as pixels. Refused: a file over
/// `MAX_PICTURE_FILE_BYTES`, one that is not a PNG, a picture over `MAX_PICTURE_SIDE` a side
/// (read from the header, before any pixel is decoded), one that does not decode.
pub fn read_png(name: &str, file: &[u8]) -> Result<Rgba, PictureFailure> {
    if file.len() as u64 > MAX_PICTURE_FILE_BYTES {
        return Err(PictureFailure::new(
            HostError::TooBig,
            format!(
                "the picture {name} is {} bytes (a picture file is at most {MAX_PICTURE_FILE_BYTES})",
                file.len()
            ),
        ));
    }
    let not_a_picture = |why: &str| {
        PictureFailure::new(HostError::BadArgument, format!("the picture {name}: {why}"))
    };
    if !file.starts_with(&crate::gfx::png::SIGNATURE) {
        return Err(not_a_picture("a file that is not a PNG"));
    }
    let (width, height) = size_of(file).map_err(|e| not_a_picture(e.0))?;
    check_size(&format!("the picture {name}"), width, height)?;
    let picture = decode_png_unkeyed(file).map_err(|e| not_a_picture(e.0))?;
    // The decoder's pixels are 0xAARRGGBB.
    let bytes: Vec<u8> = picture
        .pixels
        .iter()
        .flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8])
        .collect();
    Ok(Rgba {
        width: picture.width,
        height: picture.height,
        bytes: bytes.into(),
    })
}

/// The font of the file `file` (named `name` in the reasons).
pub fn read_font(name: &str, file: Vec<u8>) -> Result<ModFont, PictureFailure> {
    let error = if file.len() as u64 > crate::gfx::mod_font::MOST_FONT_BYTES {
        HostError::TooBig
    } else {
        HostError::BadArgument
    };
    ModFont::parse(file).map_err(|why| PictureFailure::new(error, format!("the font {name} {why}")))
}

/// Checks the text and height a program asks a picture of: at most `MAX_DRAW_TEXT_CHARS`
/// characters, none a control character, not empty; a height within the limits.
pub fn check_text_picture(text: &str, height: u32) -> Result<(), PictureFailure> {
    let bad = |why: String| Err(PictureFailure::new(HostError::BadArgument, why));
    if !(MIN_TEXT_PIXELS_HEIGHT..=MAX_TEXT_PIXELS_HEIGHT).contains(&height) {
        return bad(format!(
            "a text picture {height} pixels high (a line is {MIN_TEXT_PIXELS_HEIGHT} to {MAX_TEXT_PIXELS_HEIGHT} pixels)"
        ));
    }
    check_words("a text picture", text)
}

/// Checks the words of a line a program asks a picture or the measure of (`what` names which in
/// the reasons): 1 to `MAX_DRAW_TEXT_CHARS` characters, none a control character.
fn check_words(what: &str, text: &str) -> Result<(), PictureFailure> {
    let bad = |why: String| Err(PictureFailure::new(HostError::BadArgument, why));
    let chars = text.chars().count();
    if chars == 0 || chars > MAX_DRAW_TEXT_CHARS {
        return bad(format!(
            "{what} of {chars} characters (1 to {MAX_DRAW_TEXT_CHARS})"
        ));
    }
    if text.chars().any(char::is_control) {
        return bad(format!("{what} with a control character"));
    }
    Ok(())
}

/// Checks the text a program asks the measure of, as the words of a text picture are checked.
pub fn check_measured_text(text: &str) -> Result<(), PictureFailure> {
    check_words("a measured text", text)
}

/// Where one line of `text` in `font` (named `name` in the reasons) lies and what its letters
/// cover, as a program is answered.
pub fn text_box(name: &str, font: &ModFont, text: &str) -> Result<TextBox, PictureFailure> {
    check_measured_text(text)?;
    let line = font.measure(text).map_err(|why| {
        PictureFailure::new(
            HostError::BadArgument,
            format!("the font {name} cannot measure \"{text}\": {why}"),
        )
    })?;
    // A line with nothing drawn has an empty box at its start.
    let [left, top, right, bottom] = line.ink.unwrap_or([0.0; 4]);
    Ok(TextBox {
        width: line.width,
        left,
        top,
        right,
        bottom,
    })
}

/// One line of `text` in `font` (named `name` in the reasons), `height` pixels high, as white
/// pixels whose alpha is the letters' cover.
pub fn text_picture(
    name: &str,
    font: &ModFont,
    text: &str,
    height: u32,
) -> Result<Rgba, PictureFailure> {
    check_text_picture(text, height)?;
    let cover = font
        .line(text, height as f32, MAX_PICTURE_SIDE)
        .map_err(|why| {
            let error = if why.contains("pixels wide") {
                HostError::TooBig
            } else {
                HostError::BadArgument
            };
            PictureFailure::new(
                error,
                format!("the font {name} cannot draw \"{text}\": {why}"),
            )
        })?;
    check_size("a text picture", cover.width, cover.height)?;
    Ok(Rgba {
        width: cover.width,
        height: cover.height,
        bytes: cover.white_rgba().into(),
    })
}

/// A picture in the form a program reads it: the pixels, then the width and the height
/// (little-endian u32). The size comes last so that a program cuts it off its buffer and has the
/// pixels where they lie, with no second copy.
pub fn answer_bytes(picture: &Rgba) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(picture.bytes.len() + ANSWER_SIZE_BYTES);
    bytes.extend_from_slice(&picture.bytes);
    bytes.extend_from_slice(&picture.width.to_le_bytes());
    bytes.extend_from_slice(&picture.height.to_le_bytes());
    bytes
}

/// The bytes after the pixels in `answer_bytes`.
pub const ANSWER_SIZE_BYTES: usize = 8;

/// A picture a program made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub picture: Rgba,
    /// Changes each time the picture's pixels do: what holds a copy of them (a texture) knows by
    /// it whether its copy is the picture as it is now. No two pictures of a store ever have the
    /// same.
    pub version: u64,
}

/// The pictures one program made and holds: by id, with the limits on how many and how large.
#[derive(Debug, Default)]
pub struct MadePictures {
    held: BTreeMap<u32, Made>,
    next_id: u32,
    next_version: u64,
    bytes: usize,
}

/// A program's pictures as its calls and the drawing share them.
pub type SharedPictures = Arc<Mutex<MadePictures>>;

impl MadePictures {
    /// Takes a picture of `width` by `height` whose pixels are `rgba`: a new one (`id` none), or
    /// new pixels for the picture `id`. The picture's id. Pixels that are the ones held change
    /// nothing. Refused: a size outside the limits, pixels that are not the size's, an id that
    /// is not held, more pictures or bytes than a program may hold.
    pub fn put(
        &mut self,
        id: Option<u32>,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<u32, PictureFailure> {
        check_size("a made picture", width, height)?;
        let wanted = width as usize * height as usize * BYTES_PER_PIXEL;
        if rgba.len() != wanted {
            return Err(PictureFailure::new(
                HostError::BadArgument,
                format!(
                    "a made picture of {width} by {height} pixels came with {} bytes, not the {wanted} it has",
                    rgba.len()
                ),
            ));
        }
        let old = match id {
            Some(id) => Some(self.held.get(&id).ok_or_else(|| not_held(id))?),
            None => None,
        };
        if let (Some(id), Some(old)) = (id, old)
            && old.picture.width == width
            && old.picture.height == height
            && *old.picture.bytes == *rgba
        {
            return Ok(id);
        }
        if old.is_none() && self.held.len() >= MAX_PICTURES_HELD {
            return Err(PictureFailure::new(
                HostError::QuotaUsed,
                format!(
                    "the program holds {MAX_PICTURES_HELD} made pictures already (it may drop one)"
                ),
            ));
        }
        let freed = old.map_or(0, |old| old.picture.bytes.len());
        if self.bytes - freed + wanted > MAX_PICTURE_BYTES_HELD {
            return Err(PictureFailure::new(
                HostError::TooBig,
                format!(
                    "a made picture of {wanted} bytes: with the {} the program holds that is more than the {MAX_PICTURE_BYTES_HELD} it may (it may drop one)",
                    self.bytes - freed
                ),
            ));
        }
        let id = match id {
            Some(id) => id,
            None => self.free_id().ok_or_else(|| {
                PictureFailure::new(HostError::QuotaUsed, "no id is free for a made picture")
            })?,
        };
        self.bytes = self.bytes - freed + wanted;
        self.next_version += 1;
        self.held.insert(
            id,
            Made {
                picture: Rgba {
                    width,
                    height,
                    bytes: rgba.into(),
                },
                version: self.next_version,
            },
        );
        Ok(id)
    }

    /// An id no picture has: the next in turn, so an id let go is not given again at once (a
    /// drawing that still names it does not show another picture by mistake).
    fn free_id(&mut self) -> Option<u32> {
        // The ids a program reads are not negative as 32-bit signed numbers.
        const IDS: u32 = i32::MAX as u32;
        for _ in 0..=MAX_PICTURES_HELD {
            let id = self.next_id % IDS;
            self.next_id = (id + 1) % IDS;
            if !self.held.contains_key(&id) {
                return Some(id);
            }
        }
        None
    }

    /// Lets go of the picture `id`: its room is free. Refused: an id that is not held.
    pub fn drop_picture(&mut self, id: u32) -> Result<(), PictureFailure> {
        let old = self.held.remove(&id).ok_or_else(|| not_held(id))?;
        self.bytes -= old.picture.bytes.len();
        Ok(())
    }

    /// The picture `id`, if the program holds it.
    pub fn get(&self, id: u32) -> Option<&Made> {
        self.held.get(&id)
    }

    /// How many pictures are held, and how many bytes their pixels are.
    pub fn held(&self) -> (usize, usize) {
        (self.held.len(), self.bytes)
    }

    /// Every picture is let go (the program starts anew).
    pub fn clear(&mut self) {
        self.held.clear();
        self.bytes = 0;
    }
}

fn not_held(id: u32) -> PictureFailure {
    PictureFailure::new(
        HostError::NotKept,
        format!("the program holds no made picture {id}"),
    )
}

/// The bytes of new pixels a mod's pictures may bring to the screen's memory in a frame
/// (`MAX_PICTURE_UPLOAD_BYTES_PER_FRAME`): the first picture of a frame always goes, and one that
/// would pass the allowance after it waits for the next frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UploadBudget {
    spent: usize,
}

impl UploadBudget {
    /// A frame's allowance, nothing of it used.
    pub const fn new() -> Self {
        Self { spent: 0 }
    }

    /// Whether a picture of `bytes` goes in this frame; it is counted when it does.
    pub fn take(&mut self, bytes: usize) -> bool {
        if self.spent != 0 && self.spent + bytes > MAX_PICTURE_UPLOAD_BYTES_PER_FRAME {
            return false;
        }
        self.spent += bytes.max(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(width: u32, height: u32, value: u8) -> Vec<u8> {
        vec![value; width as usize * height as usize * BYTES_PER_PIXEL]
    }

    #[test]
    fn a_made_picture_is_kept_by_its_id_and_replaced_in_place() {
        let mut store = MadePictures::default();
        let a = store.put(None, 2, 3, &pixels(2, 3, 7)).unwrap();
        let b = store.put(None, 1, 1, &pixels(1, 1, 9)).unwrap();
        assert_ne!(a, b);
        assert_eq!(store.held(), (2, 24 + 4));
        let first = store.get(a).unwrap().version;
        // The same pixels again: nothing changes.
        assert_eq!(store.put(Some(a), 2, 3, &pixels(2, 3, 7)), Ok(a));
        assert_eq!(store.get(a).unwrap().version, first);
        // Other pixels, another size: the same id, a new version, the room counted anew.
        assert_eq!(store.put(Some(a), 4, 4, &pixels(4, 4, 1)), Ok(a));
        let made = store.get(a).unwrap();
        assert_ne!(made.version, first);
        assert_eq!((made.picture.width, made.picture.height), (4, 4));
        assert_eq!(store.held(), (2, 64 + 4));
        assert_ne!(store.get(b).unwrap().version, made.version);
    }

    #[test]
    fn odd_pictures_and_ids_are_refused_with_their_codes() {
        let mut store = MadePictures::default();
        let code = |r: Result<u32, PictureFailure>| r.unwrap_err().error;
        assert_eq!(code(store.put(None, 0, 4, &[])), HostError::BadArgument);
        assert_eq!(
            code(store.put(None, MAX_PICTURE_SIDE + 1, 1, &[])),
            HostError::TooBig
        );
        assert_eq!(
            code(store.put(None, 2, 2, &pixels(2, 1, 0))),
            HostError::BadArgument
        );
        assert_eq!(
            code(store.put(Some(5), 1, 1, &pixels(1, 1, 0))),
            HostError::NotKept
        );
        assert_eq!(store.drop_picture(5).unwrap_err().error, HostError::NotKept);
        assert_eq!(store.held(), (0, 0));
    }

    #[test]
    fn the_bounds_are_on_what_is_held_at_once_and_dropping_frees_at_once() {
        let mut store = MadePictures::default();
        let ids: Vec<u32> = (0..MAX_PICTURES_HELD)
            .map(|_| store.put(None, 1, 1, &pixels(1, 1, 0)).unwrap())
            .collect();
        let over = store.put(None, 1, 1, &pixels(1, 1, 0)).unwrap_err();
        assert_eq!(over.error, HostError::QuotaUsed);
        assert!(over.why.contains("drop"), "{}", over.why);
        // One dropped: one more fits, and its id is not the one just let go.
        store.drop_picture(ids[3]).unwrap();
        let again = store.put(None, 1, 1, &pixels(1, 1, 0)).unwrap();
        assert!(!ids.contains(&again));
        // Many made and dropped over time: never refused, and a dropped id is held no more.
        let mut last = again;
        for _ in 0..1000 {
            store.drop_picture(last).unwrap();
            assert_eq!(
                store.put(Some(last), 1, 1, &[0; 4]).unwrap_err().error,
                HostError::NotKept
            );
            last = store.put(None, 1, 1, &pixels(1, 1, 0)).unwrap();
        }
        assert_eq!(store.held(), (MAX_PICTURES_HELD, MAX_PICTURES_HELD * 4));
        // The bytes: four pictures of the largest size fill the room.
        let mut store = MadePictures::default();
        let side = MAX_PICTURE_SIDE;
        let big = pixels(side, side, 1);
        let most = MAX_PICTURE_BYTES_HELD / big.len();
        let held: Vec<u32> = (0..most)
            .map(|_| store.put(None, side, side, &big).unwrap())
            .collect();
        assert_eq!(
            store.put(None, side, side, &big).unwrap_err().error,
            HostError::TooBig
        );
        // Replacing one of them by another of its size is no more room.
        let other = pixels(side, side, 2);
        assert_eq!(store.put(Some(held[0]), side, side, &other), Ok(held[0]));
        store.drop_picture(held[1]).unwrap();
        assert!(store.put(None, side, side, &big).is_ok());
    }

    #[test]
    fn a_frames_uploads_wait_past_the_allowance_but_the_first_always_goes() {
        let mut frame = UploadBudget::new();
        assert!(
            frame.take(MAX_PICTURE_UPLOAD_BYTES_PER_FRAME * 4),
            "the first"
        );
        assert!(!frame.take(1));
        let mut frame = UploadBudget::new();
        assert!(frame.take(MAX_PICTURE_UPLOAD_BYTES_PER_FRAME / 2));
        assert!(frame.take(MAX_PICTURE_UPLOAD_BYTES_PER_FRAME / 2));
        assert!(!frame.take(1));
        let mut frame = UploadBudget::new();
        assert!(frame.take(0));
        assert!(frame.take(MAX_PICTURE_UPLOAD_BYTES_PER_FRAME - 1));
    }

    /// A PNG of one row made by hand: the signature, a header chunk and no data.
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut file = crate::gfx::png::SIGNATURE.to_vec();
        file.extend_from_slice(&13u32.to_be_bytes());
        file.extend_from_slice(b"IHDR");
        file.extend_from_slice(&width.to_be_bytes());
        file.extend_from_slice(&height.to_be_bytes());
        file.extend_from_slice(&[8, 6, 0, 0, 0]);
        file.extend_from_slice(&[0; 4]);
        file
    }

    #[test]
    fn a_file_that_is_no_picture_or_too_large_is_refused_before_it_is_decoded() {
        let code = |file: &[u8]| read_png("programs/x.png", file).unwrap_err();
        assert_eq!(code(b"hello").error, HostError::BadArgument);
        assert_eq!(code(&[]).error, HostError::BadArgument);
        // A header that promises a huge picture: refused by its size, nothing made for it.
        let huge = code(&png_header(60_000, 60_000));
        assert_eq!(huge.error, HostError::TooBig);
        assert!(huge.why.contains("60000 by 60000"), "{}", huge.why);
        assert_eq!(code(&png_header(0, 5)).error, HostError::BadArgument);
        // A header of a fine size with no pixels after it does not decode.
        assert_eq!(code(&png_header(4, 4)).error, HostError::BadArgument);
        let long = vec![0; MAX_PICTURE_FILE_BYTES as usize + 1];
        assert_eq!(code(&long).error, HostError::TooBig);
    }

    #[test]
    fn a_text_picture_has_bounds_on_its_words_and_height() {
        assert!(check_text_picture("8000", 24).is_ok());
        for (text, height) in [
            ("", 24),
            ("a\nb", 24),
            ("ok", MIN_TEXT_PIXELS_HEIGHT - 1),
            ("ok", MAX_TEXT_PIXELS_HEIGHT + 1),
        ] {
            assert_eq!(
                check_text_picture(text, height).unwrap_err().error,
                HostError::BadArgument,
                "{text:?} {height}"
            );
        }
        assert!(check_text_picture(&"x".repeat(MAX_DRAW_TEXT_CHARS + 1), 24).is_err());
        // A measured text has the same bounds on its words.
        assert!(check_measured_text("8000").is_ok());
        for text in ["", "a\nb", &"x".repeat(MAX_DRAW_TEXT_CHARS + 1)] {
            let refused = check_measured_text(text).unwrap_err();
            assert_eq!(refused.error, HostError::BadArgument, "{text:?}");
            assert!(
                refused.why.starts_with("a measured text"),
                "{}",
                refused.why
            );
        }
        assert_eq!(
            read_font("f.ttf", b"nope".to_vec()).unwrap_err().error,
            HostError::BadArgument
        );
    }
}
