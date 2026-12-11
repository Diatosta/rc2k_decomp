//! The picture of a stage for the stage page, which the game's own stages have as a map of their
//! route over the country. The stage's one map (`route_map::picture_with_land`, drawn as `top_view`
//! draws it) is also the race's minimap; the page's picture is that same map fitted to the page's room and
//! faded softly into the page at the edges of the land (`programs::route_picture`). It is kept in
//! the mod as a PNG with alpha (`mods::stage::MENU_PICTURE`) that the page lays over its own picture.

use crate::gfx::png_write::{encode_rgba_with_text, text_of};
use crate::programs::route_picture::RoutePicture;

/// The room the page gives a stage's map: the size of the game's stage overlays.
pub const ROOM: (usize, usize) = (401, 502);

/// The page's picture of a stage's map (`route_map::Made::page`): the whole map fitted into the room,
/// turned where that makes it larger, its land fading into the page at its edge, with the places of
/// the page's two flags. The page lays a course a program built its map the same way. None: a map
/// with no tile.
pub fn render(map: &rc2k_program::built::Map) -> Option<RoutePicture> {
    crate::programs::route_picture::render(map, ROOM)
}

/// The key of the PNG's text chunk that holds where the page's start and finish markers go.
const MARKERS_KEY: &str = "rc2k-markers";

/// The picture's PNG (red, green, blue and the share the page lays it by as alpha), with the places
/// of the page's two markers when it has them.
pub fn png_of(picture: &RoutePicture) -> Result<Vec<u8>, crate::Invalid> {
    let mut rgba = Vec::with_capacity(picture.pixels.len() * 4);
    for (&pixel, &alpha) in picture.pixels.iter().zip(&picture.alpha) {
        rgba.extend_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8, alpha]);
    }
    let markers = picture
        .markers
        .map(|[(a, b), (c, d)]| format!("{a} {b} {c} {d}"));
    let text: Vec<(&str, &str)> = markers.iter().map(|m| (MARKERS_KEY, m.as_str())).collect();
    encode_rgba_with_text(picture.width as u32, picture.height as u32, &rgba, &text)
}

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

#[cfg(test)]
mod tests {
    use super::super::route_map::{Land, RouteDrawn, frame_for, picture_with_land};
    use super::super::top_view::{GRASS, Material, Patch};
    use super::*;

    /// A map of a route across a lake and the land round it, with a side road.
    fn map() -> rc2k_program::built::Map {
        let route: Vec<[f64; 2]> = (0..=60)
            .map(|k| [f64::from(k) * 40.0, f64::from(k) * 30.0])
            .collect();
        let frame = frame_for(&route).unwrap();
        let lake = Patch {
            corners: [
                [600.0, 300.0],
                [900.0, 300.0],
                [600.0, 600.0],
                [900.0, 600.0],
            ],
            count: 4,
            material: Material::Water,
            height: 0.0,
            heights: [0.0; 4],
        };
        let grass = Patch {
            corners: [
                [-100.0, -100.0],
                [2000.0, -100.0],
                [-100.0, 1500.0],
                [2000.0, 1500.0],
            ],
            material: Material::Grass,
            ..lake
        };
        let timed = [route[0], route[60]];
        picture_with_land(
            &frame,
            &RouteDrawn {
                route: &route,
                timed: &timed,
            },
            &Land {
                patches: &[grass, lake],
                roads: &[vec![[0.0, 900.0], [1500.0, 0.0]]],
            },
        )
        .unwrap()
        .page
    }

    #[test]
    fn the_stages_map_fits_the_page_with_land_water_route_and_a_fading_edge() {
        let picture = render(&map()).unwrap();
        assert_eq!((picture.width, picture.height), ROOM);
        let has = |want: &dyn Fn(u32, u32, u32) -> bool| {
            picture
                .pixels
                .iter()
                .zip(&picture.alpha)
                .any(|(&p, &a)| a == 255 && want((p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF))
        };
        let near = |c: [u8; 3]| {
            move |r: u32, g: u32, b: u32| {
                r.abs_diff(u32::from(c[0])) < 6
                    && g.abs_diff(u32::from(c[1])) < 6
                    && b.abs_diff(u32::from(c[2])) < 6
            }
        };
        assert!(has(&near(GRASS)));
        assert!(has(&|r, g, b| b > 200 && r < 150 && g < 200));
        assert!(has(&|r, g, b| r > 190 && g < 110 && b < 100));
        assert!(picture.alpha.contains(&0));
        assert!(picture.alpha.iter().any(|&a| a > 0 && a < 255));
        assert!(picture.markers.is_some());
    }

    #[test]
    fn the_png_reads_back_as_the_picture() {
        let made = render(&map()).unwrap();
        let read = read_png(&png_of(&made).unwrap()).unwrap();
        assert_eq!(read.pixels, made.pixels);
        assert_eq!(read.alpha, made.alpha);
        assert_eq!(read.markers, made.markers);
        let small = crate::gfx::png_write::encode_rgba(2, 2, &[0; 16]).unwrap();
        assert!(read_png(&small).is_err());
    }
}
