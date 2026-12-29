//! The mods' HUD in the race: after the game's own HUD of each frame, the pieces the mods in force
//! draw, for each player's view.
//!
//! A piece is a `hud.frame` handler of a mod's interface program. For each view it is drawn in the
//! game asks it for a draw list (`rc2k_core::programs::hud::timing` says when: a list may be
//! good for many frames), puts the list where the view's anchors say with the player's scale and
//! shifts (`geometry`) and draws the shapes into the HUD's own batch (`hud::mod_batch`) after the
//! game's. The program never learns the real resolution. With no mod that has a piece, nothing
//! here runs and the frame is the game's alone.
//!
//! A list's shapes and pictures are drawn in its order (`programs::pictures` brings the pictures
//! to textures). Its texts in the game's fonts are drawn over the frame once the 3D scene is done
//! (`draw_texts`, from the frame's end), so over the shapes of every piece.
//!
//! A piece may stand in for one of the game's own (`replaces`): what is replaced in which view is
//! worked out once a frame, before the game's HUD is drawn (`begin_frame`), and the game's HUD
//! leaves those pieces out (`hud::replaced`).

use super::interface::{CallResult, EventCall};
use crate::errors::Refused;
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::mods::HudPiece;
use crate::owners::Owners;
use crate::race::owner::Race;
use rc2k_core::mods::manifest::PieceRaces;
use rc2k_core::mods::var_files::ModFile;
use rc2k_core::programs::hud::geometry::{Shapes, shapes_of};
use rc2k_core::programs::hud::options::{ModPieces, PieceOptions, Row, Saved};
use rc2k_core::programs::hud::replace::{Replaceable, ReplacedSet, VIEWS, option_bit};
use rc2k_core::programs::hud::timing::{Cached, Governor, due};
use rc2k_core::programs::hud::view::ViewBox;
use rc2k_core::programs::interface::draw::DrawContext;
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_core::programs::pictures::UploadBudget;
use rc2k_core::race::view::{PlayerPart, Split};
use rc2k_program::course::{CarCourse, CourseIn, CoursePlace};
use rc2k_program::event::Event;
use rc2k_program::hud::{HudBar, HudFrameIn, HudInput, HudScreen, HudView, ViewMode};
use rc2k_program::limits::MAX_COURSE_PLACES;
use rc2k_program::query::Settings;
use rc2k_program::registration::Param;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// The fonts a program's text may name.
const FONTS: u8 = rc2k_core::programs::hud::text::FONTS;

/// Whether a render of a replay shows the mods' HUD: as the viewer does, unless `--no-mod-hud`.
static IN_RENDERS: AtomicBool = AtomicBool::new(true);
/// Changes with every choice the player makes for a piece, so what was drawn for the old one is old.
static CHOICES: AtomicU64 = AtomicU64::new(0);

/// What the command line asked for the renders of replays.
pub fn set_in_renders(on: bool) {
    IN_RENDERS.store(on, Ordering::Relaxed);
}

/// A piece in a view.
type Slot = (String, String, usize);

/// A piece's drawing shown in this frame: whose it is and the view it is in.
struct Shown {
    shapes: Arc<Shapes>,
    mod_id: String,
    player: usize,
}

struct Entry {
    cached: Cached<Arc<Shapes>>,
    /// When the program was last called for it.
    called: Instant,
}

/// What a frame draws of the mods' pieces: for each piece of `mods::hud_pieces` (by its place in
/// that list), the views it is drawn in; and the game's pieces replaced in each view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Plan {
    drawn: Vec<[bool; VIEWS]>,
    replaced: ReplacedSet,
}

