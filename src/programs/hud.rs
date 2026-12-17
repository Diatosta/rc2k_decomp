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
//! A list's texts are drawn in the game's fonts over the frame once the 3D scene is done
//! (`draw_texts`, from the frame's end), so over the shapes of every piece. Its sprites are checked
//! and counted but not drawn yet (they need texture slots of their own); the log says so once for
//! each piece.

use super::interface::{CallResult, EventCall};
use crate::errors::Refused;
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::mods::HudPiece;
use crate::owners::Owners;
use crate::race::owner::Race;
use rc2k_core::programs::hud::geometry::{Shapes, shapes_of};
use rc2k_core::programs::hud::options::{PieceOptions, Row, Saved};
use rc2k_core::programs::hud::replace::Replaceable;
use rc2k_core::programs::hud::timing::{Cached, Governor, due};
use rc2k_core::programs::hud::view::ViewBox;
use rc2k_core::programs::interface::draw::DrawContext;
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_core::race::view::{PlayerPart, Split};
use rc2k_program::course::{CarCourse, CourseIn, CoursePlace};
use rc2k_program::event::Event;
use rc2k_program::hud::{HudBar, HudFrameIn, HudScreen, HudView, INPUT_COURSE, ViewMode};
use rc2k_program::limits::MAX_COURSE_PLACES;
use rc2k_program::registration::Param;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// The fonts a program's text may name.
const FONTS: u8 = rc2k_core::programs::hud::text::FONTS;

/// Whether a render of a replay shows the mods' HUD (`--mod-hud`).
static IN_RENDERS: AtomicBool = AtomicBool::new(false);
/// Changes with every choice the player makes for a piece, so what was drawn for the old one is old.
static CHOICES: AtomicU64 = AtomicU64::new(0);

/// What the command line asked for the renders of replays.
pub fn set_in_renders(on: bool) {
    IN_RENDERS.store(on, Ordering::Relaxed);
}

/// A piece in a view.
type Slot = (String, String, usize);

struct Entry {
    cached: Cached<Arc<Shapes>>,
    /// When the program was last called for it.
    called: Instant,
}

#[derive(Default)]
struct Engine {
    frame: u64,
    entries: HashMap<Slot, Entry>,
    governors: HashMap<String, Governor>,
    /// What was said in the log already (once for each piece).
    said: HashSet<String>,
    options: Option<Saved>,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

/// The texts of this frame's pieces, for the frame's end.
static TEXTS: Mutex<Vec<Arc<Shapes>>> = Mutex::new(Vec::new());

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

/// The choices from `var\rc2k_mod_hud.toml`: none when there is no file. A file that is not
/// choices is put aside as `.bad` and said in the log; every piece then has its default.
fn read_options() -> Saved {
    let path = crate::files::host_path(rc2k_core::programs::hud::options::FILE.as_bytes());
    let text = match crate::files::capped_read::read_text_capped(
        &path,
        crate::files::capped_read::MOST_SETTINGS_BYTES,
    ) {
        Ok(text) => text,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                log(&format!(
                    "{} is not read ({e}); every piece has its default",
                    rc2k_core::programs::hud::options::FILE
                ));
            }
            return Saved::default();
        }
    };
    Saved::parse(&text).unwrap_or_else(|why| {
        let bad = path.with_extension("toml.bad");
        let kept = match std::fs::copy(&path, &bad) {
            Ok(_) => format!("kept as {}", bad.display()),
            Err(e) => format!("and could not be kept: {e}"),
        };
        log(&format!(
            "{} is not a file of choices ({why}); every piece has its default ({kept})",
            rc2k_core::programs::hud::options::FILE
        ));
        Saved::default()
    })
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
    let path = crate::files::host_path(rc2k_core::programs::hud::options::FILE.as_bytes());
    if let Err(e) = std::fs::write(&path, saved.to_text()) {
        log(&format!(
            "{} could not be written: {e}",
            rc2k_core::programs::hud::options::FILE
        ));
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
    let path = crate::files::host_path(rc2k_core::programs::hud::options::FILE.as_bytes());
    if let Err(e) = std::fs::write(&path, saved.to_text()) {
        log(&format!(
            "{} could not be written: {e}",
            rc2k_core::programs::hud::options::FILE
        ));
    }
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
    match crate::race::snapshot::take(race, o.race.effects.get(), player) {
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

/// Whether the piece's mod has a say on the course of this race: a piece that replaces one of the
/// game's draws only on a course a program builds, of its own mod or of a mod that needs it.
fn applies_here(piece: &HudPiece) -> bool {
    crate::race::program_course::chosen_mod()
        .is_some_and(|builder| crate::mods::course_of_mod_or_dependant(&builder, &piece.mod_id))
}

/// Whether a piece of a mod in force replaces the game's piece `replaced`: the piece is switched on
/// for the player, its mod's program has not stopped, and the mods' HUD is shown at all (a render
/// of a replay leaves it out, and then keeps the game's own).
pub(crate) fn replaces(replaced: Replaceable) -> bool {
    if crate::video::active() && !IN_RENDERS.load(Ordering::Relaxed) {
        return false;
    }
    let pieces = crate::mods::hud_pieces();
    if pieces.iter().all(|p| p.def.replaces != Some(replaced)) {
        return false;
    }
    let mut guard = engine();
    let engine = guard.get_or_insert_with(Engine::default);
    pieces.iter().any(|piece| {
        piece.def.replaces == Some(replaced)
            && applies_here(piece)
            && options_of(engine)
                .get(&piece.mod_id, &piece.def.id, piece.def.default_on)
                .is_on()
            && !super::session::is_stopped(&piece.mod_id)
    })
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
    let mut spent: HashMap<String, u64> = HashMap::new();
    let mut shown: Vec<Arc<Shapes>> = Vec::new();
    for piece in &pieces {
        let options = options_of(engine).get(&piece.mod_id, &piece.def.id, piece.def.default_on);
        if !options.is_on() || (piece.def.replaces.is_some() && !applies_here(piece)) {
            continue;
        }
        let players: Vec<usize> = if piece.def.per_player {
            (0..views as usize)
                .filter(|p| options.shown_for(*p))
                .collect()
        } else {
            vec![0]
        };
        for player in players {
            let part = piece
                .def
                .per_player
                .then(|| part_of(race, views, player, screen))
                .flatten();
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
            let cars = snapshot.states(piece.inputs);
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
                    course: if piece.inputs & INPUT_COURSE != 0 {
                        course_of(&cars)
                    } else {
                        CourseIn::default()
                    },
                    cars: cars.clone(),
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
                                inputs: piece.inputs,
                            },
                        },
                        menu_state: None,
                    },
                );
                *spent.entry(piece.mod_id.clone()).or_default() +=
                    started.elapsed().as_micros() as u64;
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
                shown.push(entry.cached.value.clone());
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
    drop(guard);
    for shapes in &shown {
        crate::hud::mod_batch::draw_fills(&race.frame, hud, pen, &shapes.fills)?;
    }
    // A frame that is not shown leaves its texts to be replaced by the next one's.
    shown.retain(|shapes| !shapes.texts.is_empty());
    *TEXTS.lock().unwrap_or_else(PoisonError::into_inner) = shown;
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
