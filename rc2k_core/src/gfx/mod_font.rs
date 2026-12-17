//! A font file of a mod (TrueType or OpenType) and a line of text drawn with it.
//!
//! The file is a mod's: untrusted data. It is parsed by a parser that reads every table through
//! checked ranges, and a glyph is drawn into a raster of its own, sized from its outline's own
//! points after they are checked against the line's size: no outline, however odd, makes the
//! game ask for more memory than a few lines of text take, and none reaches outside its raster.
//!
//! A line is `height` pixels high from the font's ascender to its descender, the glyphs set one
//! after the other by their advance widths (no kerning, no shaping: one glyph for each
//! character). A character the font has no glyph for is drawn as the font's glyph 0 (its
//! "missing" box).

use ab_glyph_rasterizer::{Point, Rasterizer, point};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// The most bytes a font file has.
pub const MOST_FONT_BYTES: u64 = rc2k_program::limits::MAX_FONT_FILE_BYTES;
/// A glyph's outline may reach this many line heights past the line either way; a glyph that
/// reaches further is not a letter (and its raster would be large).
const MOST_REACH_LINES: f32 = 2.0;
/// The most segments a glyph's outline has.
const MOST_SEGMENTS: usize = 20_000;

/// A line of text as cover: `width` by `height` values from 0 (clear) to 255 (covered), rows from
/// the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    pub width: u32,
    pub height: u32,
    pub alpha: Vec<u8>,
}

impl Cover {
    /// The cover as a picture of white pixels: red, green, blue 255 and the cover as alpha.
    pub fn white_rgba(&self) -> Vec<u8> {
        self.alpha
            .iter()
            .flat_map(|&a| [255, 255, 255, a])
            .collect()
    }
}

/// A mod's font, checked: its file's bytes, which parse as a font with glyphs and a line height.
#[derive(Debug)]
pub struct ModFont {
    bytes: Vec<u8>,
}

/// One piece of an outline, in the font's units.
enum Segment {
    Move(Point),
    Line(Point),
    Quad(Point, Point),
    Cubic(Point, Point, Point),
    Close,
}

/// Gathers a glyph's outline, so its size is known before anything is drawn.
#[derive(Default)]
struct Outline {
    segments: Vec<Segment>,
    /// Too many segments: the glyph is refused.
    too_long: bool,
}

