//! The editor's run: asked for from the advanced page, opened in the menu loop's next frame as
//! the developers' test race is (the stage loads as for a race), then its own loop in the
//! place of the race's: the keys and the gamepad, the free camera, the scene made to show the
//! edits (faces taken away, points moved), and the frame drawn without the race's HUD. No physics
//! step runs, so nothing moves, no clock runs, no computer driver starts and no result is made.

use super::load;
use super::state::{self, Camera, Editor, FIRST_SPEED, Facts, Mode, SPEEDS};
use crate::errors::Refused;
use crate::owners::Owners;
use crate::race::owner::Race;
use rc2k_core::math::portable;
use rc2k_core::stage_edit::describe::{classify, flatness, surface_name};
use rc2k_core::stage_edit::edits::EditList;
use rc2k_core::stage_edit::image::{CourseImage, FaceBytes, UNIT, switches};
use rc2k_core::stage_edit::pad::{PadActions, PadTracker};
use rc2k_core::stage_edit::session::Session;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

/// The editor is asked for.
static WANTED: AtomicBool = AtomicBool::new(false);

/// The stage the advanced page has chosen.
static CHOSEN: AtomicU32 = AtomicU32::new(FIRST_STAGE);

/// The lowest course number the editor opens: below it the courses are the game's short test
/// courses, which have no route notes (the developers' test race refuses them too).
const FIRST_STAGE: u32 = 0x15;

/// The courses there are (`course_present` has a hundred).
const COURSES: u32 = 100;

/// The face type byte nothing draws or uses: how a face taken away is hidden in the scene.
const HIDDEN: u8 = 0x80;

/// The scan codes of the keys (the game's key tables).
mod key {
    pub const ESCAPE: usize = 0x01;
    pub const CONTROL: usize = 0x1D;
    pub const SHIFT: usize = 0x2A;
    pub const W: usize = 0x11;
    pub const A: usize = 0x1E;
    pub const S: usize = 0x1F;
    pub const D: usize = 0x20;
    pub const Q: usize = 0x10;
    pub const E: usize = 0x12;
    pub const C: usize = 0x2E;
    pub const Z: usize = 0x2C;
    pub const Y: usize = 0x15;
    pub const DELETE: usize = 0x6E;
    pub const TAB: usize = 0x0F;
    pub const LEFT_BRACKET: usize = 0x1A;
    pub const RIGHT_BRACKET: usize = 0x1B;
    pub const UP: usize = 0x66;
    pub const PAGE_UP: usize = 0x67;
    pub const LEFT: usize = 0x68;
    pub const RIGHT: usize = 0x69;
    pub const DOWN: usize = 0x6B;
    pub const PAGE_DOWN: usize = 0x6C;
}

/// How fast the gamepad's right stick turns the camera at full travel, in radians a second.
const PAD_TURN: f64 = 2.0;

/// The step of a nudge the editor starts with, in units.
const FIRST_STEP: f32 = 0.5;

/// How much faster the shift key makes the camera fly.
const SHIFT_FACTOR: f64 = 4.0;

/// How far behind the car and how high above it "behind the car" puts the camera, in units.
const BEHIND: f64 = 14.0;
const ABOVE: f64 = 5.0;

/// The most a frame's time counts for in the camera's flying, so that a stall does not throw
/// the camera.
const LONGEST_FRAME: f64 = 0.1;

/// The pitch the camera may not pass, in radians.
const MOST_PITCH: f64 = 1.5;

/// The engine's pitch turns the other way from the editor's (a positive engine pitch looks down).
const PITCH_SIGN: f64 = -1.0;

/// Asks for the editor at the menu's next frame.
pub fn ask() {
    WANTED.store(true, Ordering::Relaxed);
}

/// The stage the page shows.
pub fn chosen_stage() -> u32 {
    CHOSEN.load(Ordering::Relaxed)
}

/// The next (`up`) or previous course there is, from the page's keys.
pub fn step_stage(o: Owners<'static>, up: bool) {
    let present = |n: u32| o.race.shared.switches.borrow().course_present[n as usize] != 0;
    let now = chosen_stage();
    let found = (1..COURSES)
        .map(|k| {
            if up {
                (now + k) % COURSES
            } else {
                (now + COURSES - k) % COURSES
            }
        })
        .find(|&n| n >= FIRST_STAGE && present(n));
    if let Some(n) = found {
        CHOSEN.store(n, Ordering::Relaxed);
    }
}

