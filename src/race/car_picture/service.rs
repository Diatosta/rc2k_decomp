//! A car's picture in the service area (`--service-picture <car> --out <file.png>`): the game's own
//! service scene drawn as the pictures of its 34 cars were taken, with the car asked for in it, and
//! written as a PNG of 800 x 600. What is where in it is in `rc2k_core::race::service_scene`, its vans in
//! `rc2k_core::race::service_vans`.
//!
//! `--van-template <file.png>` writes the plain van's picture to paint on, and `--list-vans` the vans.

use super::{Job, NIGHT_LAMPS, absolute, fixed, png_file, units};
use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use crate::physics::car_store::Car;
use crate::race::owner::Race;
use rc2k_core::gfx::big_picture::{self, BigPicture};
use rc2k_core::race::car_def::Patched;
use rc2k_core::race::service_scene as scene;
use rc2k_core::race::service_vans::{PLAIN_PICTURE, VanChoice, paint_plain};
use rc2k_core::race::stage_files::StagePrefsFile;
use rc2k_core::system::program_switches::Switches;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// The samples a pixel is drawn with, where the renderer takes them: edges a little smoother than the
/// game's own pictures' (which have the steps of the graphics cards of 1999), and nothing else changed.
const SAMPLES: u32 = 4;

/// The kind of the course's faces that mark where an object stands, and where they hold its turn.
const MARKER_KIND: u8 = 0xFF;
const MARKER_TURN_AT: u32 = 8;
/// The darkness of one polygon of a soft shade (`StagePrefs.shadow_alpha`).
const RING_DARKNESS: u32 = 34;

pub(super) struct Picture {
    pub car: Patched,
    van: VanChoice,
    out: PathBuf,
}

/// The picture this run draws, if it is such a run.
fn picture() -> Option<&'static Picture> {
    match super::JOB.get()? {
        Job::Service(picture) => Some(picture),
        Job::Template(_) | Job::Icons(_) => None,
    }
}

impl Picture {
    /// The picture of `car` the switches ask for.
    pub fn asked(car: &Patched, switches: &Switches) -> Result<Self, String> {
        let out = switches
            .out
            .as_deref()
            .ok_or("--service-picture needs --out <file.png>")?;
        Ok(Self {
            car: car.clone(),
            van: match &switches.van {
                Some(VanChoice::Own(file)) => VanChoice::Own(absolute(file)?),
                Some(van) => van.clone(),
                None => VanChoice::Plain,
            },
            out: png_file(out)?,
        })
    }

    /// The player's own van picture kept, if there is one.
    pub fn read_van(&self) -> Result<(), String> {
        if let VanChoice::Own(file) = &self.van {
            let _ = OWN_VAN.set(read_own_van(file)?);
        }
        Ok(())
    }

    /// Draws the scene and writes it; the program ends.
    pub fn draw(&self, o: Owners<'static>) -> Result<std::convert::Infallible, Refused> {
        let race = o.race;
        if self.van == VanChoice::Plain {
            let _ = OWN_VAN.set(plain_van_png(o)?.into());
        }
        super::set_drawing(SAMPLES);
        super::load(o, super::car_number(&self.car))?;
        dress(race);
        stand_van(race, o)?;
        stand_tent(race, o)?;
        stand_car(race, o)?;
        super::look(race, &scene::EYE);
        let frame = super::take_frame(o)?;
        let rgb: Vec<u8> = frame
            .bgrx
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[b, g, r, _]| [r, g, b])
            .collect();
        let png = rc2k_core::gfx::png_write::encode_rgb(frame.width, frame.height, &rgb)
            .map_err(|why| BadInput(why.0))?;
        super::write(&[(self.out.clone(), png)])
    }
}

/// The van's picture when it is not a file of the game's: a PNG or PCX as it is on the disk.
static OWN_VAN: OnceLock<Arc<[u8]>> = OnceLock::new();

/// The player's own van picture, looked at before anything is loaded.
fn read_own_van(file: &Path) -> Result<Arc<[u8]>, String> {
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

/// The plain van's picture, from the game's own files.
fn plain_van(o: Owners<'static>) -> Result<BigPicture, Refused> {
    const NONE: BadInput = BadInput("the game's van picture (files/b/TX1210.PCX) cannot be read");
    let (name, _) =
        crate::scene::load_texture_picture::picture_file_names(&o.race.course, PLAIN_PICTURE)?;
    let mut picture = crate::gfx::replacement_picture::whole_picture(&name, None)?.ok_or(NONE)?;
    paint_plain(&mut picture).map_err(|why| BadInput(why.0))?;
    Ok(picture)
}

/// The plain van's picture as a PNG.
pub(super) fn plain_van_png(o: Owners<'static>) -> Result<Vec<u8>, Refused> {
    Ok(png_of(&plain_van(o)?).map_err(|why| BadInput(why.0))?)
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

/// The car settled on its springs, then stood under the tent.
fn stand_car(race: &'static Race, o: Owners<'static>) -> Result<(), Refused> {
    super::settle_car(race, o, scene::CAR_HEADING)?;
    let mut blocks = race.car_blocks_mut();
    let position = &mut blocks.cars[0].position;
    let settled = units(position[1].to_bits());
    let [x, z] = scene::CAR_PLACE;
    for (k, at) in [x, settled + scene::CAR_RISE, z].into_iter().enumerate() {
        position[k] = f32::from_bits(fixed(at));
    }
    Ok(())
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
pub(in crate::race) fn cast_shades(car: &Car, cast: Cast<'_>) -> Result<bool, Refused> {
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
