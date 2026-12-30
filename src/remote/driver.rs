//! The test driver behind the `remote` door (cargo feature `remote`; shipped builds have none,
//! see `off.rs`). `RC2K_REMOTE` names a folder. `tools/remote.py` renames a file of commands to `cmd` in
//! it; each is run at the next pump and answered with a line in `reply`, `<id> <answer>`.
//! Keys and buttons are SDL events, so they take the path real ones take.
//!
//! ```text
//! <id> key <scancode name> <ms>      a press of ms (a letter, digit or space also typed into a field being edited)
//! <id> down|up <scancode name>       held until told
//! <id> pad <button name> <ms>        a gamepad button (the menus' side)
//! <id> joy attach                    a plain stand-in stick plugged in (4 axes, 17
//!                                    buttons, 1 hat; USB ids 0x1209 / 0x5253)
//! <id> joy axis <n> <value>          its axis n set (-32768 .. 32767)
//! <id> joy button <n> <0|1>          its button n let go or pressed
//! <id> joy detach                    the stick unplugged
//! <id> gamepad attach|axis|button|detach   a stand-in gamepad in SDL's standard layout, set the same way
//! <id> shot <name>                   the next frame to <name>.raw, BGRA; answers its size
//! <id> window <w> <h>                the window's size set (its frames are shown scaled in it)
//! <id> wshot <name>                  the window's own pixels (what the player sees) to <name>.raw, BGRA
//! <id> state                         frames, race flag, menu, highlighted item
//! <id> follow ...                    the car driven along a path (`follow.rs`)
//! <id> quit                          as closing the window
//! ```
//!
//! `RC2K_HELD_SHOTS` (frame numbers, comma-separated; with `RC2K_HELD_RACE`): the frame shown after
//! each of those frames of the held race (the race's first frame is 1) is saved as
//! `held_<number>.raw`, the same picture in every run of the race.
//!
//! `RC2K_SHOT_CLOCKS` (car 0's replay clocks, comma-separated): playing a replay, the frame
//! drawn after each of those ticks is saved as `replay_<clock>.raw` (BGRA; its size in
//! `reply`). From the replay's stage load on, the game's clock is the one it keeps for
//! recording a replay as pictures (`VIEWER_PANEL.picture_clock`), 10 ms a drawn frame
//! (`shots_loading`, `shot_frame_drawn`), and the random numbers start from one state, so the
//! picture is the same from run to run (the picture check, `scratchpad/shots.sh`).

use crate::gfx::owner::Gfx;
use crate::memory::plain_floats::FloatRow;
use crate::menu::owner::Menus;
use crate::owners::Owners;
use crate::platform::ffi::sdl_input;
use crate::race::owner::Race;
use crate::race::owner_course::Course;
use std::borrow::Cow;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

fn folder() -> Option<&'static PathBuf> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| std::env::var_os("RC2K_REMOTE").map(PathBuf::from))
        .as_ref()
}

enum Release {
    Key(sdl_input::Scancode),
    Pad(sdl_input::GamepadButton),
}

#[derive(Default)]
struct Pending {
    /// The keys and buttons to let go, with the game's clock value (`tick_count`) they are due at.
    releases: Vec<(u32, Release)>,
    shot: Option<(String, String)>,
    /// The window's picture asked for: the command's id and the file's name.
    window_shot: Option<(String, String)>,
}

fn pending() -> std::sync::MutexGuard<'static, Pending> {
    static PENDING: OnceLock<Mutex<Pending>> = OnceLock::new();
    PENDING
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The stand-in camera's frame (set by `camframe`).
fn fake_frame() -> std::sync::MutexGuard<'static, Option<crate::platform::ffi::sdl_camera::Frame>> {
    static FRAME: Mutex<Option<crate::platform::ffi::sdl_camera::Frame>> = Mutex::new(None);
    FRAME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether the save code page has a stand-in camera (`RC2K_FAKE_CAMERA` set): a test cannot
/// have a real one.
pub fn fake_camera() -> bool {
    std::env::var_os("RC2K_FAKE_CAMERA").is_some()
}

/// How many stand-in cameras there are (`RC2K_FAKE_CAMERA_COUNT`, at least one): the odd ones
/// face the user.
pub fn fake_camera_count() -> usize {
    std::env::var("RC2K_FAKE_CAMERA_COUNT")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1)
        .max(1)
}

/// The stand-in camera's frame.
pub fn fake_camera_frame() -> Option<crate::platform::ffi::sdl_camera::Frame> {
    fake_frame()
        .as_ref()
        .map(|f| crate::platform::ffi::sdl_camera::Frame {
            width: f.width,
            height: f.height,
            rgba: f.rgba.clone(),
            facing_user: f.facing_user,
        })
}

/// A binary PGM ("P5 w h 255" and the grey bytes) as an RGBA frame.
fn load_pgm(path: &str) -> Option<crate::platform::ffi::sdl_camera::Frame> {
    let data = std::fs::read(path).ok()?;
    let mut at = 0;
    let mut words = Vec::new();
    while words.len() < 4 {
        while data.get(at)?.is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while !data.get(at)?.is_ascii_whitespace() {
            at += 1;
        }
        words.push(std::str::from_utf8(&data[start..at]).ok()?.to_owned());
    }
    at += 1;
    let (w, h): (usize, usize) = (words[1].parse().ok()?, words[2].parse().ok()?);
    let grey = data.get(at..at.checked_add(w.checked_mul(h)?)?)?;
    let rgba = match fake_layout() {
        // The picture as a camera of that format would send it, with padded rows, read back
        // by the conversion the real camera's frames go through.
        Some(layout) => {
            let (bytes, pitch) = encode_grey(layout, w, h, grey);
            rc2k_core::gfx::camera_frame::to_rgba(layout, w, h, pitch, &bytes)?
        }
        None => grey.iter().flat_map(|&g| [g, g, g, 255]).collect(),
    };
    Some(crate::platform::ffi::sdl_camera::Frame {
        width: w,
        height: h,
        rgba,
        facing_user: std::env::var_os("RC2K_FAKE_CAMERA_FACING_USER").is_some(),
    })
}

/// The pixel layout `RC2K_FAKE_CAMERA` names (`rgba`, `bgra`, `rgb24`, `yuy2`, `yvyu`, `uyvy`,
/// `nv12`, `nv21`, `i420`, `yv12`); none for another value (frames then go in as RGBA).
fn fake_layout() -> Option<rc2k_core::gfx::camera_frame::Layout> {
    use rc2k_core::gfx::camera_frame::Layout;
    let name = std::env::var("RC2K_FAKE_CAMERA").ok()?;
    Some(match name.to_ascii_lowercase().as_str() {
        "rgba" => Layout::Packed32 { r: 0, g: 1, b: 2 },
        "bgra" => Layout::Packed32 { r: 2, g: 1, b: 0 },
        "rgb24" => Layout::Rgb24 { r: 0, g: 1, b: 2 },
        "yuy2" => Layout::Yuy2,
        "yvyu" => Layout::Yvyu,
        "uyvy" => Layout::Uyvy,
        "nv12" => Layout::Nv12,
        "nv21" => Layout::Nv21,
        "i420" => Layout::I420,
        "yv12" => Layout::Yv12,
        _ => return None,
    })
}

/// A grey picture in `layout`, rows padded by 8 bytes (as a camera's often are), and the pitch.
fn encode_grey(
    layout: rc2k_core::gfx::camera_frame::Layout,
    w: usize,
    h: usize,
    grey: &[u8],
) -> (Vec<u8>, usize) {
    use rc2k_core::gfx::camera_frame::Layout;
    let luma = |g: u8| (16 + u32::from(g) * 219 / 255) as u8;
    let (even_w, even_h) = (w.div_ceil(2) * 2, h.div_ceil(2) * 2);
    let at = |x: usize, y: usize| grey[y.min(h - 1) * w + x.min(w - 1)];
    match layout {
        Layout::Rgb24 { .. } | Layout::Packed32 { .. } => {
            let bytes = if matches!(layout, Layout::Rgb24 { .. }) {
                3
            } else {
                4
            };
            let pitch = w * bytes + 8;
            let mut out = vec![0x55; pitch * h];
            for y in 0..h {
                for x in 0..w {
                    out[y * pitch + x * bytes..y * pitch + x * bytes + 3].fill(at(x, y));
                }
            }
            (out, pitch)
        }
        Layout::Yuy2 | Layout::Yvyu | Layout::Uyvy => {
            let pitch = even_w * 2 + 8;
            let mut out = vec![0x55; pitch * h];
            for y in 0..h {
                for x in (0..even_w).step_by(2) {
                    let (a, b) = (luma(at(x, y)), luma(at(x + 1, y)));
                    let q = match layout {
                        Layout::Uyvy => [128, a, 128, b],
                        _ => [a, 128, b, 128],
                    };
                    out[y * pitch + x * 2..y * pitch + x * 2 + 4].copy_from_slice(&q);
                }
            }
            (out, pitch)
        }
        _ => {
            let pitch = even_w + 8;
            let cp = pitch.div_ceil(2);
            let chroma_rows = even_h / 2;
            let total = match layout {
                Layout::Nv12 | Layout::Nv21 => pitch * h + pitch * chroma_rows,
                _ => pitch * h + 2 * cp * chroma_rows,
            };
            let mut out = vec![128; total];
            for y in 0..h {
                for x in 0..w {
                    out[y * pitch + x] = luma(grey[y * w + x]);
                }
            }
            (out, pitch)
        }
    }
}

