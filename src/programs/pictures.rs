//! The pictures a mod's HUD draws: the mod's PNG files, the pictures its program made, the game's
//! own HUD pictures, and lines of text in the mod's font files. Each is checked when the program's
//! drawing is taken (`check_list`: a drawing that names a picture that is not there is refused
//! whole) and brought to a texture when it is first drawn (`draw`).
//!
//! A mod's file is untrusted data: it is read within its size limit and decoded through
//! `rc2k_core::programs::pictures`, which refuses what is not a picture or a font in words. What
//! is read is kept for as long as the mod's program runs: a file is read once, not once a frame.
//!
//! The textures are levels of the program's own (`texture_store::levels::make_picture_level`),
//! which the three renderers draw alike. A picture the program made is brought up again only when
//! its pixels changed, and within the frame's allowance (`UploadBudget`): past it the picture is
//! drawn as it was until a later frame has the room.

use crate::draw_calls::texture_store::levels::{
    make_picture_level, picture_note, release_picture_level,
};
use crate::errors::Refused;
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::race::owner_frame::Frame;
use crate::render::TextureId;
use rc2k_core::gfx::mod_font::ModFont;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::hud::geometry::{Laid, Picture, Words};
use rc2k_core::programs::interface::draw::DrawList;
use rc2k_core::programs::pictures::{
    self as rules, MadePictures, Rgba, SharedPictures, UploadBudget,
};
use rc2k_program::draw::{Blend, DrawCmd, Font, RectF, TextAlign};
use rc2k_program::limits::{
    MAX_FONT_FILE_BYTES, MAX_FONT_FILES, MAX_PICTURE_FILE_BYTES, MAX_PICTURE_FILES,
    MAX_PICTURE_SIDE, MAX_TEXT_PIXELS_HEIGHT, MIN_TEXT_PIXELS_HEIGHT,
};
use rc2k_program::picture::{GamePicture, PictureRef};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The most lines of text in a mod's fonts kept as textures for one mod: the lines a HUD shows at
/// once and those of the last frames (a clock's line changes every frame).
const MOST_WORDS_KEPT: usize = 64;

/// A picture as a texture: the level to note fans with, and its size in pixels.
#[derive(Clone, Copy)]
struct Texture {
    id: TextureId,
    width: u32,
    height: u32,
}

impl Texture {
    fn of(picture: &Rgba) -> Texture {
        Texture {
            id: make_picture_level(picture.width, picture.bytes.to_vec()),
            width: picture.width,
            height: picture.height,
        }
    }
}

/// A PNG of the mod, read; its texture is made when it is first drawn.
struct FilePicture {
    picture: Rgba,
    texture: Option<Texture>,
}

/// A line of text made a texture.
struct WordsTexture {
    font: String,
    text: String,
    /// The height the line was drawn at, in pixels.
    height: u32,
    texture: Texture,
    /// The frame it was last drawn in.
    used: u64,
}

/// What is kept of one mod's pictures.
#[derive(Default)]
struct ModPictures {
    /// The store of made pictures the textures below were made from, by its address: another
    /// store is another run of the program, whose ids are its own.
    store: usize,
    files: HashMap<String, FilePicture>,
    fonts: HashMap<String, Arc<ModFont>>,
    /// The textures of the made pictures, each with the version of the pixels it holds.
    made: HashMap<u32, (u64, Texture)>,
    words: Vec<WordsTexture>,
    /// What was said in the log already.
    said: Vec<String>,
}

impl ModPictures {
    /// Every texture let go; the files and fonts read stay.
    fn release_textures(&mut self) {
        for file in self.files.values_mut() {
            if let Some(texture) = file.texture.take() {
                release_picture_level(texture.id);
            }
        }
        for (_, (_, texture)) in self.made.drain() {
            release_picture_level(texture.id);
        }
        for words in self.words.drain(..) {
            release_picture_level(words.texture.id);
        }
    }
}