#[derive(Default)]
struct Engine {
    frame: u64,
    /// This frame's plan (`begin_frame`).
    plan: Plan,
    entries: HashMap<Slot, Entry>,
    governors: HashMap<String, Governor>,
    /// What was said in the log already (once for each piece).
    said: HashSet<String>,
    options: Option<Saved>,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

/// The texts of this frame's pieces, for the frame's end.
static TEXTS: Mutex<Vec<Arc<Shapes>>> = Mutex::new(Vec::new());

/// The game's pieces the mods replace in this frame, by view, as plain numbers the game's HUD
/// reads while it draws (`replaced_now`).
static REPLACED: [std::sync::atomic::AtomicU32; VIEWS] =
    [const { std::sync::atomic::AtomicU32::new(0) }; VIEWS];

fn engine() -> MutexGuard<'static, Option<Engine>> {
    ENGINE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn log(text: &str) {
    crate::program_log::log(&format!("mods: hud: {text}"));
}

/// The player's choices, read from their file the first time and kept.
fn options_of(engine: &mut Engine) -> &mut Saved {
    engine.options.get_or_insert_with(read_options)
}

/// The choices from each mod's own file: none for a mod that has no file. A file that is not
/// choices is put aside as `.bad` and said in the log; every piece of that mod then has its
/// default.
fn read_options() -> Saved {
    let mut saved = Saved::default();
    for (id, pieces) in crate::mods::var_files::read_all(ModFile::Hud, ModPieces::parse) {
        saved.put(&id, pieces);
    }
    saved
}

/// Writes the player's choices for the pieces of the mod `id`: its file whole, or no file when
/// every piece has its defaults.
fn write_options(saved: &Saved, id: &str) {
    let text = saved.of(id).map(ModPieces::to_text);
    crate::mods::var_files::keep(id, ModFile::Hud, text.as_deref());
}

/// The choices this run holds for the pieces of the mod `id` dropped (the mod was removed, and
/// its file with it): a mod of that id put there later has its defaults.
pub(crate) fn forget_choices(id: &str) {
    let mut guard = engine();
    let engine = guard.get_or_insert_with(Engine::default);
    options_of(engine).clear_mod(id);
    CHOICES.fetch_add(1, Ordering::Relaxed);
}

/// What the player chose for the piece.
pub(crate) fn choice(piece: &HudPiece) -> PieceOptions {
    let mut guard = engine();
    let engine = guard.get_or_insert_with(Engine::default);
    options_of(engine)
        .get(&piece.mod_id, &piece.def.id, piece.def.default_on)
        .restricted_to(&piece.def.options)
}

/// The choices of `pieces` dropped, kept at once: each has its defaults again.
pub(crate) fn reset_choices(pieces: &[HudPiece]) {
    let mut guard = engine();
    let engine = guard.get_or_insert_with(Engine::default);
    let saved = options_of(engine);
    for piece in pieces {
        saved.clear(&piece.mod_id, &piece.def.id);
    }
    let mods: std::collections::BTreeSet<&str> =
        pieces.iter().map(|piece| piece.mod_id.as_str()).collect();
    for id in mods {
        write_options(saved, id);
    }
    CHOICES.fetch_add(1, Ordering::Relaxed);
}

/// Row `row` of the piece's choices one step up or down, kept at once.
pub(crate) fn step_choice(piece: &HudPiece, row: Row, up: bool) {
    let mut guard = engine();
    let engine = guard.get_or_insert_with(Engine::default);
    let saved = options_of(engine);
    let now = saved.get(&piece.mod_id, &piece.def.id, piece.def.default_on);
    let next = now.stepped(row, piece.def.per_player, up);
    if next == now || !piece.def.options.contains(&row) {
        return;
    }
    saved.set(&piece.mod_id, &piece.def.id, next);
    write_options(saved, &piece.mod_id);
    CHOICES.fetch_add(1, Ordering::Relaxed);
}

/// The player's part of the screen in a race of `views` views: none for one view (the whole
/// screen), else the part its split gives it.
fn part_of(race: &Race, views: u32, player: usize, screen: (u32, u32)) -> Option<PlayerPart> {
    if views < 2 {
        return None;
    }
    let split = if views > 2 {
        Split::many(views, crate::race::split_layout::index())
    } else {
        Split::of(2, race.shared.vars().split == 1)
    };
    split.and_then(|split| split.part_of(views, player as u32, screen))
}

/// The part of the screen the overview map is drawn in: the quarter that a race of three players
/// leaves free. None in any other race.
fn free_part(race: &Race, views: u32, screen: (u32, u32)) -> Option<PlayerPart> {
    crate::race::split_layout::shown_split(race, views)?.free_part(views, screen)
}

/// What a view's list was made for: any change of it makes the list old. The shapes are kept in
/// screen pixels, so the view's place and size on the screen count, not only its size in units.
fn key_of(view: &ViewBox, options: &PieceOptions, player: usize) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for v in [
        view.units.0,
        view.units.1,
        view.scale,
        view.part.x,
        view.part.y,
        view.part.w,
        view.part.h,
        view.area.x,
        view.area.y,
        view.area.w,
        view.area.h,
    ] {
        v.to_bits().hash(&mut hash);
    }
    (options.scale_percent, options.x, options.y, player).hash(&mut hash);
    CHOICES.load(Ordering::Relaxed).hash(&mut hash);
    super::session::generation().hash(&mut hash);
    hash.finish()
}