fn reply(id: &str, answer: &str) {
    let Some(folder) = folder() else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("reply"))
    {
        let _ = writeln!(file, "{id} {answer}");
    }
}

fn key(scancode: sdl_input::Scancode, down: bool) {
    sdl_input::push_key_event(scancode, down);
}

/// The character a key named `name` types (letters in lower case, digits, space, the slash), if any.
fn typed_char(name: &str) -> Option<char> {
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
        _ if name.eq_ignore_ascii_case("space") => Some(' '),
        _ if name == "/" => Some('/'),
        _ => None,
    }
}

fn pad(button: sdl_input::GamepadButton, down: bool) {
    sdl_input::push_gamepad_button_event(button, down);
}

/// The stand-in stick (`joy attach`): its id and its handle, open for setting its values.
static STICK: Mutex<Option<(sdl_input::JoystickId, sdl_input::Joystick)>> = Mutex::new(None);

/// `RC2K_REMOTE_STICK`: the stand-in stick plugged in as SDL's joysticks start, so the game
/// lists it with the others at its start, with `wheel` as a steering wheel (`joy attach` later is a pad plugged in while it runs).
pub fn stick_at_start() {
    let Some(kind) = std::env::var_os("RC2K_REMOTE_STICK") else {
        return;
    };
    if folder().is_some() {
        let answer = if kind == "wheel" {
            stick(&["attach", "wheel"])
        } else {
            stick(&["attach"])
        };
        crate::program_log::log(&format!(
            "remote: the stand-in stick plugged in at the start: {}",
            answer.unwrap_or_else(|| "failed".to_string())
        ));
    }
}

/// The stand-in gamepad (`gamepad attach`): its id and its handle, open for setting its values.
static GAMEPAD: Mutex<Option<(sdl_input::JoystickId, sdl_input::Joystick)>> = Mutex::new(None);

/// The stand-in gamepad's commands: `attach`, `axis n v`, `button n 0|1`, `detach` (SDL's gamepad
/// axis and button numbers; a trigger rests at -32768).
fn gamepad(words: &[&str]) -> Option<String> {
    let mut held = GAMEPAD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match words {
        ["attach"] if held.is_none() => {
            let id = sdl_input::attach_virtual_gamepad(0x1209, 0x5254, c"Stand-in gamepad")?;
            let joystick = sdl_input::Joystick::open(id)?;
            *held = Some((id, joystick));
            Some("ok".to_string())
        }
        ["axis", n, value] => {
            let (_, joystick) = held.as_ref()?;
            joystick
                .set_virtual_axis(n.parse().ok()?, value.parse().ok()?)
                .then(|| "ok".to_string())
        }
        ["button", n, down @ ("0" | "1")] => {
            let (_, joystick) = held.as_ref()?;
            joystick
                .set_virtual_button(n.parse().ok()?, *down == "1")
                .then(|| "ok".to_string())
        }
        ["detach"] => {
            let (id, joystick) = held.take()?;
            drop(joystick);
            sdl_input::detach_virtual_stick(id).then(|| "ok".to_string())
        }
        _ => None,
    }
}

fn stick(words: &[&str]) -> Option<String> {
    let mut held = STICK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match words {
        ["attach", kind @ ..] if held.is_none() && matches!(kind, [] | ["wheel"]) => {
            let wheel = !kind.is_empty();
            let id = sdl_input::attach_virtual_stick(4, 17, 1, 0x1209, 0x5253, wheel)?;
            let joystick = sdl_input::Joystick::open(id)?;
            *held = Some((id, joystick));
            Some("ok".to_string())
        }
        ["axis", n, value] => {
            let (_, joystick) = held.as_ref()?;
            joystick
                .set_virtual_axis(n.parse().ok()?, value.parse().ok()?)
                .then(|| "ok".to_string())
        }
        ["button", n, down @ ("0" | "1")] => {
            let (_, joystick) = held.as_ref()?;
            joystick
                .set_virtual_button(n.parse().ok()?, *down == "1")
                .then(|| "ok".to_string())
        }
        ["rumble"] => {
            let v = sdl_input::VIRTUAL_RUMBLE.load(std::sync::atomic::Ordering::Relaxed);
            Some(format!("{} {}", v >> 16, v & 0xFFFF))
        }
        ["detach"] => {
            let (id, joystick) = held.take()?;
            drop(joystick);
            sdl_input::detach_virtual_stick(id).then(|| "ok".to_string())
        }
        _ => None,
    }
}

fn scancode(name: &str) -> Option<sdl_input::Scancode> {
    // The commands' words are split at spaces: an underscore stands for one ("Keypad_0").
    sdl_input::scancode_from_name(&name.replace('_', " "))
}

fn button(name: &str) -> Option<sdl_input::GamepadButton> {
    sdl_input::gamepad_button_from_name(name)
}

/// A file the game opens, listed in `opened` for tests that damage what is read.
pub fn note_open(path: &[u8]) {
    use std::io::Write;
    if let Some(folder) = folder()
        && let Ok(mut list) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder.join("opened"))
    {
        let _ = list.write_all(path);
        let _ = list.write_all(b"\n");
    }
}

/// The car `state` reports: the viewed car's block in a race. With several cars the work car
/// holds whichever was stepped last between frames.
fn driven_car(race: &Race, course: &Course) -> crate::physics::car_store::Car {
    let viewed = crate::race::blocks_store::CarBlocks::index_of(race.shared.view().view_blocks[0]);
    match viewed {
        Some(n) if course.in_race() => race.car_blocks().cars[n].clone(),
        _ => race.shared.car().clone(),
    }
}

/// Sets the driven car's time left (the car `driven_car` names).
fn set_driven_time_left(race: &Race, course: &Course, value: u32) {
    let viewed = crate::race::blocks_store::CarBlocks::index_of(race.shared.view().view_blocks[0]);
    match viewed {
        Some(n) if course.in_race() => race.car_blocks_mut().cars[n].time_left = value,
        _ => race.shared.car_mut().time_left = value,
    }
}

/// Sets the driven car's stage time (hundredths of a second, the race clock the HUD shows).
fn set_driven_stage_time(race: &Race, course: &Course, value: u32) {
    let viewed = crate::race::blocks_store::CarBlocks::index_of(race.shared.view().view_blocks[0]);
    match viewed {
        Some(n) if course.in_race() => race.car_blocks_mut().cars[n].stage_time = value,
        _ => race.shared.car_mut().stage_time = value,
    }
}

/// The course faces the car has touched (the lit list), one per `;`: the face (and how often it is
/// listed), its object slot,
/// the object's kind and that kind's contact kind, the moving bytes (turn 9, 0x11 count, 0x12 way,
/// 0x13 tilt) and the offset the face has been moved by (x, z, whole units); for the checks of what
/// a touch does to each kind of object.
fn lit_faces(o: &Owners<'static>, course: &Course) -> String {
    use crate::race::course_places::face_field;
    let race = o.race;
    let count = race.physics.lit_faces.borrow().count.min(0x100);
    let listed: Vec<u32> = race.physics.lit_faces.borrow().faces[..count as usize].to_vec();
    let mut lines = Vec::new();
    // A face a car stays in is listed again every step: each is told once, with how often.
    let mut told: Vec<u32> = Vec::new();
    for &face in &listed {
        if told.contains(&face) {
            continue;
        }
        told.push(face);
        let times = listed.iter().filter(|&&f| f == face).count();
        let byte = |at: u32| face_field::<u8>(course.reads(), face, at).unwrap_or(0xFF);
        let word = |at: u32| face_field::<u32>(course.reads(), face, at).unwrap_or(0) as i32;
        let slot = u32::from(byte(1));
        let kind: u32 = o.scene.objects.tables.borrow().object_kind(slot);
        let contact = crate::scene::polygon::material_run_byte(race.polygon_tables(), kind, 0x1C)
            .unwrap_or(0xFF);
        lines.push(format!(
            "face {face} x{times} slot {slot} kind {kind} contact {contact} turn {} count {} way {} tilt {} moved {:.2},{:.2}",
            byte(9),
            byte(0x11),
            byte(0x12),
            byte(0x13),
            f64::from(word(0x30)) / 65536.0,
            f64::from(word(0x38)) / 65536.0,
        ));
    }
    format!("lit={count} {}", lines.join("; "))
}

