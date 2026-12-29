//! The pictures of a mod's program page: read and decoded when the page is built (an unreadable
//! one stops the program with its reason), laid over the page's background when that is loaded,
//! each fitted into the rows it covers.

use crate::errors::{BadInput, Refused};
use rc2k_core::gfx::big_picture::{BigPicture, decode_png, decode_png_unkeyed};
use rc2k_core::screens::panels::Quad;
use rc2k_core::screens::settings_pages::picture_box;
use rc2k_program::page::{MAX_CAROUSEL_ITEMS, MAX_PICTURES, PictureSource, slide_file};
use std::sync::{Arc, Mutex};

/// The most bytes a picture file may have, and the most pixels along a side.
const MOST_BYTES: u64 = rc2k_program::limits::MAX_MENU_PICTURE_FILE_BYTES;
const MOST_SIDE: u32 = rc2k_program::limits::MAX_MENU_PICTURE_SIDE;
/// The most pictures kept: every picture the open page may hold (each of its pictures may be a
/// carousel of the most items), and a few of the pages opened before it. The ones used longest
/// ago go first, so the open page's are never among them.
const MOST_KEPT: usize = MAX_PICTURES * MAX_CAROUSEL_ITEMS + 8;

/// A picture on the screen shown: where it comes from, the row it starts at and the rows it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub source: PictureSource,
    pub slot: usize,
    pub rows: usize,
}

/// The pictures read, by the mod and the source, the one used last at the end.
static READ: Mutex<Kept> = Mutex::new(Kept(Vec::new()));

/// The pictures kept, in the order they were last used.
struct Kept(Vec<(String, PictureSource, Arc<BigPicture>)>);

impl Kept {
    /// The picture `source` of mod `mod_id`, which becomes the one used last.
    fn used(&mut self, mod_id: &str, source: &PictureSource) -> Option<Arc<BigPicture>> {
        let at = self
            .0
            .iter()
            .position(|(m, s, _)| m == mod_id && s == source)?;
        let entry = self.0.remove(at);
        let picture = entry.2.clone();
        self.0.push(entry);
        Some(picture)
    }

    /// Keeps a picture read now; with the room full, the one used longest ago goes.
    fn keep(&mut self, mod_id: &str, source: &PictureSource, picture: Arc<BigPicture>) {
        if self.0.len() >= MOST_KEPT {
            self.0.remove(0);
        }
        self.0.push((mod_id.to_owned(), source.clone(), picture));
    }
}

