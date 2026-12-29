//! The picture of a stage for the stage page, which the game's own stages have as a map of their
//! route over the country. The stage's one map (`route_map::picture_with_land`, drawn as `top_view`
//! draws it) is also the race's minimap; the page's picture is that same map fitted to the page's room and
//! faded softly into the page at the edges of the land (`programs::route_picture`). It is kept in
//! the mod as a PNG with alpha (`mods::stage::MENU_PICTURE`) that the page lays over its own picture.

use crate::gfx::png_write::text_of;
use crate::programs::route_picture::RoutePicture;

/// The room the page gives a stage's map: the size of the game's stage overlays.
pub const ROOM: (usize, usize) = (401, 502);

/// The key of the PNG's text chunk that holds where the page's start and finish markers go.
const MARKERS_KEY: &str = "rc2k-markers";

/// The picture a stage's PNG holds, as the page lays it. Refused: a file that is not a PNG of the
/// room's size.
pub fn read_png(file: &[u8]) -> Result<RoutePicture, &'static str> {
    let big = crate::gfx::big_picture::decode_png(file).map_err(|e| e.0)?;
    if (big.width as usize, big.height as usize) != ROOM {
        return Err("the menu picture is not 401 by 502 pixels");
    }
    Ok(RoutePicture {
        width: ROOM.0,
        height: ROOM.1,
        pixels: big.pixels.iter().map(|p| p & 0x00FF_FFFF).collect(),
        alpha: big.pixels.iter().map(|p| (p >> 24) as u8).collect(),
        markers: text_of(file, MARKERS_KEY).and_then(|text| {
            let mut numbers = text.split(' ').map(str::parse::<i32>);
            let mut next = || numbers.next()?.ok();
            Some([(next()?, next()?), (next()?, next()?)])
        }),
    })
}