fn state(o: &Owners<'static>, course: &Course) -> String {
    let race = o.race;
    let screens = &o.menus.screens;
    #[allow(non_snake_case)]
    let CAR = driven_car(race, course);
    let at = CAR.checkpoint as usize;
    // The stage line ahead, for `tools/remote.py pilot`.
    let (ahead_map, near_map) = race.checkpoints().read(|tables| {
        let last = tables.map_x.len() - 1;
        let (ahead, near) = ((at + LOOK_AHEAD).min(last), (at + LOOK_NEAR).min(last));
        (
            (tables.map_x[ahead] as i32, tables.map_y[ahead] as i32),
            (tables.map_x[near] as i32, tables.map_y[near] as i32),
        )
    });
    format!(
        "renderer={:?} frames={} screen_frames={} race={} menu={:?} item={} focused={} speed={:.0} time={} splits={} finished={} stuck={} checkpoints={} checkpoint={} map={},{} target={},{} near={},{} channels={} mix={} heading={} gear={} box={} driver={} controls={},{},{},{},{},{} matrix={} cars={} shown={} throttle={} wear={:.8},{:.8},{} pos={:.2},{:.2},{:.2} camera={:.2},{:.2},{:.2},{:.2},{:.2} velocity={:.2},{:.2},{:.2} off={},{},{},{} surface={},{},{},{},{} arcade={},{},{},{},{},{}",
        crate::render::running_wish(),
        o.gfx.drawing.draw_surface.frames.get(),
        screen_frames(o.gfx),
        u32::from(course.in_race()),
        screens.loop_flags.menu.get().ok(),
        screens.loop_flags.read().item,
        u32::from(o.system.session.flags.window_focused.is_set()),
        CAR.speed,
        CAR.stage_time,
        CAR.splits_passed,
        CAR.finish_flag,
        CAR.stuck_count,
        race.shared.vars().checkpoint_count,
        at,
        CAR.map_place[0] as i32,
        CAR.map_place[1] as i32,
        ahead_map.0,
        ahead_map.1,
        near_map.0,
        near_map.1,
        o.audio
            .state
            .facts
            .channels_used
            .load(std::sync::atomic::Ordering::Relaxed),
        LAST_PEAK.swap(0, std::sync::atomic::Ordering::Relaxed),
        CAR.car_heading as i32,
        CAR.gear,
        CAR.gearbox_kind.word(),
        CAR.driver_kind.word(),
        race.shared.run().gear_inputs.steer as i32,
        race.shared.run().gear_inputs.first,
        race.shared.run().gear_inputs.second,
        race.shared.run().gear_inputs.hold,
        race.shared.run().gear_inputs.gear_up,
        race.shared.run().gear_inputs.gear_down,
        CAR.crash_matrix[..12]
            .iter()
            .map(|value| format!("{value:.2}"))
            .collect::<Vec<_>>()
            .join(","),
        // The players' cars and the car the car choice shows, for the menus' checks.
        (0..crate::game_data::player::PLAYERS)
            .filter_map(|p| crate::game_data::player::player(&o.data.slots, p))
            .map(|p| p.get().car_number.to_string())
            .collect::<Vec<_>>()
            .join(","),
        screens.event.read().shown.car,
        CAR.input_throttle,
        // The engine's and the first tyre's wear, and the tyre kind (for the checks of a course's
        // wear and tyre rules).
        CAR.engine_damage,
        CAR.tyre_wears[0],
        CAR.tyre_kind.map_or(-1, |kind| kind as i32),
        // The car's place (metres) and velocity, and whether the front, rear, driven and all
        // wheels are off the ground (for the checks of how a road is driven).
        f64::from(CAR.position.bits_at(0) as i32) / 65536.0,
        f64::from(CAR.position.bits_at(1) as i32) / 65536.0,
        f64::from(CAR.position.bits_at(2) as i32) / 65536.0,
        // The camera's place (metres), heading and pitch (degrees).
        f64::from(CAR.camera_position[0].to_bits() as i32) / 65536.0,
        f64::from(CAR.camera_position[1].to_bits() as i32) / 65536.0,
        f64::from(CAR.camera_position[2].to_bits() as i32) / 65536.0,
        f64::from(CAR.camera_heading) / 4_294_967_296.0 * 360.0,
        f64::from(CAR.camera_pitch) / 4_294_967_296.0 * 360.0,
        CAR.velocity[0],
        CAR.velocity[1],
        CAR.velocity[2],
        u32::from(CAR.front_wheels_off),
        u32::from(CAR.rear_wheels_off),
        u32::from(CAR.driven_wheels_off),
        u32::from(CAR.all_wheels_off),
        // The surface kind under each of the car's five ground points (the four wheels, then the
        // centre): 5 is water (for the checks of a ford).
        CAR.wheel_surface_a[0],
        CAR.wheel_surface_a[1],
        CAR.wheel_surface_a[2],
        CAR.wheel_surface_a[3],
        CAR.wheel_surface_a[4],
        // The arcade's figures (for the checks of a level's end): the countdown, the place, the
        // counters of a car that stands with a failed drive train or out of time, the drive train
        // failed, and the car's outcome word.
        CAR.time_left,
        CAR.mode2_place,
        CAR.started_stand_timer,
        CAR.go_stand_timer,
        u32::from(CAR.damage_failed),
        CAR.stop_state.word() as i32
    )
}

/// The cars of the race in progress.
fn race_cars(race: &Race) -> Vec<crate::physics::car_store::Car> {
    let n = (race.shared.view().race_cars as usize).min(8);
    race.car_blocks().cars[..n].to_vec()
}

/// The lobby chat box's text as the player sees it: its lines joined by `|`.
fn chat_lines(o: &Owners<'static>) -> String {
    let chat = o.net.lobby().chat.read();
    let end = chat.iter().position(|&b| b == 0).unwrap_or(chat.len());
    rc2k_core::strings::letters::text_of(&chat[..end])
        .split('\n')
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("|")
}

/// How many checkpoints ahead `state`'s target is.
const LOOK_AHEAD: usize = 12;
/// And its near target, for a slow car in a sharp turn.
const LOOK_NEAR: usize = 4;