static HELD: Mutex<Option<HashMap<String, ModPictures>>> = Mutex::new(None);

fn held() -> MutexGuard<'static, Option<HashMap<String, ModPictures>>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

fn lock(made: &SharedPictures) -> MutexGuard<'_, MadePictures> {
    made.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The pictures of a mod, for the run of its program that `made` is the store of: a new run
/// starts with nothing kept (the mod's files may have changed, and its made pictures are new).
fn of_run<'a>(
    all: &'a mut HashMap<String, ModPictures>,
    mod_id: &str,
    made: &SharedPictures,
) -> &'a mut ModPictures {
    let store = Arc::as_ptr(made) as usize;
    let kept = all.entry(mod_id.to_owned()).or_default();
    if kept.store != store {
        kept.release_textures();
        *kept = ModPictures {
            store,
            ..ModPictures::default()
        };
    }
    kept
}

/// Lets go of everything kept for the mods that are not among `mods` (their programs are gone).
pub(crate) fn keep_only(mods: &[&str]) {
    let mut guard = held();
    let Some(all) = guard.as_mut() else {
        return;
    };
    all.retain(|id, kept| {
        let stays = mods.contains(&id.as_str());
        if !stays {
            kept.release_textures();
        }
        stays
    });
}

/// Why a file of the mod could not be had, in words.
fn file_error(what: &str, key: &str, most: u64, e: FileError) -> String {
    match e {
        FileError::NotFound => format!("draws {what} {key}, which is not in the mod"),
        FileError::TooBig => format!("draws {what} {key}, which is more than {most} bytes"),
        FileError::Failed(why) => format!("draws {what} {key}, which could not be read: {why}"),
    }
}

/// The size of the mod's picture file `key`, read and decoded if it is not yet.
fn file_size(
    kept: &mut ModPictures,
    files: &mut dyn Files,
    key: &str,
) -> Result<(u32, u32), String> {
    if let Some(file) = kept.files.get(key) {
        return Ok((file.picture.width, file.picture.height));
    }
    if kept.files.len() >= MAX_PICTURE_FILES {
        return Err(format!(
            "draws the picture {key}: its drawings name {MAX_PICTURE_FILES} picture files already"
        ));
    }
    let bytes = files
        .load(key, MAX_PICTURE_FILE_BYTES)
        .map_err(|e| file_error("the picture", key, MAX_PICTURE_FILE_BYTES, e))?;
    let picture = rules::read_png(key, &bytes).map_err(|e| format!("draws {}", e.why))?;
    let size = (picture.width, picture.height);
    kept.files.insert(
        key.to_owned(),
        FilePicture {
            picture,
            texture: None,
        },
    );
    Ok(size)
}

/// The mod's font file `key`, read and checked if it is not yet.
fn font(kept: &mut ModPictures, files: &mut dyn Files, key: &str) -> Result<Arc<ModFont>, String> {
    if let Some(font) = kept.fonts.get(key) {
        return Ok(font.clone());
    }
    if kept.fonts.len() >= MAX_FONT_FILES {
        return Err(format!(
            "draws text in the font {key}: its drawings name {MAX_FONT_FILES} font files already"
        ));
    }
    let bytes = files
        .load(key, MAX_FONT_FILE_BYTES)
        .map_err(|e| file_error("text in the font", key, MAX_FONT_FILE_BYTES, e))?;
    let font = rules::read_font(key, bytes).map_err(|e| format!("draws text in {}", e.why))?;
    let font = Arc::new(font);
    kept.fonts.insert(key.to_owned(), font.clone());
    Ok(font)
}

/// One of the game's HUD pictures: the texture it is on (the HUD's number for it) and its
/// rectangle there (left, top, width, height; a width held as a negative number is read right to
/// left). The map is a whole texture, a view's own.
struct GameSheet {
    texture: u32,
    rect: [u32; 4],
}

/// The side of a view's map picture, in pixels.
const MAP_SIDE: u32 = rc2k_core::race::map::BLITTED * rc2k_core::race::map::TILE;

