//! A car's picture in the service area (`--service-picture <car> --out <file.png>`): the game's own
//! service scene drawn as the pictures of its 34 cars were taken, with the car asked for in it, and
//! written as a PNG of 800 x 600. What is where in it is in `rc2k_core::race::service_scene`, its vans in
//! `rc2k_core::race::service_vans`.
//!
//! The race's own loading and drawing make the picture: the scene is a stage of the game's, and the car
//! stands in it as the first player's. The run opens no window and plays no sound. It changes nothing:
//! it takes no lock (so it runs beside a game that is open), writes its log to a file of its own and
//! saves nothing. A refusal is said to the terminal, and the program ends with code 1.
//!
//! `--van-template <file.png>` writes the plain van's picture to paint on, and `--list-vans` the vans.

use crate::errors::{BadInput, Refused};
use crate::memory::plain_floats::FloatRowMut;
use crate::owners::Owners;
use crate::physics::car_store::Car;
use crate::platform::os::Icon;
use crate::race::owner::Race;
use rc2k_core::gfx::big_picture::{self, BigPicture};
use rc2k_core::gfx::sampling_levels::OFF;
use rc2k_core::race::car_def::Patched;
use rc2k_core::race::service_scene as scene;
use rc2k_core::race::service_vans::{PLAIN_PICTURE, VanChoice, paint_plain};
use rc2k_core::race::stage_files::StagePrefsFile;
use rc2k_core::system::program_switches::Switches;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

/// The log of such a run, in the game's folder: the log of a game that is open (or of the last one) is
/// left as it is.
pub const LOG_FILE: &str = "rc2k_service_picture.log";

/// The code the program ends with when there is no picture.
const REFUSED: i32 = 1;

/// World units, and a heading of the whole circle, as the game holds them.
const UNIT: f64 = 65536.0;

/// The samples a pixel is drawn with, where the renderer takes them: edges a little smoother than the
/// game's own pictures' (which have the steps of the graphics cards of 1999), and nothing else changed.
const SAMPLES: u32 = 4;

/// The 3D drawn at the picture's own size, in percent.
const WHOLE_SIZE: u32 = 100;

/// The race setting that draws the cars whole, the people in them and their see-through glass.
const WHOLE_CARS: u32 = 2;
/// The bit of a stage's flags that fits the cars' night lamps.
const NIGHT_LAMPS: u32 = 2;
/// The kind of the course's faces that mark where an object stands, and where they hold its turn.
const MARKER_KIND: u8 = 0xFF;
const MARKER_TURN_AT: u32 = 8;
/// The camera of the finish scenes, which stays where it is put.
const PLACED_CAMERA: u32 = 6;
/// The frames drawn before the one that is kept: what a frame draws from the last one's has settled.
const FRAMES_BEFORE: u32 = 2;
/// The darkness of one polygon of a soft shade (`StagePrefs.shadow_alpha`).
const RING_DARKNESS: u32 = 34;

/// What the command line asked for.
enum Job {
    Picture(Picture),
    /// The plain van's picture into this file.
    Template(PathBuf),
}

struct Picture {
    car: Patched,
    van: VanChoice,
    out: PathBuf,
}

static JOB: OnceLock<Job> = OnceLock::new();

/// The van's picture when it is not a file of the game's: a PNG or PCX as it is on the disk.
static OWN_VAN: OnceLock<Arc<[u8]>> = OnceLock::new();

/// The frame being drawn is the picture.
static WANTED: AtomicBool = AtomicBool::new(false);

/// Whether this run draws a service area's picture or writes the van's template.
pub fn active() -> bool {
    JOB.get().is_some()
}

/// The picture this run draws, if it is such a run.
fn picture() -> Option<&'static Picture> {
    match JOB.get()? {
        Job::Picture(picture) => Some(picture),
        Job::Template(_) => None,
    }
}

/// The one mod in force (with those it needs): that of the car the picture is of.
pub fn mod_of_the_car() -> Option<&'static str> {
    match &picture()?.car {
        Patched::Added(id) => Some(id.mod_id.as_str()),
        Patched::Game(_) => None,
    }
}

/// The race screen's size in such a run.
pub fn size() -> Option<(u32, u32)> {
    picture().map(|_| scene::SIZE)
}

