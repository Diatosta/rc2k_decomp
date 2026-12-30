//! Pictures of a car made by the game for the car's own file: its picture in the service area
//! (`service`, `--service-picture`) and its small pictures in the race's corner and in the menus'
//! tables (`icons`, `--car-icons`). The race's own loading and drawing make them: the car is loaded
//! into the game's service scene as the first player's, stands there on its springs, and the frames
//! drawn are taken from the screen.
//!
//! Such a run opens no window and plays no sound. It changes nothing: it takes no lock (so it runs
//! beside a game that is open), writes its log to a file of its own and saves nothing. A refusal is
//! said to the terminal, and the program ends with code 1.

pub mod icons;
pub mod service;

use crate::errors::{BadInput, Refused};
use crate::memory::plain_floats::FloatRowMut;
use crate::owners::Owners;
use crate::platform::os::Icon;
use crate::race::owner::Race;
use rc2k_core::gfx::sampling_levels::OFF;
use rc2k_core::race::car_def::Patched;
use rc2k_core::race::service_scene::{self as scene, Eye};
use rc2k_core::system::program_switches::Switches;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// The log of such a run, in the game's folder: the log of a game that is open (or of the last one) is
/// left as it is.
pub const LOG_FILE: &str = "rc2k_car_picture.log";

/// The code the program ends with when there is no picture.
const REFUSED: i32 = 1;

/// World units, as the game holds them.
const UNIT: f64 = 65536.0;

/// The 3D drawn at the picture's own size, in percent.
const WHOLE_SIZE: u32 = 100;

/// The race setting that draws the cars whole, the people in them and their see-through glass.
const WHOLE_CARS: u32 = 2;
/// The bit of a stage's flags that fits the cars' night lamps.
const NIGHT_LAMPS: u32 = 2;
/// The camera of the finish scenes, which stays where it is put.
const PLACED_CAMERA: u32 = 6;
/// The frames drawn before the one that is kept: what a frame draws from the last one's has settled.
const FRAMES_BEFORE: u32 = 2;

/// What the command line asked for.
enum Job {
    Service(service::Picture),
    /// The plain van's picture into this file.
    Template(PathBuf),
    Icons(icons::Icons),
}

static JOB: OnceLock<Job> = OnceLock::new();

/// The frame being drawn is to be kept.
static WANTED: AtomicBool = AtomicBool::new(false);

/// The car is drawn alone, before a backdrop of the colour in `BACKDROP` (0xRRGGBB).
static ALONE: AtomicBool = AtomicBool::new(false);
static BACKDROP: AtomicU32 = AtomicU32::new(0);

/// The frame kept.
static FRAME: Mutex<Option<Frame>> = Mutex::new(None);

/// A frame of the race's screen: its pixels, four bytes each (blue, green, red and one unused).
struct Frame {
    width: u32,
    height: u32,
    bgrx: Vec<u8>,
}

/// Whether this run draws pictures of a car or writes the van's template.
pub fn active() -> bool {
    JOB.get().is_some()
}

/// The car this run draws, if it is such a run.
fn car_asked() -> Option<&'static Patched> {
    match JOB.get()? {
        Job::Service(picture) => Some(&picture.car),
        Job::Icons(icons) => Some(&icons.car),
        Job::Template(_) => None,
    }
}

/// The one mod in force (with those it needs): that of the car the pictures are of.
pub fn mod_of_the_car() -> Option<&'static str> {
    match car_asked()? {
        Patched::Added(id) => Some(id.mod_id.as_str()),
        Patched::Game(_) => None,
    }
}

/// The race screen's size in such a run.
pub fn size() -> Option<(u32, u32)> {
    match JOB.get()? {
        Job::Service(_) => Some(scene::SIZE),
        Job::Icons(_) => Some(icons::SCREEN),
        Job::Template(_) => None,
    }
}

