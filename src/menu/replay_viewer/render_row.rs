//! The replay viewer's "render to video" button, a third row under the two rows of buttons: the
//! snapshot button's camera picture, centred, which the down arrow reaches from the lower row.
//! Enter on it opens the dialog of `menu::replay_viewer::render_dialog` (size, frame rate, part of
//! the replay, quality, sound); "render" there has a program of its own render the part chosen into
//! a video file in `savedata/videos`, named by the date and time
//! (`menu::replay_viewer::render_progress` shows how far it has come), and "cancel" leaves the
//! viewer as it was. The row's state is `race::render_row`. Beside the render button is the
//! "mods" button, a text: Enter on it opens the window of `menu::replay_viewer::mods_window` that
//! says which mods the replay was made with.

use crate::errors::Refused;
use crate::owners::Owners;
use crate::race::owner::Race;
use crate::race::render_row::{mods_selected, render_selected};
use rc2k_core::race::render_dialog::Part;

/// The viewer's number of the key table's down, up and left arrows, and Enter.
pub const KEY_UP: u8 = 0x66;
pub const KEY_DOWN: u8 = 0x6B;
pub const KEY_LEFT: u8 = 0x68;
pub const KEY_RIGHT: u8 = 0x69;
pub const KEY_ENTER: u8 = 0x1C;

/// The lower row's buttons (the down arrow from them reaches the row).
pub const LOWER_ROW: std::ops::RangeInclusive<u32> = 13..=25;

