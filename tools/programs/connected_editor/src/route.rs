//! The rolling progress bar of a rally of joined stages, as a HUD piece that replaces the game's
//! progress bar, and the debug window's section for it. It is made of what any course gives a HUD
//! call (`rc2k_program::course`): the course's timed places (start, split and finish lines, with
//! how far along each lies) and each car's way along it. It knows nothing of the road builder.
//!
//! The main bar is a window of 21.6 km of the course with the car a third of the way in, drawn
//! as the game draws its stage bar (frame, parts with their borders, colours by how the car did
//! at the place that ends each, a line between parts); a stage's start is marked by two white lines
//! and its finish by a chequer, a road (a finish line to the next start line) is striped. A thin bar
//! under the strip shows the whole course. A call costs at most `MAX_RECTS` rectangles of the
//! view's 512 vertices: what does not fit is left out, stripes first.
//!
//! Units: the game's HUD places (600 high, 800 across at 4:3), the strip anchored at the top and
//! centre. The bar's parts lie where the game's own bar puts them (`HudBar`: its left and right
//! ends in the view, which a wide view stretches), the end caps outside with the clocks.

use rc2k_program::block::BlockWriter;
use rc2k_program::course::{CarCourse, CourseIn, CoursePlace, ROLE_FINISH, ROLE_START};
use rc2k_program::debug::{DebugButton, DebugMark, DebugSection};
use rc2k_program::draw::{
    Anchor, DrawCmd, HAnchor, Point, RectF, Rgba, VAnchor, Valid, write_draw_list,
};
use rc2k_program::guest::Failure;
use rc2k_program::hud::{HudFrameIn, INPUT_COURSE};

/// Where the bar's parts lie across the strip: its left edge in units from the view's centre (the
/// anchor) and its width.
#[derive(Clone, Copy)]
struct Span {
    left: f32,
    width: f32,
}

impl Span {
    /// The game's bar of the view.
    fn of(input: &HudFrameIn) -> Span {
        Span {
            left: input.bar.left - input.view.width / 2.0,
            width: input.bar.right - input.bar.left,
        }
    }

    fn right(&self) -> f32 {
        self.left + self.width
    }

    /// A place across the bar: `metres` of `span`, rounded.
    fn pixel(&self, metres: f64, span: f64) -> f32 {
        if span <= 0.0 {
            return 0.0;
        }
        let width = f64::from(self.width);
        (width * metres / span).round().clamp(0.0, width) as f32
    }
}

/// The metres of course the main bar shows (about the length of an average stage of Wales).
const WINDOW_METRES: f64 = 21_600.0;
/// How far into the window the car is: a third.
const CAR_SHARE: f64 = 1.0 / 3.0;
/// The strip's frame colour and the stage colours the game's bar has (red, green, blue).
const FRAME: Rgba = [33, 36, 99, 255];
const BLACK: Rgba = [0, 0, 0, 255];
const WHITE: Rgba = [255, 255, 255, 255];
const FASTER: [u8; 3] = [225, 38, 38];
const SLOWER: [u8; 3] = [50, 161, 38];
const AHEAD: [u8; 3] = [34, 126, 220];
const ROAD_AHEAD: [u8; 3] = [90, 104, 140];
const ROAD_PASSED: [u8; 3] = [74, 138, 102];
const STRIPE: Rgba = [28, 42, 72, 120];
/// The alphas: borders and frames, the colours inside.
const SOLID: u8 = 0xE0;
const SEE_THROUGH: u8 = 0x78;
/// The rows of the main band (its top border row and its height), and where the strip ends.
const BAND_TOP: f32 = 3.0;
const BAND_HEIGHT: f32 = 25.0;
const STRIP_BOTTOM: f32 = 32.0;
/// The thin bar's tab: its height, where its bar's top border lies in it and its bar's height.
const TAB_HEIGHT: f32 = 10.0;
const THIN_TOP: f32 = 2.0;
const THIN_HEIGHT: f32 = 4.0;
/// The most rectangles a call draws (4 vertices each, 512 a view).
const MAX_RECTS: usize = 124;
/// The stripes' spacing on a road, in places.
const STRIPE_EVERY: f32 = 14.0;

fn alpha(c: [u8; 3], a: u8) -> Rgba {
    [c[0], c[1], c[2], a]
}

/// One place the bars know.
#[derive(Clone, Copy)]
struct Place {
    at: f64,
    role: u8,
}

struct Route {
    places: Vec<Place>,
}

