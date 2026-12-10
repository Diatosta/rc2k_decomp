//! The picture of a stage for the stage page, which the game's own stages have as a map of their
//! route over the country: made here from the stage's faces and route as `top_view` draws them,
//! fitted to the room the page gives its map and faded softly into the page at the edges of the
//! land (`programs::route_fit`). It is kept in the mod as a PNG with alpha (`mods::stage::MENU_PICTURE`)
//! that the page lays over its own picture.

use super::top_view::{Patch, Raster, View};
use crate::gfx::png_write::{encode_rgba_with_text, text_of};
use crate::programs::route_fit::{Source, lay};
use crate::programs::route_picture::{MARKER_HALF, RoutePicture, SOURCE_ROOM};

/// The room the page gives a stage's map: the size of the game's stage overlays.
pub const ROOM: (usize, usize) = (401, 502);

/// The most pixels a metre of the stage is drawn at: a short stage is not blown up.
const MOST_SCALE: f64 = 0.25;
/// The share of the picture's long side left round the stage for the land's fade.
const MARGIN: f64 = 0.04;
/// How much wider the lines of the picture are drawn than on the race's map: the picture is made
/// smaller on the page, and its lines are to be as thick there as the game's map lines are.
const LINE_SCALE: f64 = 1.3;

/// What the picture shows: the faces seen from above, the route in the order it is driven, and its
/// timed places (the first the start, the last the finish).
pub struct Scene<'a> {
    pub patches: &'a [Patch],
    pub route: &'a [[f64; 2]],
    pub timed: &'a [[f64; 2]],
}

