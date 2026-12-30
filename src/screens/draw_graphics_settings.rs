//! The graphics page: item 2 (the video card) is choosable where the system lists more than one
//! card (`render::gpu_choice`), and says the card's name; each setting's name is a string picked by its value, with the screen mode
//! ("w x h x bits") on row 1. The page has two parts (`menu::graphics_page`): the game's own
//! rows and the screen mode, then the rows added since. Refuses what `menu::enable_item` refuses (no current menu).

use crate::errors::Refused;
use crate::gfx::owner::Gfx;
use crate::menu::disable_item::set_item;
use crate::menu::owner::Menus;
use crate::text::draw_text::Canvas;

/// (the setting, its first string, its row) for the names; row 1 is the screen mode.
type Name = (fn(&Menus, &Gfx) -> u32, u32, i32);

const NAMES: [Name; 8] = [
    (|_, gfx| gfx.display.choices.card.get(), 0x38F, 0),
    (|_, gfx| gfx.display.choices.buffering.get(), 0x391, 2),
    (|_, gfx| gfx.display.choices.mipmapping.get(), 0x56D, 3),
    (|menus, _| menus.options.read().lens_flare, 0x56D, 4),
    (|menus, _| menus.options.read().reflections, 0x56D, 5),
    (|menus, _| menus.options.read().car_shadows, 0x396, 6),
    (|menus, _| menus.options.read().car_detail, 0x393, 7),
    (|menus, _| menus.options.read().headlights, 0x394, 8),
];

/// The page's anisotropic filtering, anti-aliasing, sharp scaling and driver items.
const ANISOTROPY_ITEM: u32 = 0x11;
const ANTI_ALIASING_ITEM: u32 = 0x12;
const SHARP_SCALING_ITEM: u32 = 0x14;
const DRIVER_INSIDE_ITEM: u32 = 0x15;

/// The frame limit as the page shows it: "off", "display (72 fps)" or "30 fps".
fn frame_limit_text(o: crate::owners::Owners<'static>) -> Vec<u8> {
    use crate::strings::append_string_by_id::own_text;
    use rc2k_core::gfx::frame_limit::{FrameLimit, display_rate};
    use rc2k_core::strings::format::{Pad, decimal};
    use rc2k_core::strings::own::id;
    let own = |n: u32| own_text(o.strings, n);
    let smooth = crate::race::blend::smooth_on();
    let rate = |frames: u32| {
        let mut text = decimal(frames, Pad::None);
        text.push(b' ');
        text.extend(own(id::FRAMES_A_SECOND));
        text
    };
    match crate::platform::pacing::frame_limit() {
        FrameLimit::Off => own(id::NO_LIMIT),
        FrameLimit::Rate(n) => rate(n),
        FrameLimit::Display => {
            let shown = display_rate(crate::platform::pacing::display_refresh(), smooth);
            let mut text = own(id::DISPLAY);
            text.extend(b" (");
            text.extend(rate(shown.round() as u32));
            text.push(b')');
            text
        }
    }
}

/// How an item looks and where it stands in a part of the page: the part's rows take the
/// places of the first rows, the item's table place less what is raised.
struct Placed {
    item: u32,
    /// The row of the part's value column the item's value is drawn in.
    row: i32,
    /// The item's look when shown.
    look: rc2k_core::menu::items::Look,
}

const fn row(item: u32, row: i32, string: u32) -> Placed {
    Placed {
        item,
        row,
        look: rc2k_core::menu::items::Look {
            string,
            passed_over: false,
            behind: rc2k_core::screens::menus::Behind::NothingEither,
        },
    }
}