impl Outline {
    fn push(&mut self, segment: Segment) {
        if self.segments.len() >= MOST_SEGMENTS {
            self.too_long = true;
        } else {
            self.segments.push(segment);
        }
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.push(Segment::Move(point(x, y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.push(Segment::Line(point(x, y)));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.push(Segment::Quad(point(x1, y1), point(x, y)));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.push(Segment::Cubic(point(x1, y1), point(x2, y2), point(x, y)));
    }
    fn close(&mut self) {
        self.push(Segment::Close);
    }
}

impl Outline {
    /// Every point of the outline, the curves' control points too (a curve lies within them).
    fn points(&self) -> impl Iterator<Item = Point> + '_ {
        self.segments.iter().flat_map(|segment| {
            let (a, b, c) = match *segment {
                Segment::Move(p) | Segment::Line(p) => (Some(p), None, None),
                Segment::Quad(p, q) => (Some(p), Some(q), None),
                Segment::Cubic(p, q, r) => (Some(p), Some(q), Some(r)),
                Segment::Close => (None, None, None),
            };
            [a, b, c].into_iter().flatten()
        })
    }
}

impl ModFont {
    /// The font of a file's bytes. Refused, in words: a file that is too large, does not parse as a
    /// font, or is a font without glyphs or without a line height.
    pub fn parse(bytes: Vec<u8>) -> Result<ModFont, String> {
        if bytes.len() as u64 > MOST_FONT_BYTES {
            return Err(format!(
                "is {} bytes (a font file is at most {MOST_FONT_BYTES})",
                bytes.len()
            ));
        }
        let face = Face::parse(&bytes, 0)
            .map_err(|e| format!("is not a TrueType or OpenType font the game can read ({e})"))?;
        if face.number_of_glyphs() == 0 {
            return Err("is a font without glyphs".to_owned());
        }
        if face.units_per_em() == 0 || i32::from(face.ascender()) <= i32::from(face.descender()) {
            return Err("is a font without a line height".to_owned());
        }
        Ok(ModFont { bytes })
    }

    /// The font's bytes as a face. They parsed when the font was made.
    fn face(&self) -> Option<Face<'_>> {
        Face::parse(&self.bytes, 0).ok()
    }

    /// `text` as one line `height` pixels high. Refused, in words: no size, a line wider than
    /// `most_width` pixels, a glyph whose outline is not a letter's.
    pub fn line(&self, text: &str, height: f32, most_width: u32) -> Result<Cover, String> {
        let face = self
            .face()
            .ok_or_else(|| "is not a font any more".to_owned())?;
        if !height.is_finite() || height < 1.0 {
            return Err(format!("a line {height} pixels high"));
        }
        let (ascender, descender) = (f32::from(face.ascender()), f32::from(face.descender()));
        // Pixels to a unit of the font: the ascender to the descender is the line.
        let scale = height / (ascender - descender);
        let rows = height.ceil() as u32;
        // The glyphs and where each starts.
        let mut caret = 0.0f32;
        let mut set: Vec<(GlyphId, f32)> = Vec::new();
        for c in text.chars() {
            let glyph = face.glyph_index(c).unwrap_or(GlyphId(0));
            set.push((glyph, caret));
            caret += f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)) * scale;
            if !caret.is_finite() || caret > most_width as f32 {
                return Err(format!("a line of text more than {most_width} pixels wide"));
            }
        }
        let width = (caret.ceil() as u32).max(1);
        let mut cover = Cover {
            width,
            height: rows,
            alpha: vec![0; width as usize * rows as usize],
        };
        for (glyph, start) in set {
            let mut outline = Outline::default();
            if face.outline_glyph(glyph, &mut outline).is_none() || outline.segments.is_empty() {
                // A glyph with no outline (a space).
                continue;
            }
            if outline.too_long {
                return Err(format!("a glyph of more than {MOST_SEGMENTS} segments"));
            }
            draw_glyph(
                &outline,
                scale,
                [start, ascender * scale],
                height,
                &mut cover,
            )?;
        }
        Ok(cover)
    }
}

