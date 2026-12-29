//! The answer to `hud.frame`: a draw list, decoded and checked whole before anything is drawn. One
//! command that is not right refuses the whole list; nothing is clamped. The cost of the list in
//! vertices is counted as it is decoded, from the commands, not from anything the program says.

use super::text::check_text;
use super::{open_block, read_record};
use crate::math::portable;
use crate::programs::Refusal;
use crate::programs::hud::text::first_unsupported;
use rc2k_program::draw::{DrawCmd, Font, Point, RectF, Valid, arc_vertices};
use rc2k_program::hud::HudInputs;
use rc2k_program::limits::{
    MAX_CLIP_DEPTH, MAX_COORDINATE, MAX_DRAW_COMMANDS, MAX_DRAW_TEXT_CHARS, MAX_HUD_OUTPUT_BYTES,
    MAX_POLY_POINTS, MAX_RATE_DIVISOR, MAX_TEXT_SIZE, MAX_VALID_FRAMES, MAX_VERTICES_PER_VIEW,
    MIN_POLY_POINTS, MIN_TEXT_SIZE,
};
use rc2k_program::picture::PictureRef;
use rc2k_program::tags::interface as tag;

/// What the game knows when it checks a draw list.
#[derive(Clone, Copy, Debug)]
pub struct DrawContext {
    /// How many fonts the game has for it (a font number is below this).
    pub fonts: u8,
    /// The inputs the drawing is told of: the ones the piece's handler asked for. A drawing may
    /// wait for a change of these and of no other, since an input it is not told of never changes
    /// for it.
    pub inputs: HudInputs,
}

/// A checked draw list.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawList {
    pub commands: Vec<DrawCmd>,
    /// What drawing it costs, in vertices (at most `MAX_VERTICES_PER_VIEW`).
    pub vertices: u32,
    pub valid: Valid,
    pub rate_divisor: u8,
}

fn coordinate(what: &str, v: f32) -> Result<(), Refusal> {
    if v.is_finite() && v.abs() <= MAX_COORDINATE {
        Ok(())
    } else {
        Err(Refusal::new(format!(
            "has a {what} of {v}, which is not a number within {MAX_COORDINATE} either way"
        )))
    }
}

fn size(what: &str, v: f32) -> Result<(), Refusal> {
    coordinate(what, v)?;
    if v < 0.0 {
        return Err(Refusal::new(format!(
            "has a {what} of {v}, which is below 0"
        )));
    }
    Ok(())
}

fn point(p: &Point) -> Result<(), Refusal> {
    coordinate("x", p.x)?;
    coordinate("y", p.y)
}

fn rect(r: &RectF) -> Result<(), Refusal> {
    coordinate("x", r.x)?;
    coordinate("y", r.y)?;
    size("width", r.w)?;
    size("height", r.h)
}

/// Whether the points are the corners of a convex polygon, in either direction, each once: every
/// turn goes the same way, and the turns add up to one full turn (so a star is not convex).
fn is_convex(points: &[Point]) -> bool {
    let n = points.len();
    let (mut sign, mut total) = (0.0f64, 0.0f64);
    for i in 0..n {
        let a = &points[i];
        let b = &points[(i + 1) % n];
        let c = &points[(i + 2) % n];
        let (ux, uy) = (
            f64::from(b.x) - f64::from(a.x),
            f64::from(b.y) - f64::from(a.y),
        );
        let (vx, vy) = (
            f64::from(c.x) - f64::from(b.x),
            f64::from(c.y) - f64::from(b.y),
        );
        if (ux == 0.0 && uy == 0.0) || (vx == 0.0 && vy == 0.0) {
            return false;
        }
        let cross = ux * vy - uy * vx;
        let dot = ux * vx + uy * vy;
        if cross != 0.0 {
            if sign != 0.0 && cross.signum() != sign {
                return false;
            }
            sign = cross.signum();
        }
        total += portable::atan2(cross, dot);
    }
    sign != 0.0 && (total.abs() - std::f64::consts::TAU).abs() < 1e-3
}

