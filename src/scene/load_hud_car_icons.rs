//! `scene::load_hud_car_icons`: the two car icons painted into the HUD's texture (kind 0xC1), or
//! with three or more players every race car's at half size (`car_icons::half_place`):
//! car 0's model and car 1's, from the icon sheets `tx1822` .. `tx1825` (the 34 cars and the
//! bonus vehicles, 82 x 42 each, with their masks). The game's log calls every texture a
//! "plate".
//!
//! Unless kind 0xC1's first texture is none, twice, for the player's car (the own car, or in a
//! network session the block of the network player's car, its `car_kind`) and then for the second
//! player's car:
//! - `scene::car_icon_number` of it gives the icon's number;
//! - under 0x12 the pictures `files\b\tx1822.pcx` and `tx1823.pcx`, else `tx1824.pcx` and
//!   `tx1825.pcx`;
//! - the icon's place on the sheet from the icon tables by the number, and its place on the
//!   texture (0xAD, 0x68 for the first and 0x94 for the second);
//! - `scene::upload_car_icon`.
//!
//! A car a mod gave icon pictures (`active_cars::icon_of`) has its icon from them: the top left of the
//! mod's picture (and its mask picture) in place of the sheets' piece.
//!
//! Refuses a number of 0x24 or more (the tables' room) and a car without its block.

use crate::errors::Refused;
use crate::memory::session::TextPlace;
use crate::scene::car_icon_number::car_icon_number;
use crate::scene::file_numbers_store::texts;
use crate::scene::upload_car_icon::{CarIcon, upload_car_icon};
use rc2k_core::hud::small_cars::IconOf;

// ---- game data ----
/// `files\b\tx1822.pcx` .. `tx1825.pcx`.
const NAMES: [usize; 4] = [
    texts::CAR_ICON_0,
    texts::CAR_ICON_1,
    texts::CAR_ICON_2,
    texts::CAR_ICON_3,
];

// Logic: `rc2k_core::scene::car_icons`
pub fn load_hud_car_icons(
    scene: &crate::scene::owner::Scene,
    race: &crate::race::owner::Race,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
    net_race: &rc2k_core::net::net_race::NetRaceSlot,
) -> Result<(), Refused> {
    let shared = &race.shared;
    use rc2k_core::scene::car_icons;
    let texture: u32 = scene.textures.first_textures()[193];
    if texture == rc2k_core::scene::textures::NONE {
        return Ok(());
    }
    let player = if let Some(net_race) = net_race.get() {
        let car = car_icons::one_car(net_race.player)?;
        shared.race_car_or(car, "a car without its block")?.car_kind
    } else {
        race.car_blocks().cars[0].car_kind
    };
    // One car's icon painted at a place of the texture: its mod's pictures, or its model's piece of the sheets.
    let paint =
        |car_kind: u32, [target_x, target_y]: [u32; 2], half: bool| -> Result<(), Refused> {
            if let Some(own) = crate::race::active_cars::icon_of(car_kind) {
                let sheet = ModPicturePath::of(own.picture);
                let mask = ModPicturePath::of(own.mask);
                return upload_car_icon(
                    &CarIcon {
                        sheet: &sheet,
                        alpha_sheet: &mask,
                        texture,
                        sheet_x: 0,
                        sheet_y: 0,
                        target_x,
                        target_y,
                        half,
                    },
                    gfx,
                    system,
                );
            }
            let number = car_icon_number(race, car_kind);
            car_icons::check_numbers([number, 0])?;
            let names = car_icons::pictures(number);
            let (sheet, alpha_sheet) = (
                scene.path_text(NAMES[names]),
                scene.path_text(NAMES[names + 1]),
            );
            upload_car_icon(
                &CarIcon {
                    sheet: &sheet,
                    alpha_sheet: &alpha_sheet,
                    texture,
                    sheet_x: scene.texture_places().car_icon_sheet_x[number as usize],
                    sheet_y: scene.texture_places().car_icon_sheet_y[number as usize],
                    target_x,
                    target_y,
                    half,
                },
                gfx,
                system,
            )
        };
    if crate::race::viewer::splits_past_two(race) && net_race.get().is_none() {
        // Three or more players: every car a part may show (a replay's groups show the fifth to
        // the eighth too), at half size, four to a row's place.
        let cars = (shared.view().race_cars as usize).min(car_icons::CARS as usize);
        for n in 0..cars {
            let place = car_icons::half_place(n)
                .ok_or(crate::errors::BadInput("a car icon past the eighth car"))?;
            paint(race.car_blocks().cars[n].car_kind, place, true)?;
        }
        return Ok(());
    }
    let second = race.car_blocks().cars[1].car_kind;
    // Both numbers are checked before anything is uploaded.
    car_icons::check_numbers([icon_number(race, player), icon_number(race, second)])?;
    for (car, target_y) in [player, second].into_iter().zip(car_icons::ROWS) {
        paint(car, [car_icons::COLUMN, target_y], false)?;
    }
    Ok(())
}

/// Where a car's icon is: the paths of its picture and its mask, and its left top corner there in
/// the pixels of the game's icon sheets.
pub(crate) struct IconSource {
    pub picture: Vec<u8>,
    pub mask: Vec<u8>,
    pub corner: [u32; 2],
}

/// Where `icon` is (the icons the race shows large are painted from the same files).
pub(crate) fn icon_source(
    scene: &crate::scene::owner::Scene,
    race: &crate::race::owner::Race,
    icon: IconOf,
) -> Result<IconSource, Refused> {
    let car = match icon {
        IconOf::Mod { picture, mask } => {
            return Ok(IconSource {
                picture: ModPicturePath::of(picture).0,
                mask: ModPicturePath::of(mask).0,
                corner: [0, 0],
            });
        }
        IconOf::Game(car) => car,
    };
    use rc2k_core::scene::car_icons;
    let number = car_icon_number(race, car);
    car_icons::check_numbers([number, 0])?;
    let pair = car_icons::pictures(number);
    let path = |name: usize| scene.path_text(name).text("a car icon's path");
    let places = scene.texture_places();
    Ok(IconSource {
        picture: path(NAMES[pair])?,
        mask: path(NAMES[pair + 1])?,
        corner: [
            places.car_icon_sheet_x[number as usize],
            places.car_icon_sheet_y[number as usize],
        ],
    })
}

/// The icon number a car's model has, 0 for a car whose icon a mod gave (it has no place on the sheets).
fn icon_number(race: &crate::race::owner::Race, car_kind: u32) -> u32 {
    match crate::race::active_cars::icon_of(car_kind) {
        Some(_) => 0,
        None => car_icon_number(race, car_kind),
    }
}

/// The game's path of a mod's added picture (numbered from 3000, read from the extra folder), as a text the
/// picture loader reads; the path names a PCX, so the loader never writes to it.
struct ModPicturePath(Vec<u8>);

impl ModPicturePath {
    fn of(number: u32) -> Self {
        Self(format!("files\\s\\extr\\tx{number:04}.pcx").into_bytes())
    }
}

impl TextPlace for ModPicturePath {
    fn text(&self, _what: &str) -> Result<Vec<u8>, crate::errors::BadInput> {
        Ok(self.0.clone())
    }

    fn write_text_at(
        &self,
        _at: usize,
        _bytes: &[u8],
        _what: &str,
    ) -> Result<(), crate::errors::BadInput> {
        Err(crate::errors::BadInput(
            "a write into an icon picture's path",
        ))
    }
}