fn weather_code(weather: rc2k_core::race::snapshot::Weather) -> u8 {
    weather as u8
}

/// The race as the player's view has it; none (said once in the log) when it cannot be read.
fn snapshot_of(
    race: &Race,
    o: Owners<'static>,
    player: usize,
    said: &mut HashSet<String>,
) -> Option<rc2k_core::race::snapshot::RaceSnapshot> {
    match crate::race::snapshot::take(
        race,
        o.race.effects.get(),
        player,
        Some(o.string_owners()),
        o.input,
    ) {
        Ok(snapshot) => Some(snapshot),
        Err(e) => {
            if said.insert(format!("snapshot {player}")) {
                log(&format!(
                    "the race of view {player} cannot be read: {}",
                    e.0
                ));
            }
            None
        }
    }
}

/// The course a call is told of: the timed places (none off a course that times places) and, for
/// each car, how far along it is and what it made of the places it crossed.
pub(crate) fn course_of(cars: &[rc2k_program::hud::CarState]) -> CourseIn {
    let Some(places) = crate::race::course_splits::places() else {
        return CourseIn::default();
    };
    CourseIn {
        places: places
            .places
            .iter()
            .zip(&places.at)
            .take(MAX_COURSE_PLACES)
            .map(|(place, &metres)| CoursePlace {
                stage: place.stage,
                role: place.role,
                checkpoint: place.checkpoint,
                metres: metres as f32,
            })
            .collect(),
        cars: cars
            .iter()
            .map(|car| CarCourse {
                slot: car.slot,
                along: crate::race::course_splits::metres_at(u32::from(car.checkpoint)) as f32,
                figures: crate::race::course_splits::crossings(usize::from(car.slot))
                    .iter()
                    .take(MAX_COURSE_PLACES)
                    .map(|crossing| crossing.figure)
                    .collect(),
            })
            .collect(),
    }
}

/// Whether the race is one on a course the piece's mod has a say on: a course a program builds, of
/// the piece's own mod or of a mod that needs it.
fn on_own_course(piece: &HudPiece) -> bool {
    crate::race::program_course::chosen_mod()
        .is_some_and(|builder| crate::mods::course_of_mod_or_dependant(&builder, &piece.mod_id))
}

/// What the frame's rules need of each piece: found by the caller, so the rule itself reads
/// nothing.
struct PieceFacts<'a> {
    piece: &'a HudPiece,
    /// The player's choices for the piece.
    options: PieceOptions,
    /// Whether the race is one the piece is drawn in (`PieceRaces`).
    in_this_race: bool,
    /// Whether the piece is gone: its program stopped, or the piece was switched off.
    stopped: bool,
}