/// A menu's frame: opens the editor if it was asked for; true if it ran.
pub fn serve(o: Owners<'static>) -> Result<bool, Refused> {
    if !WANTED.swap(false, Ordering::Relaxed) {
        return Ok(false);
    }
    let stage = chosen_stage();
    crate::program_log::log(&format!("editor: stage {stage} opened"));
    load::hold_raw(true);
    let result = crate::debug::dev_front_end::run_stage(o, stage, &|race, o| open(race, o, stage));
    load::hold_raw(false);
    state::close();
    crate::program_log::log("editor: closed");
    result.map(|()| true)
}

/// The editor's own state from the stage as it loaded.
fn begin(race: &Race, stage: u32) -> Result<Editor, Refused> {
    let raw = load::take_raw().ok_or(crate::errors::BadInput(
        "the stage's course file was not kept for the editor",
    ))?;
    let mut image = CourseImage::parse(&raw).map_err(|e| {
        crate::program_log::log(&format!("editor: the course file: {e}"));
        crate::errors::Recover("The course of the stage cannot be edited (see rc2k.log).")
    })?;
    let list_path = load::list_path(&race.course.level_paths().cdat_src_text());
    let list = load::read_list(&list_path)?.unwrap_or_else(|| EditList::new(stage));
    // The points the list already moves are where it puts them.
    for (&point, moved) in &list.moved {
        match image.points.get_mut(point as usize) {
            Some(at) if *at == moved.from => *at = moved.to,
            _ => {
                crate::program_log::log(&format!(
                    "editor: the mod's edit list moves point {point} from a place the course does not have it at"
                ));
                return Err(crate::errors::Recover(
                    "The mod's edit list does not fit the stage (see rc2k.log).",
                )
                .into());
            }
        }
    }
    let users = image.point_users();
    let mod_id = super::save::holder(stage).unwrap_or_else(|| "stage_edits".to_owned());
    let mut editor = Editor {
        stage,
        image,
        session: Session::new(list),
        camera: Camera {
            place: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
        },
        speed: FIRST_SPEED,
        hits: Vec::new(),
        picked: 0,
        facts: None,
        scene_stale: true,
        hidden: std::collections::BTreeSet::new(),
        mod_id,
        message: String::new(),
        behind_car: true,
        close: false,
        show_ghosts: true,
        users,
        selected: std::collections::BTreeSet::new(),
        mode: Mode::Faces,
        corner: None,
        drag: None,
        step: FIRST_STEP,
        snap: false,
        written: std::collections::BTreeSet::new(),
        points_stale: true,
        pad_seen: false,
        pad: PadTracker::new(),
    };
    if !editor.session.list().is_empty() {
        editor.message = format!(
            "{} face(s) already taken away and {} point(s) already moved by a mod",
            editor.session.list().removed.len(),
            editor.session.list().moved.len()
        );
    }
    Ok(editor)
}

fn open(race: &Race, o: Owners<'static>, stage: u32) -> Result<(), Refused> {
    state::open(begin(race, stage)?);
    // The panel is drawn by the debug UI's window.
    if !crate::debug::imgui_sdl::is_open() {
        crate::debug::overlay::toggle_ui();
    }
    editor_loop(race, o)
}

/// An engine turn (a whole number of 2^32 to the circle) from radians.
fn engine_turn(radians: f64) -> u32 {
    let turns = radians / std::f64::consts::TAU;
    (turns.rem_euclid(1.0) * 4_294_967_296.0) as u64 as u32
}

/// Radians from an engine turn.
fn radians_of(turn: u32) -> f64 {
    f64::from(turn) / 4_294_967_296.0 * std::f64::consts::TAU
}

/// The way the camera looks, from its yaw and pitch: x, y (up), z.
pub(super) fn forward(camera: &Camera) -> [f64; 3] {
    let (sy, cy) = portable::sin_cos(camera.yaw);
    let (sp, cp) = portable::sin_cos(camera.pitch);
    [sy * cp, sp, cy * cp]
}