fn run(o: &Owners<'static>, line: &str) {
    let course = &o.race.course;
    let words: Vec<&str> = line.split_whitespace().collect();
    let [id, command, rest @ ..] = &words[..] else {
        return;
    };
    // When a key or button is let go: its hold in the game's clock, which a held race counts in
    // frames and `RC2K_SPEED` runs fast, so a hold lasts the same number of game ticks at any speed.
    let due = |w: Option<&&str>| {
        crate::clock::tick_count::tick_count(&o.system.session.picture_clock)
            .after(w.and_then(|m| m.parse().ok()).unwrap_or(100))
            .get()
    };
    let answer = match (*command, rest) {
        // The arcade's countdown, so a test can reach a level's end whatever the pilot's pace.
        ("time", [n]) => n.parse().ok().map(|n: u32| {
            set_driven_time_left(o.race, course, n);
            "ok".to_string()
        }),
        // Ghost mode for this machine's races, so a test can see cars pass through each other
        // and be drawn see-through without a network session (which alone sets it for
        // players): switched in the race in hand, and kept for the races started after it,
        // whose replays then keep it (a replay's header is written as its race starts).
        ("ghost", [on @ ("on" | "off")]) => {
            let on = *on == "on";
            LOCAL_GHOST.store(on, std::sync::atomic::Ordering::Relaxed);
            o.race
                .shared
                .ghost_cars
                .store(on, std::sync::atomic::Ordering::Relaxed);
            Some("ok".to_string())
        }
        // The race clock put at a time (in hundredths), so a test can see times past an hour.
        ("clock", [n]) => n.parse().ok().map(|n: u32| {
            set_driven_stage_time(o.race, course, n);
            "ok".to_string()
        }),
        // The viewed car hurt, so a test can see its parts come off and its body crumple: the four
        // parts that fall when hit come off at the coming steps, and the eight octant marks are put
        // at the given share (0 to 1, default 0.8), `tools/remote.py hurt`.
        ("hurt", args) if args.len() <= 1 => {
            let share = args.first().map_or(Some(0.8), |w| w.parse::<f32>().ok());
            share.filter(|s| (0.0..=1.0).contains(s)).map(|share| {
                let viewed = crate::race::blocks_store::CarBlocks::index_of(
                    o.race.shared.view().view_blocks[0],
                );
                match viewed {
                    Some(n) if course.in_race() => {
                        let mut blocks = o.race.car_blocks_mut();
                        let car = &mut blocks.cars[n];
                        crate::physics::drop_hit_parts::force_drops(4);
                        car.impact_octant_marks = [share; 8];
                        format!("ok car {} parts {:#x}", car.car_kind, car.parts_present)
                    }
                    _ => "error: no race".to_string(),
                }
            })
        }
        // `ctrl+S`: the key with Ctrl held, as a keyboard's chord.
        ("key", [chord, tail @ ..]) if chord.to_ascii_lowercase().starts_with("ctrl+") => {
            let name = &chord["ctrl+".len()..];
            scancode(name)
                .zip(scancode("Left_Ctrl"))
                .map(|(code, ctrl)| {
                    key(ctrl, true);
                    key(code, true);
                    let due = due(tail.first());
                    pending().releases.push((due, Release::Key(code)));
                    pending().releases.push((due, Release::Key(ctrl)));
                    "ok".to_string()
                })
        }
        ("key", [name, tail @ ..]) => scancode(name).map(|code| {
            key(code, true);
            // A real keyboard's key also gives SDL's text event, which a pushed key does not: a
            // field being edited takes its characters from that.
            if let Some(c) = typed_char(name) {
                crate::input::typed_text::typed_by_keyboard(&c.to_string());
            }
            pending()
                .releases
                .push((due(tail.first()), Release::Key(code)));
            "ok".to_string()
        }),
        // Text as a keyboard's input method or a screen keyboard gives it: the words joined by
        // single spaces, taken by the field being edited (accented letters included).
        ("text", words) if !words.is_empty() => {
            crate::input::typed_text::typed_by_keyboard(&words.join(" "));
            Some("ok".to_string())
        }
        // Text typed at the window as SDL's text event gives it: taken by a field of the debug
        // window that is being edited.
        ("uitext", words) if !words.is_empty() => {
            sdl_input::push_text_event(&words.join(" "));
            Some("ok".to_string())
        }
        // The mouse at a place of the window, with a button (1 left, 3 right) down or up there.
        ("mouse", [x, y, tail @ ..]) => {
            x.parse::<f32>()
                .ok()
                .zip(y.parse::<f32>().ok())
                .and_then(|(x, y)| {
                    sdl_input::push_mouse_motion_event(x, y);
                    match tail {
                        [] => Some("ok".to_string()),
                        [button, state @ ("down" | "up")] => button.parse::<u8>().ok().map(|b| {
                            sdl_input::push_mouse_button_event(b, *state == "down", x, y);
                            "ok".to_string()
                        }),
                        _ => None,
                    }
                })
        }
        // The mouse wheel turned by so many notches (negative: toward the user).
        ("wheel", [notches]) => notches.parse::<f32>().ok().map(|n| {
            sdl_input::push_mouse_wheel_event(n);
            "ok".to_string()
        }),
        ("down" | "up", [name]) => scancode(name).map(|code| {
            key(code, *command == "down");
            "ok".to_string()
        }),
        ("pad", [name, tail @ ..]) => button(name).map(|code| {
            pad(code, true);
            pending()
                .releases
                .push((due(tail.first()), Release::Pad(code)));
            "ok".to_string()
        }),
        // The right stick's vertical axis of the stand-in gamepad, -32768 .. 32767.
        ("padaxis", ["righty", value]) => value.parse::<i16>().ok().map(|v| {
            sdl_input::push_gamepad_right_stick_y(v);
            "ok".to_string()
        }),
        ("joy", words) => stick(words),
        ("gamepad", words) => gamepad(words),
        // The save code page's camera, clipboard: a frame for the stand-in camera (a PGM file),
        // and the clipboard's text set from, or written to, a file.
        ("camframe", [path]) => load_pgm(path).map(|frame| {
            *fake_frame() = Some(frame);
            "ok".to_string()
        }),
        ("clipset", [path]) => std::fs::read_to_string(path)
            .ok()
            .filter(|text| crate::platform::ffi::sdl_clipboard::set_text(text))
            .map(|_| "ok".to_string()),
        ("clipget", [path]) => crate::platform::ffi::sdl_clipboard::text()
            .filter(|text| std::fs::write(path, text).is_ok())
            .map(|text| format!("ok {}", text.len())),
        ("shot", [name]) if plain_file_name(name) => {
            pending().shot = Some(((*id).to_string(), (*name).to_string()));
            return;
        }
        ("window", [width, height]) => width
            .parse::<usize>()
            .ok()
            .zip(height.parse::<usize>().ok())
            .map(|(w, h)| {
                if let Ok(screen) = crate::shell::screen::SCREEN.lock()
                    && let Some(screen) = screen.as_ref()
                {
                    screen.window.set_size(w, h);
                }
                // The handheld's GL draws on its panel, not on a window of its own.
                #[cfg(not(handheld))]
                if let Some(gl) = crate::render::session::window() {
                    gl.set_size(w, h);
                }
                "ok".to_string()
            }),
        ("wshot", [name]) if plain_file_name(name) => {
            pending().window_shot = Some(((*id).to_string(), (*name).to_string()));
            WINDOW_SHOT.store(true, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        ("state", []) => Some(state(o, course)),
        // The frames' pace: `pace start` begins the count, `pace` tells it so far.
        ("pace", ["start"]) => {
            *pace() = Some(Pace::default());
            Some("ok".to_string())
        }
        ("pace", []) => pace().as_ref().map(Pace::report),
        ("lit", []) => Some(lit_faces(o, course)),
        // Each race car's checkpoint and place (x, z), for the network bots' checks.
        ("cars", []) => Some(
            race_cars(o.race)
                .iter()
                .enumerate()
                .map(|(n, car)| {
                    format!(
                        "{n}:{}@{},{}",
                        car.checkpoint,
                        car.position[0].to_bits() as i32,
                        car.position[2].to_bits() as i32
                    )
                })
                .collect::<Vec<_>>()
                .join(" "),
        ),
        // Every car's step count and wear and damage gauges (`gauge_words`' order), for comparing
        // the copies of one car on the machines of a network race (`tools/remote.py gauges`).
        ("gauges", []) => Some(
            race_cars(o.race)
                .iter()
                .enumerate()
                .map(|(n, car)| {
                    let gauges = crate::physics::reset_car_grades::gauge_bits(car);
                    let gauges: Vec<String> = gauges
                        .iter()
                        .map(|&bits| format!("{:.4}", f32::from_bits(bits)))
                        .collect();
                    format!(
                        "{n}@{}@{}:{}",
                        car.step_clock,
                        car.tyre_kind.map_or(-1, |kind| kind as i32),
                        gauges.join(",")
                    )
                })
                .collect::<Vec<_>>()
                .join(" "),
        ),
        // The player's car's damage words as the race started with them (the 13 the race keeps of
        // the record's 14: the parts a service repairs, the tyres' last), `tools/remote.py damage`.
        // The first car's place (metres) in the race, its height too: what the car stands on
        // (`tools/remote.py carplace`).
        ("carplace", []) => {
            let blocks = o.race.car_blocks();
            let car = &blocks.cars[0];
            let metres = |k: usize| {
                f64::from(car.position[k].to_bits() as i32)
                    / f64::from(rc2k_core::stage_edit::image::UNIT)
            };
            Some(format!(
                "car place {:.3} {:.3} {:.3}",
                metres(0),
                metres(1),
                metres(2)
            ))
        }
        // The driver left out of the car seen from inside, or back, and the angle its steering
        // wheel was last drawn at (degrees to the right).
        ("cabin", ["shown" | "hidden"]) => {
            crate::race::cabin_view::set_driver_hidden(rest == ["hidden"]);
            Some("ok".to_string())
        }
        ("cabin", []) => Some(format!(
            "cabin {:.2}",
            crate::race::cabin_view::drawn_angle().to_degrees()
        )),
        ("damage", []) => Some(format!(
            "{:?}",
            o.race.shared.state.data().settings.cars[0].damage
        )),
        // The player's car's setups as the race has them: tyre, brake balance, ride height,
        // suspension stiffness, steering sensitivity, gear ratio, `tools/remote.py setup`.
        ("setup", []) => {
            let data = o.race.shared.state.data();
            let car = &data.settings.cars[0];
            Some(format!(
                "tyre={} brake_balance={} ride_height={} stiffness={} steering={} gear_ratio={}",
                car.tyre,
                car.brake_balance,
                car.ride_height,
                car.suspension_stiffness,
                car.steering_sensitivity,
                car.gear_ratio
            ))
        }
        // The lobby chat box's lines, top to bottom, joined by `|` (for the network chat check).
        ("chat", []) => Some(chat_lines(o)),
        // The game's own computer driver at the player's car's wheel (`tools/remote.py pilot`).
        ("drive", [switch @ ("on" | "off")]) => {
            crate::drive::pilot::set_on(*switch == "on");
            Some("ok".to_string())
        }
        // Whether a race the computer drove counts for the records (`counting on`): a test of the
        // records' own paths (what a finished stage writes) cannot be driven by hand headless.
        ("counting", [switch @ ("on" | "off")]) => {
            RECORDS_COUNT_ANYWAY.store(*switch == "on", std::sync::atomic::Ordering::Relaxed);
            Some("ok".to_string())
        }
        // The computer driver's steering word forced (-512 .. 511), or given back with `off`.
        ("steer", [word]) => {
            let word = if *word == "off" {
                Some(None)
            } else {
                word.parse::<i32>()
                    .ok()
                    .filter(|w| (-512..512).contains(w))
                    .map(Some)
            };
            word.map(|w| {
                crate::drive::pilot::force_steering(w);
                "ok".to_string()
            })
        }
        // The car driven along a path at a steady speed, and what it felt (`follow.rs`).
        ("follow", words) => super::follow::command(words),
        // The debug window shown or hidden (Ctrl+F11), for tests of its pages.
        ("debugui", []) => {
            crate::debug::overlay::toggle_ui();
            Some("ok".to_string())
        }
        // The debug window's Network tab selected (the window itself is shown by `debugui`).
        #[cfg(debug_ui)]
        ("nettab", []) => {
            crate::debug::network::ask_tab();
            Some("ok".to_string())
        }
        // This machine's race messages held back for the given ms (the Network tab's switch).
        ("netdrop", [ms]) => ms.parse::<u64>().ok().map(|ms| {
            crate::net::health::stop_sends_for(ms);
            "ok".to_string()
        }),
        // The next race message with a limited field sent with an impossible value there.
        ("netbad", []) => {
            crate::net::health::send_bad_next();
            Some("ok".to_string())
        }
        // The Network tab's figures as one line a player (for the checks of two copies).
        ("nethealth", []) => Some(crate::net::health::with(|h| h.summary().join(" | "))),
        // The game's clock speed at any moment (the debug window's game speed, 1 to 16).
        ("speed", [n]) => n
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=16).contains(n))
            .map(|n| {
                crate::clock::game_speed::set_speed(n);
                "ok".to_string()
            }),
        // The first player's car put on a checkpoint (the debug window's teleport).
        ("teleport", [n]) => n.parse::<u32>().ok().map(|n| {
            crate::drive::teleport::request(n);
            "ok".to_string()
        }),
        // The first player's car put at a place: x y z (metres) and the heading (degrees).
        ("teleportat", [x, y, z, heading]) => {
            let v: Vec<Option<f64>> = [x, y, z, heading].iter().map(|s| s.parse().ok()).collect();
            match (v[0], v[1], v[2], v[3]) {
                (Some(x), Some(y), Some(z), Some(h)) => {
                    crate::drive::teleport::request_at([x, y, z, h]);
                    Some("ok".to_string())
                }
                _ => None,
            }
        }
        // The 3D's renderer swapped in game: `gpu`, `gl` or `software`.
        ("renderer", [name]) => crate::render::choice::parse(name).map(|wish| {
            #[cfg(not(handheld))]
            let done = crate::shell::screen::swap_renderer(o, wish);
            #[cfg(handheld)]
            let done: Result<(), String> = {
                let _ = wish;
                Err("the handheld swaps at its next start".into())
            };
            match done {
                Ok(()) => format!("ok {:?}", crate::render::running_wish()),
                Err(why) => format!("error: {why}; {:?} runs", crate::render::running_wish()),
            }
        }),
        // An invitation to a network game pretended accepted: the first session the TCP/IP
        // connection finds at `host` is joined from the menus (Steam is not involved).
        ("invite", [host]) if host.len() < 64 => {
            let mut field = [0u8; 64];
            field[..host.len()].copy_from_slice(host.as_bytes());
            o.net.setup().host_address.write(&field);
            crate::net::invite::offer(crate::net::invite::Invite {
                provider: rc2k_core::net::address::SP_TCPIP,
                instance: None,
            });
            Some("ok".to_string())
        }
        // An ending scene run as the menus run it: the arcade finale, or the demonstration (the
        // development front end that runs it is built only with the debug window).
        #[cfg(debug_ui)]
        ("ending", [which @ ("finale" | "demo")]) => {
            crate::debug::dev_front_end::ask_ending(*which == "finale");
            Some("ok".to_string())
        }
        // The viewed car's four tyres lost, as after punctures: a car that then stands in neutral
        // for three seconds has its tyres changed at the roadside, `tools/remote.py puncture`.
        ("puncture", []) => {
            let viewed =
                crate::race::blocks_store::CarBlocks::index_of(o.race.shared.view().view_blocks[0]);
            match viewed {
                Some(n) if course.in_race() => {
                    let mut blocks = o.race.car_blocks_mut();
                    let car = &mut blocks.cars[n];
                    car.parts_present &= !0x1E;
                    drop(blocks);
                    // The roadside change is a championship rule: the race runs as an event's.
                    o.race.shared.vars_mut().run_kind = 1;
                    let blocks = o.race.car_blocks();
                    let car = &blocks.cars[n];
                    Some(format!("ok parts {:#x}", car.parts_present))
                }
                _ => Some("error: no race".to_string()),
            }
        }
        // The viewed car turned upside down where it is, a little above the ground, for the look
        // of a car on its roof.
        ("overturn", []) => {
            let viewed =
                crate::race::blocks_store::CarBlocks::index_of(o.race.shared.view().view_blocks[0]);
            match viewed {
                Some(n) if course.in_race() => {
                    let mut blocks = o.race.car_blocks_mut();
                    let car = &mut blocks.cars[n];
                    // Half a turn about the car's length: its side and up axes the other way.
                    for value in &mut car.crash_matrix[..7] {
                        *value = -*value;
                    }
                    // The place is kept as whole units in the field's bits.
                    let height = car.position[1].to_bits().wrapping_add(OVERTURNED_LIFT);
                    car.position[1] = f32::from_bits(height);
                    Some("ok".to_string())
                }
                _ => Some("error: no race".to_string()),
            }
        }
        // The race paused as when the window loses its focus: it waits for a key (`key Return`),
        // `tools/remote.py pause`.
        ("pause", []) => {
            o.system.window_loop().paused.set(1);
            Some("ok".to_string())
        }
        ("quit", []) => {
            sdl_input::push_quit_event();
            Some("ok".to_string())
        }
        _ => None,
    };
    reply(
        id,
        answer
            .as_deref()
            .unwrap_or("error: unknown command or name"),
    );
}

