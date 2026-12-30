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
//! view's 512 vertices, and the car's mark on the thin bar is always among them (`MARK_RECTS` are
//! kept for it). What does not fit is simplified before anything is left out: the road stripes go
//! first, then the thin bar's edges between its parts, then its smallest parts are merged into
//! their neighbours (`THIN_BUDGET` rectangles at most, whatever the course), and last the band's
//! rightmost stretches are cut.
//!
//! The other players' cars are marked as the game's bar marks them: a triangle over the band in the
//! colour the game gives the player (`CarState::marker_color`; a computer's car has none and is not
//! marked), the viewed car's own over them all. The band shows a part of the course only: a car
//! outside its window has no triangle, and is found on the thin bar, where every marked car has a
//! mark. Their marks take their rectangles from the rest of the drawing (`Shares`).
//!
//! The bar is drawn again whenever a car's way along the course changes, so a call must stay well
//! within a HUD call's instructions on the longest course (the test `connected_route_bar` holds it
//! to half): what follows from the places alone is worked out once and kept (`KEPT`) until the
//! course changes, with the frame and the thin bar written once and put in as written; a call
//! looks only at the places in the window, counts first whether the stripes fit, and writes its
//! rectangles straight into the drawing's block.
//!
//! Units: the game's HUD places (600 high, 800 across at 4:3), the strip anchored at the top and
//! centre. The bar's parts lie where the game's own bar puts them (`HudBar`: its left and right
//! ends in the view, which a wide view stretches), the end caps outside with the clocks.

use core::cell::RefCell;
use rc2k_program::block::{BlockError, BlockWriter, HEADER_BYTES};
use rc2k_program::course::{CarCourse, CourseIn, CoursePlace, ROLE_FINISH, ROLE_START};
use rc2k_program::debug::{DebugButton, DebugMark, DebugSection};
use rc2k_program::draw::{
    Anchor, DrawCmd, HAnchor, Point, RECT_RECORD_BYTES, RectF, Rgba, VAnchor, Valid,
    write_draw_list, write_rect_record,
};
use rc2k_program::guest::Failure;
use rc2k_program::hud::{HudFrameIn, HudInput, HudInputs};
use rc2k_program::limits::MAX_VERTICES_PER_VIEW;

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
        round(width * metres / span).clamp(0.0, width) as f32
    }
}