/// The view that fits the box round the scene into `room` pixels with a margin round it, and the
/// picture's size. None: a scene with nothing in it.
pub fn fit(scene: &Scene, room: (usize, usize)) -> Option<(View, [usize; 2])> {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    let places = scene
        .patches
        .iter()
        .flat_map(|p| p.corners[..p.count].iter())
        .chain(scene.route);
    for p in places {
        for k in 0..2 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    if low[0] > high[0] || room.0 == 0 || room.1 == 0 {
        return None;
    }
    let (wide, tall) = ((high[0] - low[0]).max(1.0), (high[1] - low[1]).max(1.0));
    let long = wide.max(tall);
    let pad = long * MARGIN;
    let scale = (room.0 as f64 / (wide + 2.0 * pad))
        .min(room.1 as f64 / (tall + 2.0 * pad))
        .min(MOST_SCALE);
    let size = [
        (((wide + 2.0 * pad) * scale).ceil() as usize).clamp(1, room.0),
        (((tall + 2.0 * pad) * scale).ceil() as usize).clamp(1, room.1),
    ];
    let view = View {
        origin: [(-low[0] + pad) * scale, (high[1] + pad) * scale],
        scale,
    };
    Some((view, size))
}

/// The scene as the picture it is before it is fitted to the page.
pub fn source_of(scene: &Scene) -> Option<Source> {
    let (view, size) = fit(scene, SOURCE_ROOM)?;
    let mut raster = Raster::filled(size, [0, 0, 0]);
    raster.line_scale = LINE_SCALE;
    raster.patches(&view, scene.patches);
    // The page marks the start and the finish with its own sprites, at the markers' places.
    raster.route(&view, scene.route, &[]);
    let end = |place: Option<&[f64; 2]>| {
        place.map_or((0.0, 0.0), |&p| {
            let [x, y] = view.pixel(p);
            (x, y)
        })
    };
    Some(Source {
        width: size[0],
        height: size[1],
        rgb: raster.rgb,
        coverage: raster
            .covered
            .iter()
            .map(|&c| if c { 255 } else { 0 })
            .collect(),
        start: end(scene.timed.first().or(scene.route.first())),
        finish: end(scene.timed.last().or(scene.route.last())),
    })
}

/// The picture for the page. None: nothing to draw, or no room for it.
pub fn render(scene: &Scene) -> Option<RoutePicture> {
    let laid = lay(ROOM, &source_of(scene)?).ok()?;
    Some(RoutePicture {
        width: ROOM.0,
        height: ROOM.1,
        pixels: laid.pixels,
        alpha: laid.alpha,
        markers: Some(
            [laid.spots.start, laid.spots.finish].map(|(x, y)| (x - MARKER_HALF, y - MARKER_HALF)),
        ),
    })
}

/// The key of the PNG's text chunk that holds where the page's start and finish markers go.
const MARKERS_KEY: &str = "rc2k-markers";

/// The picture's PNG (red, green, blue and the share the page lays it by as alpha), with the places
/// of the page's two markers when it has them.
pub fn png_of(picture: &RoutePicture) -> Vec<u8> {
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
    use super::super::top_view::Material;
    use super::*;

    fn square(x: f64, z: f64, side: f64, material: Material) -> Patch {
        Patch {
            corners: [[x, z], [x + side, z], [x, z + side], [x + side, z + side]],
            count: 4,
            material,
            height: 0.0,
        }
    }

    /// A 3 km square of grass with a lake and a route across it.
    fn scene() -> (Vec<Patch>, Vec<[f64; 2]>) {
        let patches = vec![
            square(0.0, 0.0, 3000.0, Material::Grass),
            square(1800.0, 400.0, 500.0, Material::Water),
        ];
        let route: Vec<[f64; 2]> = (0..=30)
            .map(|k| [200.0 + f64::from(k) * 80.0, 300.0 + f64::from(k) * 70.0])
            .collect();
        (patches, route)
    }

    #[test]
    fn the_scene_is_fitted_into_the_room_with_a_margin() {
        let (patches, route) = scene();
        let scene = Scene {
            patches: &patches,
            route: &route,
            timed: &[],
        };
        let (view, size) = fit(&scene, (640, 640)).unwrap();
        assert!(size[0] <= 640 && size[1] <= 640 && size[0].max(size[1]) >= 600);
        let corner = view.pixel([0.0, 3000.0]);
        assert!(corner[0] > 5.0 && corner[1] > 5.0);
        let far = view.pixel([3000.0, 0.0]);
        assert!(far[0] < size[0] as f64 - 5.0 && far[1] < size[1] as f64 - 5.0);
        let nothing = Scene {
            patches: &[],
            route: &[],
            timed: &[],
        };
        assert!(fit(&nothing, (640, 640)).is_none());
    }

    #[test]
    fn a_small_stage_is_not_blown_up() {
        let patches = [square(0.0, 0.0, 100.0, Material::Grass)];
        let scene = Scene {
            patches: &patches,
            route: &[],
            timed: &[],
        };
        assert!(fit(&scene, (640, 640)).unwrap().0.scale <= MOST_SCALE);
    }

    #[test]
    fn the_picture_has_land_water_and_route_and_fades_at_its_edge() {
        let (patches, route) = scene();
        let timed = [route[0], route[30]];
        let scene = Scene {
            patches: &patches,
            route: &route,
            timed: &timed,
        };
        let picture = render(&scene).unwrap();
        assert_eq!((picture.width, picture.height), ROOM);
        let has = |colour: [u8; 3]| {
            let want =
                u32::from(colour[0]) << 16 | u32::from(colour[1]) << 8 | u32::from(colour[2]);
            picture
                .pixels
                .iter()
                .zip(&picture.alpha)
                .any(|(&p, &a)| a == 255 && p == want)
        };
        assert!(has(Material::Water.colour()));
        // The route is red where the fit has not mixed it with the land beside it.
        assert!(picture.pixels.iter().zip(&picture.alpha).any(|(&p, &a)| {
            let (r, g, b) = ((p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF);
            a == 255 && r > 190 && g < 110 && b < 100
        }));
        // Part of the land is whole, part of the picture is the page's, and the edge is between.
        assert!(picture.alpha.contains(&255) && picture.alpha.contains(&0));
        assert!(picture.alpha.iter().any(|&a| a > 0 && a < 255));
    }

    #[test]
    fn the_png_reads_back_as_the_picture() {
        let (patches, route) = scene();
        let scene = Scene {
            patches: &patches,
            route: &route,
            timed: &[],
        };
        let made = render(&scene).unwrap();
        let read = read_png(&png_of(&made)).unwrap();
        assert_eq!(read.pixels, made.pixels);
        assert_eq!(read.alpha, made.alpha);
        assert_eq!(read.markers, made.markers);
        assert!(made.markers.is_some());
        let small = crate::gfx::png_write::encode_rgba(2, 2, &[0; 16]);
        assert!(read_png(&small).is_err());
    }
}