/// The car's camera set to the editor's: what the frame draws the view from.
fn show_camera(race: &Race, camera: &Camera) {
    let car = &race.car_blocks().cars[0];
    for (k, v) in camera.place.iter().enumerate() {
        car.camera_position
            .set_bits_at(k, (v * f64::from(UNIT)).round() as i32 as u32);
    }
    car.camera_heading.set(engine_turn(camera.yaw));
    car.camera_pitch.set(engine_turn(PITCH_SIGN * camera.pitch));
    car.camera_roll_turn.set(0);
    car.camera_offset_turns.set_bits([0; 3]);
}

/// The camera put behind the first car, looking along it.
fn behind_car(race: &Race) -> Camera {
    let car = &race.car_blocks().cars[0];
    let at: [f64; 3] =
        std::array::from_fn(|k| f64::from(car.position.bits_at(k) as i32) / f64::from(UNIT));
    let yaw = radians_of(car.car_heading.get());
    let mut camera = Camera {
        place: at,
        yaw,
        pitch: -0.2,
    };
    let (sy, cy) = portable::sin_cos(yaw);
    camera.place[0] -= sy * BEHIND;
    camera.place[2] -= cy * BEHIND;
    camera.place[1] += ABOVE;
    camera
}

/// The surfaces the face's texture has (its record's four cells' surface kinds, once each).
fn surfaces(race: &Race, face: &FaceBytes) -> Vec<u8> {
    let tables = race.shared.buffers.polygon_tables();
    let mut kinds = Vec::new();
    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (_, _, cell) = rc2k_core::physics::ground::flip_cell_index(u32::from(face[0]), x, y);
        if let Ok(kind) =
            crate::scene::polygon::texture_info_byte(tables, u32::from(face[1]), 0x10 + cell)
            && !kinds.contains(&kind)
        {
            kinds.push(kind);
        }
    }
    kinds
}

/// What the panel says about a face, in words.
fn facts_of(race: &Race, editor: &Editor, face_number: u32) -> Option<Facts> {
    let face = editor.image.faces.get(face_number as usize)?;
    let surface_kinds = if face[0] < 0x10 {
        surfaces(race, face)
    } else {
        Vec::new()
    };
    let class = classify(&editor.image, face, surface_kinds.first().copied());
    let mut lines = vec![format!(
        "Stage {}, face {face_number}: {}{}",
        editor.stage,
        class.word(),
        if editor.session.is_removed(face_number) {
            " (taken away)"
        } else {
            ""
        }
    )];
    if face[0] < 0x10 {
        let bits = switches(face);
        let mut how = Vec::new();
        if bits & 0xC00 != 0 {
            how.push("solid wall");
        }
        if bits & 0x80 != 0 {
            how.push("the car does not drive on it");
        }
        if bits & 0x1000 != 0 {
            how.push("wet by the look");
        }
        lines.push(format!(
            "Type byte {}, texture {}{}, switches {bits:#06x}{}",
            face[0],
            face[1],
            if face[0x21] != 0 {
                format!(" and {} over it", face[0x21])
            } else {
                String::new()
            },
            if how.is_empty() {
                String::new()
            } else {
                format!(" ({})", how.join(", "))
            }
        ));
        let names: Vec<&str> = surface_kinds.iter().map(|&k| surface_name(k)).collect();
        lines.push(format!(
            "Surface: {}; {}",
            if names.is_empty() {
                "unknown".to_owned()
            } else {
                names.join(", ")
            },
            flatness(&editor.image, face).map_or_else(
                || "no area".to_owned(),
                |f| format!(
                    "{:.0} degrees from flat",
                    portable::atan2((1.0 - f * f).max(0.0).sqrt(), f).to_degrees()
                )
            )
        ));
    } else {
        lines.push(format!("Type byte {}, kind {}", face[0], face[1]));
        lines.push(
            "A marker: it can be moved (its point) but not taken away (only drawn faces are)."
                .to_owned(),
        );
    }
    Some(Facts {
        face: face_number,
        lines,
    })
}