/// The program's switches read: whether a picture is to be drawn. `Err`: why it cannot be.
pub fn begin(switches: &Switches) -> Result<(), String> {
    let job = if let Some(car) = &switches.service_picture {
        Job::Service(service::Picture::asked(car, switches)?)
    } else if let Some(car) = &switches.car_icons {
        Job::Icons(icons::Icons::asked(car, switches)?)
    } else if let Some(out) = &switches.van_template {
        Job::Template(png_file(out)?)
    } else {
        return Ok(());
    };
    if !crate::first_run::game_is_here() {
        return Err(crate::first_run::NOT_THE_GAMES_FOLDER.to_owned());
    }
    if crate::install::record::is_source_folder() {
        return Err("the game in this folder is not installed yet: start it once first".to_owned());
    }
    if let Job::Service(picture) = &job {
        picture.read_van()?;
    }
    let _ = JOB.set(job);
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        crate::platform::ffi::sdl::use_offscreen_video();
    }
    if std::env::var_os("SDL_AUDIODRIVER").is_none() {
        crate::platform::ffi::sdl::use_dummy_audio();
    }
    Ok(())
}

/// The file `path` as it is named from here: the program may change its folder.
fn absolute(path: &Path) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The PNG file `path`, in a folder that is there.
fn png_file(path: &str) -> Result<PathBuf, String> {
    let file = absolute(path.as_ref())?;
    if !file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return Err(format!("{path}: the picture is a .png file"));
    }
    if !file.parent().is_some_and(Path::is_dir) {
        return Err(format!("{path}: there is no such folder"));
    }
    Ok(file)
}

/// The run ends with no picture: why, to the log and to who started it.
pub fn refuse(why: &str) -> ! {
    crate::program_log::log(&format!("car picture: refused: {why}"));
    // From the switches: a refusal may come before there is a job.
    let what = match crate::platform::os::program_switches().car_icons {
        Some(_) => "The car's icons were",
        None => "The service area's picture was",
    };
    crate::standalone::tell_at_start(Icon::Warning, &format!("{what} not made: {why}\n"));
    std::process::exit(REFUSED)
}

/// A notice of the game's in such a run (a picture of the mod that cannot be read): said to the
/// terminal, as there is no screen to show it on.
pub fn note_notice(text: &str) {
    if active() {
        crate::platform::os::print_to_terminal(&format!("{text}\n"));
    }
}

/// Writes `files` and ends the run.
fn write(files: &[(PathBuf, Vec<u8>)]) -> ! {
    let mut text = String::new();
    for (file, bytes) in files {
        let shown = file.display();
        if let Err(why) = crate::files::write_file::write_whole_atomic(file, bytes) {
            refuse(&format!("{shown}: {why}"));
        }
        text.push_str(&format!("Written: {shown}\n"));
    }
    crate::program_log::log(&format!("car picture: {}", text.trim_end()));
    crate::standalone::tell_at_start(Icon::Information, &text);
    std::process::exit(0)
}

/// The game's data and the mods are read: a run for the van's template writes it and ends here.
pub fn write_template(o: Owners<'static>) {
    if let Some(Job::Template(file)) = JOB.get() {
        match service::plain_van_png(o) {
            Ok(png) => write(&[(file.clone(), png)]),
            Err(why) => refuse(&reason(&why)),
        }
    }
}

/// A refusal of the game's in words.
fn reason(why: &Refused) -> String {
    match why {
        Refused::Fatal(e) if e.message.is_empty() => format!("error {:#x}", e.code),
        Refused::Fatal(e) => e.message.to_owned(),
        Refused::BadInput(e) => e.0.to_owned(),
        Refused::Recoverable(e) => e.0.to_owned(),
    }
}

/// The main menu is set up: a run for a car's pictures draws them, writes them and ends.
pub fn run_once(o: Owners<'static>) {
    let drawn = match JOB.get() {
        Some(Job::Service(picture)) => picture.draw(o),
        Some(Job::Icons(icons)) => icons.draw(o),
        Some(Job::Template(_)) | None => return,
    };
    match drawn {
        Ok(never) => match never {},
        Err(why) => refuse(&reason(&why)),
    }
}