/// The frame's plan for `pieces` in a race of `views` views whose players' HUD options are
/// `flags`: the views each piece is drawn in, and what that replaces of the game's HUD.
///
/// A piece is drawn where the player has it on and its program runs. One that replaces a piece of
/// the game's is drawn only where the player has the game's own piece switched on (the game's
/// switch goes on working for what stands in its place), and it gives way, in a view, to a piece
/// of another mod that replaces the same on that mod's own course.
fn plan_of(pieces: &[PieceFacts<'_>], views: usize, flags: [u32; VIEWS]) -> Plan {
    let views = views.clamp(1, VIEWS);
    let wanted = |facts: &PieceFacts<'_>| -> [bool; VIEWS] {
        let mut drawn = [false; VIEWS];
        if !facts.options.is_on() || !facts.in_this_race || facts.stopped {
            return drawn;
        }
        let def = &facts.piece.def;
        let game_on = |view: usize| {
            def.replaces
                .and_then(option_bit)
                .is_none_or(|bit| flags[view] & bit != 0)
        };
        if def.per_player {
            for (view, slot) in drawn.iter_mut().enumerate().take(views) {
                *slot = facts.options.shown_for(view) && game_on(view);
            }
        } else {
            // Drawn once, over the whole screen: the first view stands for it.
            drawn[0] = game_on(0);
        }
        drawn
    };
    let mut drawn: Vec<[bool; VIEWS]> = pieces.iter().map(wanted).collect();
    // On a mod's own course its piece is the one that stands in the game's place.
    for n in 0..pieces.len() {
        let def = &pieces[n].piece.def;
        let (Some(replaced), PieceRaces::All) = (def.replaces, def.races) else {
            continue;
        };
        for view in 0..VIEWS {
            let own_there = (0..pieces.len()).any(|other| {
                let theirs = &pieces[other].piece.def;
                other != n
                    && theirs.replaces == Some(replaced)
                    && theirs.races == PieceRaces::Own
                    && (drawn[other][view] || (!theirs.per_player && drawn[other][0]))
            });
            if own_there {
                drawn[n][view] = false;
            }
        }
    }
    let mut replaced = ReplacedSet::NONE;
    for (facts, views_drawn) in pieces.iter().zip(&drawn) {
        let Some(game) = facts.piece.def.replaces else {
            continue;
        };
        if facts.piece.def.per_player {
            for (view, _) in views_drawn.iter().enumerate().filter(|(_, on)| **on) {
                replaced.set(game, view);
            }
        } else if views_drawn[0] {
            replaced.set_all(game);
        }
    }
    Plan { drawn, replaced }
}

/// A race begins: every mod's HUD is called at its full rate again.
pub(crate) fn new_race() {
    if let Some(engine) = engine().as_mut() {
        engine.governors.values_mut().for_each(Governor::new_race);
    }
}

/// Works out what the mods' pieces draw and replace in the frame about to be drawn: before the
/// game's own HUD, which leaves out what is replaced (`replaced_now`).
pub(crate) fn begin_frame(race: &Race) {
    let pieces = if crate::video::active() && !IN_RENDERS.load(Ordering::Relaxed) {
        // A render of a replay leaves the mods' HUD out, and then keeps the game's own.
        Vec::new()
    } else {
        crate::mods::hud_pieces()
    };
    let mut guard = engine();
    let engine = guard.get_or_insert_with(Engine::default);
    let plan = if pieces.is_empty() {
        Plan::default()
    } else {
        let facts: Vec<PieceFacts<'_>> = pieces
            .iter()
            .map(|piece| PieceFacts {
                piece,
                options: options_of(engine).get(&piece.mod_id, &piece.def.id, piece.def.default_on),
                in_this_race: piece.def.races == PieceRaces::All || on_own_course(piece),
                stopped: super::session::piece_is_gone(&piece.mod_id, &piece.def.id),
            })
            .collect();
        let flags = race.frame.panel.borrow().hud_flags;
        plan_of(&facts, race.shared.view().views as usize, flags)
    };
    for (kept, bits) in REPLACED.iter().zip(plan.replaced.bits()) {
        kept.store(bits, Ordering::Relaxed);
    }
    engine.plan = plan;
}

/// The game's pieces the mods replace in the frame being drawn (`begin_frame`).
pub(crate) fn replaced_now() -> ReplacedSet {
    ReplacedSet::from_bits(std::array::from_fn(|view| {
        REPLACED[view].load(Ordering::Relaxed)
    }))
}