/// The screen now (the menu and the race flag) and the frame count when it began.
static SCREEN: std::sync::Mutex<(Option<crate::menu::menus_store::MenuId>, u32, u32)> =
    std::sync::Mutex::new((None, 0, 0));

/// The screen's identity: its menu (none outside the menus) and the race flag.
fn screen_now(menus: &Menus, course: &Course) -> (Option<crate::menu::menus_store::MenuId>, u32) {
    let menu = menus.screens.loop_flags.menu.get().ok();
    (menu, u32::from(course.in_race()))
}

/// A change of screen noted at its first frame.
fn note_screen(menus: &Menus, gfx: &Gfx, course: &Course) {
    let (menu, race) = screen_now(menus, course);
    let frames = gfx.drawing.draw_surface.frames.get();
    let mut s = SCREEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if (s.0, s.1) != (menu, race) {
        *s = (menu, race, frames);
    }
}

/// The frames drawn since the screen (menu or race) changed: a test presses keys once its
/// screen has drawn a few, not by waiting a fixed time.
fn screen_frames(gfx: &Gfx) -> u32 {
    let s = SCREEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    gfx.drawing.draw_surface.frames.get().wrapping_sub(s.2)
}

/// Whether `name` is one plain file name (no folder, no `..`, not absolute): a picture is
/// written inside the remote folder under it.
fn plain_file_name(name: &str) -> bool {
    let mut parts = std::path::Path::new(name).components();
    matches!(
        (parts.next(), parts.next()),
        (Some(std::path::Component::Normal(_)), None)
    ) && !name.contains(['/', '\\'])
}

/// At each pump: the releases due, then the commands waiting.
pub fn poll(o: &Owners<'static>, course: &Course) {
    let Some(folder) = folder() else { return };
    send_window_shot(folder);
    note_screen(o.menus, o.gfx, course);
    let now = Instant::now();
    note_slow_frame(o.race, o.gfx, course, now);
    if let Some(pace) = pace().as_mut() {
        pace.note(o.gfx.drawing.draw_surface.frames.get(), now);
    }
    super::follow::pump(&driven_car(o.race, course), course.in_race());
    let clock = crate::clock::tick_count::tick_count(&o.system.session.picture_clock);
    pending().releases.retain(|(when, release)| {
        if !clock.has_reached(rc2k_core::system::time::Millis::new(*when)) {
            return true;
        }
        match release {
            Release::Key(code) => key(*code, false),
            Release::Pad(code) => pad(*code, false),
        }
        false
    });
    // The file is renamed first: one written under the name after that is a new command file for
    // the next pump, not deleted unread. Read as bytes: a file that is not UTF-8 is still taken
    // (and removed) rather than read again, and failing again, at every pump.
    let path = folder.join("cmd");
    let taken = folder.join("cmd.taken");
    if std::fs::rename(&path, &taken).is_ok() {
        let bytes = std::fs::read(&taken).unwrap_or_default();
        let _ = std::fs::remove_file(&taken);
        String::from_utf8_lossy(&bytes)
            .lines()
            .for_each(|line| run(o, line));
    }
}