/// Where the game's picture `picture` is, for the view of `player`.
fn game_sheet(picture: GamePicture, player: usize) -> Option<GameSheet> {
    use crate::hud::block_store::{rect_row, texture};
    if !picture.is_valid() {
        return None;
    }
    let on = |texture: u32, rect: usize| {
        Some(GameSheet {
            texture,
            rect: rect_row(rect)?,
        })
    };
    match picture {
        GamePicture::RevDial => on(texture::SPRITES, 0x5E),
        GamePicture::RevDialLow => on(texture::DIAL_FACE_LOW, 0x60),
        GamePicture::MapFrame => on(texture::SPRITES, 0x5F),
        GamePicture::MapMarker => on(texture::SPRITES, crate::hud::draw_map_cars::RECT as usize),
        GamePicture::Map => Some(GameSheet {
            texture: [
                texture::DIAL_FIRST,
                texture::DIAL_SECOND,
                texture::DIAL_THIRD,
                texture::DIAL_FOURTH,
            ]
            .get(player)
            .copied()?,
            rect: [0, 0, MAP_SIDE, MAP_SIDE],
        }),
        GamePicture::GearFrame => on(texture::NEEDLES_AND_DIGITS, 0x49),
        GamePicture::Gear(gear) => on(
            texture::NEEDLES_AND_DIGITS,
            usize::try_from(0x41 + i32::from(gear)).ok()?,
        ),
        GamePicture::Stopwatch => on(texture::NEEDLES_AND_DIGITS, 0x4A),
        GamePicture::Digit(digit) => on(
            texture::NEEDLES_AND_DIGITS,
            rc2k_core::hud::panels::LAP_BASE as usize + usize::from(digit),
        ),
        GamePicture::DigitColon => on(texture::NEEDLES_AND_DIGITS, 0x16),
        GamePicture::DigitPoint => on(texture::NEEDLES_AND_DIGITS, 0x17),
        GamePicture::PaceNote(note) => on(texture::SPRITES, 0x4C + usize::from(note)),
    }
}

/// The size of the game's picture `picture`, in its pixels.
fn game_size(picture: GamePicture) -> Option<(u32, u32)> {
    let [_, _, width, height] = game_sheet(picture, 0)?.rect;
    Some(((width as i32).unsigned_abs(), height))
}

/// Whether `part` lies inside a picture of `size` pixels.
fn part_fits(part: &RectF, size: (u32, u32)) -> bool {
    part.x >= 0.0
        && part.y >= 0.0
        && part.x + part.w <= size.0 as f32
        && part.y + part.h <= size.1 as f32
}