/// Checks a program's draw list. Refused: more bytes, commands or vertices than the limits, a
/// number that is not finite or is out of range, a negative size, a polygon that is not convex, a
/// font that is not there, a picture or font file that is not a file of the mod's own folder, a
/// game picture there is not, odd text, clips that do not nest, two `Meta`. Whether a file is
/// there and reads, and whether a made picture is held, is for the game to say when it takes the
/// list (`programs::pictures`).
pub fn decode_draw_list(bytes: &[u8], context: &DrawContext) -> Result<DrawList, Refusal> {
    let block = open_block(bytes, MAX_HUD_OUTPUT_BYTES, tag::DRAW_TAGS)?;
    if block.len() > MAX_DRAW_COMMANDS {
        return Err(Refusal::new(format!(
            "has {} commands, more than the {MAX_DRAW_COMMANDS} allowed",
            block.len()
        )));
    }
    let mut list = DrawList {
        commands: Vec::with_capacity(block.len()),
        vertices: 0,
        valid: Valid::Every,
        rate_divisor: 1,
    };
    let (mut open, mut meta) = (Vec::with_capacity(MAX_CLIP_DEPTH), false);
    for record in block.records() {
        let command = read_record(record.tag, record.data, 1, |f| DrawCmd::read(record.tag, f))?;
        let cost = check_command(&command, context, &mut open)?;
        if let DrawCmd::Meta {
            valid,
            rate_divisor,
        } = &command
        {
            if meta {
                return Err(Refusal::new("has two Meta commands"));
            }
            meta = true;
            check_meta(valid, *rate_divisor, context.inputs)?;
            list.valid = *valid;
            list.rate_divisor = *rate_divisor;
        }
        list.vertices = list.vertices.saturating_add(cost);
        if list.vertices > MAX_VERTICES_PER_VIEW {
            return Err(Refusal::new(format!(
                "costs more than the {MAX_VERTICES_PER_VIEW} vertices allowed"
            )));
        }
        list.commands.push(command);
    }
    if !open.is_empty() {
        return Err(Refusal::new("ends inside a clip"));
    }
    Ok(list)
}

fn check_meta(valid: &Valid, rate_divisor: u8, inputs: HudInputs) -> Result<(), Refusal> {
    match valid {
        Valid::UntilChange(waited) if waited.is_empty() => {
            return Err(Refusal::new(
                "is valid until a change of no input (it would never be drawn again)",
            ));
        }
        Valid::UntilChange(waited) if !waited.without(inputs).is_empty() => {
            let missing: Vec<&str> = waited
                .without(inputs)
                .iter()
                .map(rc2k_program::hud::HudInput::name)
                .collect();
            return Err(Refusal::new(format!(
                "is valid until a change of {}, which its piece did not ask for (it would never be drawn again)",
                missing.join(", ")
            )));
        }
        Valid::Frames(n) if *n == 0 || *n > MAX_VALID_FRAMES => {
            return Err(Refusal::new(format!(
                "is valid for {n} frames, not 1 to {MAX_VALID_FRAMES}"
            )));
        }
        _ => {}
    }
    if rate_divisor == 0 || rate_divisor > MAX_RATE_DIVISOR {
        return Err(Refusal::new(format!(
            "asks for a rate divisor of {rate_divisor}, not 1 to {MAX_RATE_DIVISOR}"
        )));
    }
    Ok(())
}

/// The endings of a picture file and of a font file a drawing may name.
pub const PICTURE_ENDINGS: &[&str] = &[".png"];
pub const FONT_ENDINGS: &[&str] = &[".ttf", ".otf"];
/// The ending of a speech's file (a series' or a picture screen's).
pub const SPEECH_ENDINGS: &[&str] = &[".wav"];

/// Whether `file` is a file of the mod's own folder (`programs/`) under a path the overlay
/// takes, with one of `endings`.
pub fn is_own_file(file: &str, endings: &[&str]) -> bool {
    file.starts_with(crate::programs::reads::OWN_FOLDER)
        && endings.iter().any(|ending| file.ends_with(ending))
        && crate::mods::overlay::checked_key(file).is_ok_and(|key| key == file)
}

/// Checks the path of a file of the mod's own a drawing names. `what` says what it is.
fn check_own_file(what: &str, file: &str, endings: &[&str]) -> Result<(), Refusal> {
    if is_own_file(file, endings) {
        return Ok(());
    }
    Err(Refusal::new(format!(
        "draws {what} \"{}\", which is not a {} file of its programs/ folder (a path of lower-case letters, digits and _ - . with / between folders)",
        crate::mods::clip(file),
        endings.join(" or ")
    )))
}

/// The shape of a clip a list has open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenClip {
    Rect,
    Circle,
}