/// The number the car has in this run. The program ends when it has none, or when the mod this run
/// is made with (`--only-mod`) is not in force: the picture would be of the car without it.
fn car_number(car: &Patched) -> u32 {
    if let Some(only) = &crate::platform::os::program_switches().only_mod {
        check_mod(only);
    }
    match car {
        Patched::Game(number) => *number as u32,
        Patched::Added(id) => {
            check_mod(id.mod_id.as_str());
            crate::race::active_cars::active()
                .number_of(id)
                .unwrap_or_else(|| refuse(&why_no_car(id)))
        }
    }
}

/// The program ends, with the reason, when the mod `id` is not in force.
fn check_mod(id: &str) {
    use crate::mods::Standing;
    match crate::mods::standing(id) {
        Standing::InForce => {}
        Standing::Missing => refuse(&format!(
            "there is no folder mods/{id} and no mods/{id}.zip in the game's folder"
        )),
        Standing::Refused => refuse(&format!(
            "the game does not take the mod {id}: {}",
            crate::mods::why_refused(id).unwrap_or_else(|| format!("--check-mod {id} says why"))
        )),
        Standing::NotInForce => refuse(&format!("the mod {id} is not in force in this run")),
    }
}

/// Why the mod in force that car `id` is of has no such car.
fn why_no_car(id: &rc2k_core::mods::id::ContentId) -> String {
    let cars: Vec<String> = crate::race::active_cars::active()
        .added
        .iter()
        .filter(|car| car.id.mod_id == id.mod_id)
        .map(|car| car.id.to_string())
        .collect();
    if cars.is_empty() {
        format!("the mod {} adds no cars", id.mod_id)
    } else {
        format!("the mod has no car {id}; it has {}", cars.join(", "))
    }
}

/// How the game draws in such a run: as the picture needs it, not as the player has it. `samples`
/// are those a pixel is drawn with, where the renderer takes them.
fn set_drawing(samples: u32) {
    crate::render::sampling::set_chosen(OFF, samples);
    crate::render::set_render_scale(WHOLE_SIZE);
    crate::render::hires::set_enabled(Some(true));
}

/// The scene loaded as a race's stage, with the car as the first player's.
fn load(o: Owners<'static>, car: u32) -> Result<(), Refused> {
    use crate::race::single_rally::{Call, step};
    use crate::race::{race_end, race_shell, stage_free};
    let race = o.race;
    crate::race::single_rally::player_settings_in(o.menus, race, o.data)?;
    for call in [
        Call::StopMusic,
        Call::SetRaceScreenMode,
        Call::SetUpRaceSoundObjects,
        Call::SetUpRaceSounds,
    ] {
        step(o, call)?;
    }
    stage_free::render3d_tidy(race, &o.scene.scratch)?;
    stage_free::objects_tidy(race, &o.scene.scratch)?;
    race_end::release_textures(o.scene, o.gfx);
    race.shared.switches.borrow_mut().mask_kind = 0;
    race_shell::clear_player_absences(race);
    race.course.set_replay_mode(0);
    crate::race::settings_copy::copy_settings_in(race, o.gfx, &o.saves.best_tables)?;
    race.shared.vars_mut().stage_number = scene::STAGE;
    race.shared.vars_mut().race_car_kinds[0] = car;
    {
        let mut blocks = race.car_blocks_mut();
        blocks.cars[0].car_kind = car;
        blocks.cars[0].start_slot_value = rc2k_core::race::car_marks::NO_NUMBER;
    }
    // The settings of the finish scenes, which this one is a sister of.
    crate::drive::finish_race::set_up(race);
    {
        let mut vars = race.shared.vars_mut();
        vars.graphics.car_detail = WHOLE_CARS;
        // The pictures were taken without the textures' smaller levels: the cars are sharp in them.
        vars.mip_setting = 0;
    }
    // The scene has no checkpoints: the loading takes such a course from the editor alone.
    race.shared.switches.borrow_mut().editor_mode = true;
    let loaded = crate::race::stage_loading::load_stage(race, o);
    race.shared.switches.borrow_mut().editor_mode = false;
    loaded?;
    race.shared.view_mut().after_credits = 0;
    crate::race::course_data::reset_face_lights(race)?;
    Ok(())
}