/// The pictures and the backdrop laid over the background as it is loaded now.
static LAID: Mutex<(Vec<Placed>, Vec<Quad>)> = Mutex::new((Vec::new(), Vec::new()));

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a page that is opened afresh reads again (a mod's file may have changed).
pub fn forget() {
    super::page_ring::forget();
    lock(&READ).0.clear();
    *lock(&LAID) = (Vec::new(), Vec::new());
}

/// The picture `source` of mod `mod_id` as `read` kept it.
pub fn kept(mod_id: &str, source: &PictureSource) -> Option<Arc<BigPicture>> {
    lock(&READ).used(mod_id, source)
}

/// Reads and decodes the picture `source` of mod `mod_id`, and keeps it. Refused, in words: no
/// such file, a file that cannot be read, is not a PNG, or is larger than a page's picture may be.
pub fn read(mod_id: &str, source: &PictureSource) -> Result<(), String> {
    if lock(&READ).used(mod_id, source).is_some() {
        return Ok(());
    }
    let (name, picture) = match source {
        // A car is drawn as a model on the ring: it has no picture to read.
        PictureSource::Car(_) => return Ok(()),
        PictureSource::Own(file) => {
            let bytes = crate::mods::own_file(mod_id, file, MOST_BYTES)?
                .ok_or_else(|| format!("its picture {file} is not in the mod"))?;
            // A picture of the mod's own is drawn as it is (a pixel's alpha, or opaque).
            let picture =
                decode_png_unkeyed(&bytes).map_err(|e| format!("its picture {file}: {}", e.0))?;
            (file.clone(), picture)
        }
        PictureSource::Slide { car, number } => {
            let key = slide_file(*car, *number)
                .ok_or_else(|| format!("its slideshow picture {car}/{number} is not one"))?;
            let picture = game_picture(&key)?;
            (key, picture)
        }
        PictureSource::Stage { place, country } => {
            let name = format!("the picture of stage {place}");
            (name, stage_picture(*place, *country)?)
        }
    };
    if picture.width == 0
        || picture.height == 0
        || picture.width > MOST_SIDE
        || picture.height > MOST_SIDE
    {
        return Err(format!(
            "its picture {name} is {} by {} pixels (at most {MOST_SIDE} a side)",
            picture.width, picture.height
        ));
    }
    lock(&READ).keep(mod_id, source, Arc::new(picture));
    Ok(())
}

/// A picture of the game's files, by its key; as the game's pictures are, magenta is clear in it.
fn game_picture(key: &str) -> Result<BigPicture, String> {
    use rc2k_core::programs::host::Files;
    let bytes = crate::programs::game_files::GameFiles
        .load(key, MOST_BYTES)
        .map_err(|e| format!("its picture {key}: {e:?}"))?;
    decode_png(&bytes).map_err(|e| format!("its picture {key}: {}", e.0))
}

/// The picture the stage page lays for the stage of `place`, with the game's map of the country
/// under it when `country`: a game stage's route map, a mod stage's own menu picture or else its
/// base stage's route map.
fn stage_picture(place: u32, country: bool) -> Result<BigPicture, String> {
    use rc2k_core::content::registry::MOD_STAGE_FIRST;
    use rc2k_core::mods::rally::{COURSES, stage_map_file};
    let route = if place < MOD_STAGE_FIRST {
        let key = stage_map_file(place)
            .ok_or_else(|| format!("stage {place} is no stage of the game"))?;
        game_picture(&key)?
    } else {
        let stages = crate::mods::stages();
        let stage = stages
            .get((place - MOD_STAGE_FIRST) as usize)
            .ok_or_else(|| format!("no mod stage {place} is in force"))?;
        match crate::mods::stage_redirect::Selected::of(stage).menu_picture() {
            Some(own) => BigPicture {
                width: own.width as u32,
                height: own.height as u32,
                pixels: own
                    .pixels
                    .iter()
                    .zip(&own.alpha)
                    .map(|(&rgb, &alpha)| u32::from(alpha) << 24 | rgb)
                    .collect(),
            },
            None => {
                let course = *COURSES
                    .get(stage.def.base_track as usize)
                    .ok_or_else(|| "a mod stage on a track the game does not have".to_owned())?;
                let key = stage_map_file(course)
                    .ok_or_else(|| "a mod stage on no stage's course".to_owned())?;
                game_picture(&key)?
            }
        }
    };
    if !country {
        return Ok(route);
    }
    let mut map = game_picture(COUNTRY_MAP)?;
    lay_at_corner(&mut map, &route);
    Ok(map)
}

/// The game's map of the country, under a stage's route.
const COUNTRY_MAP: &str = "files/g/graphics/screens/ukmap.png";

/// `over` laid on `under` at its top left corner, by its pixels' alpha (the part past `under` is
/// left off).
fn lay_at_corner(under: &mut BigPicture, over: &BigPicture) {
    for y in 0..over.height.min(under.height) as usize {
        for x in 0..over.width.min(under.width) as usize {
            let from = over.pixels[y * over.width as usize + x];
            let to = &mut under.pixels[y * under.width as usize + x];
            let alpha = from >> 24;
            *to = 0xFF00_0000 | mix(*to & 0xFF_FFFF, from & 0xFF_FFFF, alpha);
        }
    }
}

/// Whether the pictures and the backdrop laid now are not the ones wanted: the background is then
/// loaded again.
pub fn changed(wanted: &[Placed], backdrop: &[Quad]) -> bool {
    let laid = lock(&LAID);
    laid.0 != wanted || laid.1 != backdrop
}

/// Tints the picture loaded into the picture buffer with the see-through `backdrop` quads (in
/// order), then lays `wanted` (of mod `mod_id`) over it, and notes both as laid. Refused: a
/// picture the page did not have read, or one past the picture's room.
pub fn lay(
    gfx: &crate::gfx::owner::Gfx,
    mod_id: &str,
    wanted: &[Placed],
    backdrop: &[Quad],
) -> Result<(), Refused> {
    *lock(&LAID) = (wanted.to_vec(), backdrop.to_vec());
    tint(gfx, backdrop)?;
    for placed in wanted {
        let picture =
            kept(mod_id, &placed.source).ok_or(BadInput("a page's picture that was not read"))?;
        let size = (picture.width as usize, picture.height as usize);
        let Some((x, y, w, h)) = picture_box(placed.slot, placed.rows, size) else {
            continue;
        };
        let at = |v: i32| u32::try_from(v).unwrap_or(0);
        lay_box(gfx, &picture, (at(x), at(y), at(w), at(h)))?;
    }
    Ok(())
}

/// `picture` laid over the picture loaded into the picture buffer, fitted into the box at `x`, `y`
/// (screen pixels from the top left) `w` wide and `h` high, by its pixels' alpha.
pub fn lay_box(
    gfx: &crate::gfx::owner::Gfx,
    picture: &BigPicture,
    (x, y, w, h): (u32, u32, u32, u32),
) -> Result<(), Refused> {
    let size = (picture.width as usize, picture.height as usize);
    let row = gfx.pictures.picture.row_bytes.get() as usize;
    let (screen_w, screen_h) = (
        gfx.pictures.picture.width.get() as usize,
        gfx.pictures.picture.height.get() as usize,
    );
    crate::gfx::picture::with_picture(&gfx.pictures, |to| {
        for dy in 0..h as usize {
            let py = y as usize + dy;
            if py >= screen_h {
                break;
            }
            for dx in 0..w as usize {
                let px = x as usize + dx;
                if px >= screen_w {
                    break;
                }
                let at = py * row + px * 4;
                let Some(slot) = to.get_mut(at..at + 4) else {
                    return;
                };
                let (r, g, b, a) = sample(picture, size, (dx, dy), (w as usize, h as usize));
                let under = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]);
                let over = u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
                slot.copy_from_slice(&mix(under, over, u32::from(a)).to_le_bytes());
            }
        }
    })?;
    Ok(())
}