/// Checks the pictures and fonts a program's drawing names, reading the mod's files it names for
/// the first time through `files`. Refused, in words that go on "its hud.frame returned a reply
/// that ...": a picture or font file that is not there or does not read, a made picture the
/// program does not hold, a part that is not inside its picture, more files than a mod may name.
pub(crate) fn check_list(
    mod_id: &str,
    files: &mut dyn Files,
    made: &SharedPictures,
    list: &DrawList,
) -> Result<(), String> {
    let names_files = list.commands.iter().any(|command| {
        matches!(
            command,
            DrawCmd::Picture { .. }
                | DrawCmd::Text {
                    font: Font::File(_),
                    ..
                }
        )
    });
    if !names_files {
        return Ok(());
    }
    let mut guard = held();
    let kept = of_run(guard.get_or_insert_with(HashMap::new), mod_id, made);
    for command in &list.commands {
        match command {
            DrawCmd::Text {
                font: Font::File(file),
                ..
            } => {
                font(kept, files, file)?;
            }
            DrawCmd::Picture { picture, part, .. } => {
                let (name, size) = match picture {
                    PictureRef::File(file) => {
                        (format!("the picture {file}"), file_size(kept, files, file)?)
                    }
                    PictureRef::Game(game) => (
                        format!("the game's picture {game:?}"),
                        game_size(*game).ok_or_else(|| {
                            format!("draws the game's picture {game:?}, which the game has none of")
                        })?,
                    ),
                    PictureRef::Made(id) => {
                        let number = id.number();
                        let store = lock(made);
                        let held = store.get(number).ok_or_else(|| {
                            format!(
                                "draws the made picture {number}, which the program does not hold (never made, or dropped)"
                            )
                        })?;
                        (
                            format!("the made picture {number}"),
                            (held.picture.width, held.picture.height),
                        )
                    }
                };
                if let Some(part) = part
                    && !part_fits(part, size)
                {
                    return Err(format!(
                        "draws the part {}, {} of {} by {} pixels of {name}, which is {} by {} pixels",
                        part.x, part.y, part.w, part.h, size.0, size.1
                    ));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Lays `texture` on the screen as a fan: `corners` are screen pixels and places in the texture
/// (shares of its width and height).
fn fan(
    hud: &mut Hud,
    pen: Pen,
    texture: Texture,
    corners: &[[f32; 4]],
    rgba: [u8; 4],
    blend: Blend,
) {
    if let Some(note) = picture_note(texture.id, texture.width, texture.height) {
        crate::hud::mod_batch::draw_picture_fan(hud, pen, note, corners, rgba, blend);
    }
}

/// The corners of a picture with the places of its part made places in the whole picture of
/// `size` pixels.
fn in_picture(picture: &Picture, size: (u32, u32)) -> Vec<[f32; 4]> {
    let part = picture.part.unwrap_or(RectF {
        x: 0.0,
        y: 0.0,
        w: size.0 as f32,
        h: size.1 as f32,
    });
    picture
        .corners
        .iter()
        .map(|c| {
            [
                c[0],
                c[1],
                (part.x + c[2] * part.w) / size.0 as f32,
                (part.y + c[3] * part.h) / size.1 as f32,
            ]
        })
        .collect()
}

/// The texture of the made picture `id` as it is to be drawn now: brought up again when its
/// pixels changed and the frame's allowance has the room, else as it was (none for a picture
/// never brought up).
fn made_texture(
    kept: &mut ModPictures,
    made: &SharedPictures,
    id: u32,
    budget: &mut UploadBudget,
) -> Option<Texture> {
    let store = lock(made);
    let Some(now) = store.get(id) else {
        // Dropped since the drawing was made: its texture goes too.
        if let Some((_, texture)) = kept.made.remove(&id) {
            release_picture_level(texture.id);
        }
        return None;
    };
    let before = kept.made.get(&id).copied();
    if let Some((version, texture)) = before
        && version == now.version
    {
        return Some(texture);
    }
    if !budget.take(now.picture.bytes.len()) {
        return before.map(|(_, texture)| texture);
    }
    if let Some((_, old)) = before {
        release_picture_level(old.id);
    }
    let texture = Texture::of(&now.picture);
    kept.made.insert(id, (now.version, texture));
    Some(texture)
}

/// The textures of made pictures the program has dropped are let go.
fn drop_gone(kept: &mut ModPictures, made: &SharedPictures) {
    let store = lock(made);
    kept.made.retain(|id, (_, texture)| {
        let stays = store.get(*id).is_some();
        if !stays {
            release_picture_level(texture.id);
        }
        stays
    });
}

fn draw_picture(
    kept: &mut ModPictures,
    drawing: &mut Drawing<'_>,
    picture: &Picture,
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
) -> Result<(), Refused> {
    match &picture.picture {
        PictureRef::Game(game) => {
            let Some(sheet) = game_sheet(*game, drawing.player) else {
                return Ok(());
            };
            crate::hud::mod_batch::draw_game_picture(
                frame,
                hud,
                pen,
                (sheet.texture, sheet.rect),
                picture,
            )
        }
        PictureRef::File(file) => {
            let Some(held) = kept.files.get_mut(file) else {
                return Ok(());
            };
            let texture = *held
                .texture
                .get_or_insert_with(|| Texture::of(&held.picture));
            let corners = in_picture(picture, (texture.width, texture.height));
            fan(hud, pen, texture, &corners, picture.colour, picture.blend);
            Ok(())
        }
        PictureRef::Made(id) => {
            if let Some(texture) = made_texture(kept, drawing.made, id.number(), drawing.budget) {
                let corners = in_picture(picture, (texture.width, texture.height));
                fan(hud, pen, texture, &corners, picture.colour, picture.blend);
            }
            Ok(())
        }
    }
}

/// The height a line `height` screen pixels high is drawn at as a picture: whole pixels, within
/// what a text picture may be (a taller line is the picture stretched).
fn words_height(height: f32) -> u32 {
    (height.round() as u32).clamp(MIN_TEXT_PIXELS_HEIGHT, MAX_TEXT_PIXELS_HEIGHT)
}

/// The texture of `words`, made if the mod has none of the line at that height; the least lately
/// drawn goes when the mod keeps as many as it may.
fn words_texture(kept: &mut ModPictures, words: &Words, now: u64) -> Option<Texture> {
    let height = words_height(words.height);
    if let Some(known) = kept
        .words
        .iter_mut()
        .find(|w| w.height == height && w.text == words.text && w.font == words.font)
    {
        known.used = now;
        return Some(known.texture);
    }
    let font = kept.fonts.get(&words.font)?.clone();
    let cover = match font.line(&words.text, height as f32, MAX_PICTURE_SIDE) {
        Ok(cover) => cover,
        Err(why) => {
            // Said once for a font and a reason, with the first line it met: a line that
            // changes every frame (a clock) is not a new note each frame.
            let said = format!("{}: {why}", words.font);
            if !kept.said.contains(&said) {
                crate::program_log::log(&format!(
                    "mods: hud: the font {} cannot draw \"{}\": {why}",
                    words.font, words.text
                ));
                kept.said.push(said);
            }
            return None;
        }
    };
    if kept.words.len() >= MOST_WORDS_KEPT
        && let Some(oldest) = (0..kept.words.len()).min_by_key(|&n| kept.words[n].used)
    {
        release_picture_level(kept.words.swap_remove(oldest).texture.id);
    }
    let texture = Texture {
        id: make_picture_level(cover.width, cover.white_rgba()),
        width: cover.width,
        height: cover.height,
    };
    kept.words.push(WordsTexture {
        font: words.font.clone(),
        text: words.text.clone(),
        height,
        texture,
        used: now,
    });
    Some(texture)
}

fn draw_words(kept: &mut ModPictures, words: &Words, now: u64, hud: &mut Hud, pen: Pen) {
    let Some(texture) = words_texture(kept, words, now) else {
        return;
    };
    // The picture is as high as the line, and as wide as that makes its own shape.
    let scale = words.height / texture.height as f32;
    let width = texture.width as f32 * scale;
    let left = match words.align {
        TextAlign::Left => words.at[0],
        TextAlign::Centre => words.at[0] - width / 2.0,
        TextAlign::Right => words.at[0] - width,
    };
    let (top, right, bottom) = (words.at[1], left + width, words.at[1] + words.height);
    let corners = [
        [left, top, 0.0, 0.0],
        [right, top, 1.0, 0.0],
        [right, bottom, 1.0, 1.0],
        [left, bottom, 0.0, 1.0],
    ];
    let corners = words.clip.cut_picture(&corners);
    if corners.len() >= 3 {
        fan(hud, pen, texture, &corners, words.colour, words.blend);
    }
}

/// What a piece's pictures are drawn with: whose they are and the frame's state.
pub(crate) struct Drawing<'a> {
    pub mod_id: &'a str,
    /// The program's made pictures.
    pub made: &'a SharedPictures,
    /// The view the piece is drawn in (whose map a `GamePicture::Map` is).
    pub player: usize,
    /// The frame's number (what a line of text was last drawn in).
    pub now: u64,
    /// What is left of the mod's allowance of new pixels in this frame.
    pub budget: &'a mut UploadBudget,
}

/// Draws a picture or a line of text of a mod's piece over what the HUD has drawn.
pub(crate) fn draw(
    drawing: &mut Drawing<'_>,
    laid: &Laid,
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
) -> Result<(), Refused> {
    let mut guard = held();
    let kept = of_run(
        guard.get_or_insert_with(HashMap::new),
        drawing.mod_id,
        drawing.made,
    );
    match laid {
        Laid::Picture(picture) => draw_picture(kept, drawing, picture, frame, hud, pen),
        Laid::Words(words) => {
            draw_words(kept, words, drawing.now, hud, pen);
            Ok(())
        }
    }
}

/// A frame of the mod's HUD is done: the textures of the made pictures its program dropped are
/// let go.
pub(crate) fn end_frame(mod_id: &str, made: &SharedPictures) {
    let mut guard = held();
    if let Some(kept) = guard.as_mut().and_then(|all| all.get_mut(mod_id))
        && kept.store == Arc::as_ptr(made) as usize
    {
        drop_gone(kept, made);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::picture::{GEAR_PICTURES, PACE_NOTE_PICTURES};

    /// Every picture a program may name has a place on the game's sheets, of the size the crate's
    /// documentation gives.
    #[test]
    fn every_game_picture_has_its_place_and_documented_size() {
        let sized = |picture, size| assert_eq!(game_size(picture), Some(size), "{picture:?}");
        sized(GamePicture::RevDial, (128, 128));
        sized(GamePicture::RevDialLow, (128, 128));
        sized(GamePicture::MapFrame, (126, 128));
        sized(GamePicture::MapMarker, (14, 14));
        sized(GamePicture::Map, (128, 128));
        sized(GamePicture::GearFrame, (46, 60));
        sized(GamePicture::Stopwatch, (24, 34));
        sized(GamePicture::DigitColon, (8, 15));
        sized(GamePicture::DigitPoint, (8, 15));
        for gear in GEAR_PICTURES {
            sized(GamePicture::Gear(gear), (30, 44));
        }
        for digit in 0..10 {
            sized(GamePicture::Digit(digit), (19, 15));
        }
        for note in 0..PACE_NOTE_PICTURES {
            let (width, height) = game_size(GamePicture::PaceNote(note)).unwrap();
            assert!((32..=56).contains(&width) && height == 58, "note {note}");
            // A sign and its mirror image are as wide.
            assert_eq!(game_size(GamePicture::PaceNote(note % 8)).unwrap().0, width);
        }
        // A number past the pictures there are has no place.
        assert!(game_sheet(GamePicture::Gear(-2), 0).is_none());
        assert!(game_sheet(GamePicture::Map, 4).is_none());
    }

    #[test]
    fn a_part_must_lie_inside_its_picture() {
        let part = |x, y, w, h| RectF { x, y, w, h };
        assert!(part_fits(&part(0.0, 0.0, 64.0, 32.0), (64, 32)));
        assert!(part_fits(&part(10.0, 4.0, 20.0, 8.0), (64, 32)));
        assert!(!part_fits(&part(-1.0, 0.0, 4.0, 4.0), (64, 32)));
        assert!(!part_fits(&part(60.0, 0.0, 8.0, 4.0), (64, 32)));
        assert!(!part_fits(&part(0.0, 30.0, 4.0, 4.0), (64, 32)));
    }

    #[test]
    fn a_line_is_drawn_at_a_whole_height_within_the_limits() {
        assert_eq!(words_height(23.6), 24);
        assert_eq!(words_height(0.5), MIN_TEXT_PIXELS_HEIGHT);
        assert_eq!(words_height(5000.0), MAX_TEXT_PIXELS_HEIGHT);
    }
}