impl Route {
    fn of(course: &CourseIn) -> Option<Route> {
        let places: Vec<Place> = course
            .places
            .iter()
            .map(|p: &CoursePlace| Place {
                at: f64::from(p.metres),
                role: p.role,
            })
            .collect();
        let ordered = places.windows(2).all(|w| w[0].at <= w[1].at);
        (places.len() >= 2 && ordered).then_some(Route { places })
    }

    fn length(&self) -> f64 {
        self.places.last().map_or(0.0, |p| p.at)
    }

    /// Whether the stretch after place `i` is a road: a finish line to the next start line.
    fn road_after(&self, i: usize) -> bool {
        matches!(
            (self.places.get(i), self.places.get(i + 1)),
            (Some(a), Some(b)) if a.role == ROLE_FINISH && b.role == ROLE_START
        )
    }

    /// The window with the car's place `at` a third in, held inside the course.
    fn window(&self, at: f64) -> (f64, f64) {
        let length = self.length();
        if length <= WINDOW_METRES {
            return (0.0, length);
        }
        let lo = (at - WINDOW_METRES * CAR_SHARE).clamp(0.0, length - WINDOW_METRES);
        (lo, lo + WINDOW_METRES)
    }
}

/// The draw list being made, with the rectangles it has cost.
struct Canvas {
    cmds: Vec<DrawCmd>,
    rects: usize,
}

impl Canvas {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        if w <= 0.0 || h <= 0.0 || self.rects >= MAX_RECTS {
            return;
        }
        self.rects += 1;
        self.cmds.push(DrawCmd::Rect {
            rect: RectF { x, y, w, h },
            color,
        });
    }

    fn room(&self, rects: usize) -> bool {
        self.rects + rects <= MAX_RECTS
    }
}

/// The colour kind of the stretch ending at each place after the first, from the figures the car
/// made there: not above the one before (0x63 before the first) is the slower colour, else the
/// faster (the game's split colours).
fn kinds(figures: &[u32]) -> Vec<[u8; 3]> {
    let mut before = 0x63u32;
    figures
        .iter()
        .map(|&s| {
            let c = if (before.wrapping_sub(s) as i32) < 0 {
                FASTER
            } else {
                SLOWER
            };
            before = s;
            c
        })
        .collect()
}

/// The strip's frame, as the game's one-player strip has it: its end pieces and the black line under
/// it reach the screen's edges (`edges`, left and right from the view's centre, the anchor).
fn frame(c: &mut Canvas, bar: Span, (edge_left, edge_right): (f32, f32)) {
    let left = bar.left;
    let right = bar.right();
    c.rect(
        edge_left,
        0.0,
        left - edge_left,
        STRIP_BOTTOM,
        alpha_of(FRAME, SOLID),
    );
    c.rect(
        right,
        0.0,
        edge_right - right,
        STRIP_BOTTOM,
        alpha_of(FRAME, SOLID),
    );
    c.rect(left, 0.0, right - left, BAND_TOP, alpha_of(FRAME, SOLID));
    c.rect(left, 0x1D as f32, right - left, 3.0, alpha_of(FRAME, SOLID));
    c.rect(
        edge_left,
        STRIP_BOTTOM - 1.0,
        edge_right - edge_left,
        1.0,
        BLACK,
    );
}

/// The screen's left and right edges in units from the view's centre (where the list's anchor
/// puts its zero): never inside the view, which the bar's frame spans.
fn screen_edges(input: &HudFrameIn) -> (f32, f32) {
    let (screen, view) = (&input.screen, &input.view);
    let middle = view.width / 2.0;
    (
        (screen.left - middle).min(-middle),
        (screen.left + screen.width - middle).max(middle),
    )
}

fn alpha_of(c: Rgba, a: u8) -> Rgba {
    [c[0], c[1], c[2], a]
}

/// A start line's two white lines or a finish line's chequer at place `x`, in a row.
fn line_mark(c: &mut Canvas, role: u8, x: f32, top: f32, height: f32) {
    if role == ROLE_START {
        c.rect(x - 1.0, top, 1.0, height + 1.0, WHITE);
        c.rect(x + 1.0, top, 1.0, height + 1.0, WHITE);
    } else if role == ROLE_FINISH {
        c.rect(x - 1.0, top, 3.0, height + 1.0, WHITE);
        c.rect(x, top, 1.0, height + 1.0, BLACK);
    }
}