/// The game's own rows (items 2 to 0xA: card, resolution, buffering, mipmapping, lens flare,
/// reflections, car shadows, car detail, headlights) and their strings: the first part's.
const GAME_ROWS: [(u32, u32); 9] = [
    (2, 0x380),
    (3, 0x381),
    (4, 0x383),
    (5, 0x384),
    (6, 0x385),
    (7, 0x38A),
    (8, 0x38B),
    (9, 0x38C),
    (0xA, 0x38D),
];
/// The first part's rows added to the game's own: the screen mode, on the row after the game's.
const FIRST_PART_ADDED: [Placed; 1] = [row(0xE, 9, 0x20E1)];
/// The second part's rows, in order.
const SECOND_PART: [Placed; 8] = [
    row(0x10, 0, 0x20B0),
    row(0xB, 1, 0x20C8),
    row(0xC, 2, 0x20E8),
    row(0xD, 3, 0x20E0),
    row(ANISOTROPY_ITEM, 4, 0x21DA),
    row(ANTI_ALIASING_ITEM, 5, 0x21DB),
    row(SHARP_SCALING_ITEM, 6, 0x21DD),
    row(
        DRIVER_INSIDE_ITEM,
        7,
        rc2k_core::strings::own::id::DRIVER_INSIDE,
    ),
];
/// The table's y of the row an item is on is `FIRST_ROW_Y + 27 * row` for the rows of the first
/// part, so an item `raised` by the difference stands on another row.
const FIRST_ROW_Y: i32 = 147;
const ROW_STEP: i32 = 27;
/// The turning button (above "test new mode") and the test button, on both parts.
const TURN_ITEM: u32 = 0x13;
const APPLY_ITEM: u32 = 0xF;

/// Shows the items of the part on show, hides the others and places them.
fn arrange_items(menus: &Menus, second: bool) -> Result<(), Refused> {
    use crate::menu::axes_items::{set_look, shown_look};
    use rc2k_core::menu::items::Look;
    use rc2k_core::screens::menus::Behind;
    let raise = |item: u32, by: i32| -> Result<(), Refused> {
        crate::menu::item_at::item_at(menus, item)?.update(|state| state.raised = by as u32);
        Ok(())
    };
    let (shown, hidden) = if second {
        (&SECOND_PART[..], &FIRST_PART_ADDED[..])
    } else {
        (&FIRST_PART_ADDED[..], &SECOND_PART[..])
    };
    for placed in shown {
        set_look(menus, placed.item, placed.look, false)?;
        let stands_at = FIRST_ROW_Y + ROW_STEP * placed.row;
        let table_y = crate::menu::item_at::item_at(menus, placed.item)?.fixed().y;
        raise(placed.item, table_y - stands_at)?;
    }
    for placed in hidden {
        set_look(menus, placed.item, placed.look, true)?;
    }
    for (item, string) in GAME_ROWS {
        set_look(menus, item, shown_look(string), second)?;
    }
    // The test button and the turning button are on both parts; the turning button reads "more
    // options" on the first and "first page" on the second.
    use rc2k_core::strings::own::id::{ADVANCED_FIRST, GRAPHICS_MORE};
    let turn_text = if second {
        ADVANCED_FIRST
    } else {
        GRAPHICS_MORE
    };
    for (item, string) in [(APPLY_ITEM, 0x38E), (TURN_ITEM, turn_text)] {
        let look = Look {
            string,
            passed_over: false,
            behind: Behind::RightButton,
        };
        set_look(menus, item, look, false)?;
    }
    Ok(())
}

/// The anisotropic filtering and anti-aliasing values (rows 4 and 5 of the second part), or the
/// items greyed and the values left out where the renderer takes none (the software rasteriser,
/// the handheld's GL ES).
fn draw_sampling_rows(
    menus: &Menus,
    screen: &mut crate::screens::game_screen::SettingsScreen<'_>,
    own: &dyn Fn(u32) -> Vec<u8>,
) -> Result<(), Refused> {
    use crate::render::sampling;
    use rc2k_core::gfx::sampling_levels::{OFF, times};
    use rc2k_core::screens::settings_pages::graphics_value;
    let text = |samples: u32| {
        if samples == OFF {
            own(rc2k_core::strings::own::id::OFF)
        } else {
            times(samples).into_bytes()
        }
    };
    for (item, row, available, samples) in [
        (
            ANISOTROPY_ITEM,
            4,
            sampling::anisotropy_available(),
            sampling::anisotropy(),
        ),
        (
            ANTI_ALIASING_ITEM,
            5,
            sampling::multisampling_available(),
            sampling::samples(),
        ),
    ] {
        set_item(menus, item, available)?;
        if available {
            graphics_value(screen, row, &text(samples))?;
        }
    }
    Ok(())
}

