//! `race::loadlevel_init`'s "render3d initmud": 64 KB on `CourseLists.mud_list[0]` for the mud
//! (`mud`), the car's mud file (`files\b\mudfile.0xx`, xx the car's file number; a mod's car: its own
//! mud picture) read into it, the
//! mud's state cleared, and 256 colours sampled from a picture surface
//! (`Textures::first_textures[193]`, locked and unlocked by `draw_calls::texture_store::lock_texture` /
//! `draw_calls::texture_store::unlock_texture`).

use crate::errors::BadInput;
use crate::errors::Refused;
use crate::race::kind_store::KindTables;
use crate::race::owner::Race;
use crate::race::owner_shared::RaceShared;
use rc2k_core::net::net_race::NetRace;

const MUD_LEN: u32 = 0x1_0000;

/// The car number held to the cars in the tables (signed), its entry of `car_file_numbers`.
pub fn car_file_number(kinds: &KindTables, car: u32) -> u32 {
    // Logic in `rc2k_core::race::cars::table_entry`.
    let n = rc2k_core::race::cars::table_entry(car, kinds.car_file_numbers.len());
    kinds.car_file_numbers[n]
}

/// The pixel at (x, y) of `surface`, taken apart by `gfx::pixel_to_components`. The conversion
/// looks only at the bits its format's masks name, which for a 16-bit surface are all in the low
/// half, so the pixel alone is handed to it.
fn read_pixel(
    x: u32,
    y: u32,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<u32, BadInput> {
    let drawing = &gfx.drawing;
    let rows = crate::gfx::rows::Rows::new(
        drawing.draw_surface.pixels.get(),
        drawing.draw_surface.pitch.get(),
        drawing.draw_surface.height.get(),
    );
    let row = rows.at(y, 0)?;
    // A pixel of the surface's row: bytes of a picture, not a record.
    let pixel = if drawing.draw_surface.bits_per_pixel.get() == 0x10 {
        u32::from(
            row.offset(x.wrapping_mul(2))
                .read::<u16>("the surface's pixel")?,
        )
    } else {
        row.offset(x.wrapping_mul(4))
            .read::<u32>("the surface's pixel")?
    };
    let format = crate::gfx::pixel_format::layout(system, gfx, drawing.draw_surface.format.get())?;
    Ok(crate::gfx::pixel_to_components::pixel_to_components(
        &format, pixel,
    ))
}

/// `read_pixel` inside the surface (unsigned), else 0.
pub(super) fn mud_pixel(
    x: u32,
    y: u32,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<u32, BadInput> {
    let drawing = &gfx.drawing;
    // Logic in `rc2k_core::race::mud::inside`.
    if !rc2k_core::race::mud::inside(
        x,
        y,
        drawing.draw_surface.width.get(),
        drawing.draw_surface.height.get(),
    ) {
        return Ok(0);
    }
    read_pixel(x, y, gfx, system)
}

/// The player's car's mud: a mod's mud picture for the car where there is one, else the game's file.
///
/// The game's: writes the car's file number's two digits (tens and units, each + '0') into the path and
/// reads the file into the mud's `MUD_LEN` bytes (what the file does not reach stays 0).
fn load_mud(
    kinds: &KindTables,
    shared: &RaceShared,
    net_race: Option<NetRace>,
) -> Result<Vec<u8>, Refused> {
    let car = shared.own_car(net_race).car_kind;
    if let Some(path) = super::active_cars::media_path(car, rc2k_core::race::car_media::Slot::Mud) {
        let resolved = crate::files::resolve_path::resolve_for_read(&path)?;
        let file = crate::files::read_game_file(&resolved)
            .map_err(|_| BadInput("a car's mud picture that cannot be read"))?;
        let picture = rc2k_core::gfx::big_picture::decode(&file)?;
        return Ok(rc2k_core::race::mud::strength_maps(&picture)?);
    }
    // Logic in `rc2k_core::race::mud::file_digits`.
    let (tens, units) = rc2k_core::race::mud::file_digits(car_file_number(kinds, car));
    let path = {
        let mut vars = shared.vars_mut();
        vars.mud_path[0x11] = tens as u8;
        vars.mud_path[0x12] = units as u8;
        let end = vars
            .mud_path
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(vars.mud_path.len());
        vars.mud_path[..end].to_vec()
    };
    let mut mud = vec![0; MUD_LEN as usize];
    crate::files::read_whole_file::read_whole_file_into(&path, &mut mud)?;
    Ok(mud)
}

/// Zeroes the 18 mud dwords and the two after them.
fn clear_mud_state(shared: &RaceShared) {
    // The 18 dwords from `mud_frames` to the end of `mud_splash_counts`.
    let mut v = shared.vars_mut();
    v.mud_frames = 0;
    v.mud_texture = 0;
    v.mud_thrown_in = [0.0; 4];
    v.mud_splashes_in = [0.0; 4];
    v.mud_thrown_counts = [0; 4];
    v.mud_splash_counts = [0; 4];
    v.mud_turn_a[0] = 0;
    v.mud_turn_b[0] = 0;
}

/// Samples 256 colours from the locked surface (`draw_calls::texture_store::lock_texture`): colour n at
/// (0x89 + (n & 3) + (n >> 5) * 4, 0x68 + ((n & 0x1C) >> 2)) by `mud_pixel`; then unlocks it
/// (`draw_calls::texture_store::unlock_texture`).
fn sample_mud_colours(
    shared: &RaceShared,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    let textures = &scene.textures;
    // `Textures::first_textures[193]`: the surface sampled.
    crate::draw_calls::texture_store::lock_texture::lock_texture_in(
        gfx,
        textures.first_textures()[193],
    )?;
    // Logic in `rc2k_core::race::mud::sample_place`.
    for n in 0..rc2k_core::race::mud::SAMPLES {
        let (x, y) = rc2k_core::race::mud::sample_place(n);
        shared.vars_mut().mud_colours[n as usize] = mud_pixel(x, y, gfx, system)?;
    }
    crate::draw_calls::texture_store::unlock_texture::unlock_texture(
        gfx,
        textures.first_textures()[193],
    )?;
    Ok(())
}

/// Adds 0x10000 to the list's total, loads the mud and stores it (`StageData::mud`), then runs
/// `clear_mud_state` and `sample_mud_colours`.
pub(super) fn init_mud(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
    net_race: &rc2k_core::net::net_race::NetRaceSlot,
) -> Result<(), Refused> {
    let course = &race.course;
    {
        let mut lists = course.lists.borrow_mut();
        lists.course_bytes_total = lists.course_bytes_total.wrapping_add(MUD_LEN);
    }
    let mud = load_mud(race.kind_tables(), &race.shared, net_race.get())?;
    course
        .stage
        .mud
        .take(&course.memory().mud_list, MUD_LEN, mud)?;
    clear_mud_state(&race.shared);
    sample_mud_colours(&race.shared, scene, gfx, system)
}