/// The main bar's quads for the window `lo`..`hi`, the car `car` metres along, `kinds[i]` the colour
/// of the stretch that ends at place `i + 1`. Returns the car's place across the bar.
fn main_band(
    c: &mut Canvas,
    bar: Span,
    route: &Route,
    (lo, hi): (f64, f64),
    car: f64,
    kinds: &[[u8; 3]],
    stripes: bool,
) -> f32 {
    let span = hi - lo;
    let (top, height) = (BAND_TOP, BAND_HEIGHT);
    // The border above and below the whole bar.
    c.rect(bar.left, top, bar.width + 1.0, 1.0, BLACK);
    c.rect(bar.left, top + height, bar.width + 1.0, 1.0, BLACK);
    let places = &route.places;
    for (i, pair) in places.windows(2).enumerate() {
        let (from, to) = (pair[0].at.max(lo), pair[1].at.min(hi));
        if to <= from {
            continue;
        }
        let (a, b) = (bar.pixel(from - lo, span), bar.pixel(to - lo, span));
        let road = route.road_after(i);
        let driven = kinds.get(i).copied();
        let fill = if road {
            alpha(
                if driven.is_some() {
                    ROAD_PASSED
                } else {
                    ROAD_AHEAD
                },
                SEE_THROUGH,
            )
        } else {
            alpha(driven.unwrap_or(AHEAD), SEE_THROUGH)
        };
        c.rect(bar.left + a, top + 1.0, b - a, height - 1.0, fill);
        if road && stripes {
            let mut x = a + 3.0;
            while x < b - 2.0 && c.room(2) {
                c.rect(bar.left + x, top + 1.0, 1.0, height - 1.0, STRIPE);
                x += STRIPE_EVERY;
            }
        }
        // A line between parts (a black line with the frame's colour either side).
        if pair[1].at < hi && c.room(2) {
            c.rect(bar.left + b - 1.0, top, 3.0, height + 1.0, BLACK);
            c.rect(bar.left + b, top, 1.0, height + 1.0, alpha_of(FRAME, SOLID));
        }
    }
    for p in places {
        if p.at > lo && p.at < hi && c.room(3) {
            line_mark(
                c,
                p.role,
                bar.left + bar.pixel(p.at - lo, span),
                top,
                height,
            );
        }
    }
    bar.pixel((car - lo).clamp(0.0, span), span)
}

/// The thin bar under the strip: the whole course, a part for each stage and each road, driven
/// ones coloured, the window's two ends and the car's mark.
fn thin_bar(c: &mut Canvas, bar: Span, route: &Route, window: (f64, f64), car: f64) {
    // The tab reaches four places past the bar's parts either side.
    let (left, right) = (bar.left - 4.0, bar.right() + 4.0);
    let bottom = STRIP_BOTTOM;
    let bar_top = bottom + THIN_TOP;
    let bar_end = bar_top + THIN_HEIGHT + 1.0;
    let frame = alpha_of(FRAME, SOLID);
    c.rect(left, bottom, right - left, THIN_TOP, frame);
    c.rect(left, bar_top, 4.0, bar_end - bar_top, frame);
    c.rect(
        bar.right() + 1.0,
        bar_top,
        right - (bar.right() + 1.0),
        bar_end - bar_top,
        frame,
    );
    c.rect(
        left,
        bar_end,
        right - left,
        bottom + TAB_HEIGHT - 1.0 - bar_end,
        frame,
    );
    c.rect(left, bottom + TAB_HEIGHT - 1.0, right - left, 1.0, BLACK);
    let span = route.length();
    let mut from = route.places.first().map_or(0.0, |p| p.at);
    let mut bounds: Vec<(f64, f64, bool)> = Vec::new();
    for (i, p) in route.places.iter().enumerate() {
        if p.role == ROLE_FINISH {
            bounds.push((from, p.at, false));
            from = p.at;
        } else if p.role == ROLE_START && i > 0 && route.places[i - 1].role == ROLE_FINISH {
            bounds.push((from, p.at, true));
            from = p.at;
        }
    }
    if from < span {
        bounds.push((from, span, false));
    }
    let x0 = bar.left;
    c.rect(x0, bar_top, bar.width + 1.0, 1.0, BLACK);
    c.rect(x0, bar_top + THIN_HEIGHT, bar.width + 1.0, 1.0, BLACK);
    for &(a, b, road) in &bounds {
        let (pa, pb) = (bar.pixel(a, span), bar.pixel(b, span));
        let reached = car >= b;
        let color = match (road, reached) {
            (true, true) => ROAD_PASSED,
            (true, false) => ROAD_AHEAD,
            (false, true) => SLOWER,
            (false, false) => AHEAD,
        };
        c.rect(
            x0 + pa,
            bar_top + 1.0,
            pb - pa,
            THIN_HEIGHT - 1.0,
            alpha(color, SEE_THROUGH),
        );
        // The part's edge, so neighbours of one colour are told apart.
        c.rect(x0 + pb, bar_top, 1.0, THIN_HEIGHT + 1.0, BLACK);
    }
    for metres in [window.0, window.1] {
        c.rect(
            x0 + bar.pixel(metres, span),
            bar_top - 1.0,
            1.0,
            THIN_HEIGHT + 3.0,
            WHITE,
        );
    }
    let at = x0 + bar.pixel(car.clamp(0.0, span), span);
    c.rect(at - 2.0, bar_top - 2.0, 5.0, THIN_HEIGHT + 4.0, BLACK);
    c.rect(at - 1.0, bar_top - 1.0, 3.0, THIN_HEIGHT + 2.0, WHITE);
}