pub fn draw_graphics_settings(
    o: crate::owners::Owners<'static>,
    gfx: &crate::gfx::owner::Gfx,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let menus = o.menus;
    let display = &gfx.display;
    // The logic is in `rc2k_core::screens::settings_pages::graphics`.
    use crate::screens::game_screen::SettingsScreen;
    {
        let own = |n: u32| crate::strings::append_string_by_id::own_text(o.strings, n);
        // The video card's row can be stepped where the system lists several cards.
        let card = crate::render::gpu_choice::row(&own);
        set_item(menus, 2, card.enabled)?;
        let place = display.choices.resolution.get();
        let size = |i: usize| display.choices.list.dword(place, i, "a screen mode");
        let resolution = if crate::gfx::monitor_sizes::is_window_listed(size(0)?, size(1)?) {
            rc2k_core::gfx::resolutions::window_label(
                size(0)?,
                size(1)?,
                &own(rc2k_core::strings::own::id::WINDOW),
            )
        } else {
            rc2k_core::gfx::resolutions::label(
                size(0)?,
                size(1)?,
                crate::gfx::monitor_sizes::custom(),
                &own(rc2k_core::strings::own::id::CUSTOM),
            )
        };
        let second = crate::menu::graphics_page::second_part();
        arrange_items(menus, second)?;
        let mut screen = SettingsScreen::new(canvas, o);
        use rc2k_core::screens::settings_pages::graphics_value;
        use rc2k_core::strings::own::id;
        if second {
            let rain = own(if crate::menu::advanced_items::rain_and_snow_on(o) {
                id::ON
            } else {
                id::OFF
            });
            graphics_value(&mut screen, 0, &rain)?;
            graphics_value(&mut screen, 1, &frame_limit_text(o))?;
            let mut scale = rc2k_core::strings::format::decimal(
                crate::render::render_scale(),
                rc2k_core::strings::format::Pad::None,
            );
            scale.extend(b" %");
            graphics_value(&mut screen, 2, &scale)?;
            let hud_box = match crate::hud::box_ratio::get() {
                rc2k_core::hud::anchor::BoxRatio::Full => own(id::FULL_SCREEN),
                other => other.name().as_bytes().to_vec(),
            };
            graphics_value(&mut screen, 3, &hud_box)?;
            draw_sampling_rows(menus, &mut screen, &own)?;
            let sharp = if crate::render::sampling::sharp_scaling() {
                id::ON
            } else {
                id::OFF
            };
            graphics_value(&mut screen, 6, &own(sharp))?;
            let driver = if crate::race::cabin_view::driver_hidden() {
                id::DRIVER_HIDDEN
            } else {
                id::DRIVER_SHOWN
            };
            graphics_value(&mut screen, 7, &own(driver))?;
        } else {
            let ids = NAMES.map(|(setting, first, _)| setting(menus, gfx).wrapping_add(first));
            rc2k_core::screens::settings_pages::graphics(
                &mut screen,
                ids,
                Some(&card.text),
                &resolution,
            )?;
            let window = own(match crate::platform::window_mode::get() {
                crate::platform::window_mode::WindowMode::Window => id::WINDOW,
                crate::platform::window_mode::WindowMode::FullScreen => id::FULL_SCREEN,
                crate::platform::window_mode::WindowMode::Borderless => id::BORDERLESS,
            });
            graphics_value(&mut screen, FIRST_PART_ADDED[0].row, &window)?;
        }
        Ok(())
    }
}