/// The scene made to show the edits: a face taken away is given the type byte nothing draws,
/// a face put back its own.
fn show_edits(race: &Race, editor: &mut Editor) -> Result<(), Refused> {
    let away: std::collections::BTreeSet<u32> =
        editor.session.list().removed.keys().copied().collect();
    let course = race.course.reads();
    let write = |face: u32, byte: u8| {
        crate::race::course_places::write_face_field::<u8>(course, face, 0, byte)
    };
    for &face in away.difference(&editor.hidden) {
        write(face, HIDDEN)?;
    }
    for &face in editor.hidden.difference(&away) {
        let original = editor.image.faces.get(face as usize).map_or(0, |f| f[0]);
        write(face, original)?;
    }
    editor.hidden = away;
    editor.scene_stale = false;
    Ok(())
}

/// The scene's points made to show the points as they are now (a drag in progress included).
fn show_points(race: &Race, editor: &mut Editor) -> Result<(), Refused> {
    let mut now: std::collections::BTreeSet<u32> =
        editor.session.list().moved.keys().copied().collect();
    if let Some(drag) = &editor.drag {
        now.extend(drag.points.iter().map(|(p, _)| *p));
    }
    let course = race.course.reads();
    for &point in now.union(&editor.written) {
        let Some(at) = editor.shown(point) else {
            continue;
        };
        for (k, v) in at.iter().enumerate() {
            crate::race::scene_points::put_point_word(
                course,
                &crate::race::scene_points::no_own(),
                point,
                k as u32,
                *v as u32,
            )?;
        }
    }
    editor.written = now;
    editor.points_stale = false;
    Ok(())
}

/// The gamepad's turn in a frame: the camera flown and turned by the sticks, the buttons doing what
/// the keys do.
fn take_pad(o: Owners<'static>, editor: &mut Editor, seconds: f64) {
    let state = crate::platform::input::editor_pad();
    editor.pad_seen = state.is_some();
    let PadActions {
        fly,
        look,
        pick,
        remove,
        next_face,
        mode,
        undo,
        redo,
        nudge,
        next_speed,
        save,
        close,
    } = editor.pad.update(&state.unwrap_or_default());
    let speed = SPEEDS[editor.speed] * seconds;
    let ahead = forward(&editor.camera);
    let (sy, cy) = portable::sin_cos(editor.camera.yaw);
    let right = [cy, 0.0, -sy];
    for k in 0..3 {
        editor.camera.place[k] += speed
            * (f64::from(fly[0]) * right[k]
                + f64::from(fly[2]) * ahead[k]
                + if k == 1 { f64::from(fly[1]) } else { 0.0 });
    }
    editor.camera.yaw += f64::from(look[0]) * PAD_TURN * seconds;
    editor.camera.pitch += f64::from(look[1]) * PAD_TURN * seconds;
    if pick && editor.drag.is_none() {
        let (width, height) = crate::shell::frame::screen_size(o.system);
        if let Some(projection) = crate::debug::ui::projection() {
            let centre = [f64::from(width) / 2.0, f64::from(height) / 2.0];
            let corner = editor.mode == Mode::Corner
                && super::panel::corner_at_centre(editor, &projection, centre);
            if corner {
                editor.message = format!("corner point {} chosen", editor.corner.unwrap_or(0));
            } else {
                super::panel::pick_at(editor, &projection, centre, false);
            }
        }
    }
    if remove {
        super::panel::toggle_removed(editor);
    }
    if next_face {
        super::panel::next_hit(editor);
    }
    if mode {
        super::panel::switch_mode(editor);
    }
    if undo {
        super::panel::undo(editor);
    }
    if redo {
        super::panel::redo(editor);
    }
    if nudge != [0; 3] {
        super::panel::nudge(editor, nudge, false);
    }
    if next_speed {
        editor.speed = (editor.speed + 1) % SPEEDS.len();
    }
    if save {
        super::panel::save_now(editor);
    }
    if close {
        editor.close = true;
    }
}

