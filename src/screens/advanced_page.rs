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
    Kind, MOD_LINE_CHARS, ModsAction, Part, ROW_SLOTS, ROWS, Renderer, mod_name_room, mods_action,
    mods_actions, mods_on_page, mods_parts, part, rows_on_page, shorten,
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

/// The fewest characters a setting's label is cut to.
const MOD_MIN_LABEL: usize = 6;

/// The most reasons of refused mods the page lists under its rows, with the most rows of
/// actions that leave room for that many above the buttons.
const REFUSED_NOTES: [(usize, usize); 2] = [(3, 3), (4, 1)];

/// How many reasons of refused mods are listed when the page has `actions` rows of actions.
fn refused_most(actions: usize) -> usize {
    REFUSED_NOTES
        .iter()
        .rev()
        .find(|(rows, _)| actions >= *rows)
        .map_or(REFUSED_NOTES[0].1, |&(_, most)| most)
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
    if let Some(place) = advanced_items::open_mod().filter(|&place| place < rows.len()) {
        if advanced_items::hud_open() {
            return draw_mod_hud(o, canvas, place);
        }
        return draw_mod_settings(o, canvas, place, &rows[place]);
    }
    let shown = mods_on_page(n, rows.len());
    let pickers = crate::mods::pick::PICKERS;
    let removing = advanced_items::removing();
    for slot in 0..ROW_SLOTS {
        let action = mods_action(slot, pickers);
        let hidden = action.is_none() && shown.start + slot >= shown.end;
        let name = match action {
            Some(ModsAction::Add) => id::MODS_ADD,
            Some(ModsAction::AddFolder) => id::MODS_ADD_FOLDER,
            Some(ModsAction::Rescan) => id::MODS_RESCAN,
            Some(ModsAction::Remove) if removing => id::MODS_REMOVE_CANCEL,
            Some(ModsAction::Remove) => id::MODS_REMOVE,
            None if hidden => id::BLANK,
            None => id::MODS_ROW,
        };
        set_look(o.menus, 2 + slot as u32, shown_look(name), hidden)?;
        let sprite = if action.is_some() {
            ACTION_SPRITE
        } else {
            SETTING_SPRITE
        };
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprites = ItemSprite::Sprite(sprite));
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
        if let crate::mods::Status::Refused(why) = &row.status
            && notes.len() < refused_most(mods_actions(pickers).len())
        {
            let note = format!("{}: {why}", row.id);
            notes.push(crate::files::ansi_bytes(&shorten(&note, NOTE_CHARS)));
        }
    }
    if rows.is_empty() {
        notes.push(own(id::MODS_NONE));
    }
    notes.push(own(if removing {
        id::MODS_REMOVE_HINT
    } else {
        id::MODS_HELP
    }));
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced(&mut screen, &values)?;
    // The notes begin under the rows of actions, which come after the six rows of mods.
    rc2k_core::screens::settings_pages::advanced_notes_below(
        &mut screen,
        &notes,
        mods_actions(pickers).len(),
    )?;
    Ok(())
}

/// The HUD page of the mod at `place`: four rows for each of its pieces (who sees it, its size and
/// how far it is moved across and down), the piece's name on the first.
fn draw_mod_hud(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
    place: usize,
) -> Result<(), Refused> {
    use crate::screens::game_screen::SettingsScreen;
    use rc2k_core::programs::hud::options::Row;
    let own = |n: u32| own_text(o.strings, n);
    let pieces = crate::mods::hud_pieces_at(place);
    let lines = pieces.len() * Row::ALL.len();
    for slot in 0..ROW_SLOTS {
        let hidden = slot >= lines;
        let name = if hidden { id::BLANK } else { id::MODS_ROW };
        set_look(o.menus, 2 + slot as u32, shown_look(name), hidden)?;
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprites = ItemSprite::Sprite(SETTING_SPRITE));
    }
    set_turn_button(o, id::MODS_BUTTON)?;
    let mut values = Vec::new();
    for piece in &pieces {
        let choice = crate::programs::hud::choice(piece);
        for row in Row::ALL {
            let label = match row {
                Row::Players => shorten(&piece.def.name, MOD_LINE_CHARS - 8),
                Row::Scale => String::from_utf8_lossy(&own(id::MODS_HUD_SIZE)).into_owned(),
                Row::X => String::from_utf8_lossy(&own(id::MODS_HUD_ACROSS)).into_owned(),
                Row::Y => String::from_utf8_lossy(&own(id::MODS_HUD_DOWN)).into_owned(),
            };
            let mut line = crate::files::ansi_bytes(&shorten(&label, MOD_LINE_CHARS - 8));
            line.extend(b" - ");
            line.extend(crate::files::ansi_bytes(
                &choice.shown(row, piece.def.per_player),
            ));
            values.push(line);
        }
    }
    let notes = vec![own(id::MODS_HUD_HELP)];
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced(&mut screen, &values)?;
    rc2k_core::screens::settings_pages::advanced_notes(&mut screen, &notes)?;
    Ok(())
}