/// Draws the mods' HUD pieces on the frame the game's HUD has just drawn.
pub(crate) fn draw(
    o: Owners<'static>,
    race: &Race,
    hud: &mut Hud,
    pen: Pen,
) -> Result<(), Refused> {
    TEXTS.lock().unwrap_or_else(PoisonError::into_inner).clear();
    if crate::video::active() && !IN_RENDERS.load(Ordering::Relaxed) {
        return Ok(());
    }
    let pieces = crate::mods::hud_pieces();
    if pieces.is_empty() {
        return Ok(());
    }
    let mut guard = engine();
    let engine = guard.get_or_insert_with(Engine::default);
    engine.frame += 1;
    let screen = pen.system.session.screen.copied();
    let screen = (screen.width, screen.height);
    let views = race.shared.view().views;
    let mode = if race.course.replay_mode() == 2 {
        ViewMode::Replay
    } else {
        ViewMode::Race
    };
    let mut snapshots = HashMap::new();
    let mut maps: HashMap<usize, Option<rc2k_program::hud::RaceMap>> = HashMap::new();
    let mut spent: HashMap<String, u64> = HashMap::new();
    // Each mod's settings, read once for the frame.
    let mut settings: HashMap<String, Result<Settings, String>> = HashMap::new();
    let mut shown: Vec<Shown> = Vec::new();
    // The plan is the frame's (`begin_frame`); one made for another list of pieces is not used.
    let plan = if engine.plan.drawn.len() == pieces.len() {
        engine.plan.clone()
    } else {
        Plan::default()
    };
    for (piece, drawn_in) in pieces.iter().zip(&plan.drawn) {
        if !drawn_in.contains(&true) {
            continue;
        }
        let options = options_of(engine).get(&piece.mod_id, &piece.def.id, piece.def.default_on);
        // What the piece's handler asked to be told of; none while its program does not run.
        let Some(inputs) = super::session::piece_inputs(o, &piece.mod_id, &piece.def.id) else {
            continue;
        };
        let players = (0..VIEWS).filter(|view| drawn_in[*view]);
        for player in players {
            // The overview map has the quarter no player has for its view; a piece of the mod that
            // replaces it is not called where there is none.
            let overview = piece.def.replaces == Some(Replaceable::OverviewMap);
            let part = if overview {
                let Some(free) = free_part(race, views, screen) else {
                    engine
                        .entries
                        .remove(&(piece.mod_id.clone(), piece.def.id.clone(), player));
                    continue;
                };
                Some(free)
            } else {
                piece
                    .def
                    .per_player
                    .then(|| part_of(race, views, player, screen))
                    .flatten()
            };
            let usable = crate::hud::safe_inset::get(screen, part);
            let rect = part.map_or([0, 0, screen.0, screen.1], |p| {
                [p.x, p.y, p.width, p.height]
            });
            let Some(view) = ViewBox::new(rect, usable, crate::hud::box_ratio::get()) else {
                continue;
            };
            let slot: Slot = (piece.mod_id.clone(), piece.def.id.clone(), player);
            let size = format!(
                "{}x{} units of {}x{} pixels (usable {usable:?})",
                view.units.0, view.units.1, rect[2], rect[3]
            );
            let view_note = format!("view {}:{}:{player} {size}", piece.mod_id, piece.def.id);
            if engine.said.insert(view_note) {
                log(&format!(
                    "the piece {}:{} in view {player} is {size}",
                    piece.mod_id, piece.def.id
                ));
            }
            let snapshot = snapshots
                .entry(player)
                .or_insert_with(|| snapshot_of(race, o, player, &mut engine.said));
            let Some(snapshot) = snapshot else {
                engine.entries.remove(&slot);
                continue;
            };
            // A piece that stands in for one of the game's with a moment of its own (the pause,
            // the question, the tyre change) is called only while the game's piece would show.
            if piece.def.replaces.is_some_and(|game| !snapshot.is_up(game)) {
                engine.entries.remove(&slot);
                continue;
            }
            let cars = snapshot.states(inputs);
            let map = if inputs.has(HudInput::Map) {
                maps.entry(player)
                    .or_insert_with(|| crate::race::hud_map::take(race, player))
                    .clone()
            } else {
                None
            };
            let own_settings = match settings
                .entry(piece.mod_id.clone())
                .or_insert_with(|| crate::mods::setting_records(&piece.mod_id).map(Settings::new))
            {
                Ok(own) => own.clone(),
                // The mod's settings cannot be told (not the program's doing): the piece is not
                // drawn, and the log says so once.
                Err(why) => {
                    let note = format!("settings {}", piece.mod_id);
                    if engine.said.insert(note) {
                        log(&format!(
                            "the pieces of {} are not called: its settings cannot be told: {why}",
                            piece.mod_id
                        ));
                    }
                    engine.entries.remove(&slot);
                    continue;
                }
            };
            let key = key_of(&view, &options, player);
            let divisor = engine
                .governors
                .get(&piece.mod_id)
                .map_or(1, Governor::divisor);
            let wanted = due(
                engine.entries.get(&slot).map(|e| &e.cached),
                engine.frame,
                key,
                divisor,
                &cars,
                map.as_ref(),
            );
            if wanted {
                let delta_ms = engine
                    .entries
                    .get(&slot)
                    .map_or(0, |e| e.called.elapsed().as_millis().min(10_000) as u32);
                let input = HudFrameIn {
                    view: HudView {
                        player: player as u8,
                        width: view.units.0,
                        height: view.units.1,
                        part_x: 0.0,
                        part_y: 0.0,
                        part_width: view.units.0,
                        part_height: view.units.1,
                        safe_inset: view.safe_inset,
                        aspect: view.units.0 / view.units.1,
                        frame: engine.frame as u32,
                        delta_ms,
                        mode,
                        camera: snapshot.view.camera,
                        weather: weather_code(snapshot.view.weather),
                        metric: snapshot.view.metric,
                    },
                    viewed: snapshot.view.car,
                    screen: {
                        let [left, top, width, height] = view.screen_units();
                        HudScreen {
                            left,
                            top,
                            width,
                            height,
                        }
                    },
                    bar: {
                        let (left, right) = view.bar_units(views < 2);
                        HudBar { left, right }
                    },
                    course: if inputs.has(HudInput::Course) {
                        course_of(&cars)
                    } else {
                        CourseIn::default()
                    },
                    cars: cars.clone(),
                    map: map.clone(),
                    settings: own_settings,
                };
                let input = match input.block() {
                    Ok(input) => input,
                    // The game's own input does not fit its block (not the program's doing): the
                    // piece is not drawn, as when its view cannot be told, and the log says so once.
                    Err(why) => {
                        let note = format!("input {}:{}:{player}", piece.mod_id, piece.def.id);
                        if engine.said.insert(note) {
                            log(&format!(
                                "the piece {}:{} in view {player} is not called: its input does not fit a block ({why:?})",
                                piece.mod_id, piece.def.id
                            ));
                        }
                        engine.entries.remove(&slot);
                        continue;
                    }
                };
                // The program may ask how wide its texts are: the game's fonts, as they are now
                // (the language and the screen's colour depth may change them between calls).
                if let Some(fonts) = crate::gfx::notice_text::measuring_fonts(o) {
                    let held = rc2k_core::programs::hud::measure::fonts();
                    if !held.is_some_and(|held| held.same(&fonts)) {
                        rc2k_core::programs::hud::measure::set_fonts(Arc::new(fonts));
                    }
                }
                let started = Instant::now();
                // The average of the mod's HUD time counts what the game's thread ran for the
                // call, not the clock: a machine busy with other work does not slow the mod's HUD.
                let cost = super::call_clock::work_started();
                let result = super::session::call(
                    o,
                    &piece.mod_id,
                    &EventCall {
                        event: Event::HudFrame,
                        param: Param::Piece(piece.def.id.clone()),
                        input: &input,
                        context: ReplyContext {
                            draw: DrawContext {
                                fonts: FONTS,
                                inputs,
                            },
                        },
                    },
                );
                // A call that ran on the program's reserve is a larger job done once in a while:
                // the reserve bounds it, and the average of the mod's HUD time does not count it;
                // nor an abandoned call, which has had its own consequence (the program made
                // again).
                if !super::session::hud_call_uncounted(&piece.mod_id) {
                    *spent.entry(piece.mod_id.clone()).or_default() +=
                        cost.elapsed().as_micros() as u64;
                }
                match result {
                    CallResult::Reply(Decoded::Draw(list)) => {
                        let shapes = shapes_of(&list.commands, &view, &options.style());
                        engine.entries.insert(
                            slot.clone(),
                            Entry {
                                cached: Cached::made(
                                    Arc::new(shapes),
                                    engine.frame,
                                    key,
                                    list.valid,
                                    list.rate_divisor,
                                    &cars,
                                    map.as_ref(),
                                ),
                                called: started,
                            },
                        );
                    }
                    // A frame that was refused, a program that is off or has no handler: the
                    // earlier list is not shown in its place.
                    _ => {
                        engine.entries.remove(&slot);
                    }
                }
            }
            if let Some(entry) = engine.entries.get(&slot) {
                shown.push(Shown {
                    shapes: entry.cached.value.clone(),
                    mod_id: piece.mod_id.clone(),
                    player,
                });
            }
        }
    }
    // Every mod's frame counts, the frames it was not called in too: the average is per frame.
    let mut mods: Vec<(&str, &str)> = pieces
        .iter()
        .map(|p| (p.mod_id.as_str(), p.mod_name.as_str()))
        .collect();
    mods.dedup();
    for (id, name) in mods {
        let micros = spent.get(id).copied().unwrap_or(0);
        let governor = engine.governors.entry(id.to_owned()).or_default();
        if let Some(divisor) = governor.frame(micros) {
            log(&format!(
                "{id}: its HUD calls average over {} us a frame: called every {divisor} frames now",
                rc2k_core::programs::hud::timing::SOFT_CAP_MICROS
            ));
            super::session::notice(&format!(
                "The mod {name}'s HUD takes long: it is drawn every {divisor} frames now."
            ));
        }
    }
    let now = engine.frame;
    drop(guard);
    // The frame's allowance of new pixels and the made pictures, for each mod that draws.
    let mut budgets: HashMap<&str, UploadBudget> = HashMap::new();
    let mut made: HashMap<&str, Option<rc2k_core::programs::pictures::SharedPictures>> =
        HashMap::new();
    for piece in &shown {
        let mod_id = piece.mod_id.as_str();
        let shapes = &piece.shapes;
        // The fills and the pictures in the list's order: each picture after the fills before it.
        let mut filled = 0;
        for laid in &shapes.laid {
            let upto = laid.after_fills().min(shapes.fills.len());
            crate::hud::mod_batch::draw_fills(&race.frame, hud, pen, &shapes.fills[filled..upto])?;
            filled = upto;
            let pictures = made
                .entry(mod_id)
                .or_insert_with(|| super::session::pictures(mod_id));
            if let Some(pictures) = pictures {
                let mut drawing = super::pictures::Drawing {
                    mod_id,
                    made: pictures,
                    player: piece.player,
                    now,
                    budget: budgets.entry(mod_id).or_default(),
                };
                super::pictures::draw(&mut drawing, laid, &race.frame, hud, pen)?;
            }
        }
        crate::hud::mod_batch::draw_fills(&race.frame, hud, pen, &shapes.fills[filled..])?;
    }
    for (mod_id, pictures) in &made {
        if let Some(pictures) = pictures {
            super::pictures::end_frame(mod_id, pictures);
        }
    }
    let running: Vec<&str> = pieces.iter().map(|p| p.mod_id.as_str()).collect();
    super::pictures::keep_only(&running);
    // A frame that is not shown leaves its texts to be replaced by the next one's.
    let texts: Vec<Arc<Shapes>> = shown
        .into_iter()
        .map(|piece| piece.shapes)
        .filter(|shapes| !shapes.texts.is_empty())
        .collect();
    *TEXTS.lock().unwrap_or_else(PoisonError::into_inner) = texts;
    Ok(())
}

