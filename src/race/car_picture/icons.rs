//! A car's small pictures (`--car-icons <car> --out <folder>`): the icon in the race's corner with its
//! mask, and the small car of the results rows, written as the car's own file takes them. How they
//! come out of the drawn car is in `rc2k_core::race::car_icons`.
//!
//! The car stands alone before a flat backdrop, once black and once white: what of the backdrop comes
//! through tells the car from what is round it, and its windows from the rest of it.

use super::{NIGHT_LAMPS, absolute};
use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use crate::race::owner::Race;
use rc2k_core::gfx::pcx_write;
use rc2k_core::race::car_def::{ICON_SHEET, Patched};
use rc2k_core::race::car_icons::{self, Cutout, View};
use rc2k_core::system::program_switches::Switches;
use std::path::PathBuf;

/// The race screen's size in such a run: the car is drawn some twenty times as large as in its icon.
pub const SCREEN: (u32, u32) = (1640, 840);

/// No smoothing of edges: a pixel is the car's or not, and shrinking the picture smooths it.
const SAMPLES: u32 = 1;

/// The distance of the picture's plane, in its pixels, that the car is first drawn with, to see how
/// large it is.
const FIRST_ZOOM: f64 = 500.0;

const BLACK: u32 = 0x00_0000;
const WHITE: u32 = 0xFF_FFFF;

/// What the command line asked for.
pub(super) struct Icons {
    pub car: Patched,
    /// The folder the pictures are written into.
    out: PathBuf,
}

/// The names the pictures' files begin with: the car's own.
fn stem(car: &Patched) -> String {
    match car {
        Patched::Game(number) => format!("car_{number:02}"),
        Patched::Added(id) => id.name().to_owned(),
    }
}

impl Icons {
    /// The icons of `car` the switches ask for.
    pub fn asked(car: &Patched, switches: &Switches) -> Result<Self, String> {
        let out = switches
            .out
            .as_deref()
            .ok_or("--car-icons needs --out <folder>")?;
        let folder = absolute(out.as_ref())?;
        if !folder.is_dir() {
            return Err(format!("{out}: there is no such folder"));
        }
        Ok(Self {
            car: car.clone(),
            out: folder,
        })
    }

    /// Draws the car and writes its pictures; the program ends.
    pub fn draw(&self, o: Owners<'static>) -> Result<std::convert::Infallible, Refused> {
        let race = o.race;
        super::set_drawing(SAMPLES);
        super::load(o, super::car_number(&self.car))?;
        fit_lamps(race, true);
        {
            let mut prefs = race.course.stage_prefs.borrow_mut();
            prefs.shine_scale = prefs.shine_scale * car_icons::SHINE_PERCENT / 100;
        }
        super::settle_car(race, o, car_icons::CAR_HEADING)?;
        // The game's cars have their night lamps on in the results pictures and not in the race icons.
        let (from_the_side, unit) = cut_out(o, &car_icons::RESULTS_VIEW)?;
        fit_lamps(race, false);
        let [icon, mask] = car_icons::race_icon(&cut_out(o, &car_icons::RACE_VIEW)?.0);
        let results = car_icons::results_picture(&from_the_side, unit);
        let sheet = [ICON_SHEET; 2];
        let stem = stem(&self.car);
        let mut files = Vec::new();
        for (name, [width, height], rgb) in [
            ("icon", sheet, icon),
            ("icon_mask", sheet, mask),
            (
                "results",
                car_icons::RESULTS_SIZE.map(|v| v as u32),
                results,
            ),
        ] {
            let pcx = pcx_write::encode_rgb(width, height, &rgb).map_err(|why| BadInput(why.0))?;
            files.push((self.out.join(format!("{stem}_{name}.pcx")), pcx));
        }
        super::write(&files)
    }
}

/// The night lamps put on the cars, or taken off them.
fn fit_lamps(race: &Race, fitted: bool) {
    let mut prefs = race.course.stage_prefs.borrow_mut();
    if fitted {
        prefs.refresh_flags_a |= NIGHT_LAMPS;
    } else {
        prefs.refresh_flags_a &= !NIGHT_LAMPS;
    }
}

/// The car seen from `view`, as large as it is whole on the screen, and the pixels a world unit then
/// takes.
fn cut_out(o: Owners<'static>, view: &View) -> Result<(Cutout, f64), Refused> {
    let room = drawn(o, view, FIRST_ZOOM)?
        .room()
        .map_err(|why| BadInput(why.0))?;
    let zoom = FIRST_ZOOM * room;
    let (_, reach) = car_stands(o.race);
    Ok((drawn(o, view, zoom)?, view.unit(reach, zoom)))
}

/// The car drawn from `view` with the picture's plane `zoom` pixels away, cut out of its backdrop.
fn drawn(o: Owners<'static>, view: &View, zoom: f64) -> Result<Cutout, Refused> {
    let (place, reach) = car_stands(o.race);
    super::look(
        o.race,
        &view.eye(place, car_icons::CAR_HEADING, reach, zoom),
    );
    let before = |colour| {
        super::draw_alone_before(colour);
        super::take_frame(o)
    };
    let (black, white) = (before(BLACK)?, before(WHITE)?);
    Ok(
        Cutout::of(&black.bgrx, &white.bgrx, black.width as usize)
            .map_err(|why| BadInput(why.0))?,
    )
}

/// The car's middle, and how far the farthest of its hull's points is from it along the ground.
fn car_stands(race: &Race) -> ([f64; 3], f64) {
    let blocks = race.car_blocks();
    let car = &blocks.cars[0];
    let points = 0..car.probe_count as usize;
    let reach = car.probe_point_x[points.clone()]
        .iter()
        .zip(&car.probe_point_z[points])
        .map(|(x, z)| (f64::from(*x).powi(2) + f64::from(*z).powi(2)).sqrt())
        .fold(0.0, f64::max);
    (car.position.map(|v| super::units(v.to_bits())), reach)
}
