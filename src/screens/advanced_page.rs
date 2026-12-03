//! The advanced page's drawing: the rows' names are the menu's items; the values (on / off, a
//! number, the renderer) are drawn here in the names' column, with "next start" beside a
//! renderer that will only run at the next start.

use crate::errors::Refused;
use crate::menu::advanced_items;
use crate::menu::axes_items::{set_look, shown_look};
use crate::menu::item_sprites_store::ItemSprite;
use crate::strings::append_string_by_id::own_text;
use crate::text::draw_text::Canvas;
use rc2k_core::options::advanced::{
    Kind, Part, ROW_SLOTS, ROWS, Renderer, mod_name_room, mods_on_page, mods_parts, part,
    rows_on_page, shorten,
};
use rc2k_core::strings::format::{Pad, decimal};
use rc2k_core::strings::own::id;

/// The sprite of a setting's row (the left / right arrows) and the one of an action (the single
/// right arrow of the menus' entries that open something).
const SETTING_SPRITE: u32 = 2;
const ACTION_SPRITE: u32 = 1;

/// The text id of a row's name.
fn row_name(row: usize) -> u32 {
    // The names of the rows follow each other in the own texts (the eighth, rain and snow, is
    // the graphics page's).
    let first = |n: u32| id::ADVANCED_ROWS + n;
    match ROWS[row].kind {
        Kind::Threads => first(0),
        Kind::Renderer => first(1),
        Kind::QuitPictures => first(10),
        Kind::DeleteData => id::DELETE_DATA,
        Kind::Extra if crate::platform::caps::STAGE_EDITOR => id::STAGE_EDITOR,
        Kind::Extra => id::SHARE_LOG,
        Kind::SmoothFrames => id::SMOOTH_FRAMES,
        Kind::Flag { key, .. } => match key {
            "framecounter" => first(2),
            "nofmv" => first(3),
            "screensnapshot" => first(4),
            "nonlinearsteering" => first(5),
            "noautoneutral" => first(6),
            "usesavegamekeys" => id::SAVE_CONTROLS,
            "sensiblesaving" => id::SAVE_EVERY_STAGE,
            _ => id::BLANK,
        },
    }
}

/// The renderer the program is running with, as the page names it.
fn running() -> Renderer {
    use crate::render::choice::Wish;
    match crate::render::running_wish() {
        Wish::Gl => Renderer::Gl,
        Wish::GpuFirst => Renderer::Gpu,
        Wish::Software => Renderer::Software,
    }
}

pub fn draw_advanced(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    match part(advanced_items::page()) {
        Part::Settings(n) => draw_settings(o, canvas, n),
        Part::Mods(n) => draw_mods(o, canvas, n),
    }
}

/// The button between the parts: its text says where it goes.
fn set_turn_button(o: crate::owners::Owners<'static>, text: u32) -> Result<(), Refused> {
    crate::menu::item_at::item_at(o.menus, 2 + ROW_SLOTS as u32 + 1)?
        .string_id()
        .set(text);
    Ok(())
}

