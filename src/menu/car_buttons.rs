//! The variables: `event.shown.car` the car shown (an entry of the carousel's records, up to
//! `car_table.last_car`), `event.shown.picture` the slideshow's picture (0 .. 99),
//! `event.shown.car_page` the specification's page (0 .. 3), `loop_flags.leave_screen` the screen
//! loop's leaving switch.

use crate::errors::Refused;
use crate::menu::load_car_background::load_car_background;
use crate::menu::load_slideshow_picture::load_slideshow_picture_in;
use crate::menu::owner::Menus;
use crate::owners::Owners;
use crate::sound::play_car_stream::play_car_stream;

pub use rc2k_core::menu::cars::{Button as Which, Call};

/// A button through `rc2k_core::menu::cars::press`: the variables loaded, changed and
/// stored, then its calls made.
pub fn press(
    menus: &Menus,
    b: Which,
    call: &mut dyn FnMut(Call) -> Result<(), Refused>,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    use rc2k_core::menu::cars::Shown;

    let mut s = Shown {
        car: menus.screens.event.read().shown.car,
        last_car: data.cars.table.read().last_car,
        picture: menus.screens.event.read().shown.picture,
        page: menus.screens.event.read().shown.car_page,
        leave: menus.screens.loop_flags.read().leave_screen,
    };
    let calls = rc2k_core::menu::cars::press(b, &mut s);
    menus.screens.event.write().shown.car = s.car;
    menus.screens.event.write().shown.picture = s.picture;
    menus.screens.event.write().shown.car_page = s.page;
    menus.screens.loop_flags.write().leave_screen = s.leave;
    for &c in calls {
        call(c)?;
    }

    Ok(())
}

/// A button's call made.
pub(super) fn make_call(o: Owners<'static>, call: Call) -> Result<(), Refused> {
    let data = o.data;
    match call {
        Call::Background => load_car_background(o.menus, o.gfx, o.system, data),
        Call::Stream => play_car_stream(
            &mut |name, volume| {
                crate::sound::start_stream::start_stream(o, name, volume);
            },
            o.menus,
            o.sound,
            &o.audio.sample_names,
            data,
        ),
        Call::Picture(way) => load_slideshow_picture_in(o, way),
    }
}