/// Blends each quad of `backdrop` over the picture buffer by its see-through (of 255).
fn tint(gfx: &crate::gfx::owner::Gfx, backdrop: &[Quad]) -> Result<(), Refused> {
    let row = gfx.pictures.picture.row_bytes.get() as usize;
    let (screen_w, screen_h) = (
        gfx.pictures.picture.width.get() as usize,
        gfx.pictures.picture.height.get() as usize,
    );
    crate::gfx::picture::with_picture(&gfx.pictures, |to| {
        for quad in backdrop {
            let (x0, x1) = (quad.x as usize, (quad.x + quad.w) as usize);
            let (y0, y1) = (quad.y as usize, (quad.y + quad.h) as usize);
            for y in y0..y1.min(screen_h) {
                for x in x0..x1.min(screen_w) {
                    let Some(slot) = to.get_mut(y * row + x * 4..y * row + x * 4 + 4) else {
                        return;
                    };
                    let under = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]);
                    slot.copy_from_slice(&mix(under, quad.colour, quad.see).to_le_bytes());
                }
            }
        }
    })?;
    Ok(())
}

/// The picture's colour at the pixel (`dx`, `dy`) of a box `to` wide and high: the average of the
/// pixels of the picture that the box's pixel covers (a box larger than the picture takes the
/// nearest one). Red, green, blue and how opaque.
fn sample(
    picture: &BigPicture,
    (w, h): (usize, usize),
    (dx, dy): (usize, usize),
    to: (usize, usize),
) -> (u8, u8, u8, u8) {
    let span = |d: usize, from: usize, into: usize| {
        let first = d * from / into;
        let last = ((d + 1) * from).div_ceil(into).max(first + 1).min(from);
        (first, last)
    };
    let (x0, x1) = span(dx, w, to.0);
    let (y0, y1) = span(dy, h, to.1);
    let (mut sum, mut count, mut alpha) = ([0u32; 3], 0u32, 0u32);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = picture.pixels[y * w + x];
            let a = p >> 24;
            // Colours weigh by how opaque the pixel is.
            sum[0] += ((p >> 16) & 0xFF) * a;
            sum[1] += ((p >> 8) & 0xFF) * a;
            sum[2] += (p & 0xFF) * a;
            alpha += a;
            count += 1;
        }
    }
    if alpha == 0 || count == 0 {
        return (0, 0, 0, 0);
    }
    (
        (sum[0] / alpha) as u8,
        (sum[1] / alpha) as u8,
        (sum[2] / alpha) as u8,
        (alpha / count) as u8,
    )
}