/// The keys of the editor, once a frame.
fn take_keys(o: Owners<'static>, editor: &mut Editor, seconds: f64) {
    let devices = &o.input.devices;
    let down = |k: usize| devices.keys_now.get(k) != 0;
    let pressed = |k: usize| devices.keys_pressed.get(k) & 1 != 0;
    let control = down(key::CONTROL);
    if pressed(key::ESCAPE) {
        if editor.drag.is_some() {
            super::panel::cancel_drag(editor);
        } else {
            editor.close = true;
        }
    }
    if !control {
        let speed = SPEEDS[editor.speed] * if down(key::SHIFT) { SHIFT_FACTOR } else { 1.0 };
        let ahead = forward(&editor.camera);
        let (sy, cy) = portable::sin_cos(editor.camera.yaw);
        // Right of the way the camera looks, level.
        let right = [cy, 0.0, -sy];
        let mut step = [0.0f64; 3];
        let mut add = |on: bool, by: [f64; 3], sign: f64| {
            if on {
                for k in 0..3 {
                    step[k] += by[k] * sign;
                }
            }
        };
        add(down(key::W), ahead, 1.0);
        add(down(key::S), ahead, -1.0);
        add(down(key::D), right, 1.0);
        add(down(key::A), right, -1.0);
        add(down(key::E), [0.0, 1.0, 0.0], 1.0);
        add(down(key::Q), [0.0, 1.0, 0.0], -1.0);
        for k in 0..3 {
            editor.camera.place[k] += step[k] * speed * seconds;
        }
        if pressed(key::C) {
            editor.behind_car = true;
        }
        if pressed(key::RIGHT_BRACKET) && editor.speed + 1 < SPEEDS.len() {
            editor.speed += 1;
        }
        if pressed(key::LEFT_BRACKET) && editor.speed > 0 {
            editor.speed -= 1;
        }
        if pressed(key::DELETE) {
            super::panel::toggle_removed(editor);
        }
        if pressed(key::TAB) {
            super::panel::next_hit(editor);
        }
        // The arrow keys nudge in the course's axes (x right and z ahead when the camera looks along z),
        // Page Up and Down in y; Shift makes it ten steps.
        let arrow =
            |plus: usize, minus: usize| i32::from(pressed(plus)) - i32::from(pressed(minus));
        let nudge = [
            arrow(key::RIGHT, key::LEFT),
            arrow(key::PAGE_UP, key::PAGE_DOWN),
            arrow(key::UP, key::DOWN),
        ];
        if nudge != [0; 3] {
            super::panel::nudge(editor, nudge, down(key::SHIFT));
        }
    } else {
        if pressed(key::Z) {
            super::panel::undo(editor);
        }
        if pressed(key::Y) {
            super::panel::redo(editor);
        }
        if pressed(key::S) {
            super::panel::save_now(editor);
        }
    }
    editor.camera.pitch = editor.camera.pitch.clamp(-MOST_PITCH, MOST_PITCH);
}

/// The editor's loop with the race's HUD off (the countdown, the clock, the gauges, the map): the
/// race's own "no place" state, which its panel and mirror are not drawn in, is set for the loop.
fn editor_loop(race: &Race, o: Owners<'static>) -> Result<(), Refused> {
    race.replay.finish_mut().no_place = 1;
    let result = frames(race, o);
    race.replay.finish_mut().no_place = 0;
    result
}

fn frames(race: &Race, o: Owners<'static>) -> Result<(), Refused> {
    let system = o.system;
    for c in 0..8 {
        race.car_blocks().cars[c as usize].reset_marker.set(10);
    }
    system.window_loop().paused.set(0);
    race.shared.vars.get().scene_switch.set(0);
    crate::drive::race_parts::restart_clock(race, &system.session.picture_clock);
    let mut last = Instant::now();
    loop {
        crate::drive::race_parts::restart_clock(race, &system.session.picture_clock);
        if system.session.flags.window_active.get() == 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            last = Instant::now();
            continue;
        }
        crate::drive::race_parts::input_update(o);
        let seconds = last.elapsed().as_secs_f64().min(LONGEST_FRAME);
        last = Instant::now();
        {
            let mut guard = state::lock();
            let Some(editor) = guard.as_mut() else {
                return Ok(());
            };
            take_keys(o, editor, seconds);
            take_pad(o, editor, seconds);
            editor.camera.pitch = editor.camera.pitch.clamp(-MOST_PITCH, MOST_PITCH);
            if editor.close {
                return Ok(());
            }
            if editor.behind_car {
                editor.camera = behind_car(race);
                editor.behind_car = false;
            }
            if editor.scene_stale {
                show_edits(race, editor)?;
            }
            if editor.points_stale {
                show_points(race, editor)?;
            }
            editor.facts = editor.picked_face().and_then(|f| facts_of(race, editor, f));
            show_camera(race, &editor.camera);
        }
        crate::drive::race_parts::race_frame(race, o)?;
    }
}