/// `x` rounded to the nearest whole number, halves away from zero: what `f64::round` gives, in
/// fewer instructions than a call to the library's function.
fn round(x: f64) -> f64 {
    let whole = x.trunc();
    // The fraction is exact: a number and its whole part share their high digits.
    if (x - whole).abs() >= 0.5 {
        whole + x.signum()
    } else {
        whole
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
/// The most rectangles a call draws, and a rectangle's and a car's triangle's vertices.
const MAX_RECTS: usize = 124;
const RECT_VERTICES: usize = 4;
const TRIANGLE_VERTICES: usize = 3;
/// The rectangles of the thin bar's marks: the window's two ends and the viewed car's mark of two.
/// They are drawn last and the rest of the drawing keeps clear of them.
const MARK_RECTS: usize = 4;
/// The rectangles of the frame and the band on the longest rally (71 places, 95 km), road stripes
/// and all: the thin bar leaves them their room.
const BAND_RECTS: usize = 79;
/// The most rectangles the thin bar (its tab and parts) is made of, however many parts the course
/// has: what is beyond is shown by merging parts.
const THIN_BUDGET: usize = 40;
/// The stripes' spacing on a road, in places.
const STRIPE_EVERY: f32 = 14.0;

/// How the rectangles a call may draw are shared out, with as many other cars marked as there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shares {
    /// The most rectangles of the whole drawing: with every marked car's triangle they are within
    /// the vertices of a view.
    most: usize,
    /// Those of all but the marks: the frame, the band and the thin bar.
    body: usize,
    /// Those of the thin bar.
    thin: usize,
}

impl Shares {
    fn of(others: usize) -> Shares {
        let triangles = (others + 1) * TRIANGLE_VERTICES;
        let most = ((MAX_VERTICES_PER_VIEW as usize).saturating_sub(triangles) / RECT_VERTICES)
            .min(MAX_RECTS);
        // Another car's mark on the thin bar is one rectangle.
        let body = most.saturating_sub(MARK_RECTS + others);
        Shares {
            most,
            body,
            thin: body.saturating_sub(BAND_RECTS).min(THIN_BUDGET),
        }
    }
}

fn alpha(c: [u8; 3], a: u8) -> Rgba {
    [c[0], c[1], c[2], a]
}

/// How far along the course a place lies, in metres.
fn at(place: &CoursePlace) -> f64 {
    f64::from(place.metres)
}

/// A part of the thin bar: a stage or a road, from and to metres along the course, and where its
/// ends lie across a bar of `Route::fitted` places.
#[derive(Clone, Copy)]
struct Part {
    from: f64,
    to: f64,
    road: bool,
    left: f32,
    right: f32,
}

/// What the bars draw that follows from the course's places alone (and the bar's width).
struct Route {
    /// The places as the call was told them.
    places: Vec<CoursePlace>,
    /// The course's parts, in order.
    parts: Vec<Part>,
    /// The width of the bar the parts' ends were placed across, and the most rectangles the thin
    /// bar was shaped to.
    fitted: (f32, usize),
    /// The parts the thin bar shows across that bar: `parts`, or those merged when the bar would
    /// have more rectangles than its budget.
    drawn: Vec<Part>,
    /// Whether the thin bar has an edge after each part (only when every part fits with one).
    edges: bool,
    /// The thin bar's rectangles across that bar: its tab and `drawn`'s fills (of the parts that
    /// have a width) and edges.
    thin_rects: usize,
}

/// What a call keeps for the next: the route of the course the last call was told of, made again
/// only when the places change, and the pieces of the drawing that change seldom, written.
struct Kept {
    route: Route,
    /// The strip's frame, for the bar's left edge and width and the screen's edges it was made for.
    frame: Option<([f32; 4], Piece)>,
    /// The thin bar's tab and parts.
    thin: Option<ThinBar>,
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// Rectangles written once and put into the drawings while what they show is the same: a finished
/// block of rectangles' records alone, so that its first `n` records are its first `n` record sizes.
struct Piece {
    block: Vec<u8>,
    rects: usize,
}

impl Piece {
    /// The rectangles `draw` makes (as many as a drawing may have), written.
    fn of(draw: impl FnOnce(&mut Canvas)) -> Piece {
        let mut block = BlockWriter::new();
        // Room for as many as there may be at once: a block grown a record at a time costs a
        // call many times over what the room does.
        block.reserve(MAX_RECTS * RECT_RECORD_BYTES);
        let mut c = Canvas::new(0, Some(&mut block));
        draw(&mut c);
        let rects = c.rects;
        Piece {
            block: block.finish(),
            rects,
        }
    }

    /// The end of the first `n` records in `block`.
    fn end(n: usize) -> usize {
        HEADER_BYTES + n * RECT_RECORD_BYTES
    }

    /// Puts the first `n` of its records (all, when it has fewer) into `block`; how many it put.
    fn put(&self, n: usize, block: &mut BlockWriter) -> Result<usize, Failure> {
        let n = n.min(self.rects);
        if n > 0 {
            block
                .append_block(&self.block[..Piece::end(n)])
                .map_err(does_not_fit)?;
        }
        Ok(n)
    }
}

/// The thin bar's tab and parts, written as far as the drawings have needed them (a long course's
/// do not all fit), and put into each drawing as far as it has room. When the car passes the end of
/// a part, the part's fill is written again in its place.
struct ThinBar {
    /// The bar's left edge and width the records were written for.
    bar: (f32, f32),
    /// The parts the car had passed the end of.
    reached: usize,
    /// The records.
    piece: Piece,
    /// The parts written, each with its fill's record (`None`: it has none).
    fills: Vec<Option<usize>>,
}

impl ThinBar {
    /// The thin bar of `bar`, for the parts of `route`, with its tab written.
    fn new(bar: Span, route: &Route) -> ThinBar {
        ThinBar {
            bar: (bar.left, bar.width),
            reached: 0,
            piece: Piece::of(|c| thin_tab(c, bar)),
            fills: Vec::with_capacity(route.drawn.len()),
        }
    }

    /// Makes the records as the car is `reached` parts along, and at least `rects` of them
    /// written (all, if the bar has fewer).
    fn write(&mut self, rects: usize, bar: Span, route: &Route, reached: usize) {
        if reached != self.reached {
            let (from, to) = (reached.min(self.reached), reached.max(self.reached));
            for i in from..to.min(self.fills.len()) {
                if let (Some(record), Some(part)) = (self.fills[i], route.drawn.get(i)) {
                    let mut fill = BlockWriter::new();
                    thin_fill(&mut Canvas::new(0, Some(&mut fill)), bar, part, i < reached);
                    let fill = fill.finish();
                    self.piece.block[Piece::end(record)..Piece::end(record + 1)]
                        .copy_from_slice(&fill[HEADER_BYTES..]);
                }
            }
            self.reached = reached;
        }
        let first = self.fills.len();
        if self.piece.rects >= rects || first == route.drawn.len() {
            return;
        }
        let mut more = BlockWriter::new();
        more.reserve(MAX_RECTS * RECT_RECORD_BYTES);
        let mut c = Canvas::new(self.piece.rects, Some(&mut more));
        for (i, part) in route.drawn.iter().enumerate().skip(first) {
            if c.rects >= rects || c.full() {
                break;
            }
            let record = c.rects;
            let filled = thin_part(&mut c, bar, part, i < reached, route.edges);
            self.fills.push(filled.then_some(record));
        }
        self.piece.rects = c.rects;
        self.piece
            .block
            .extend_from_slice(&more.finish()[HEADER_BYTES..]);
    }
}

fn does_not_fit(error: BlockError) -> Failure {
    Failure(format!(
        "the drawing does not fit what the game reads: {error}"
    ))
}

/// Writes `commands` into `block`.
fn write(commands: &[DrawCmd], block: &mut BlockWriter) -> Result<(), Failure> {
    write_draw_list(commands, block).map_err(does_not_fit)
}

impl Route {
    fn of(course: &CourseIn) -> Option<Route> {
        let places = &course.places;
        let ordered = places.windows(2).all(|w| at(&w[0]) <= at(&w[1]));
        if places.len() < 2 || !ordered {
            return None;
        }
        Some(Route {
            places: places.clone(),
            parts: parts(places),
            fitted: (f32::NAN, 0),
            drawn: Vec::new(),
            edges: true,
            thin_rects: 0,
        })
    }

    /// Places the thin bar's parts across `bar`, in `budget` rectangles at most, if they are not
    /// already placed so; whether they were placed anew.
    fn fit(&mut self, bar: Span, budget: usize) -> bool {
        if self.fitted == (bar.width, budget) {
            return false;
        }
        let span = self.length();
        // A part starts where the one before it ends.
        let mut left = self
            .parts
            .first()
            .map_or(0.0, |part| bar.pixel(part.from, span));
        for part in &mut self.parts {
            part.left = left;
            part.right = bar.pixel(part.to, span);
            left = part.right;
        }
        self.fitted = (bar.width, budget);
        self.shape_thin(bar.width, budget);
        true
    }

    /// Chooses what the thin bar draws across a bar of `width`: every part with its edge when that
    /// is within the budget, else every part without edges, else the parts merged in runs of at
    /// least a share of the bar's width, so that no more than the budget's rectangles are made.
    fn shape_thin(&mut self, width: f32, budget: usize) {
        let room = budget - TAB_RECTS;
        self.edges = thin_part_rects(&self.parts, true) <= room;
        if self.edges || thin_part_rects(&self.parts, false) <= room {
            self.drawn.clone_from(&self.parts);
        } else {
            // Every run but the last is at least `least` across, so a bar of `width` has at most
            // `room - 1` of them and the last: within the room, whatever the course.
            self.drawn = merged(&self.parts, width / (room - 2) as f32);
        }
        self.thin_rects = TAB_RECTS + thin_part_rects(&self.drawn, self.edges);
    }

    /// Whether the route is the one of `places`.
    fn is_of(&self, places: &[CoursePlace]) -> bool {
        self.places == places
    }

    fn length(&self) -> f64 {
        self.places.last().map_or(0.0, at)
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

/// The thin bar's parts of the course of `places`: a stage from its start (or the course's start)
/// to its finish, a road from a finish line to the next start line, and what is left after the
/// last finish.
fn parts(places: &[CoursePlace]) -> Vec<Part> {
    let span = places.last().map_or(0.0, at);
    let mut from = places.first().map_or(0.0, at);
    // At most a part a place and the stretch after the last finish line.
    let mut parts = Vec::with_capacity(places.len() + 1);
    let mut before = None;
    for p in places {
        let road = p.role == ROLE_START && before == Some(ROLE_FINISH);
        if p.role == ROLE_FINISH || road {
            add_part(&mut parts, from, at(p), road);
            from = at(p);
        }
        before = Some(p.role);
    }
    if from < span {
        add_part(&mut parts, from, span, false);
    }
    parts
}

/// The rectangles the thin bar has for `parts`: a fill for each that has a width, and an edge for
/// each when it has edges.
fn thin_part_rects(parts: &[Part], edges: bool) -> usize {
    parts
        .iter()
        .map(|part| usize::from(part.right > part.left) + usize::from(edges))
        .sum()
}

/// `parts` with each run of them narrower than `least` places across merged into one part (the
/// last run may stay narrower). A merged part is a road when its widest part is one, so that
/// the biggest part gives the colour. With a `least` of 0 nothing is merged.
fn merged(parts: &[Part], least: f32) -> Vec<Part> {
    if least <= 0.0 {
        return parts.to_vec();
    }
    let mut out = Vec::new();
    // The run being made, and the width of the widest part in it.
    let mut run: Option<(Part, f32)> = None;
    for part in parts {
        let width = part.right - part.left;
        let (whole, widest) = match run.take() {
            None => (*part, width),
            Some((mut whole, widest)) => {
                whole.to = part.to;
                whole.right = part.right;
                if width > widest {
                    whole.road = part.road;
                }
                (whole, widest.max(width))
            }
        };
        if whole.right - whole.left >= least {
            out.push(whole);
        } else {
            run = Some((whole, widest));
        }
    }
    out.extend(run.map(|(whole, _)| whole));
    out
}

/// Adds a part. Not inlined: the loop over the places runs its whole body for each place, and
/// most add none.
#[inline(never)]
fn add_part(parts: &mut Vec<Part>, from: f64, to: f64, road: bool) {
    parts.push(Part {
        from,
        to,
        road,
        left: 0.0,
        right: 0.0,
    });
}

/// The rectangles of a drawing being written, with how many it has cost; one with no block only
/// counts them.
struct Canvas<'a> {
    block: Option<&'a mut BlockWriter>,
    rects: usize,
    /// How many rectangles it may have: more are left out.
    limit: usize,
}

impl<'a> Canvas<'a> {
    /// A canvas writing into `block` that has cost `rects` rectangles already.
    fn new(rects: usize, block: Option<&'a mut BlockWriter>) -> Canvas<'a> {
        Canvas {
            block,
            rects,
            limit: MAX_RECTS,
        }
    }

    /// Adds a rectangle, unless it has no size or the canvas is full; whether it did. Not
    /// inlined: the drawing's loops run their whole bodies each time round.
    #[inline(never)]
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba) -> bool {
        if w <= 0.0 || h <= 0.0 || self.rects >= self.limit {
            return false;
        }
        self.rects += 1;
        if let Some(block) = self.block.as_deref_mut() {
            write_rect_record(&RectF { x, y, w, h }, &color, block);
        }
        true
    }

    /// Puts `piece`'s rectangles in, as many as there is room for.
    fn put(&mut self, piece: &Piece) -> Result<(), Failure> {
        if let Some(block) = self.block.as_deref_mut() {
            self.rects += piece.put(self.limit.saturating_sub(self.rects), block)?;
        }
        Ok(())
    }

    fn room(&self, rects: usize) -> bool {
        self.rects + rects <= self.limit
    }

    /// Whether no more rectangles are drawn: what is left would be left out anyway.
    fn full(&self) -> bool {
        self.rects >= self.limit
    }
}

/// The colour kind of the stretch ending at place `i + 1`, from the figures the car made at the
/// places after the first: not above the one before (0x63 before the first) is the slower colour,
/// else the faster (the game's split colours). `None` for a place the car has not crossed.
fn kind(figures: &[u32], i: usize) -> Option<[u8; 3]> {
    let s = *figures.get(i)?;
    let before = i.checked_sub(1).map_or(0x63, |k| figures[k]);
    Some(if (before.wrapping_sub(s) as i32) < 0 {
        FASTER
    } else {
        SLOWER
    })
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

/// The main bar's quads for the window `lo`..`hi`, the car `car` metres along, `figures` what it
/// made at the places it crossed after the first. Returns the car's place across the bar.
fn main_band(
    c: &mut Canvas,
    bar: Span,
    route: &Route,
    (lo, hi): (f64, f64),
    car: f64,
    figures: &[u32],
    stripes: bool,
) -> f32 {
    let span = hi - lo;
    let (top, height) = (BAND_TOP, BAND_HEIGHT);
    // The border above and below the whole bar.
    c.rect(bar.left, top, bar.width + 1.0, 1.0, BLACK);
    c.rect(bar.left, top + height, bar.width + 1.0, 1.0, BLACK);
    let places = &route.places;
    // The stretches in the window: from the last place at or before its start to the last place
    // before its end (the places are in order).
    let end = places.partition_point(|p| at(p) < hi);
    let first = places
        .partition_point(|p| at(p) <= lo)
        .saturating_sub(1)
        .min(end);
    for i in first..end {
        if c.full() {
            break;
        }
        stretch(c, bar, route, (lo, hi), i, figures, stripes);
    }
    for p in &places[first..end] {
        if at(p) > lo && at(p) < hi && c.room(3) {
            line_mark(
                c,
                p.role,
                bar.left + bar.pixel(at(p) - lo, span),
                top,
                height,
            );
        }
    }
    bar.pixel((car - lo).clamp(0.0, span), span)
}

/// The stretch from place `i` to the next across the band showing `lo` to `hi` metres: its fill,
/// a road's stripes (`stripes`) and the line at its end. Not inlined: the loop over the stretches
/// runs its whole body each time round.
#[inline(never)]
fn stretch(
    c: &mut Canvas,
    bar: Span,
    route: &Route,
    (lo, hi): (f64, f64),
    i: usize,
    figures: &[u32],
    stripes: bool,
) {
    let (Some(start), Some(end)) = (route.places.get(i), route.places.get(i + 1)) else {
        return;
    };
    let span = hi - lo;
    let (top, height) = (BAND_TOP, BAND_HEIGHT);
    let (from, to) = (at(start).max(lo), at(end).min(hi));
    if to <= from {
        return;
    }
    let (a, b) = (bar.pixel(from - lo, span), bar.pixel(to - lo, span));
    let road = route.road_after(i);
    let driven = kind(figures, i);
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
    if at(end) < hi && c.room(2) {
        c.rect(bar.left + b - 1.0, top, 3.0, height + 1.0, BLACK);
        c.rect(bar.left + b, top, 1.0, height + 1.0, alpha_of(FRAME, SOLID));
    }
}

/// The rectangles of the thin bar's tab ([`thin_tab`]).
const TAB_RECTS: usize = 7;

/// The thin bar under the strip (the whole course): its tab, which reaches four places past the
/// bar's parts either side, with the bar's borders.
fn thin_tab(c: &mut Canvas, bar: Span) {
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
    c.rect(bar.left, bar_top, bar.width + 1.0, 1.0, BLACK);
    c.rect(bar.left, bar_top + THIN_HEIGHT, bar.width + 1.0, 1.0, BLACK);
}

/// A part of the thin bar, a stage or a road, coloured as driven when the car has passed its end
/// (`passed`): its fill, and (`edge`) its edge so that neighbours of one colour are told apart.
/// Whether the fill was drawn (a part of no width has none).
fn thin_part(c: &mut Canvas, bar: Span, part: &Part, passed: bool, edge: bool) -> bool {
    let filled = thin_fill(c, bar, part, passed);
    if edge {
        let bar_top = STRIP_BOTTOM + THIN_TOP;
        c.rect(
            bar.left + part.right,
            bar_top,
            1.0,
            THIN_HEIGHT + 1.0,
            BLACK,
        );
    }
    filled
}

/// A part's fill on the thin bar, coloured as driven when the car has passed its end (`passed`);
/// whether it was drawn (a part of no width has none).
fn thin_fill(c: &mut Canvas, bar: Span, part: &Part, passed: bool) -> bool {
    let color = match (part.road, passed) {
        (true, true) => ROAD_PASSED,
        (true, false) => ROAD_AHEAD,
        (false, true) => SLOWER,
        (false, false) => AHEAD,
    };
    c.rect(
        bar.left + part.left,
        STRIP_BOTTOM + THIN_TOP + 1.0,
        part.right - part.left,
        THIN_HEIGHT - 1.0,
        alpha(color, SEE_THROUGH),
    )
}

/// The thin bar's marks: the window's two ends and the viewed car's mark in its `color`, the car
/// `car` metres along.
fn thin_marks(
    c: &mut Canvas,
    bar: Span,
    route: &Route,
    window: (f64, f64),
    car: f64,
    color: Rgba,
) {
    let span = route.length();
    let bar_top = STRIP_BOTTOM + THIN_TOP;
    let x0 = bar.left;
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
    c.rect(at - 1.0, bar_top - 1.0, 3.0, THIN_HEIGHT + 2.0, color);
}

/// Another car's mark on the thin bar.
fn other_thin_mark(c: &mut Canvas, bar: Span, route: &Route, other: Other) {
    let span = route.length();
    let at = bar.left + bar.pixel(other.along.clamp(0.0, span), span);
    c.rect(
        at - 1.0,
        STRIP_BOTTOM + THIN_TOP - 1.0,
        3.0,
        THIN_HEIGHT + 2.0,
        other.color,
    );
}

/// A car's marker on the band: a triangle over the place `x`.
fn marker(x: f32, color: Rgba) -> DrawCmd {
    DrawCmd::Poly {
        points: vec![
            Point { x: x - 5.0, y: 0.0 },
            Point { x: x + 5.0, y: 0.0 },
            Point { x, y: 8.0 },
        ],
        color,
    }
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

/// A marked car other than the viewed one: how far along the course it is, in metres, and its
/// colour.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Other {
    along: f64,
    color: Rgba,
}

/// The colour the game marks the car in `slot` in; `None` for a car it does not mark.
fn color_of(input: &HudFrameIn, slot: u8) -> Option<Rgba> {
    input.cars.iter().find(|c| c.slot == slot)?.marker_color
}

/// The marked cars other than the one in slot `own`, in the game's order.
fn others(input: &HudFrameIn, own: u8) -> Vec<Other> {
    input
        .course
        .cars
        .iter()
        .filter(|car| car.slot != own)
        .filter_map(|car| {
            Some(Other {
                along: f64::from(car.along),
                color: color_of(input, car.slot)?,
            })
        })
        .collect()
}

/// The handler of `Event::HudFrame` for the piece `route_bar`, in the raw form: `input` is the
/// game's block (the view on the screen, the course's timed places and each car's way along the
/// course) and the answer the block of the drawing, written here so that the pieces kept from
/// call to call are put in as they were written.
pub fn draw_route_bar(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let input = HudFrameIn::parse(input).ok_or_else(|| {
        Failure("what the game sent for hud.frame cannot be read as this program reads it".into())
    })?;
    let meta = DrawCmd::Meta {
        valid: Valid::UntilChange(HudInputs::of(&[HudInput::Course])),
        rate_divisor: 1,
    };
    let mut block = BlockWriter::new();
    let Some(car) = car_of(&input) else {
        write(&[meta], &mut block)?;
        return Ok(block.finish());
    };
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        if !kept
            .as_ref()
            .is_some_and(|kept| kept.route.is_of(&input.course.places))
        {
            *kept = Route::of(&input.course).map(|route| Kept {
                route,
                frame: None,
                thin: None,
            });
        }
        match kept.as_mut() {
            Some(kept) => draw(&input, kept, car, meta, &mut block)?,
            // A course with no places, or places that are not in order: nothing to draw.
            None => write(&[meta], &mut block)?,
        }
        Ok(block.finish())
    })
}

/// The bar's drawing into `block`: `meta`, then the strip with every detail, or without the road
/// stripes when that does not fit (the lines between parts left out last), then the cars' markers.
fn draw(
    input: &HudFrameIn,
    kept: &mut Kept,
    car: &CarCourse,
    meta: DrawCmd,
    block: &mut BlockWriter,
) -> Result<(), Failure> {
    let metres = f64::from(car.along);
    let color = color_of(input, car.slot).unwrap_or(WHITE);
    let others = others(input, car.slot);
    let shares = Shares::of(others.len());
    let bar = Span::of(input);
    let edges = screen_edges(input);
    let Kept {
        route,
        frame: kept_frame,
        thin: kept_thin,
    } = kept;
    if route.fit(bar, shares.thin) {
        *kept_thin = None;
    }
    let route = &*route;
    let window = route.window(metres);
    // The parts whose end the car has passed (they are in order).
    let reached = route.drawn.partition_point(|part| metres >= part.to);
    let frame_key = [bar.left, bar.width, edges.0, edges.1];
    if kept_frame.as_ref().is_none_or(|(key, _)| *key != frame_key) {
        *kept_frame = Some((frame_key, Piece::of(|c| frame(c, bar, edges))));
    }
    if kept_thin
        .as_ref()
        .is_none_or(|thin| thin.bar != (bar.left, bar.width))
    {
        *kept_thin = Some(ThinBar::new(bar, route));
    }
    let (Some((_, frame_piece)), Some(thin)) = (&*kept_frame, kept_thin) else {
        return Ok(());
    };
    // The frame and the band have what the thin bar (within its budget) and the marks leave. Whether
    // every detail fits: the strip with the road stripes counted; past the limit the band is what
    // is left out, from its right end.
    let band_limit = shares.body.saturating_sub(route.thin_rects);
    let mut count = Canvas::new(frame_piece.rects, None);
    count.limit = band_limit;
    main_band(&mut count, bar, route, window, metres, &car.figures, true);
    let stripes = count.rects < band_limit;
    // The meta and anchor, the rectangles and the markers.
    block.reserve((3 + others.len() + MAX_RECTS) * RECT_RECORD_BYTES);
    write(
        &[
            meta,
            DrawCmd::Anchor(Anchor {
                h: HAnchor::Centre,
                v: VAnchor::Top,
            }),
        ],
        block,
    )?;
    let mut c = Canvas::new(0, Some(&mut *block));
    c.limit = band_limit;
    c.put(frame_piece)?;
    let at = main_band(&mut c, bar, route, window, metres, &car.figures, stripes);
    c.limit = shares.body;
    thin.write(route.thin_rects, bar, route, reached);
    c.put(&thin.piece)?;
    // The marks have the rectangles kept for them.
    c.limit = shares.most;
    for &other in &others {
        other_thin_mark(&mut c, bar, route, other);
    }
    thin_marks(&mut c, bar, route, window, metres, color);
    // The cars' markers over the band, the viewed car's over the others'.
    let (lo, hi) = window;
    let mut markers = Vec::with_capacity(others.len() + 1);
    for other in others.iter().filter(|o| (lo..=hi).contains(&o.along)) {
        let x = bar.left + bar.pixel(other.along - lo, hi - lo);
        markers.push(marker(x, other.color));
    }
    markers.push(marker(bar.left + at, color));
    write(&markers, block)
}

/// The handler of `Event::DebugSection`: the mod's section of the debug window, for the course
/// `course` of the race. A button for the start of each stage and the middle of each join (a
/// finish line and the start line after it), which puts the car there, and a mark at each.
pub fn debug_section(course: CourseIn) -> Result<DebugSection, Failure> {
    let mut section = DebugSection::new("Stages and joins");
    for (i, place) in course.places.iter().enumerate() {
        if place.role != ROLE_START {
            continue;
        }
        section.buttons.push(DebugButton::new(
            format!("Start {}", place.stage),
            place.checkpoint,
        ));
        section.marks.push(DebugMark::new(
            format!("Start {}", place.stage),
            place.checkpoint,
            [60, 220, 90, 255],
        ));
        if let Some(before) = i.checked_sub(1).and_then(|k| course.places.get(k))
            && before.role == ROLE_FINISH
        {
            let (a, b) = (
                before.checkpoint.min(place.checkpoint),
                before.checkpoint.max(place.checkpoint),
            );
            let middle = a + (b - a) / 2;
            let label = format!("Join {}-{}", before.stage, place.stage);
            section
                .buttons
                .push(DebugButton::new(label.clone(), middle));
            section
                .marks
                .push(DebugMark::new(label, middle, [255, 200, 40, 255]));
        }
    }
    Ok(section)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::course::ROLE_SPLIT;
    use rc2k_program::limits::MAX_HUD_CARS;

    /// The bar the game's own strip has at 4:3.
    const BAR: Span = Span {
        left: -263.0,
        width: 550.0,
    };

    /// A course of `stages` stages of five places, a road between each finish and the next start,
    /// every stage `stage_metres` long and every road a tenth of that.
    fn course(stages: u32, stage_metres: f32) -> Vec<CoursePlace> {
        let mut places = Vec::new();
        for stage in 0..stages {
            let from = stage as f32 * stage_metres * 1.1;
            for k in 0..5u32 {
                places.push(CoursePlace {
                    stage,
                    role: match k {
                        0 => ROLE_START,
                        4 => ROLE_FINISH,
                        _ => ROLE_SPLIT,
                    },
                    checkpoint: places.len() as u32,
                    metres: from + stage_metres * k as f32 / 4.0,
                });
            }
        }
        places
    }

    fn route(stages: u32, stage_metres: f32) -> Route {
        let course = CourseIn {
            places: course(stages, stage_metres),
            cars: Vec::new(),
        };
        let mut route = Route::of(&course).expect("a course with places");
        route.fit(BAR, THIN_BUDGET);
        route
    }

    #[test]
    fn a_course_of_a_few_stages_keeps_every_part_and_its_edge() {
        // 8 stages and the 7 roads between them.
        let route = route(8, 6_000.0);
        assert_eq!(route.parts.len(), 15);
        assert!(route.edges);
        assert_eq!(route.drawn.len(), route.parts.len());
        assert_eq!(route.thin_rects, TAB_RECTS + 2 * 15);
    }

    #[test]
    fn a_course_of_many_parts_loses_its_edges_and_then_merges_parts_to_the_budget() {
        // 14 stages (the longest rally's): 27 parts, which fit with a fill each but not with edges.
        let long = route(14, 6_000.0);
        assert_eq!(long.parts.len(), 27);
        assert!(!long.edges);
        assert_eq!(long.drawn.len(), 27);
        assert_eq!(long.thin_rects, TAB_RECTS + 27);
        // 51 stages: 101 parts, over the budget even without edges.
        let many = route(51, 2_000.0);
        assert_eq!(many.parts.len(), 101);
        assert!(!many.edges);
        assert!(many.drawn.len() < many.parts.len());
        assert!(many.thin_rects <= THIN_BUDGET, "{}", many.thin_rects);
        // The merged parts still cover the bar from end to end, one after the other.
        let (first, last) = (many.drawn.first().unwrap(), many.drawn.last().unwrap());
        assert_eq!((first.left, last.right), (0.0, BAR.width));
        assert!(many.drawn.windows(2).all(|w| w[0].right == w[1].left));
        assert!(many.drawn.windows(2).all(|w| w[0].to == w[1].from));
    }

    /// With the most cars a race has, and alone.
    #[test]
    fn the_band_with_its_stripes_fits_beside_the_frame_the_thin_bar_and_the_marks() {
        // The longest rally: every place of the window in the band, at every car place.
        let mut route = route(14, 6_000.0);
        let frame = Piece::of(|c| frame(c, BAR, (-400.0, 400.0))).rects;
        let length = route.length();
        let mut most = 0;
        for step in 0..=240 {
            let car = length * f64::from(step) / 240.0;
            let mut band = Canvas::new(frame, None);
            main_band(&mut band, BAR, &route, route.window(car), car, &[], true);
            most = most.max(band.rects);
        }
        assert!(most <= BAND_RECTS, "{most}");
        for others in [0, 1, MAX_HUD_CARS - 1] {
            let shares = Shares::of(others);
            route.fit(BAR, shares.thin);
            assert!(route.thin_rects <= shares.thin, "{others}");
            assert!(most + route.thin_rects <= shares.body, "{others}: {most}");
            assert!(shares.body + MARK_RECTS + others <= shares.most, "{others}");
            let vertices = shares.most * RECT_VERTICES + (others + 1) * TRIANGLE_VERTICES;
            assert!(vertices <= MAX_VERTICES_PER_VIEW as usize, "{others}");
        }
        // A car alone has the bar as it is with no other marks to draw.
        assert_eq!(
            Shares::of(0),
            Shares {
                most: MAX_RECTS,
                body: MAX_RECTS - MARK_RECTS,
                thin: THIN_BUDGET
            }
        );
    }

    #[test]
    fn a_bar_as_wide_as_the_game_allows_stays_within_the_budget() {
        // The widest screen's bar: the stretch of a place is a few places across at most.
        for width in [300.0, 550.0, 1_500.0, 4_000.0] {
            let bar = Span {
                left: -width / 2.0,
                width,
            };
            let course = CourseIn {
                places: course(51, 2_000.0),
                cars: Vec::new(),
            };
            let mut route = Route::of(&course).unwrap();
            route.fit(bar, THIN_BUDGET);
            assert!(
                route.thin_rects <= THIN_BUDGET,
                "{width}: {}",
                route.thin_rects
            );
        }
    }

    #[test]
    fn merged_parts_are_a_road_when_the_widest_of_them_is() {
        let part = |from: f64, to: f64, road: bool, left: f32, right: f32| Part {
            from,
            to,
            road,
            left,
            right,
        };
        let parts = [
            part(0.0, 10.0, false, 0.0, 1.0),
            part(10.0, 20.0, true, 1.0, 2.0),
            part(20.0, 40.0, true, 2.0, 4.0),
            part(40.0, 400.0, false, 4.0, 40.0),
        ];
        assert_eq!(merged(&parts, 0.0).len(), 4);
        let two = merged(&parts, 3.0);
        assert_eq!(two.len(), 2);
        assert_eq!(
            (two[0].from, two[0].to, two[0].left, two[0].right),
            (0.0, 40.0, 0.0, 4.0)
        );
        assert!(two[0].road);
        assert!(!two[1].road);
        // Everything in one part at a width of the whole bar.
        let one = merged(&parts, 40.0);
        assert_eq!((one.len(), one[0].to, one[0].right), (1, 400.0, 40.0));
    }
}