/// The program's switches read: whether a picture is to be drawn. `Err`: why it cannot be.
pub fn begin(switches: &Switches) -> Result<(), String> {
    let job = match (&switches.service_picture, &switches.van_template) {
        (Some(car), _) => {
            let out = switches
                .out
                .as_deref()
                .ok_or("--service-picture needs --out <file.png>")?;
            Job::Picture(Picture {
                car: car.clone(),
                van: match &switches.van {
                    Some(VanChoice::Own(file)) => VanChoice::Own(absolute(file)?),
                    Some(van) => van.clone(),
                    None => VanChoice::Plain,
                },
                out: png_file(out)?,
            })
        }
        (None, Some(out)) => Job::Template(png_file(out)?),
        (None, None) => return Ok(()),
    };
    if !crate::first_run::game_is_here() {
        return Err(crate::first_run::NOT_THE_GAMES_FOLDER.to_owned());
    }
    if crate::install::record::is_source_folder() {
        return Err("the game in this folder is not installed yet: start it once first".to_owned());
    }
    if let Job::Picture(Picture {
        van: VanChoice::Own(file),
        ..
    }) = &job
    {
        let _ = OWN_VAN.set(read_own_van(file)?);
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
fn absolute(path: &std::path::Path) -> Result<PathBuf, String> {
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
    if !file.parent().is_some_and(std::path::Path::is_dir) {
        return Err(format!("{path}: there is no such folder"));
    }
    Ok(file)
}

/// The player's own van picture, looked at before anything is loaded.
fn read_own_van(file: &std::path::Path) -> Result<Arc<[u8]>, String> {
    let shown = file.display();
    let bytes = std::fs::read(file).map_err(|e| format!("--van {shown}: {e}"))?;
    let picture = big_picture::decode(&bytes).map_err(|why| format!("--van {shown}: {}", why.0))?;
    if picture.width != picture.height {
        return Err(format!(
            "--van {shown}: {} x {}: the van's picture is square, as --van-template writes it",
            picture.width, picture.height
        ));
    }
    Ok(bytes.into())
}

/// The run ends with no picture: why, to the log and to who started it.
pub fn refuse(why: &str) -> ! {
    crate::program_log::log(&format!("service picture: refused: {why}"));
    crate::standalone::tell_at_start(
        Icon::Warning,
        &format!("The service area's picture was not made: {why}\n"),
    );
    std::process::exit(REFUSED)
}

/// A notice of the game's in such a run (a picture of the mod that cannot be read): said to the
/// terminal, as there is no screen to show it on.
pub fn note_notice(text: &str) {
    if active() {
        crate::platform::os::print_to_terminal(&format!("{text}\n"));
    }
}

/// The run ends: `file` is written.
fn written(file: &std::path::Path) -> ! {
    let text = format!("Written: {}\n", file.display());
    crate::program_log::log(&format!("service picture: {}", text.trim_end()));
    crate::standalone::tell_at_start(Icon::Information, &text);
    std::process::exit(0)
}

fn write(file: &std::path::Path, png: Result<Vec<u8>, rc2k_core::Invalid>) -> ! {
    let done = png.map_err(|why| why.0.to_owned()).and_then(|png| {
        crate::files::write_file::write_whole_atomic(file, &png).map_err(|e| e.to_string())
    });
    match done {
        Ok(()) => written(file),
        Err(why) => refuse(&format!("{}: {why}", file.display())),
    }
}

/// The plain van's picture, from the game's own files.
fn plain_van(o: Owners<'static>) -> Result<BigPicture, Refused> {
    const NONE: BadInput = BadInput("the game's van picture (files/b/TX1210.PCX) cannot be read");
    let (name, _) =
        crate::scene::load_texture_picture::picture_file_names(&o.race.course, PLAIN_PICTURE)?;
    let mut picture = crate::gfx::replacement_picture::whole_picture(&name, None)?.ok_or(NONE)?;
    paint_plain(&mut picture).map_err(|why| BadInput(why.0))?;
    Ok(picture)
}

/// `picture` as a PNG, with its alpha: the van's windows and what is round its wheels are see-through.
fn png_of(picture: &BigPicture) -> Result<Vec<u8>, rc2k_core::Invalid> {
    let rgba: Vec<u8> = picture
        .pixels
        .iter()
        .flat_map(|p| {
            let [b, g, r, a] = p.to_le_bytes();
            [r, g, b, a]
        })
        .collect();
    rc2k_core::gfx::png_write::encode_rgba(picture.width, picture.height, &rgba)
}

/// The game's data and the mods are read: a run for the van's template writes it and ends here.
pub fn write_template(o: Owners<'static>) {
    if let Some(Job::Template(file)) = JOB.get() {
        match plain_van(o) {
            Ok(picture) => write(file, png_of(&picture)),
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

/// The main menu is set up: a run for a picture draws it, writes it and ends.
pub fn run_once(o: Owners<'static>) {
    if let Some(picture) = picture()
        && let Err(why) = draw(o, picture)
    {
        refuse(&reason(&why));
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

/// Draws the scene and writes it; the program ends when it is written (`frame`).
fn draw(o: Owners<'static>, picture: &Picture) -> Result<(), Refused> {
    let race = o.race;
    if picture.van == VanChoice::Plain {
        let png = png_of(&plain_van(o)?).map_err(|why| BadInput(why.0))?;
        let _ = OWN_VAN.set(png.into());
    }
    // Nothing of how the player has the game drawn shows in the picture.
    crate::render::sampling::set_chosen(OFF, SAMPLES);
    crate::render::set_render_scale(WHOLE_SIZE);
    crate::render::hires::set_enabled(Some(true));
    let car = car_number(&picture.car);
    load(o, car)?;
    dress(race);
    stand_van(race, o)?;
    stand_tent(race, o)?;
    stand_car(race, o)?;
    look(race);
    for n in 0..=FRAMES_BEFORE {
        WANTED.store(n == FRAMES_BEFORE, Relaxed);
        crate::drive::race_parts::restart_clock(race, &o.system.session.picture_clock);
        crate::drive::race_frame::race_frame(race, o)?;
    }
    refuse("the renderer gave no picture")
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

/// The stage's settings, as its file gave them, made the picture's: the van beside the car.
pub fn choose_van(prefs: &mut StagePrefsFile) -> Result<(), BadInput> {
    let Some(asked) = picture() else {
        return Ok(());
    };
    let (object, van_picture) = asked.van.numbers();
    prefs
        .set_slot_kind(scene::VAN_SLOT, object)
        .and_then(|()| prefs.swap_picture(scene::COURSE_VAN_PICTURE, van_picture))
        .map_err(|why| BadInput(why.0))
}

/// The van's own picture, for the texture that is given picture `number` of the game's.
pub fn van_sheet(number: u32) -> Option<Arc<[u8]>> {
    (number == picture()?.van.numbers().1)
        .then(|| OWN_VAN.get().cloned())
        .flatten()
}

/// The car's lamps fitted and its shine that of the pictures.
fn dress(race: &Race) {
    let mut prefs = race.course.stage_prefs.borrow_mut();
    prefs.refresh_flags_a |= NIGHT_LAMPS;
    prefs.shine_scale = prefs.shine_scale * scene::SHINE_PERCENT / 100;
    prefs.shadow_alpha = RING_DARKNESS;
}

/// Where an object of the scene stands: its marker face's number, its point and its turn.
struct Marker {
    point: u32,
    place: [f64; 3],
    turn: u8,
}

/// The marker of the object of slot `slot`.
fn marker_of(race: &Race, slot: u8) -> Result<Marker, Refused> {
    use crate::race::course_places::face_number;
    let course = race.course.reads();
    let faces: u32 = race.course.course.borrow().course_face_count;
    for n in 0..faces {
        let face = face_number(course, n)?;
        if face.kind() == MARKER_KIND && face.object() == slot {
            let point = face.point(0);
            let own = crate::race::scene_points::no_own();
            let at = crate::race::scene_points::point_number(course, &own, point)?;
            return Ok(Marker {
                point,
                place: at.map(units),
                turn: crate::race::course_places::face_field(course, n, MARKER_TURN_AT)?,
            });
        }
    }
    Err(BadInput("the game's service scene (files/levels/LEVEL15) has no tent or no van").into())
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

/// The van put on its wheels: an object of the cars' kinds is drawn lower than its marker, as cars are.
fn stand_van(race: &Race, o: Owners<'static>) -> Result<(), Refused> {
    let marker = marker_of(race, scene::VAN_SLOT)?;
    let own = crate::race::scene_points::no_own();
    crate::race::scene_points::put_point_word(
        race.course.reads(),
        &own,
        marker.point,
        1,
        fixed(marker.place[1]).wrapping_add(crate::physics::figures::GROUND_DROP),
    )?;
    let mut reach = [0.0f64; 2];
    let (first, count) = object_points(o, scene::VAN_SLOT);
    for n in 0..count {
        let [x, _, z] = race
            .course
            .stage
            .object_points
            .point(first + 12 * n)?
            .map(units);
        reach = [reach[0].max(x.abs()), reach[1].max(z.abs())];
    }
    let _ = VAN_STANDS.set(Standing {
        place: marker.place,
        heading: -f64::from(marker.turn) / 256.0 * 360.0,
        reach,
    });
    Ok(())
}

/// The points of the object of slot `slot`: the first one's place and their count.
fn object_points(o: Owners<'static>, slot: u8) -> (u32, u32) {
    let shapes = o.scene.objects.slots.borrow();
    let slot = usize::from(slot);
    (
        crate::scene::object_points_store::BASE + 12 * shapes.first_point[slot],
        shapes.point_counts[slot],
    )
}

/// The feet of the tent's poles drawn over the ground (`service_scene::foot_on_ground`).
fn stand_tent(race: &Race, o: Owners<'static>) -> Result<(), Refused> {
    let marker = marker_of(race, scene::TENT_SLOT)?;
    let eye = scene::in_axes_of(marker.place, marker.turn, scene::EYE.place);
    let points = &race.course.stage.object_points;
    let (first, count) = object_points(o, scene::TENT_SLOT);
    for at in (0..count).map(|n| first + 12 * n) {
        let foot = points.point(at)?.map(units);
        points.set_point(at, scene::foot_on_ground(eye, foot).map(fixed))?;
    }
    Ok(())
}

/// The car let down on its springs on clear ground, then stood under the tent.
fn stand_car(race: &'static Race, o: Owners<'static>) -> Result<(), Refused> {
    race.shared.work_mut().current_car = 0;
    crate::drive::load_car::load_car(&race.shared)?;
    {
        let mut car = race.shared.car_mut();
        for (k, at) in scene::SETTLING_PLACE.into_iter().enumerate() {
            car.position.set_bits_at(k, fixed(at));
        }
        car.car_heading = turned(scene::CAR_HEADING);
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
    let mut blocks = race.car_blocks_mut();
    let position = &mut blocks.cars[0].position;
    let settled = units(position[1].to_bits());
    let [x, z] = scene::CAR_PLACE;
    for (k, at) in [x, settled + scene::CAR_RISE, z].into_iter().enumerate() {
        position[k] = f32::from_bits(fixed(at));
    }
    Ok(())
}

/// The eye put where the pictures were taken from.
fn look(race: &Race) {
    let eye = &scene::EYE;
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

// ---- the shades ----

/// Where the van stands, for its shade.
struct Standing {
    place: [f64; 3],
    heading: f64,
    /// How far it reaches to the side and ahead of its middle.
    reach: [f64; 2],
}

static VAN_STANDS: OnceLock<Standing> = OnceLock::new();

/// A shade to draw: the corners of its polygons round a car's middle, as `Car`'s own shadow points.
type Cast<'a> = &'a mut dyn FnMut(&Car, &[f32; 16]) -> Result<(), Refused>;

/// In a run for a picture, the soft shades under the car and the van drawn by `cast` (a polygon
/// each call, in the shape of the shadow points of the car it is given), in place of the cars' own
/// shadows; false in any other run.
pub(super) fn cast_shades(car: &Car, cast: Cast<'_>) -> Result<bool, Refused> {
    let Some(van) = VAN_STANDS.get() else {
        return Ok(false);
    };
    let points = 0..car.probe_count as usize;
    let reach_of = |at: &[f32; 64]| {
        at[points.clone()]
            .iter()
            .fold(0.0, |far: f64, v| far.max(f64::from(v.abs())))
    };
    let car_reach = [reach_of(&car.probe_point_x), reach_of(&car.probe_point_z)];
    shade(
        car,
        scene::CAR_SHADE.rings(car_reach),
        scene::CAR_HEADING,
        cast,
    )?;
    let mut under_van = car.clone();
    for (k, at) in van.place.into_iter().enumerate() {
        under_van.position[k] = f32::from_bits(fixed(at));
    }
    shade(
        &under_van,
        scene::VAN_SHADE.rings(van.reach),
        van.heading,
        cast,
    )?;
    Ok(true)
}

/// The polygons `rings` drawn round the middle of `at`, turned to `heading` (degrees).
fn shade<const POINTS: usize>(
    at: &Car,
    rings: [[[f64; 2]; POINTS]; scene::RINGS],
    heading: f64,
    cast: Cast<'_>,
) -> Result<(), Refused> {
    let (sin, cos) = rc2k_core::math::portable::sin_cos(heading.to_radians());
    let (sin, cos) = (sin as f32, cos as f32);
    let turn = [
        cos, 0.0, -sin, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        sin, 0.0, cos, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ];
    let mut shaded = at.clone();
    shaded.probe_count = POINTS as u32;
    for ring in rings {
        for (k, [x, z]) in ring.into_iter().enumerate() {
            shaded.probe_point_x[k] = x as f32;
            shaded.probe_point_y[k] = 0.0;
            shaded.probe_point_z[k] = z as f32;
        }
        cast(&shaded, &turn)?;
    }
    Ok(())
}

// ---- the picture ----

/// The frame just drawn is the picture: the screen is to be brought back for `frame`.
pub fn frame_wanted() -> bool {
    WANTED.load(Relaxed)
}

/// The picture drawn (`bgrx`, four bytes a pixel): written, and the program ends.
pub fn frame(bgrx: &[u8], width: u32, height: u32) -> ! {
    let Some(asked) = picture() else {
        refuse("no picture was asked for");
    };
    if (width, height) != scene::SIZE {
        refuse(&format!("the picture came out {width} x {height}"));
    }
    let rgb: Vec<u8> = bgrx
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[b, g, r, _]| [r, g, b])
        .collect();
    write(
        &asked.out,
        rc2k_core::gfx::png_write::encode_rgb(width, height, &rgb),
    )
}