/// Opens a clip of `shape`, if the list has room for one more.
fn open_clip(open: &mut Vec<OpenClip>, shape: OpenClip) -> Result<(), Refusal> {
    if open.len() == MAX_CLIP_DEPTH {
        return Err(Refusal::new(format!(
            "nests clips deeper than {MAX_CLIP_DEPTH}"
        )));
    }
    open.push(shape);
    Ok(())
}

/// Checks one command and returns what it costs in vertices. `open` is the clips the list has
/// open, the outermost first.
fn check_command(
    command: &DrawCmd,
    context: &DrawContext,
    open: &mut Vec<OpenClip>,
) -> Result<u32, Refusal> {
    Ok(match command {
        DrawCmd::Anchor(_) | DrawCmd::Blend(_) | DrawCmd::Meta { .. } => 0,
        DrawCmd::Rect { rect: r, .. } => {
            rect(r)?;
            4
        }
        DrawCmd::Line {
            from, to, width, ..
        } => {
            point(from)?;
            point(to)?;
            size("line width", *width)?;
            4
        }
        DrawCmd::Poly { points, .. } => {
            if !(MIN_POLY_POINTS..=MAX_POLY_POINTS).contains(&points.len()) {
                return Err(Refusal::new(format!(
                    "has a polygon of {} points, not {MIN_POLY_POINTS} to {MAX_POLY_POINTS}",
                    points.len()
                )));
            }
            for p in points {
                point(p)?;
            }
            if !is_convex(points) {
                return Err(Refusal::new("has a polygon that is not convex"));
            }
            points.len() as u32
        }
        DrawCmd::Arc {
            centre,
            r0,
            r1,
            a0,
            a1,
            ..
        } => {
            point(centre)?;
            size("inner radius", *r0)?;
            size("outer radius", *r1)?;
            if r0 > r1 {
                return Err(Refusal::new(
                    "has an arc whose inner radius is past its outer",
                ));
            }
            coordinate("angle", *a0)?;
            coordinate("angle", *a1)?;
            arc_vertices(*a0, *a1).ok_or_else(|| Refusal::new("has an arc of no size"))?
        }
        DrawCmd::Text {
            font,
            text,
            at,
            size: height,
            ..
        } => {
            check_text("drawn text", text, MAX_DRAW_TEXT_CHARS, false, false)?;
            match font {
                Font::Game(number) => {
                    // The game's fonts are drawn by the game's own text code, which cuts to
                    // rectangles only.
                    if open.contains(&OpenClip::Circle) {
                        return Err(Refusal::new(
                            "draws text in one of the game's fonts inside a round clip (only a font file of the mod is cut to a circle)",
                        ));
                    }
                    if *number >= context.fonts {
                        return Err(Refusal::new(format!(
                            "draws in font {number}, of the {} there are",
                            context.fonts
                        )));
                    }
                    if let Some(c) = first_unsupported(text) {
                        return Err(Refusal::new(format!(
                            "draws the character U+{:04X}, which the game's fonts have not (ASCII and Latin-1 letters, digits, punctuation and spaces, in a Polish game the Polish letters too, each accented letter as one character)",
                            u32::from(c)
                        )));
                    }
                }
                Font::File(file) => check_own_file("a font", file, FONT_ENDINGS)?,
            }
            point(at)?;
            if !(MIN_TEXT_SIZE..=MAX_TEXT_SIZE).contains(height) {
                return Err(Refusal::new(format!(
                    "draws text {height} units high, not {MIN_TEXT_SIZE} to {MAX_TEXT_SIZE}"
                )));
            }
            4 * text.chars().count() as u32
        }
        DrawCmd::Picture {
            picture,
            rect: r,
            part,
            turn,
            pivot,
            ..
        } => {
            match picture {
                PictureRef::File(file) => check_own_file("a picture", file, PICTURE_ENDINGS)?,
                PictureRef::Game(game) if !game.is_valid() => {
                    return Err(Refusal::new(format!(
                        "draws the game's picture {game:?}, which the game has none of"
                    )));
                }
                PictureRef::Game(_) | PictureRef::Made(_) => {}
            }
            rect(r)?;
            if let Some(part) = part {
                rect(part)?;
            }
            coordinate("turn", *turn)?;
            point(pivot)?;
            4
        }
        DrawCmd::Clip(r) => {
            rect(r)?;
            open_clip(open, OpenClip::Rect)?;
            0
        }
        DrawCmd::ClipCircle { centre, radius } => {
            point(centre)?;
            size("radius", *radius)?;
            open_clip(open, OpenClip::Circle)?;
            0
        }
        DrawCmd::EndClip => {
            open.pop()
                .ok_or_else(|| Refusal::new("ends a clip it did not begin"))?;
            0
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::block::BlockWriter;
    use rc2k_program::draw::{Anchor, Blend, HAnchor, TextAlign, VAnchor, write_draw_list};
    use rc2k_program::hud::HudInput;
    use rc2k_program::picture::{GamePicture, PictureId};

    const CONTEXT: DrawContext = DrawContext {
        fonts: 3,
        inputs: HudInputs::ALL,
    };

    fn bytes(commands: &[DrawCmd]) -> Vec<u8> {
        let mut block = BlockWriter::new();
        write_draw_list(commands, &mut block).unwrap();
        block.finish()
    }

    fn rect_cmd(w: f32) -> DrawCmd {
        DrawCmd::Rect {
            rect: RectF {
                x: 0.0,
                y: 0.0,
                w,
                h: 5.0,
            },
            color: [1; 4],
        }
    }

    fn p(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    fn poly(points: Vec<Point>) -> DrawCmd {
        DrawCmd::Poly {
            points,
            color: [0; 4],
        }
    }

    fn refused(commands: &[DrawCmd]) -> bool {
        decode_draw_list(&bytes(commands), &CONTEXT).is_err()
    }

    #[test]
    fn a_good_list_is_costed_from_its_commands() {
        let commands = vec![
            DrawCmd::Anchor(Anchor {
                h: HAnchor::Left,
                v: VAnchor::Bottom,
            }),
            DrawCmd::Blend(Blend::Add),
            rect_cmd(10.0),
            DrawCmd::Clip(RectF {
                x: 0.0,
                y: 0.0,
                w: 5.0,
                h: 5.0,
            }),
            poly(vec![p(0.0, 0.0), p(4.0, 0.0), p(4.0, 4.0), p(0.0, 4.0)]),
            DrawCmd::EndClip,
            DrawCmd::Text {
                font: Font::Game(2),
                text: "Hi!".into(),
                at: p(1.0, 1.0),
                size: 20.0,
                align: TextAlign::Left,
                color: [9; 4],
            },
            DrawCmd::Meta {
                valid: Valid::UntilChange(HudInputs::of(&[HudInput::Damage])),
                rate_divisor: 2,
            },
        ];
        let list = decode_draw_list(&bytes(&commands), &CONTEXT).unwrap();
        assert_eq!(list.commands, commands);
        assert_eq!(list.vertices, 4 + 4 + 12);
        assert_eq!(
            list.valid,
            Valid::UntilChange(HudInputs::of(&[HudInput::Damage]))
        );
        assert_eq!(list.rate_divisor, 2);
        let empty = decode_draw_list(&bytes(&[]), &CONTEXT).unwrap();
        assert_eq!(
            (empty.vertices, empty.valid, empty.rate_divisor),
            (0, Valid::Every, 1)
        );
    }

    #[test]
    fn numbers_must_be_finite_and_in_range() {
        for w in [f32::NAN, f32::INFINITY, -1.0, 70000.0, f32::NEG_INFINITY] {
            assert!(refused(&[rect_cmd(w)]), "{w}");
        }
        assert!(!refused(&[rect_cmd(65536.0)]));
        assert!(refused(&[DrawCmd::Line {
            from: p(f32::NAN, 0.0),
            to: p(0.0, 0.0),
            width: 1.0,
            color: [0; 4]
        }]));
        assert!(refused(&[DrawCmd::Arc {
            centre: p(0.0, 0.0),
            r0: 9.0,
            r1: 3.0,
            a0: 0.0,
            a1: 1.0,
            color: [0; 4]
        }]));
        assert!(refused(&[DrawCmd::Arc {
            centre: p(0.0, 0.0),
            r0: 1.0,
            r1: 3.0,
            a0: f32::NAN,
            a1: 1.0,
            color: [0; 4]
        }]));
    }

    #[test]
    fn polygons_must_be_convex_and_in_bounds() {
        assert!(!refused(&[poly(vec![
            p(0.0, 0.0),
            p(4.0, 0.0),
            p(0.0, 4.0)
        ])]));
        assert!(
            !refused(&[poly(vec![
                p(0.0, 0.0),
                p(0.0, 4.0),
                p(4.0, 4.0),
                p(4.0, 0.0)
            ])]),
            "either way round"
        );
        assert!(
            refused(&[poly(vec![p(0.0, 0.0), p(4.0, 0.0)])]),
            "two points"
        );
        assert!(
            refused(&[poly(vec![
                p(0.0, 0.0),
                p(4.0, 0.0),
                p(4.0, 0.0),
                p(0.0, 4.0)
            ])]),
            "repeated point"
        );
        assert!(
            refused(&[poly(vec![p(0.0, 0.0), p(1.0, 1.0), p(2.0, 2.0)])]),
            "a line"
        );
        assert!(
            refused(&[poly(vec![
                p(0.0, 0.0),
                p(4.0, 0.0),
                p(1.0, 1.0),
                p(0.0, 4.0)
            ])]),
            "concave"
        );
        assert!(
            refused(&[poly(vec![
                p(0.0, 0.0),
                p(4.0, 4.0),
                p(0.0, 4.0),
                p(4.0, 0.0)
            ])]),
            "bow tie"
        );
        // A pentagram turns the same way at every point but winds twice.
        let star: Vec<Point> = [0, 2, 4, 1, 3]
            .iter()
            .map(|k| {
                let a = *k as f32 * std::f32::consts::TAU / 5.0;
                p(portable::cosf(a) * 50.0, portable::sinf(a) * 50.0)
            })
            .collect();
        assert!(refused(&[poly(star)]));
        assert!(refused(&[poly(
            (0..=MAX_POLY_POINTS)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 17.0;
                    p(portable::cosf(a) * 50.0, portable::sinf(a) * 50.0)
                })
                .collect()
        )]));
        assert!(refused(&[poly(vec![
            p(0.0, 0.0),
            p(70000.0, 0.0),
            p(0.0, 4.0)
        ])]));
    }

    #[test]
    fn fonts_and_text_must_exist_and_be_plain() {
        let text = |font: u8, t: &str| DrawCmd::Text {
            font: Font::Game(font),
            text: t.into(),
            at: p(0.0, 0.0),
            size: 20.0,
            align: TextAlign::Right,
            color: [0; 4],
        };
        assert!(!refused(&[text(2, "ok")]));
        assert!(refused(&[text(3, "ok")]));
        assert!(refused(&[text(0, "")]));
        assert!(refused(&[text(0, "a\u{202E}")]));
        assert!(!refused(&[text(
            0,
            "caf\u{e9} \u{fc}\u{f1}\u{e7}\u{e3} \u{df}"
        )]));
        assert!(refused(&[text(0, "\u{20ac}")]));
        assert!(refused(&[text(0, "e\u{301}")]));
        assert!(!refused(&[text(0, "ENGINE 100% (ok)")]));
        let sized = |size| DrawCmd::Text {
            font: Font::Game(0),
            text: "ok".into(),
            at: p(0.0, 0.0),
            size,
            align: TextAlign::Left,
            color: [0; 4],
        };
        assert!(!refused(&[sized(MIN_TEXT_SIZE), sized(MAX_TEXT_SIZE)]));
        assert!(refused(&[sized(MIN_TEXT_SIZE - 1.0)]));
        assert!(refused(&[sized(MAX_TEXT_SIZE + 1.0)]));
        assert!(refused(&[sized(f32::NAN)]));
        assert!(refused(&[text(0, "a\nb")]));
        assert!(refused(&[text(0, &"x".repeat(MAX_DRAW_TEXT_CHARS + 1))]));
    }

    #[test]
    fn a_font_file_is_a_file_of_the_mods_own_folder_and_takes_any_character() {
        let text = |file: &str, t: &str| DrawCmd::Text {
            font: Font::File(file.into()),
            text: t.into(),
            at: p(0.0, 0.0),
            size: 20.0,
            align: TextAlign::Left,
            color: [255; 4],
        };
        assert!(!refused(&[text("programs/digits.ttf", "8000")]));
        assert!(!refused(&[text(
            "programs/fonts/a-b_c.otf",
            "\u{20ac} \u{4e2d}"
        )]));
        for file in [
            "digits.ttf",
            "programs/digits.png",
            "programs/../digits.ttf",
            "files/g/digits.ttf",
            "Programs/digits.ttf",
            "programs/Digits.ttf",
            "",
        ] {
            assert!(refused(&[text(file, "ok")]), "{file}");
        }
        // The text's own rules hold in any font.
        assert!(refused(&[text("programs/digits.ttf", "")]));
        assert!(refused(&[text("programs/digits.ttf", "a\nb")]));
    }

    #[test]
    fn a_picture_is_a_file_of_the_mod_a_game_picture_or_a_made_one() {
        let picture = |picture: PictureRef| DrawCmd::Picture {
            picture,
            rect: RectF {
                x: 0.0,
                y: 0.0,
                w: 64.0,
                h: 64.0,
            },
            part: None,
            turn: 0.0,
            pivot: p(0.0, 0.0),
            color: [255; 4],
        };
        let good = [
            picture(PictureRef::File("programs/dial.png".into())),
            picture(PictureRef::Game(GamePicture::Gear(-1))),
            picture(PictureRef::Made(PictureId::from_number(3))),
        ];
        let list = decode_draw_list(&bytes(&good), &CONTEXT).unwrap();
        assert_eq!(list.vertices, 12);
        for file in ["dial.png", "programs/dial.jpg", "programs/../dial.png", ""] {
            assert!(refused(&[picture(PictureRef::File(file.into()))]), "{file}");
        }
        for game in [
            GamePicture::Gear(8),
            GamePicture::Digit(10),
            GamePicture::PaceNote(16),
        ] {
            assert!(refused(&[picture(PictureRef::Game(game))]), "{game:?}");
        }
        let odd = |change: fn(&mut DrawCmd)| {
            let mut command = picture(PictureRef::Game(GamePicture::RevDial));
            change(&mut command);
            refused(&[command])
        };
        assert!(odd(|c| {
            if let DrawCmd::Picture { turn, .. } = c {
                *turn = f32::NAN;
            }
        }));
        assert!(odd(|c| {
            if let DrawCmd::Picture { rect, .. } = c {
                rect.w = -1.0;
            }
        }));
        assert!(odd(|c| {
            if let DrawCmd::Picture { part, .. } = c {
                *part = Some(RectF {
                    x: 0.0,
                    y: 0.0,
                    w: f32::INFINITY,
                    h: 1.0,
                });
            }
        }));
        assert!(odd(|c| {
            if let DrawCmd::Picture { pivot, .. } = c {
                pivot.x = 1e9;
            }
        }));
    }

    #[test]
    fn clips_must_nest_and_balance() {
        let clip = DrawCmd::Clip(RectF {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        });
        assert!(refused(&[DrawCmd::EndClip]));
        assert!(refused(std::slice::from_ref(&clip)));
        let deep = vec![clip.clone(); MAX_CLIP_DEPTH];
        let mut ok = deep.clone();
        ok.extend(vec![DrawCmd::EndClip; MAX_CLIP_DEPTH]);
        assert!(!refused(&ok));
        let mut too_deep = deep;
        too_deep.push(clip);
        too_deep.extend(vec![DrawCmd::EndClip; MAX_CLIP_DEPTH + 1]);
        assert!(refused(&too_deep));
    }

    #[test]
    fn a_round_clip_nests_as_a_clip_and_takes_no_text_in_the_games_fonts() {
        let round = DrawCmd::ClipCircle {
            centre: p(10.0, 10.0),
            radius: 5.0,
        };
        let square = DrawCmd::Clip(RectF {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        });
        let text = |font: Font| DrawCmd::Text {
            font,
            text: "x".into(),
            at: p(0.0, 0.0),
            size: 20.0,
            align: TextAlign::Left,
            color: [255; 4],
        };
        let own = || Font::File("programs/digits.ttf".into());
        // It opens and closes as a clip does, and counts towards the same depth.
        assert!(!refused(&[round.clone(), rect_cmd(1.0), DrawCmd::EndClip]));
        assert!(refused(std::slice::from_ref(&round)));
        let mut too_deep = vec![round.clone(); MAX_CLIP_DEPTH + 1];
        too_deep.extend(vec![DrawCmd::EndClip; MAX_CLIP_DEPTH + 1]);
        assert!(refused(&too_deep));
        // A radius is a size: not negative, not past the coordinates' range.
        for radius in [-1.0, f32::NAN, 1e9] {
            let odd = DrawCmd::ClipCircle {
                centre: p(0.0, 0.0),
                radius,
            };
            assert!(refused(&[odd, DrawCmd::EndClip]), "{radius}");
        }
        // The mod's own font is cut to the circle; the game's fonts are not, so they are refused
        // anywhere inside one, and taken again once it is closed.
        assert!(!refused(&[round.clone(), text(own()), DrawCmd::EndClip]));
        assert!(refused(&[
            round.clone(),
            text(Font::Game(0)),
            DrawCmd::EndClip
        ]));
        assert!(refused(&[
            round.clone(),
            square.clone(),
            text(Font::Game(0)),
            DrawCmd::EndClip,
            DrawCmd::EndClip,
        ]));
        assert!(!refused(&[
            round,
            DrawCmd::EndClip,
            square,
            text(Font::Game(0)),
            DrawCmd::EndClip,
        ]));
    }

    #[test]
    fn the_budgets_hold() {
        let rects = |n| vec![rect_cmd(1.0); n];
        assert!(!refused(&rects(MAX_VERTICES_PER_VIEW as usize / 4)));
        assert!(refused(&rects(MAX_VERTICES_PER_VIEW as usize / 4 + 1)));
        assert!(refused(&vec![DrawCmd::EndClip; MAX_DRAW_COMMANDS + 1]));
        let text = DrawCmd::Text {
            font: Font::Game(0),
            text: "x".repeat(MAX_DRAW_TEXT_CHARS),
            at: p(0.0, 0.0),
            size: 20.0,
            align: TextAlign::Left,
            color: [0; 4],
        };
        assert!(!refused(&vec![text.clone(); 2]), "512 vertices of text");
        assert!(refused(&vec![text; 3]));
        assert!(decode_draw_list(&vec![0; MAX_HUD_OUTPUT_BYTES + 1], &CONTEXT).is_err());
        let arc = |a1| DrawCmd::Arc {
            centre: p(0.0, 0.0),
            r0: 1.0,
            r1: 2.0,
            a0: 0.0,
            a1,
            color: [0; 4],
        };
        assert!(!refused(&[arc(6.0)]));
        assert!(refused(&vec![arc(6.0); 6]));
    }

    #[test]
    fn meta_is_one_and_in_bounds() {
        let meta = |valid, rate_divisor| DrawCmd::Meta {
            valid,
            rate_divisor,
        };
        assert!(!refused(&[meta(Valid::Static, 1)]));
        assert!(!refused(&[meta(
            Valid::Frames(MAX_VALID_FRAMES),
            MAX_RATE_DIVISOR
        )]));
        assert!(refused(&[meta(Valid::Static, 1), meta(Valid::Every, 1)]));
        assert!(refused(&[meta(Valid::Every, 0)]));
        assert!(refused(&[meta(Valid::Every, MAX_RATE_DIVISOR + 1)]));
        assert!(refused(&[meta(Valid::Frames(0), 1)]));
        assert!(refused(&[meta(Valid::Frames(MAX_VALID_FRAMES + 1), 1)]));
        assert!(refused(&[meta(Valid::UntilChange(HudInputs::NONE), 1)]));
        assert!(!refused(&[meta(Valid::UntilChange(HudInputs::ALL), 1)]));
    }

    #[test]
    fn other_events_tags_and_trailing_bytes_are_refused() {
        let mut block = BlockWriter::new();
        block.record(tag::OUT_ACTION, &[1, 0, 0]).unwrap();
        assert!(decode_draw_list(&block.finish(), &CONTEXT).is_err());
        let mut block = BlockWriter::new();
        block.record(tag::OUT_DRAW_END_CLIP, &[1, 0, 9]).unwrap();
        assert!(decode_draw_list(&block.finish(), &CONTEXT).is_err());
    }

    #[test]
    fn a_drawing_may_wait_only_for_a_change_of_an_input_its_piece_asked_for() {
        use HudInput::{Damage, Speed, Times};
        let asked = DrawContext {
            fonts: 3,
            inputs: HudInputs::of(&[Speed, Damage]),
        };
        let waits = |inputs: &[HudInput]| {
            let mask = HudInputs::of(inputs);
            decode_draw_list(
                &bytes(&[DrawCmd::Meta {
                    valid: Valid::UntilChange(mask),
                    rate_divisor: 1,
                }]),
                &asked,
            )
        };
        assert!(waits(&[Speed]).is_ok());
        assert!(waits(&[Speed, Damage]).is_ok());
        let why = waits(&[Speed, Times]).unwrap_err();
        assert!(why.0.contains("did not ask for"), "{why}");
        assert!(why.0.contains("change of times,"), "{why}");
    }
}