/// Draws `outline` into `cover`: its points scaled by `scale`, its origin at `origin` (the pen's
/// place on the baseline, in pixels from the cover's top left), y turned downwards.
fn draw_glyph(
    outline: &Outline,
    scale: f32,
    origin: [f32; 2],
    line: f32,
    cover: &mut Cover,
) -> Result<(), String> {
    let on_line = |p: Point| point(origin[0] + p.x * scale, origin[1] - p.y * scale);
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in outline.points().map(on_line) {
        if !p.x.is_finite() || !p.y.is_finite() {
            return Err("a glyph whose outline is not numbers".to_owned());
        }
        low = [low[0].min(p.x), low[1].min(p.y)];
        high = [high[0].max(p.x), high[1].max(p.y)];
    }
    let reach = MOST_REACH_LINES * line;
    if low[0] < origin[0] - reach
        || high[0] > origin[0] + reach + line
        || low[1] < -reach
        || high[1] > line + reach
    {
        return Err("a glyph that reaches more than two lines past its place".to_owned());
    }
    // A raster of the glyph's own, a pixel wider than its outline each way: every point lies
    // inside it.
    let corner = [low[0].floor() - 1.0, low[1].floor() - 1.0];
    let size = [
        (high[0].ceil() - corner[0]) as usize + 2,
        (high[1].ceil() - corner[1]) as usize + 2,
    ];
    let mut raster = Rasterizer::new(size[0], size[1]);
    let at = |p: Point| {
        let p = on_line(p);
        point(p.x - corner[0], p.y - corner[1])
    };
    let (mut first, mut last) = (point(0.0, 0.0), point(0.0, 0.0));
    for segment in &outline.segments {
        match *segment {
            Segment::Move(p) => {
                first = at(p);
                last = first;
            }
            Segment::Line(p) => {
                raster.draw_line(last, at(p));
                last = at(p);
            }
            Segment::Quad(c, p) => {
                raster.draw_quad(last, at(c), at(p));
                last = at(p);
            }
            Segment::Cubic(c, d, p) => {
                raster.draw_cubic(last, at(c), at(d), at(p));
                last = at(p);
            }
            Segment::Close => {
                if last != first {
                    raster.draw_line(last, first);
                }
                last = first;
            }
        }
    }
    let (left, top) = (corner[0] as i64, corner[1] as i64);
    raster.for_each_pixel_2d(|x, y, value| {
        let (x, y) = (left + i64::from(x), top + i64::from(y));
        if x < 0 || y < 0 || x >= i64::from(cover.width) || y >= i64::from(cover.height) {
            return;
        }
        let place = y as usize * cover.width as usize + x as usize;
        let added = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        cover.alpha[place] = cover.alpha[place].saturating_add(added);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_that_are_no_font_are_refused_in_words() {
        for bytes in [
            Vec::new(),
            b"not a font at all".to_vec(),
            vec![0, 1, 0, 0, 0, 0],
            vec![0xFF; 4096],
        ] {
            let why = ModFont::parse(bytes).unwrap_err();
            assert!(why.contains("font"), "{why}");
        }
        let why = ModFont::parse(vec![0; MOST_FONT_BYTES as usize + 1]).unwrap_err();
        assert!(why.contains("at most"), "{why}");
    }

    /// An outline of points given in pixels (the scale is 1, the origin the top left with y up
    /// from row 20).
    fn square(low: f32, high: f32) -> Outline {
        let mut outline = Outline::default();
        outline.move_to(low, low);
        outline.line_to(high, low);
        outline.line_to(high, high);
        outline.line_to(low, high);
        outline.close();
        outline
    }

    #[test]
    fn a_glyph_is_drawn_where_the_pen_is_and_cut_to_the_line() {
        let mut cover = Cover {
            width: 24,
            height: 20,
            alpha: vec![0; 24 * 20],
        };
        // A square from 4 to 12 above the baseline, the baseline at row 16, the pen at column 2.
        draw_glyph(&square(4.0, 12.0), 1.0, [2.0, 16.0], 20.0, &mut cover).unwrap();
        let at = |x: usize, y: usize| cover.alpha[y * 24 + x];
        assert_eq!(at(10, 8), 255, "inside");
        assert_eq!(at(3, 8), 0, "left of it");
        assert_eq!(at(10, 14), 0, "under it");
        // A glyph that hangs over the line's edges is cut there, with no panic.
        draw_glyph(&square(-30.0, 30.0), 1.0, [2.0, 16.0], 20.0, &mut cover).unwrap();
        assert!(cover.alpha.iter().all(|&a| a == 255));
    }

    #[test]
    fn an_outline_that_is_no_letter_is_refused_before_it_is_drawn() {
        let mut cover = Cover {
            width: 8,
            height: 8,
            alpha: vec![0; 64],
        };
        for outline in [square(0.0, 1.0e9), square(-1.0e9, 0.0), square(0.0, 500.0)] {
            let why = draw_glyph(&outline, 1.0, [0.0, 8.0], 8.0, &mut cover).unwrap_err();
            assert!(why.contains("two lines"), "{why}");
        }
        let mut odd = Outline::default();
        odd.move_to(f32::NAN, 0.0);
        odd.line_to(1.0, 1.0);
        assert!(draw_glyph(&odd, 1.0, [0.0, 8.0], 8.0, &mut cover).is_err());
        let mut long = Outline::default();
        for _ in 0..=MOST_SEGMENTS {
            long.line_to(1.0, 1.0);
        }
        assert!(long.too_long);
    }
}