/// The state of a mod as the list words it.
fn state_text(o: crate::owners::Owners<'static>, status: &crate::mods::Status) -> Vec<u8> {
    let own = |n: u32| own_text(o.strings, n);
    match status {
        crate::mods::Status::On => own(id::ON),
        crate::mods::Status::Off => own(id::OFF),
        crate::mods::Status::Refused(_) => own(id::MODS_REFUSED),
        crate::mods::Status::Missing => own(id::MODS_MISSING),
    }
}

/// The settings page of the mod at `place` (`row`): the mod's own line first (Enter switches
/// it), then a line for each setting with its value; the button leads back to the list, and under
/// the rows are the mod's description and what the keys do.
fn draw_mod_settings(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
    place: usize,
    row: &crate::mods::Row,
) -> Result<(), Refused> {
    use crate::screens::game_screen::SettingsScreen;
    let own = |n: u32| own_text(o.strings, n);
    let settings = crate::mods::settings_of(place);
    let pieces = crate::mods::hud_pieces_at(place);
    let lines = 1 + settings.len() + usize::from(!pieces.is_empty());
    for slot in 0..ROW_SLOTS {
        let hidden = slot >= lines;
        let name = if hidden { id::BLANK } else { id::MODS_ROW };
        set_look(o.menus, 2 + slot as u32, shown_look(name), hidden)?;
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprites = ItemSprite::Sprite(SETTING_SPRITE));
    }
    set_turn_button(o, id::MODS_BUTTON)?;
    // The mod's line: its name and its state, as in the list.
    let state = state_text(o, &row.status);
    let starred = row.enabled != row.in_force
        && matches!(
            row.status,
            crate::mods::Status::On | crate::mods::Status::Off
        );
    let mut first = crate::files::ansi_bytes(&shorten(
        &row.name,
        MOD_LINE_CHARS.saturating_sub(state.len() + 3 + usize::from(starred)),
    ));
    first.extend(b" - ");
    first.extend(state);
    if starred {
        first.push(b'*');
    }
    let mut values = vec![first];
    for setting in &settings {
        let value = match &setting.shown {
            crate::mods::Shown::Switch(true) => own(id::ON),
            crate::mods::Shown::Switch(false) => own(id::OFF),
            crate::mods::Shown::Text(text) => crate::files::ansi_bytes(text),
        };
        let mut line = crate::files::ansi_bytes(&shorten(
            &setting.label,
            MOD_LINE_CHARS
                .saturating_sub(value.len() + 3)
                .max(MOD_MIN_LABEL),
        ));
        line.extend(b" - ");
        line.extend(value);
        values.push(line);
    }
    // The row that opens the pieces of HUD, and how many there are.
    if !pieces.is_empty() {
        let on = pieces
            .iter()
            .filter(|piece| crate::programs::hud::choice(piece).is_on())
            .count();
        let mut line = own(id::MODS_HUD);
        line.extend(format!(" - {on}/{}", pieces.len()).bytes());
        values.push(line);
    }
    let mut notes = Vec::new();
    if !row.description.is_empty() {
        notes.push(crate::files::ansi_bytes(&shorten(
            &row.description,
            NOTE_CHARS,
        )));
    }
    if let crate::mods::Status::Refused(why) = &row.status {
        let note = format!("{}: {why}", row.id);
        notes.push(crate::files::ansi_bytes(&shorten(&note, NOTE_CHARS)));
    }
    notes.push(own(id::MODS_SETTINGS_HELP));
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced(&mut screen, &values)?;
    rc2k_core::screens::settings_pages::advanced_notes(&mut screen, &notes)?;
    Ok(())
}