/// The time between frames since `pace start`: how smoothly a screen runs while a test holds a key
/// (`tools/remote.py pace`).
#[derive(Default)]
struct Pace {
    /// The frame counted last and when it was seen.
    last: Option<(u32, Instant)>,
    /// Each frame's number and the milliseconds since the frame before it.
    frames: Vec<(u32, f32)>,
}

/// How far a car turned upside down is lifted (two metres): clear of the ground with its roof, as its
/// place is the wheels' foot.
const OVERTURNED_LIFT: u32 = 2 * rc2k_core::stage_edit::image::UNIT as u32;

/// A frame slower than this many milliseconds is counted as slow: two frames of a 60 Hz screen.
const SLOW_FRAME_MS: f32 = 33.0;
/// How many of the slowest frames a report names.
const SLOWEST_NAMED: usize = 12;

impl Pace {
    /// A pump at `now` with `frame` frames drawn so far.
    fn note(&mut self, frame: u32, now: Instant) {
        match self.last {
            Some((seen, _)) if seen == frame => {}
            Some((_, before)) => {
                let ms = now.duration_since(before).as_secs_f32() * 1000.0;
                self.frames.push((frame, ms));
                self.last = Some((frame, now));
            }
            None => self.last = Some((frame, now)),
        }
    }

    /// The count of frames, the slowest, how many were slow and the slowest few with their numbers.
    fn report(&self) -> String {
        let mut slowest = self.frames.clone();
        slowest.sort_by(|a, b| b.1.total_cmp(&a.1));
        let slow = self.frames.iter().filter(|f| f.1 > SLOW_FRAME_MS).count();
        let named: Vec<String> = slowest
            .iter()
            .take(SLOWEST_NAMED)
            .map(|(frame, ms)| format!("{ms:.1}@{frame}"))
            .collect();
        format!(
            "frames={} slowest_ms={:.1} over_{SLOW_FRAME_MS}ms={slow} slowest={}",
            self.frames.len(),
            slowest.first().map_or(0.0, |f| f.1),
            named.join(",")
        )
    }
}

fn pace() -> std::sync::MutexGuard<'static, Option<Pace>> {
    static PACE: Mutex<Option<Pace>> = Mutex::new(None);
    PACE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// With `RC2K_SLOW_FRAMES=<ms>`, a log line for each pump in a race that comes more than
/// that many milliseconds after the one before, with the driven car's checkpoint: where on
/// the stage the frame rate drops (the five-second lines smooth the drops away).
fn note_slow_frame(race: &Race, gfx: &Gfx, course: &Course, now: Instant) {
    static LIMIT: OnceLock<Option<u128>> = OnceLock::new();
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let Some(limit) = *LIMIT.get_or_init(|| {
        std::env::var("RC2K_SLOW_FRAMES")
            .ok()
            .and_then(|v| v.trim().parse().ok())
    }) else {
        return;
    };
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let before = last.replace(now);
    let Some(before) = before else { return };
    let ms = now.duration_since(before).as_millis();
    if ms > limit && course.in_race() {
        let car = driven_car(race, course);
        crate::program_log::log(&format!(
            "remote: slow frame {ms} ms at checkpoint {} (frame {})",
            car.checkpoint,
            gfx.drawing.draw_surface.frames.get()
        ));
    }
}

/// The replay clocks to save the frame after (`RC2K_SHOT_CLOCKS`).
fn shot_clocks() -> &'static [u32] {
    static CLOCKS: OnceLock<Vec<u32>> = OnceLock::new();
    CLOCKS.get_or_init(|| {
        std::env::var("RC2K_SHOT_CLOCKS")
            .map(|v| v.split(',').filter_map(|c| c.trim().parse().ok()).collect())
            .unwrap_or_default()
    })
}

/// A replay's tick played, car 0's clock `clock`: a shot asked for when it is one of
/// `RC2K_SHOT_CLOCKS`.
pub fn replay_tick(clock: u32) {
    if folder().is_some() && shot_clocks().contains(&clock) {
        pending().shot = Some(("replay".to_string(), format!("replay_{clock}")));
    }
}

/// Whether shots are asked for (`RC2K_SHOT_CLOCKS` in a remote-driven run).
pub fn shots_on() -> bool {
    folder().is_some() && !shot_clocks().is_empty()
}

/// The replay's stage about to load (`menu::replay_viewer::load_stage`): with `RC2K_SHOT_CLOCKS`
/// set, the game's clock held as when it records a replay as pictures (`tick_count` reads
/// `picture_clock`), from one value, and the random numbers (the camera's shake, the
/// replay's cameras, some sounds) from one state: the menus before took a number of them
/// that depends on the timing (the effects' generator builds the snow's tables at load).
/// The viewer then plays at once (`shots_on`): no frame waits for a key.
pub fn shots_loading(
    race: &Race,
    effects: &crate::effects::owner::Effects,
    clock: &crate::clock::tick_count::PictureClock,
) {
    if !shots_on() {
        return;
    }
    clock.start(rc2k_core::system::time::Millis::new(0x10000));
    reseed(&race.shared.random, effects);
    // The scene's clock as the menus left it (their time on screen) is the snow's first
    // step's start: the held clock's from here.
    race.shared.run_mut().scene_clock = 0x10000u32;
    // The frame rate's text measures the host: not drawn.
    race.frame.counter_mut().show = 0;
}

/// The speed a run starts at, asked for with `RC2K_SPEED=N` (1 when unset or not a number from 2 to
/// 100000): the game's clock runs N times the wall clock and its sleeps and frame waits are N
/// times shorter (`clock::game_speed`), so scripted runs take a fraction of the wall time. Races
/// that must be exactly repeatable are also held (`RC2K_HELD_RACE`): the simulation then reads
/// the held clock and does not see the speed.
pub fn starting_speed() -> u32 {
    std::env::var("RC2K_SPEED")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|n| (2..=100_000).contains(n))
        .unwrap_or(1)
}

/// With `RC2K_HELD_RACE` (a check: two runs of a driven race the same tick for tick,
/// `RC2K_SIM_HASH`): the race's clock from its first frame on, 10 ms a frame from a fixed
/// start (the race keeps clock values in its state: a start at the wall clock made two runs
/// differ from the third tick on; 0: not held).
static HELD_CLOCK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The held race's first clock value: later than any menu's before it (the game's clock
/// starts at 0x10000), so the clock never runs backwards.
const HELD_START: u32 = 0x0100_0000;

/// The held clock's step for each frame drawn, in milliseconds: 10, or `RC2K_HELD_STEP` (1 to
/// 10) to run frames faster than the ticks (with `RC2K_BLEND_HELD`, frames between ticks).
fn held_step() -> u32 {
    static STEP: OnceLock<u32> = OnceLock::new();
    *STEP.get_or_init(|| {
        std::env::var("RC2K_HELD_STEP")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| (1..=10).contains(n))
            .unwrap_or(10)
    })
}

/// Set by the `counting on` command: the computer's race counts for the records all the same.
/// A test-only switch of the remote build (the shipped build has none: `remote::off`), off by
/// default, so that the paths that keep a finished stage's records can be tried with the
/// computer at the wheel.
static RECORDS_COUNT_ANYWAY: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Whether a race the computer drove counts for the records all the same (`counting on`).
pub fn records_count_anyway() -> bool {
    RECORDS_COUNT_ANYWAY.load(std::sync::atomic::Ordering::Relaxed)
}

static LOCAL_GHOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether this machine's own races are in ghost mode (`ghost on`).
pub fn local_ghost() -> bool {
    LOCAL_GHOST.load(std::sync::atomic::Ordering::Relaxed)
}

/// A held race was asked for (`RC2K_HELD_RACE`, remote builds).
pub fn held_race() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    folder().is_some() && *ON.get_or_init(|| std::env::var_os("RC2K_HELD_RACE").is_some())
}

/// A race's stage about to load (`race::load_stage`): with `RC2K_HELD_RACE`, the random
/// numbers from one state (the menus before took a number of them that depends on the
/// timing), the computer at the players' wheels (`drive on`), the clock free until the first
/// frame.
pub fn race_loading(race: &Race, effects: &crate::effects::owner::Effects) {
    if !held_race() {
        return;
    }
    reseed(&race.shared.random, effects);
    crate::drive::pilot::set_on(true);
    HELD_CLOCK.store(0, std::sync::atomic::Ordering::Relaxed);
}