/// The settings' part `page` (0 or 1).
fn draw_settings(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
    page: usize,
) -> Result<(), Refused> {
    use crate::screens::game_screen::SettingsScreen;
    let own = |n: u32| own_text(o.strings, n);
    let values = advanced_items::shown(o);
    let mut texts = Vec::new();
    let shown_rows = rows_on_page(page, crate::platform::caps::EXTRA_ROW);
    // The rows of the part shown take the row items in order; the rest are hidden.
    for slot in 0..ROW_SLOTS {
        let row = shown_rows.start + slot;
        let name = if row < shown_rows.end {
            row_name(row)
        } else {
            id::BLANK
        };
        set_look(
            o.menus,
            2 + slot as u32,
            shown_look(name),
            row >= shown_rows.end,
        )?;
        // A setting's row has the left / right arrows; the deletion row is an action, which
        // the buttons' single arrow says (the slots are shared by both parts of the page).
        let sprite =
            if row < shown_rows.end && matches!(ROWS[row].kind, Kind::DeleteData | Kind::Extra) {
                ItemSprite::Sprite(ACTION_SPRITE)
            } else {
                ItemSprite::Sprite(SETTING_SPRITE)
            };
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprites = sprite);
    }
    // A button: only its text changes.
    set_turn_button(
        o,
        if page == 0 {
            id::ADVANCED_MORE
        } else {
            id::ADVANCED_FIRST
        },
    )?;
    for n in shown_rows {
        let row = &ROWS[n];
        texts.push(match row.kind {
            Kind::Threads => decimal(values.threads, Pad::None),
            Kind::Renderer
                if values.renderer != Renderer::Software
                    && running() == Renderer::Software
                    && advanced_items::applied_renderer(o) == values.renderer =>
            {
                // The renderer in force was asked for and could not start (a phone whose
                // driver SDL refuses): the page shows what draws, not what was asked.
                let mut text = own(id::RENDERER_SOFTWARE);
                text.extend(b" (");
                text.extend(own(id::NO_GPU));
                text.push(b')');
                text
            }
            Kind::Renderer => {
                let mut text = own(match values.renderer {
                    Renderer::Gpu if cfg!(handheld) => id::RENDERER_GLES,
                    Renderer::Gpu => id::RENDERER_GPU,
                    Renderer::Gl => id::RENDERER_GL,
                    Renderer::Software => id::RENDERER_SOFTWARE,
                });
                // Beside a renderer that is not the one running: on the handheld a change only
                // counts at the next start; on the desktop the swap is made at Apply, so the
                // note is only for a renderer that was asked for and did not start.
                let waits = values.renderer != running()
                    && (cfg!(handheld) || advanced_items::applied_renderer(o) == values.renderer);
                if waits {
                    text.extend(b" - ");
                    text.extend(own(id::NEXT_START));
                }
                text
            }
            Kind::QuitPictures => own(if values.quit_pictures {
                id::ON
            } else {
                id::OFF
            }),
            Kind::SmoothFrames => own(if values.smooth_frames {
                id::ON
            } else {
                id::OFF
            }),
            Kind::Flag { .. } => own(if values.flags[n] { id::ON } else { id::OFF }),
            // An action: no value beside the name.
            Kind::Extra => Vec::new(),
            Kind::DeleteData => Vec::new(),
        });
    }
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced(&mut screen, &texts)?;
    Ok(())
}

/// The most characters of a note under the rows (the page is 800 pixels wide).
const NOTE_CHARS: usize = 78;

/// The mods' part `n`: each mod's place, name and version with its state in the names' column;
/// under the rows the reasons of the refused ones, then what the keys do.
fn draw_mods(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
    n: usize,
) -> Result<(), Refused> {
    use crate::screens::game_screen::SettingsScreen;
    let own = |n: u32| own_text(o.strings, n);
    let rows = crate::mods::rows();
    let shown = mods_on_page(n, rows.len());
    for slot in 0..ROW_SLOTS {
        let hidden = shown.start + slot >= shown.end;
        let name = if hidden { id::BLANK } else { id::MODS_ROW };
        set_look(o.menus, 2 + slot as u32, shown_look(name), hidden)?;
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprites = ItemSprite::Sprite(SETTING_SPRITE));
    }
    let last = n + 1 == mods_parts(rows.len());
    set_turn_button(
        o,
        if last {
            id::ADVANCED_FIRST
        } else {
            id::MODS_MORE
        },
    )?;
    let mut values = Vec::new();
    let mut notes = Vec::new();
    for place in shown.clone() {
        let row = &rows[place];
        let state = match &row.status {
            crate::mods::Status::On => own(id::ON),
            crate::mods::Status::Off => own(id::OFF),
            crate::mods::Status::Refused(_) => own(id::MODS_REFUSED),
            crate::mods::Status::Missing => own(id::MODS_MISSING),
        };
        // The list says one thing and the set in force another until the game being played ends: a star (the help
        // line says what it means).
        let starred = row.enabled != row.in_force
            && matches!(
                row.status,
                crate::mods::Status::On | crate::mods::Status::Off
            );
        let number = decimal(place as u32 + 1, Pad::None);
        let version = row.version.map(|version| format!(" {version}"));
        // The name takes what the rest of the line leaves.
        let rest = number.len()
            + 1
            + version.as_ref().map_or(0, String::len)
            + 3
            + state.len()
            + usize::from(starred);
        let mut line = number;
        line.extend(b" ");
        line.extend(crate::files::ansi_bytes(&shorten(
            &row.name,
            mod_name_room(rest),
        )));
        if let Some(version) = version {
            line.extend(version.bytes());
        }
        line.extend(b" - ");
        line.extend(state);
        if starred {
            line.push(b'*');
        }
        values.push(line);
        if let crate::mods::Status::Refused(why) = &row.status {
            let note = format!("{}: {why}", row.id);
            notes.push(crate::files::ansi_bytes(&shorten(&note, NOTE_CHARS)));
        }
    }
    if rows.is_empty() {
        notes.push(own(id::MODS_NONE));
    }
    notes.push(own(id::MODS_HELP));
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced(&mut screen, &values)?;
    rc2k_core::screens::settings_pages::advanced_notes(&mut screen, &notes)?;
    Ok(())
}