/// The video file's name for a moment: `replay_YYYY-MM-DD_HH-MM-SS.mp4`.
fn file_name(t: &rc2k_core::system::time::LocalTime) -> String {
    format!(
        "replay_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.mp4",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

/// Whether this build offers rendering a replay to a video: it starts a child process of the
/// program and `ffmpeg`, which phones, the web build and the Vita cannot do, so the viewer shows no
/// render button there.
pub const OFFERED: bool = cfg!(not(any(
    target_os = "ios",
    target_os = "android",
    web,
    target_os = "vita"
)));

/// The lower row's snapshot button, whose camera picture the render button shows.
const CAMERA_ITEM: u32 = 23;

/// Where the row is, in the panel's 800 x 600 units: the picture's `uv` (the snapshot button's),
/// its width, and the row's top and height (as far below the lower row as the lower row is
/// below the upper).
struct Place {
    uv: [u32; 4],
    width: u32,
    top: u32,
    height: u32,
}

fn row_place(race: &Race) -> Result<Option<Place>, Refused> {
    use crate::race::viewer_state_store::{ReplayViewBlock, ViewerPicture};
    let replay = &race.replay;
    let panel = race.viewer_panel();
    let ViewerPicture::Rectangle(offset) =
        ReplayViewBlock::item_picture(replay.replay_view(), CAMERA_ITEM)?
    else {
        return Ok(None);
    };
    let uv = panel.rectangle_at(offset)?;
    let place = |index: u32| -> Result<[u32; 4], Refused> {
        let bytes = ReplayViewBlock::item_place(replay.replay_view(), index)?
            .read_array::<16>("a viewer item's place")?;
        Ok(std::array::from_fn(|k| {
            u32::from_le_bytes([
                bytes[4 * k],
                bytes[4 * k + 1],
                bytes[4 * k + 2],
                bytes[4 * k + 3],
            ])
        }))
    };
    let (upper, lower) = (place(0)?, place(*LOWER_ROW.start())?);
    Ok(Some(Place {
        uv,
        width: (uv[2] as i32).unsigned_abs(),
        top: lower[1].wrapping_add(lower[1].wrapping_sub(upper[1])),
        height: lower[3],
    }))
}

/// The render button drawn on the viewer's frame, after the list's items: the snapshot button's
/// picture, centred under the lower row as far below it as the lower row is below the upper,
/// lit as a highlighted button is when it has the highlight.
pub fn draw_button(
    race: &Race,
    list_state: &crate::menu::list_state::ListState,
    system: &crate::system::owner::System,
    scene: &crate::scene::owner::Scene,
) -> Result<(), Refused> {
    if !OFFERED {
        return Ok(());
    }
    let panel = race.viewer_panel();
    let Some(place) = row_place(race)? else {
        return Ok(());
    };
    panel.item_place[0].set(400u32.wrapping_sub(place.width / 2));
    panel.item_place[1].set(place.top);
    panel.item_place[2].set(place.width);
    panel.item_place[3].set(place.height);
    let colour = rc2k_core::race::viewer::item_colour(
        0,
        render_selected(race),
        || false,
        || {
            list_state
                .read()
                .frame_clock
                .wrapping_sub(list_state.read().move_clock)
        },
    );
    crate::drive::tyre_quad::tyre_quad(
        place.uv,
        &panel.item_place,
        colour,
        panel,
        system,
        scene.scratch.game_scratch(),
        rc2k_core::hud::anchor::Spread::Centred,
    )
}

/// Layout units between the render button and the "mods" label.
const LABEL_GAP: u32 = 24;
/// The label's strength: dim at rest, flashing between full and half while it has the highlight.
const LABEL_REST: u8 = 170;
const LABEL_FLASH: u8 = 110;

/// The "mods" button, as a text in the race's notice style to the right of the render button (centred
/// where the render button is not offered), drawn over the finished frame.
pub fn draw_mods_label(o: Owners<'static>) -> Result<(), Refused> {
    let race = o.race;
    if race.shared.replay_file().index.block_count.get() == 0 {
        return Ok(());
    }
    let Some(place) = row_place(race)? else {
        return Ok(());
    };
    let text = rc2k_core::files::ansi::ansi_text(&crate::strings::append_string_by_id::own_text(
        o.strings,
        rc2k_core::strings::own::id::VIEWER_MODS,
    ));
    let screen = o.system.session.screen.get();
    let (w, h) = (screen.width.get() as i32, screen.height.get() as i32);
    // Layout units to pixels: the height over 600, the 4:3 panel centred.
    let unit = h as f32 / 600.0;
    let centre = w / 2;
    let left = if OFFERED {
        centre + ((place.width / 2 + LABEL_GAP) as f32 * unit) as i32
    } else {
        centre - (100.0 * unit) as i32
    };
    let area = [left, 0, (200.0 * unit) as i32, h];
    let strength = if mods_selected(race) {
        let clock = o
            .menus
            .list
            .read()
            .frame_clock
            .wrapping_sub(o.menus.list.read().move_clock);
        if clock & 8 == 0 { 255 } else { LABEL_FLASH }
    } else {
        LABEL_REST
    };
    let locked_here = o.gfx.locked.surface.get() != 1;
    if locked_here && crate::platform::lock_surface(o.gfx, o.system) < 1 {
        return Ok(());
    }
    crate::gfx::notice_text::draw_in(
        o,
        &rc2k_core::files::ansi::ansi_bytes(&text),
        area,
        place.top as i32 + 4,
        strength,
    );
    if locked_here {
        crate::platform::unlock_surface(o.gfx);
    }
    Ok(())
}

/// The render dialog's answer: the part of the replay chosen is rendered by a program of its own
/// (this one, started with `--render-replay` on a copy of the replay as it is viewed), which
/// draws the race at the size chosen. The viewer waits behind the progress panel
/// (`menu::replay_viewer::render_progress`) and is as it was when that ends; cancelling it removes what was
/// written. Cancelling the dialog changes nothing.
pub fn render(race: &'static Race, o: Owners<'static>) -> Result<(), Refused> {
    let replay = &race.replay;
    let blocks = race.shared.replay_file().index.block_count.get();
    if blocks == 0 {
        return Ok(());
    }
    let folder = crate::files::host_path(b"savedata\\videos");
    if let Err(e) = std::fs::create_dir_all(&folder) {
        crate::program_log::log(&format!("viewer: {}: {e}", folder.display()));
        return Ok(());
    }
    let name = file_name(&crate::platform::os::local_time());
    let out = folder.join(&name);
    let (mark_in, mark_out) = (
        race.viewer_buffers().mark_in.get(),
        race.viewer_buffers().mark_out.get(),
    );
    let marks = (mark_in, mark_out) != rc2k_core::race::viewer_flow::opened_marks(blocks);
    let target = crate::menu::replay_viewer::render_dialog::Target {
        folder: "savedata/videos",
        file: &name,
    };
    let Some(chosen) = crate::menu::replay_viewer::render_dialog::ask(o, marks, &target) else {
        return Ok(());
    };
    let view = replay.replay_view();
    let (from, to) = match chosen.part {
        Part::Whole => (None, None),
        Part::FromHere => (
            Some(view.replay_block.get() * 100 + view.replay_frame.get()),
            None,
        ),
        Part::Marked => (Some(mark_in * 100), Some(mark_out * 100)),
    };
    let stem = name.trim_end_matches(".mp4");
    let temp_name = format!("{stem}.replay.tmp");
    let saved = crate::race::save_viewed_replay::save_to_file(
        race,
        o.system,
        format!("savedata\\videos\\{temp_name}").as_bytes(),
    )?;
    if !saved {
        crate::race::dialogs::notice(
            rc2k_core::strings::own::id::RENDER_FAILED,
            "the replay could not be copied for the render",
        );
        return Ok(());
    }
    let screen = o.system.session.screen.get();
    let size = chosen
        .size
        .unwrap_or((screen.width.get(), screen.height.get()));
    let job = crate::menu::replay_viewer::render_progress::Render {
        replay: folder.join(temp_name),
        out,
        size,
        fps: chosen.fps,
        quality: chosen.quality,
        encoder: chosen.encoder,
        sound: chosen.sound,
        from,
        to,
    };
    crate::menu::replay_viewer::render_progress::run(o, &job);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_named_by_the_date() {
        let t = rc2k_core::system::time::LocalTime {
            year: 2026,
            month: 11,
            weekday: 2,
            day: 17,
            hour: 9,
            minute: 5,
            second: 7,
            milliseconds: 0,
        };
        assert_eq!(file_name(&t), "replay_2026-11-17_09-05-07.mp4");
    }
}