/// The race's loop is about to run: with `RC2K_HELD_RACE`, the held clock starts here, one frame
/// before `HELD_START` (the first frame drawn brings it there), so that the weather's first
/// frames (the snow's first step, the rain's drift) see the same clock in every run.
pub fn race_loop_begins() {
    if held_race() {
        HELD_CLOCK.store(HELD_START - 10, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The game's clock while a race is held (`clock::tick_count`).
pub fn held_clock() -> Option<u32> {
    let held = HELD_CLOCK.load(std::sync::atomic::Ordering::Relaxed);
    (held != 0).then_some(held)
}

/// Both random generators (the game's and the effects') from one state.
fn reseed(random: &crate::math::next_random::Randoms, effects: &crate::effects::owner::Effects) {
    crate::menu::launch::reseed(random, effects, 0x1234_5678, 0x8765_4321);
}

/// The held race's frames to save a shot after (`RC2K_HELD_SHOTS`).
fn held_shot_frames() -> &'static [u32] {
    static FRAMES: OnceLock<Vec<u32>> = OnceLock::new();
    FRAMES.get_or_init(|| {
        std::env::var("RC2K_HELD_SHOTS")
            .map(|v| v.split(',').filter_map(|c| c.trim().parse().ok()).collect())
            .unwrap_or_default()
    })
}

/// A race frame drawn (`drive::race_frame`): the held clock 10 ms on, unless the game is
/// recording pictures itself (`race::replay_screenshot` moves it then).
pub fn shot_frame_drawn(race: &Race, picture_clock: &crate::clock::tick_count::PictureClock) {
    if held_race() && race.course.in_race() {
        use std::sync::atomic::Ordering::Relaxed;
        let held = HELD_CLOCK.load(Relaxed);
        let next = if held == 0 {
            HELD_START
        } else {
            held.wrapping_add(held_step())
        };
        HELD_CLOCK.store(next.max(1), Relaxed);
        let frame = (next.max(1) - HELD_START) / held_step() + 1;
        if held_shot_frames().contains(&frame) {
            pending().shot = Some(("held".to_string(), format!("held_{frame}")));
        }
    }
    if !shots_on() {
        return;
    }
    if race.viewer_panel().replay_recording != 1 {
        picture_clock.advance(10);
    }
}

/// Whether the next frame is to be saved: the GPU's picture is then wanted in the canvas.
pub fn shot_wanted() -> bool {
    pending().shot.is_some()
}

/// A window's picture is wanted (`wshot`): the backend that shows the next frame takes it.
static WINDOW_SHOT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The window's picture taken by a backend: its width, height and BGRA pixels, top row first.
static WINDOW_PIXELS: Mutex<Option<(u32, u32, Vec<u8>)>> = Mutex::new(None);

/// Whether the frame being shown is to leave the window's picture (`window_taken`).
pub fn window_shot_due() -> bool {
    WINDOW_SHOT.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// The window's picture, taken from the backend that showed the frame.
pub fn window_taken(width: u32, height: u32, bgra: Vec<u8>) {
    *WINDOW_PIXELS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((width, height, bgra));
}

/// The window's picture written for the command that asked, once a backend has taken it.
fn send_window_shot(folder: &std::path::Path) {
    let Some((width, height, pixels)) = WINDOW_PIXELS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    else {
        return;
    };
    let Some((id, name)) = pending().window_shot.take() else {
        return;
    };
    let answer = match std::fs::write(folder.join(format!("{name}.raw")), pixels) {
        Ok(()) => format!("{width} {height}"),
        Err(e) => format!("error: {e}"),
    };
    reply(&id, &answer);
}

/// After a frame is shown: the screenshot asked for.
pub fn frame(pixels: &[u8], width: u32, height: u32) {
    let Some(folder) = folder() else { return };
    let Some((id, name)) = pending().shot.take() else {
        return;
    };
    let answer = match std::fs::write(folder.join(format!("{name}.raw")), pixels) {
        Ok(()) => format!("{width} {height}"),
        Err(e) => format!("error: {e}"),
    };
    reply(&id, &answer);
}

/// A race message as it is to go out: with `RC2K_MANGLE` set (a seed), some of its dwords
/// replaced, for trying what a hostile machine can do to the others' games.
pub fn mangled(data: &[u8]) -> Cow<'_, [u8]> {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static STATE: AtomicU64 = AtomicU64::new(0);
    static SEED: OnceLock<Option<u64>> = OnceLock::new();
    let Some(seed) = *SEED.get_or_init(|| {
        std::env::var("RC2K_MANGLE")
            .ok()
            .and_then(|s| s.parse().ok())
    }) else {
        return Cow::Borrowed(data);
    };
    // a sequence byte, then the tag: 'PGSM' and its like
    if !matches!(data.get(2..5), Some(b"GSM")) {
        return Cow::Borrowed(data);
    }
    let mut out = data.to_vec();
    let next = || {
        let mut x = STATE.load(Relaxed) ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        STATE.store(x, Relaxed);
        x
    };
    for dword in out[5..].as_chunks_mut::<4>().0 {
        let r = next();
        // a seed from 100: rarely, for single bad values that pass the receiver's checks
        if r & (if seed < 100 { 7 } else { 0x7F }) == 0 {
            let value: u32 = match (r >> 8) & 7 {
                0 => 0,
                1 => u32::MAX,
                2 => 0x7FFF_FFFF,
                3 => 0x8000_0000,
                4 => 0x7FC0_0000,
                5 => 0x7F80_0000,
                _ => (r >> 16) as u32,
            };
            dword.copy_from_slice(&value.to_le_bytes());
        }
    }
    Cow::Owned(out)
}

/// The loudest sample sent to the device since the remote control last asked.
static LAST_PEAK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The samples about to go to the device: their peak noted for `state`.
pub fn note_sound_peak(pcm: &[i16]) {
    if let Some(peak) = pcm.iter().map(|sample| sample.unsigned_abs() as u32).max() {
        LAST_PEAK.fetch_max(peak, std::sync::atomic::Ordering::Relaxed);
    }
}

/// A race is loaded or not (the mix hash starts a fresh count with each race).
pub fn note_racing(racing: bool) {
    crate::audio::mix_hash::set_racing(racing);
}

/// The audio thread has taken a turn's end command.
pub fn turn_end_taken() {
    crate::audio::mix_hash::turn_end_taken();
}

/// The audio thread's turn is done.
pub fn audio_turn_done() {
    crate::audio::mix_hash::audio_turn_done();
}

/// With `RC2K_SOUND_LOG`: the sounds loaded, `voices` in use of `limit` after the list `list`.
pub fn sound_loaded(voices: u32, limit: impl std::fmt::Display, list: &impl std::fmt::Debug) {
    if std::env::var_os("RC2K_SOUND_LOG").is_some() {
        crate::program_log::log(&format!(
            "sound log: {voices} voices of {limit} after loading {list:?}"
        ));
    }
}

/// With `RC2K_SOUND_LOG`: the pace note groups a stage's load made, each as "pace group: <n> at
/// checkpoint <k>: <codes>" (the codes in hex, up to the group's end), and their count.
pub fn pace_groups(pace: &crate::physics::pace_store::PaceNotes) {
    if std::env::var_os("RC2K_SOUND_LOG").is_none() {
        return;
    }
    /// The most codes of a group logged.
    const MOST_LOGGED: usize = 64;
    let groups = (pace.group_count as usize).min(pace.group_checkpoints.len());
    crate::program_log::log(&format!(
        "pace groups: {groups} of {} notes",
        pace.note_count.saturating_sub(1)
    ));
    for g in 0..groups {
        let from = pace.group_texts[g] as usize;
        let codes: Vec<String> = pace
            .text
            .get(from..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&b| b != 0)
            .take(MOST_LOGGED)
            .map(|b| format!("{b:02x}"))
            .collect();
        crate::program_log::log(&format!(
            "pace group: {g} at checkpoint {}: {}",
            pace.group_checkpoints[g],
            codes.join(" ")
        ));
    }
}

/// With `RC2K_SOUND_LOG`: a pace note's call for `car` at `checkpoint`, the note group `group`.
pub fn pace_call(car: u32, checkpoint: u32, group: u32) {
    if std::env::var_os("RC2K_SOUND_LOG").is_some() {
        crate::program_log::log(&format!(
            "pace call: car {car} checkpoint {checkpoint} group {group}"
        ));
    }
}

/// With `RC2K_SOUND_LOG`: the sounds the race starts (command 1) counted, and every 100 turns
/// logged as "sound log: sound x times" in sound order.
pub fn count_sound(racing: bool, command: u32, first_word: u32, is_turn_end: bool) {
    use std::collections::BTreeMap;
    static ON: OnceLock<bool> = OnceLock::new();
    static COUNTS: Mutex<(BTreeMap<u32, u32>, u32)> = Mutex::new((BTreeMap::new(), 0));
    if !*ON.get_or_init(|| std::env::var_os("RC2K_SOUND_LOG").is_some()) || !racing {
        return;
    }
    let Ok(mut counts) = COUNTS.lock() else {
        return;
    };
    if command == 1 {
        *counts.0.entry(first_word & 0xFFFF).or_default() += 1;
    } else if is_turn_end {
        counts.1 += 1;
        if counts.1 % 100 == 0 {
            let text: Vec<String> = counts
                .0
                .iter()
                .map(|(s, n)| format!("{s:#x}x{n}"))
                .collect();
            crate::program_log::log(&format!("sound log, turn {}: {}", counts.1, text.join(" ")));
            counts.0.clear();
        }
    }
}

/// What the driver's trials read: the surface effect asked for, once a second of the race's
/// 40 ms steps (the stand-in stick has no haptics to measure it on).
pub fn note_shake(shake: &rc2k_core::input::feedback::SurfaceEffect, engine_vibration: bool) {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static CALLS: AtomicU32 = AtomicU32::new(0);
    if CALLS.fetch_add(1, Relaxed).is_multiple_of(25) {
        crate::program_log::log(&format!(
            "feedback: surface effect row {} at speed {} (steering kind {}), engine vibration {}",
            shake.row,
            shake.speed,
            shake.kind,
            if engine_vibration { "on" } else { "off" }
        ));
    }
}

/// `RC2K_LOSE_FRAMES=n`: every n-th race frame's lock counts as refused, so the skipped-frame
/// path can be run.
pub fn lose_this_frame() -> bool {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static EVERY: OnceLock<u32> = OnceLock::new();
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let every = *EVERY.get_or_init(|| {
        std::env::var("RC2K_LOSE_FRAMES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    });
    every != 0 && COUNT.fetch_add(1, Relaxed) % every == every - 1
}

/// `RC2K_STEAM_OFF`: Steam's library is kept out entirely.
#[cfg_attr(
    not(steam_support),
    allow(dead_code, reason = "only Steam's start asks")
)]
pub fn steam_off() -> bool {
    std::env::var_os("RC2K_STEAM_OFF").is_some()
}

/// `RC2K_FAIL_RENDERER` (a list of steps): whether renderer step `step` is made to fail, to test
/// the fallbacks.
pub fn renderer_step_fails(step: &str) -> bool {
    let fails =
        std::env::var("RC2K_FAIL_RENDERER").is_ok_and(|steps| steps.split(',').any(|s| s == step));
    if fails {
        crate::program_log::log(&format!(
            "render: step `{step}` is made to fail (RC2K_FAIL_RENDERER)"
        ));
    }
    fails
}

/// `RC2K_FAKE_REFRESH`: a display's refresh rate the scripted run stands in for, or the real one.
pub fn refresh_rate(real: Option<f64>) -> Option<f64> {
    std::env::var("RC2K_FAKE_REFRESH")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .or(real)
}

/// The window's picture, when a `wshot` asked for it and this frame is the one to take it from:
/// read from the renderer.
#[cfg_attr(
    handheld,
    allow(dead_code, reason = "the handheld's panel is not an SDL window")
)]
pub fn window_shot_taken(renderer: crate::platform::ffi::sdl::Renderer) {
    if window_shot_due()
        && let Some((width, height, pixels)) = renderer.read_window()
    {
        window_taken(width, height, pixels);
    }
}

/// The hashes of the stage's stores after loading (`after` "load") or freeing it ("free").
pub fn course_hashes(race: &Race, scene: &crate::scene::owner::Scene, after: &str) {
    crate::race::course_hash::log_hashes(race, scene, after);
}

/// The texture rows' hash started anew for a stage's load.
pub fn reset_texture_hash() {
    crate::race::course_hash::reset_texture_hash();
}

/// A texture row uploaded, for the texture rows' hash.
pub fn texture_row(texture: u32, level: u32, y: u32, row: &[u8]) {
    crate::race::course_hash::note_texture_row(texture, level, y, row);
}

/// The hashes of what the marks' masks leave.
pub fn mask_hashes(
    masks: &crate::effects::mask_store::Masks,
    drops: &crate::effects::windscreen_drop_vars_store::WindscreenDrops,
    effects: &crate::effects::owner::Effects,
) {
    crate::race::course_hash::log_mask_hashes(masks, drops, effects);
}

/// The hashes of what the stage's start leaves in the checkpoints and the race variables.
pub fn started_hashes(race: &Race) {
    crate::race::course_hash::log_started_hashes(race);
}

/// The step of a pixel's value into the running fold of the rescaled picture's pixels.
pub fn fold_pixel(fold: u64, pixel: u32) -> u64 {
    fold.rotate_left(5).wrapping_mul(0x0100_0000_01B3) ^ u64::from(pixel)
}

/// While the file `hold` in the remote folder exists, every loading bar frame lasts as many
/// milliseconds as it holds, so that the loading screen can be photographed; the remote
/// commands are answered meanwhile.
pub fn hold_loading_frame(o: crate::owners::Owners<'static>) {
    let Some(folder) = std::env::var_os("RC2K_REMOTE") else {
        return;
    };
    let held = std::fs::read_to_string(std::path::Path::new(&folder).join("hold"));
    if let Some(ms) = held.ok().and_then(|v| v.trim().parse::<u64>().ok()) {
        // The test commands are answered while the frame is held (a window shot asked for in
        // the hold is taken from the next frame).
        for _ in 0..ms.div_ceil(100) {
            poll(&o, &o.race.course);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

/// With `RC2K_CAR_PLACES` (a check): after each tick the step the race is at and every car's place,
/// as the whole numbers the race keeps, logged, so that a car of one replay can be held against
/// the same car of another.
fn log_car_places(race: &Race) {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("RC2K_CAR_PLACES").is_some()) {
        return;
    }
    let blocks = race.car_blocks();
    let cars = (race.shared.view().race_cars as usize).min(blocks.cars.len());
    let places: Vec<String> = blocks.cars[..cars]
        .iter()
        .map(|car| {
            let [x, y, z] = car.position.map(|c| c.to_bits() as i32);
            format!("{x} {y} {z}")
        })
        .collect();
    crate::program_log::log(&format!(
        "car places {}: {}",
        blocks.cars[0].step_clock,
        places.join(", ")
    ));
}

/// With `RC2K_SIM_HASH` (a check, as `RC2K_FAN_HASH` for the drawing): the car blocks and the random state hashed after each tick and logged,
/// so that two runs of a replay can be compared tick by tick (the simulation must stay
/// bit-identical). The blocks are hashed by field path and value (`drive::sim_hash`), so the
/// records' layout does not matter.
pub fn sim_hash_step(race: &Race) {
    log_car_places(race);
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static ON: OnceLock<bool> = OnceLock::new();
    static TICKS: AtomicU32 = AtomicU32::new(0);
    if !*ON.get_or_init(|| std::env::var_os("RC2K_SIM_HASH").is_some()) {
        return;
    }
    let mut groups =
        crate::drive::sim_hash::car_blocks_groups(&race.car_blocks(), &race.shared.car_parts());
    let staging = race.replay.staging();
    let bytes = staging.to_bytes();
    groups.push(crate::drive::sim_hash::staging_group(&bytes));
    let tick = TICKS.fetch_add(1, Relaxed);
    if std::env::var_os("RC2K_SIM_FIELDS").is_some() && tick < 40 {
        crate::drive::sim_hash::log_fields(&race.car_blocks(), &race.shared.car_parts(), tick);
    }
    crate::program_log::log(&format!(
        "sim hash {tick}: {:016x}, random {:08x}",
        crate::drive::sim_hash::total(&groups),
        race.shared
            .random
            .state
            .load(std::sync::atomic::Ordering::Relaxed)
    ));
    // With `RC2K_SIM_CHUNKS` too: each car block's hash, to find which part of the blocks
    // differs between two runs.
    if std::env::var_os("RC2K_SIM_CHUNKS").is_some() {
        let chunks: Vec<String> = groups
            .iter()
            .map(|(name, hash)| format!("{name}={:04x}", hash & 0xFFFF))
            .collect();
        crate::program_log::log(&format!("sim chunks {tick}: {}", chunks.join(" ")));
    }
}

#[cfg(test)]
mod tests {
    use super::plain_file_name;

    #[test]
    fn picture_names_stay_inside_the_folder() {
        for good in ["menu", "replay_100", "page1edit", "a.b"] {
            assert!(plain_file_name(good), "{good}");
        }
        for bad in ["", ".", "..", "../x", "a/b", "/abs", "a\\b", "x/.."] {
            assert!(!plain_file_name(bad), "{bad}");
        }
    }
}