/// Draws the texts of the frame's pieces on the frame (its surface locked), at the frame's end,
/// and forgets them.
pub(crate) fn draw_texts(o: Owners<'static>) {
    let shown = std::mem::take(&mut *TEXTS.lock().unwrap_or_else(PoisonError::into_inner));
    for shapes in shown {
        for run in &shapes.texts {
            crate::gfx::notice_text::draw_run(o, run);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::hud::anchor::BoxRatio;

    fn piece(
        mod_id: &str,
        replaces: Option<Replaceable>,
        races: PieceRaces,
        per_player: bool,
    ) -> HudPiece {
        HudPiece {
            mod_id: mod_id.to_owned(),
            mod_name: mod_id.to_owned(),
            def: rc2k_core::mods::manifest::HudPieceDef {
                id: "p".to_owned(),
                name: "P".to_owned(),
                per_player,
                default_on: true,
                replaces,
                races,
                options: vec![Row::Players],
            },
        }
    }

    fn facts(piece: &HudPiece, in_this_race: bool) -> PieceFacts<'_> {
        PieceFacts {
            piece,
            options: PieceOptions::default_for(true),
            in_this_race,
            stopped: false,
        }
    }

    use rc2k_core::hud::pieces::{MAP_AREA, REV_COUNTER};

    #[test]
    fn a_piece_replaces_the_games_where_it_is_drawn_and_the_games_switch_holds_for_it() {
        let dial = piece("a", Some(Replaceable::RevCounter), PieceRaces::All, true);
        let plain = piece("b", None, PieceRaces::All, true);
        // Two views; the second player has the game's rev counter switched off.
        let plan = plan_of(
            &[facts(&dial, true), facts(&plain, true)],
            2,
            [REV_COUNTER | MAP_AREA, MAP_AREA, 0, 0],
        );
        assert_eq!(plan.drawn[0], [true, false, false, false]);
        assert_eq!(plan.drawn[1], [true, true, false, false]);
        assert!(plan.replaced.has(Replaceable::RevCounter, 0));
        assert!(!plan.replaced.has(Replaceable::RevCounter, 1));
        assert!(!plan.replaced.has(Replaceable::Minimap, 0));
        // A program that stopped, or a race that is not the piece's, draws and replaces nothing.
        let stopped = PieceFacts {
            stopped: true,
            ..facts(&dial, true)
        };
        for off in [stopped, facts(&dial, false)] {
            let plan = plan_of(&[off], 1, [REV_COUNTER; VIEWS]);
            assert_eq!(plan.drawn[0], [false; VIEWS]);
            assert_eq!(plan.replaced, ReplacedSet::NONE);
        }
    }

    #[test]
    fn on_a_mods_own_course_its_piece_stands_in_and_the_other_mods_gives_way() {
        let everywhere = piece("a", Some(Replaceable::ProgressBar), PieceRaces::All, true);
        let own = piece("b", Some(Replaceable::ProgressBar), PieceRaces::Own, true);
        let flags = [rc2k_core::hud::pieces::PROGRESS_BAR; VIEWS];
        // On the second mod's own course: its piece alone.
        let plan = plan_of(&[facts(&everywhere, true), facts(&own, true)], 1, flags);
        assert!(!plan.drawn[0][0]);
        assert!(plan.drawn[1][0]);
        assert!(plan.replaced.has(Replaceable::ProgressBar, 0));
        // On any other course: the first mod's.
        let plan = plan_of(&[facts(&everywhere, true), facts(&own, false)], 1, flags);
        assert_eq!((plan.drawn[0][0], plan.drawn[1][0]), (true, false));
        // A piece drawn once for the whole screen replaces the game's in every view.
        let whole = piece("c", Some(Replaceable::Minimap), PieceRaces::All, false);
        let plan = plan_of(&[facts(&whole, true)], 2, [MAP_AREA; VIEWS]);
        assert_eq!(plan.drawn[0], [true, false, false, false]);
        assert!((0..VIEWS).all(|view| plan.replaced.has(Replaceable::Minimap, view)));
    }

    #[test]
    fn a_list_kept_for_one_size_of_screen_is_old_on_another_of_the_same_shape() {
        let screen =
            |w: u32, h: u32| ViewBox::new([0, 0, w, h], [0, 0, w, h], BoxRatio::Full).unwrap();
        let options = PieceOptions::default_for(true);
        let (small, large) = (screen(640, 480), screen(800, 600));
        // Both are 800 x 600 units: only the pixels tell them apart.
        assert_eq!(small.units, large.units);
        assert_ne!(key_of(&small, &options, 0), key_of(&large, &options, 0));
        assert_eq!(
            key_of(&small, &options, 0),
            key_of(&screen(640, 480), &options, 0)
        );
        assert_ne!(key_of(&small, &options, 0), key_of(&small, &options, 1));
        let moved = PieceOptions { x: 10, ..options };
        assert_ne!(key_of(&small, &options, 0), key_of(&small, &moved, 0));
    }
}