/// The viewed car's course, or the first car's.
fn car_of(input: &HudFrameIn) -> Option<&CarCourse> {
    input
        .course
        .cars
        .iter()
        .find(|c| c.slot == input.viewed)
        .or_else(|| input.course.cars.first())
}

/// The reply of the `hud.frame` call of the piece.
pub fn hud_piece(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let input = HudFrameIn::parse(input)
        .ok_or_else(|| Failure("the frame's input does not read".into()))?;
    let mut commands = vec![DrawCmd::Meta {
        valid: Valid::UntilChange(INPUT_COURSE),
        rate_divisor: 1,
    }];
    // A course with no places, or places that are not in order: nothing to draw.
    if let (Some(route), Some(car)) = (Route::of(&input.course), car_of(&input)) {
        let metres = f64::from(car.along);
        let bar = Span::of(&input);
        let window = route.window(metres);
        let kinds = kinds(&car.figures);
        commands.push(DrawCmd::Anchor(Anchor {
            h: HAnchor::Centre,
            v: VAnchor::Top,
        }));
        // With every detail; one that does not fit again without the road stripes, the lines
        // between parts last.
        let mut best = None;
        for stripes in [true, false] {
            let mut c = Canvas {
                cmds: Vec::new(),
                rects: 0,
            };
            frame(&mut c, bar, screen_edges(&input));
            let at = main_band(&mut c, bar, &route, window, metres, &kinds, stripes);
            thin_bar(&mut c, bar, &route, window, metres);
            let fits = c.rects < MAX_RECTS;
            best = Some((c, at));
            if fits {
                break;
            }
        }
        if let Some((c, at)) = best {
            commands.extend(c.cmds);
            // The car's marker: a triangle over the band.
            let x = bar.left + at;
            commands.push(DrawCmd::Poly {
                points: vec![
                    Point { x: x - 5.0, y: 0.0 },
                    Point { x: x + 5.0, y: 0.0 },
                    Point { x, y: 8.0 },
                ],
                color: WHITE,
            });
        }
    }
    let mut block = BlockWriter::new();
    write_draw_list(&commands, &mut block)
        .map_err(|e| Failure(format!("the draw list does not fit: {e:?}")))?;
    Ok(block.finish())
}

/// The reply of `debug.section`: a button for the start of each stage and the middle of each join
/// (a finish line and the start line after it), and a mark at each.
pub fn debug_section(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let block = rc2k_program::block::Block::parse(input)
        .map_err(|e| Failure(format!("the input does not read: {e:?}")))?;
    let course =
        CourseIn::read(&block, 0).ok_or_else(|| Failure("the course does not read".into()))?;
    let mut section = DebugSection {
        title: "Stages and joins".into(),
        ..Default::default()
    };
    for (i, place) in course.places.iter().enumerate() {
        if place.role != ROLE_START {
            continue;
        }
        section.buttons.push(DebugButton {
            label: format!("Start {}", place.stage),
            checkpoint: place.checkpoint,
        });
        section.marks.push(DebugMark {
            label: format!("Start {}", place.stage),
            checkpoint: place.checkpoint,
            color: [60, 220, 90, 255],
        });
        if let Some(before) = i.checked_sub(1).and_then(|k| course.places.get(k))
            && before.role == ROLE_FINISH
        {
            let (a, b) = (
                before.checkpoint.min(place.checkpoint),
                before.checkpoint.max(place.checkpoint),
            );
            let middle = a + (b - a) / 2;
            let label = format!("Join {}-{}", before.stage, place.stage);
            section.buttons.push(DebugButton {
                label: label.clone(),
                checkpoint: middle,
            });
            section.marks.push(DebugMark {
                label,
                checkpoint: middle,
                color: [255, 200, 40, 255],
            });
        }
    }
    section
        .block()
        .map_err(|e| Failure(format!("the section does not fit: {e:?}")))
}