/// `over` (`0xRRGGBB`) on `under` by `alpha` of 255, channel by channel.
fn mix(under: u32, over: u32, alpha: u32) -> u32 {
    let channel = |shift: u32| {
        let (u, o) = ((under >> shift) & 0xFF, (over >> shift) & 0xFF);
        (u * (255 - alpha) + o * alpha + 127) / 255
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(pixels: &[u32], width: u32) -> BigPicture {
        BigPicture {
            width,
            height: pixels.len() as u32 / width,
            pixels: pixels.to_vec(),
        }
    }

    #[test]
    fn a_full_page_keeps_its_pictures_when_an_older_one_is_used_again() {
        let own = |n: usize| PictureSource::Own(format!("{n}.png"));
        let one = || Arc::new(picture(&[0], 1));
        let mut kept = Kept(Vec::new());
        // A page opened before left one picture; the open page then reads the most it may hold,
        // using the older one again on the way.
        kept.keep("m", &own(1000), one());
        let most = MAX_PICTURES * MAX_CAROUSEL_ITEMS;
        for n in 0..most {
            if kept.used("m", &own(n)).is_none() {
                kept.keep("m", &own(n), one());
            }
        }
        assert!(kept.used("m", &own(1000)).is_some());
        // More pages by turns: the room does not grow, and what was used last stays.
        for n in most..most + MOST_KEPT - 1 {
            kept.keep("m", &own(n), one());
        }
        assert_eq!(kept.0.len(), MOST_KEPT);
        assert!(kept.used("m", &own(1000)).is_some());
        assert!(kept.used("m", &own(0)).is_none());
        assert!(kept.used("other", &own(1000)).is_none());
    }

    #[test]
    fn a_box_pixel_averages_the_pixels_it_covers() {
        // 2 x 2 down to one pixel: the mean of the four, all opaque.
        let p = picture(&[0xFF00_0000, 0xFFFF_FFFF, 0xFF00_0000, 0xFFFF_FFFF], 2);
        assert_eq!(sample(&p, (2, 2), (0, 0), (1, 1)), (127, 127, 127, 255));
        // Up from one pixel to four: each takes that pixel.
        let one = picture(&[0xFF10_2030], 1);
        assert_eq!(
            sample(&one, (1, 1), (1, 1), (2, 2)),
            (0x10, 0x20, 0x30, 255)
        );
    }

    #[test]
    fn a_clear_pixel_leaves_the_page_and_a_half_clear_one_blends() {
        let p = picture(&[0x0000_0000, 0x80FF_FFFF], 2);
        assert_eq!(sample(&p, (2, 1), (0, 0), (2, 1)).3, 0);
        let (r, _, _, a) = sample(&p, (2, 1), (1, 0), (2, 1));
        assert_eq!((r, a), (255, 128));
        assert_eq!(mix(0, 0xFFFFFF, 255), 0xFFFFFF);
        assert_eq!(mix(0x102030, 0xFFFFFF, 0), 0x102030);
    }
}