/// The car let down on its springs on clear ground (`scene::SETTLING_PLACE`), turned to `heading`
/// degrees.
fn settle_car(race: &'static Race, o: Owners<'static>, heading: f64) -> Result<(), Refused> {
    race.shared.work_mut().current_car = 0;
    crate::drive::load_car::load_car(&race.shared)?;
    {
        let mut car = race.shared.car_mut();
        for (k, at) in scene::SETTLING_PLACE.into_iter().enumerate() {
            car.position.set_bits_at(k, fixed(at));
        }
        car.car_heading = turned(heading);
    }
    crate::race::car_starts::reset_car_motion(
        &crate::physics::step_inputs::StepInputs::of(race).reset(),
    )?;
    crate::drive::store_car::store_car(&race.shared)?;
    crate::race::race_cars::set_up_cars(race, o.scene, &o.net.race_slot, 0)?;
    crate::race::race_init::reset_car_race_state(race)?;
    crate::race::race_init::clear_race_slots(&race.shared);
    crate::race::race_init::reset_car_starts(&race.shared)?;
    crate::race::race_init::seed_car_randoms(&race.shared)?;
    for _ in 0..scene::SETTLING_STEPS {
        crate::drive::race_cars_step::race_cars_step(o, race)?;
    }
    crate::race::car_grades::grade_all_cars(&race.shared, o.scene)?;
    Ok(())
}

/// The eye put at `eye`.
fn look(race: &Race, eye: &Eye) {
    let mut blocks = race.car_blocks_mut();
    let car = &mut blocks.cars[0];
    car.camera_view = PLACED_CAMERA;
    for (k, at) in eye.place.into_iter().enumerate() {
        car.camera_position[k] = f32::from_bits(fixed(at));
    }
    car.camera_heading = turned(eye.heading);
    car.camera_pitch = turned(eye.pitch);
    car.camera_roll_turn = 0;
    car.camera_offset_turns = [0.0; 3];
    car.camera_zoom = eye.zoom;
}

/// A coordinate in world units.
fn units(word: u32) -> f64 {
    f64::from(word as i32) / UNIT
}

/// A coordinate as the game holds it.
fn fixed(at: f64) -> u32 {
    (at * UNIT).round() as i32 as u32
}

/// An angle in degrees as the game holds it: a whole circle is 2^32.
fn turned(degrees: f64) -> u32 {
    (degrees / 360.0 * 4_294_967_296.0).round() as i64 as u32
}

/// From here on the car is drawn alone, before a backdrop of `colour` (0xRRGGBB).
fn draw_alone_before(colour: u32) {
    BACKDROP.store(colour, Relaxed);
    ALONE.store(true, Relaxed);
}

/// The colour that is behind the car in place of the sky and the course; none where they are drawn.
pub fn backdrop() -> Option<u32> {
    ALONE.load(Relaxed).then(|| BACKDROP.load(Relaxed))
}

/// The scene drawn until it has settled, and the frame it then is, which has the size asked for.
fn take_frame(o: Owners<'static>) -> Result<Frame, Refused> {
    let race = o.race;
    for n in 0..=FRAMES_BEFORE {
        WANTED.store(n == FRAMES_BEFORE, Relaxed);
        crate::drive::race_parts::restart_clock(race, &o.system.session.picture_clock);
        crate::drive::race_frame::race_frame(race, o)?;
    }
    let frame = FRAME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or(BadInput("the renderer gave no picture"))?;
    if Some((frame.width, frame.height)) != size() {
        refuse(&format!(
            "the picture came out {} x {}",
            frame.width, frame.height
        ));
    }
    Ok(frame)
}

/// The frame just drawn is to be kept: the screen is to be brought back for `keep_frame`.
pub fn frame_wanted() -> bool {
    WANTED.load(Relaxed)
}

/// The frame drawn (`bgrx`, four bytes a pixel), kept for `take_frame`.
pub fn keep_frame(bgrx: Vec<u8>, width: u32, height: u32) {
    WANTED.store(false, Relaxed);
    *FRAME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Frame {
        width,
        height,
        bgrx,
    });
}
