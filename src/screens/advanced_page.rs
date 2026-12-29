//! The advanced page's drawing: the rows' names are the menu's items; the values (on / off, a
//! number, the renderer) are drawn here in the names' column, with "next start" beside a
//! renderer that will only run at the next start.

use crate::errors::Refused;
use crate::menu::advanced_items;
use crate::menu::axes_items::{set_look, shown_look};
use crate::menu::item_sprites_store::ItemSprite;
use crate::platform::caps;
use crate::strings::append_string_by_id::own_text;
use crate::text::draw_text::Canvas;
use rc2k_core::menu::items::Look;
use rc2k_core::options::advanced::{
    Kind, MENU_CARET_X, MOD_LINE_CHARS, MODS_PER_PAGE, ModsAction, ModsView, Part, ROW_SLOTS, ROWS,
    Renderer, menu_text_room, mods_action, mods_range, mods_view, part, rows_on_page, shorten,
    shorten_to_width, shorten_words_to_width, wrap_note,
};
use rc2k_core::screens::menus::Behind;
use rc2k_core::screens::page_spots::{Spot, list_value_x, mod_line_y, notes_y, spot};
use rc2k_core::screens::settings_pages::{
    PageCell, PageLine, Tint, car_sprite, flag_sprite, slider_percent,
};
use rc2k_core::screens::settings_pages::{SPLIT_LEFT_CHARS, TABLE_GAP, split_columns};
use rc2k_core::strings::format::{Pad, decimal};
use rc2k_core::strings::own::id;
use rc2k_program::page::{ColumnColor, ColumnKind, PageLayout};

/// What the menu's table gives the "apply" button behind its text.
const APPLY_BEHIND: Behind = Behind::RightButton;
/// The sprite list behind the apply and turn buttons, and the one with an arrow at each end that
/// the game's range buttons have.
const APPLY_SPRITE_LIST: usize = 7;
const SELECTOR_SPRITE_LIST: usize = 1;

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
        Kind::StageEditor => id::STAGE_EDITOR,
        Kind::Extra => id::SHARE_LOG,
        Kind::SmoothFrames => id::SMOOTH_FRAMES,
        Kind::AutoSaveReplays => id::AUTO_SAVE_REPLAYS,
        Kind::AutoSaveProgress => id::AUTO_SAVE_PROGRESS,
        Kind::OpponentKinds => id::OPPONENT_KINDS,
        Kind::Opponents => id::OPPONENTS,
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
    if let Some(view) = crate::menu::program_page::view() {
        return draw_program_page(o, canvas, &view);
    }
    match part(advanced_items::page()) {
        Part::Settings(n) => draw_settings(o, canvas, n),
        Part::Mods(n) => draw_mods(o, canvas, n),
    }
}

/// The button between the parts: its text says where it goes.
fn set_turn_button(o: crate::owners::Owners<'static>, text: u32) -> Result<(), Refused> {
    set_turn_button_shown(o, text, true)
}

/// The same, hidden (`shown` false) on a page that has no further part.
fn set_turn_button_shown(
    o: crate::owners::Owners<'static>,
    text: u32,
    shown: bool,
) -> Result<(), Refused> {
    let number = 2 + ROW_SLOTS as u32 + 1;
    let behind = crate::menu::item_at::item_at(o.menus, number)?
        .fixed()
        .behind;
    set_look(
        o.menus,
        number,
        Look {
            string: text,
            passed_over: false,
            behind,
        },
        !shown,
    )?;
    crate::menu::item_at::item_at(o.menus, number)?
        .update(|item| item.sprites = ItemSprite::List(APPLY_SPRITE_LIST));
    Ok(())
}

/// The mods' list's page selector on the turn button's item (above the actions' button): the
/// places the part shows and the count, on the game's range button with an arrow at each end.
/// Hidden while the list fits one part.
fn set_mods_selector(
    o: crate::owners::Owners<'static>,
    range: Option<(usize, usize, usize)>,
) -> Result<(), Refused> {
    let number = 2 + ROW_SLOTS as u32 + 1;
    let Some((first, last, count)) = range else {
        return set_turn_button_shown(o, id::MODS_RANGE, false);
    };
    let text = filled(&own_text(o.strings, id::MODS_RANGE), &[first, last, count]);
    set_turn_button_shown(
        o,
        rc2k_core::screens::highlighted_caption::CAPTION_STRING,
        true,
    )?;
    o.menus
        .text_buffers
        .caption
        .write_at(0, &[text.as_slice(), &[0]].concat(), "the caption")?;
    crate::menu::item_at::item_at(o.menus, number)?
        .update(|item| item.sprites = ItemSprite::List(SELECTOR_SPRITE_LIST));
    Ok(())
}

/// The button beside the turn button: "apply" on the settings' parts, whose rows it applies;
/// hidden on the mods' list, where a change counts at once; "defaults" (`string`) on a mod's
/// settings and HUD pages, where it sets the mod's values back to the defaults.
fn set_apply_button(
    o: crate::owners::Owners<'static>,
    shown: bool,
    string: u32,
) -> Result<(), Refused> {
    crate::menu::axes_items::set_look(
        o.menus,
        2 + ROW_SLOTS as u32,
        Look {
            string,
            passed_over: false,
            behind: APPLY_BEHIND,
        },
        !shown,
    )?;
    crate::menu::item_at::item_at(o.menus, 2 + ROW_SLOTS as u32)?
        .update(|item| item.sprites = ItemSprite::List(APPLY_SPRITE_LIST));
    Ok(())
}

/// The page selector of a program's page of several screens, on the "apply" button's item (right,
/// between the turn button and "back"): the screen's name or "Page 2 of 3" on the game's range
/// button with an arrow at each end. Hidden, and passed over by the cursor, with `None`.
fn set_page_selector(
    o: crate::owners::Owners<'static>,
    range: Option<&str>,
) -> Result<(), Refused> {
    let Some(range) = range else {
        return set_apply_button(o, false, id::APPLY);
    };
    let mut text = crate::files::ansi_bytes(range);
    text.push(0);
    o.menus
        .text_buffers
        .caption
        .write_at(0, &text, "the caption")?;
    set_apply_button(
        o,
        true,
        rc2k_core::screens::highlighted_caption::CAPTION_STRING,
    )?;
    crate::menu::item_at::item_at(o.menus, 2 + ROW_SLOTS as u32)?
        .update(|item| item.sprites = ItemSprite::List(SELECTOR_SPRITE_LIST));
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
    set_apply_button(o, true, id::APPLY)?;
    let values = advanced_items::shown(o);
    let mut texts = Vec::new();
    let shown_rows = rows_on_page(page, caps::STAGE_EDITOR, caps::SHARE_SHEET);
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
        let sprite = if row < shown_rows.end
            && matches!(
                ROWS[row].kind,
                Kind::DeleteData | Kind::Extra | Kind::StageEditor
            ) {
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
            Kind::AutoSaveReplays => own(if values.auto_save_replays {
                id::ON
            } else {
                id::OFF
            }),
            Kind::AutoSaveProgress => own(if values.auto_save_progress {
                id::ON
            } else {
                id::OFF
            }),
            Kind::OpponentKinds => decimal(values.opponents.kinds, Pad::None),
            Kind::Opponents => own(match values.opponents.which {
                rc2k_core::race::opponents::Which::Original => id::OPPONENTS_ORIGINAL,
                rc2k_core::race::opponents::Which::Any => id::OPPONENTS_ANY,
            }),
            Kind::Flag { .. } => own(if values.flags[n] { id::ON } else { id::OFF }),
            // An action: no value beside the name.
            Kind::Extra | Kind::StageEditor | Kind::DeleteData => Vec::new(),
        });
    }
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced(&mut screen, &texts)?;
    Ok(())
}

/// The most reasons of refused mods the page lists under its ten rows: the help line comes after,
/// and a third line would reach the buttons.
const REFUSED_MOST: usize = 1;

/// The rows the notes' first line is placed under when the page shows no more than this many
/// (the notes' own base: under six rows).
const NOTES_BASE_ROWS: usize = 6;

/// The most lines of a mod's description under the rows of its page (the refused reason and the
/// help line come after, and a sixth line would reach the buttons).
const DESCRIPTION_LINES: usize = 3;

/// The most lines of a refused mod's reason on its page.
const REFUSED_LINES: usize = 4;

/// The most characters of a note under the rows (the page is 800 pixels wide).
const NOTE_CHARS: usize = 78;
/// The most lines a mod's page gives what was left out of its files.
const LEFT_OUT_LINES: usize = 3;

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
        if advanced_items::menu_open() {
            return draw_mod_menu(o, canvas);
        }
        return draw_mod_settings(o, canvas, place, &rows[place]);
    }
    let view = mods_view(n, rows.len());
    let shown = match &view {
        ModsView::List(places) => places.clone(),
        ModsView::Actions => 0..0,
    };
    let pickers = crate::mods::pick::PICKERS;
    let removing = advanced_items::removing();
    for slot in 0..ROW_SLOTS {
        let action = match view {
            ModsView::Actions => mods_action(slot, pickers),
            ModsView::List(_) => None,
        };
        let hidden = match view {
            ModsView::Actions => action.is_none(),
            ModsView::List(_) => shown.start + slot >= shown.end,
        };
        let name = match action {
            Some(ModsAction::New) => id::MODS_NEW,
            Some(ModsAction::Add) => id::MODS_ADD,
            Some(ModsAction::AddFolder) => id::MODS_ADD_FOLDER,
            Some(ModsAction::Rescan) => id::MODS_RESCAN,
            Some(ModsAction::Remove) if removing => id::MODS_REMOVE_CANCEL,
            Some(ModsAction::Remove) => id::MODS_REMOVE,
            None if hidden => id::BLANK,
            None => id::BLANK,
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
    // The list's parts are turned with the selector; the button below it opens the actions, and on
    // the actions it goes back to the list.
    match view {
        ModsView::List(_) => {
            set_mods_selector(o, mods_range(n, rows.len()))?;
            set_apply_button(o, true, id::MODS_ACTIONS)?;
        }
        ModsView::Actions => {
            set_mods_selector(o, None)?;
            set_apply_button(o, true, id::MODS_BUTTON)?;
        }
    }
    let mut values = Vec::new();
    let mut notes = Vec::new();
    for place in shown.clone() {
        let row = &rows[place];
        let state = match &row.status {
            crate::mods::Status::On => own(id::ON),
            crate::mods::Status::Off => own(id::OFF),
            crate::mods::Status::Refused(_) => own(id::MODS_REFUSED),
            crate::mods::Status::Missing => own(id::MODS_MISSING),
            crate::mods::Status::SafeMode => own(id::MODS_SAFE),
        };
        // The list says one thing and the set in force another until the game being played ends: a star (the help
        // line says what it means).
        let starred = row.enabled != row.in_force
            && matches!(
                row.status,
                crate::mods::Status::On | crate::mods::Status::Off
            );
        let mut left = decimal(place as u32 + 1, Pad::None);
        left.push(b' ');
        let room = SPLIT_LEFT_CHARS.saturating_sub(left.len());
        left.extend(crate::files::ansi_bytes(&shorten(&row.name, room)));
        let mut right = row
            .version
            .map(|version| format!("{version} - ").into_bytes())
            .unwrap_or_default();
        right.extend(state);
        if starred {
            right.push(b'*');
        }
        values.push((left, right));
        if let crate::mods::Status::Refused(why) = &row.status
            && notes.len() < REFUSED_MOST
        {
            let note = format!("{}: {why}", row.id);
            notes.push(crate::files::ansi_bytes(&shorten(&note, NOTE_CHARS)));
        }
    }
    if matches!(view, ModsView::List(_)) {
        if rows.is_empty() {
            notes.push(own(id::MODS_NONE));
        }
        notes.push(own(if removing {
            id::MODS_REMOVE_HINT
        } else {
            id::MODS_HELP
        }));
    } else if removing {
        notes.push(own(id::MODS_REMOVE_HINT));
    }
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced_split(&mut screen, &values)?;
    // A list's notes begin under its ten rows; the actions' under their own.
    let under = if matches!(view, ModsView::List(_)) {
        MODS_PER_PAGE - NOTES_BASE_ROWS
    } else {
        0
    };
    rc2k_core::screens::settings_pages::advanced_notes_below(&mut screen, &notes, under)?;
    Ok(())
}

/// The HUD page of the mod at `place`: the rows each of its pieces offers (who sees it, its size and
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
    let shown_rows: usize = pieces.iter().map(|p| p.def.options.len()).sum();
    let lines = shown_rows;
    for slot in 0..ROW_SLOTS {
        let hidden = slot >= lines;
        let name = id::BLANK;
        set_look(o.menus, 2 + slot as u32, shown_look(name), hidden)?;
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprites = ItemSprite::Sprite(SETTING_SPRITE));
    }
    set_apply_button(o, true, id::MODS_DEFAULTS)?;
    set_turn_button(o, id::MODS_BUTTON)?;
    let mut values = Vec::new();
    for piece in &pieces {
        let choice = crate::programs::hud::choice(piece);
        for &row in &piece.def.options {
            let label = match row {
                Row::Players => piece.def.name.clone(),
                Row::Scale => String::from_utf8_lossy(&own(id::MODS_HUD_SIZE)).into_owned(),
                Row::X => String::from_utf8_lossy(&own(id::MODS_HUD_ACROSS)).into_owned(),
                Row::Y => String::from_utf8_lossy(&own(id::MODS_HUD_DOWN)).into_owned(),
            };
            values.push((
                crate::files::ansi_bytes(&shorten(&label, SPLIT_LEFT_CHARS)),
                crate::files::ansi_bytes(&choice.shown(row, piece.def.per_player)),
            ));
        }
    }
    let notes = vec![own(id::MODS_HUD_HELP)];
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced_split(&mut screen, &values)?;
    rc2k_core::screens::settings_pages::advanced_notes(&mut screen, &notes)?;
    Ok(())
}

/// The page of the open mod's menu entries: one row for each entry of the page, its label on the
/// left and, on the right, why it cannot be picked (a locked one's reason, or "off").
fn draw_mod_menu(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    use crate::screens::game_screen::SettingsScreen;
    use rc2k_core::menu::places::{page_rows, pages};
    let own = |n: u32| own_text(o.strings, n);
    let (rows, page) = advanced_items::menu_rows();
    let per_page = advanced_items::MENU_PER_PAGE;
    let shown = page_rows(page, rows.len(), per_page);
    let shown_rows = shown.len();
    for slot in 0..ROW_SLOTS {
        let hidden = slot >= shown.len();
        set_look(o.menus, 2 + slot as u32, shown_look(id::BLANK), hidden)?;
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprites = ItemSprite::Sprite(ACTION_SPRITE));
    }
    set_apply_button(o, false, id::APPLY)?;
    let more = pages(rows.len(), per_page) > 1;
    set_turn_button(o, if more { id::MODS_MORE } else { id::MODS_BUTTON })?;
    // Each text takes the pixels it has before the caret, at the right end of the row.
    let mut width = |text: &str| -> i32 {
        crate::text::measure_text::text_width(
            crate::gfx::typefaces::fonts::LIST,
            &crate::files::ansi_bytes(text),
            canvas,
        )
    };
    let mut values: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for row in &rows[shown] {
        let right = match (&row.locked, row.enabled) {
            (Some(reason), _) => Some(reason.clone()),
            (None, false) => Some(String::from_utf8_lossy(&own(id::OFF)).into_owned()),
            (None, true) => None,
        };
        let (left_room, right_room) = menu_text_room(right.is_some());
        values.push((
            crate::files::ansi_bytes(&shorten_words_to_width(&row.label, left_room, &mut width)),
            right.map_or_else(Vec::new, |text| {
                crate::files::ansi_bytes(&shorten_words_to_width(&text, right_room, &mut width))
            }),
        ));
    }
    for slot in 0..shown_rows {
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprite_x = Some(MENU_CARET_X));
    }
    let notes = vec![own(id::MODS_MENU_HELP)];
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced_split(&mut screen, &values)?;
    // The help line goes under the last row shown, whatever their number.
    let under = shown_rows.saturating_sub(NOTES_BASE_ROWS);
    rc2k_core::screens::settings_pages::advanced_notes_below(&mut screen, &notes, under)?;
    Ok(())
}

/// The game's own text (Windows-1252 bytes) as text, to be shortened and encoded again.
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// A program's page: its title at the top right with the mod's name under it, a row for each line
/// of the screen's rows (what a widget says on the left, what it is set to on the right), and what
/// the keys do under the rows.
fn draw_program_page(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
    view: &crate::menu::program_page::View,
) -> Result<(), Refused> {
    use crate::screens::game_screen::SettingsScreen;
    use rc2k_core::programs::interface::page_rows::{Act, Row};
    use rc2k_core::screens::settings_pages::{
        PAGE_HEAD_RIGHT, PAGE_TITLE_ROOM, advanced_notes_at, page_head, program_page_lines,
    };
    let own = |n: u32| own_text(o.strings, n);
    // A question takes the rows' place while it is asked.
    let shown_rows: &[rc2k_core::programs::interface::page_rows::Row] = if view.asking.is_some() {
        &[]
    } else {
        &view.rows
    };
    for slot in 0..ROW_SLOTS {
        let row = shown_rows.get(slot);
        let look = Look {
            string: id::BLANK,
            passed_over: row.is_none_or(Row::is_static),
            behind: Behind::NothingEither,
        };
        set_look(o.menus, 2 + slot as u32, look, row.is_none())?;
        let sprite = match row.map(|row| &row.act) {
            None | Some(Act::None) => ItemSprite::None,
            Some(Act::Button { .. } | Act::ListRow { .. }) => ItemSprite::Sprite(ACTION_SPRITE),
            // A carousel's arrows are on the caption button.
            Some(Act::Choice { .. }) if row.is_some_and(Row::is_ring) => ItemSprite::None,
            Some(
                Act::Toggle { .. }
                | Act::Choice { .. }
                | Act::Number { .. }
                | Act::Slider { .. }
                | Act::Entry { .. }
                | Act::Ask { .. },
            ) => ItemSprite::Sprite(SETTING_SPRITE),
        };
        // The caret goes where the layout puts the row (the table's place is the list's).
        let here = spot(view.layout, slot);
        let item = crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?;
        item.update(|item| {
            item.sprites = sprite;
            item.sprite_x = Some(here.caret as u32);
            item.raised = (spot(PageLayout::List, slot).y - here.y) as u32;
        });
    }
    set_page_selector(o, view.range.as_deref().filter(|_| view.asking.is_none()))?;
    // The page selector turns the screens: a program's page has no "more" button.
    set_turn_button_shown(o, id::PAGE_MORE, false)?;
    let mut measure = |font: crate::gfx::typefaces::FontId, bytes: &[u8]| -> i32 {
        crate::text::measure_text::text_width(font, bytes, canvas)
    };
    let mut spots: Vec<Spot> = (0..shown_rows.len())
        .map(|slot| spot(view.layout, slot))
        .collect();
    // The list's value column starts where the widest label ends, not at the game's options
    // page's fixed place, so a long value has the room the labels leave.
    if view.layout == PageLayout::List {
        let widest = shown_rows
            .iter()
            .filter(|row| {
                matches!(
                    row.look,
                    rc2k_core::programs::interface::page_rows::Look::Plain
                        | rc2k_core::programs::interface::page_rows::Look::Gauge { .. }
                )
            })
            .map(|row| {
                measure(
                    crate::gfx::typefaces::fonts::LIST,
                    &crate::files::ansi_bytes(&row.left),
                )
            })
            .max()
            .unwrap_or(0);
        for spot in &mut spots {
            spot.value = list_value_x(spot.left, spot.value, widest);
        }
    }
    let lines: Vec<PageLine> = shown_rows
        .iter()
        .zip(&spots)
        .map(|(row, spot)| page_line(row, spot, &own, &mut measure))
        .collect();
    // The title, as long as its room, and the mod's line, each ending at the screen's right margin.
    let mut head = |font: crate::gfx::typefaces::FontId, text: &str, room: i32| -> (Vec<u8>, i32) {
        let bytes = crate::files::ansi_bytes(&shorten_to_width(text, room, |t| {
            crate::text::measure_text::text_width(font, &crate::files::ansi_bytes(t), canvas)
        }));
        let at = PAGE_HEAD_RIGHT - crate::text::measure_text::text_width(font, &bytes, canvas);
        (bytes, at)
    };
    // The screens' own titles are in capitals. The head font ends its text at the x it is given
    // (as a game menu's title label does), so the title is drawn at the margin itself.
    let title = (
        head(
            crate::gfx::typefaces::fonts::HEAD,
            &view.title.to_uppercase(),
            PAGE_TITLE_ROOM,
        )
        .0,
        PAGE_HEAD_RIGHT,
    );
    // The page selector names the screen shown: the mod's line does not repeat it.
    // A page of the game's own (the new mod's form) is no mod's: it has no such line.
    let by_text = if view.mod_name.is_empty() {
        String::new()
    } else {
        latin1(&own(id::PAGE_MOD)).replace("{}", &view.mod_name)
    };
    let by = head(
        crate::gfx::typefaces::fonts::SMALL,
        &by_text,
        PAGE_TITLE_ROOM,
    );
    // The chosen row's own help, when it has one, takes the place of the keys' line.
    let chosen = o
        .menus
        .screens
        .loop_flags
        .read()
        .item
        .saturating_sub(crate::menu::advanced_items::FIRST_ROW_ITEM) as usize;
    let chosen_row = view.rows.get(chosen);
    let notes = match chosen_row.map(|row| row.shown.help.as_str()) {
        Some(help) if !help.is_empty() => vec![crate::files::ansi_bytes(help)],
        _ => vec![own(id::PAGE_HELP)],
    };
    let since_key = o
        .system
        .clocks()
        .frame
        .get()
        .wrapping_sub(o.menus.play.champ_view.read().key_clock.last_key_time);
    // The caption button: the chosen carousel's item. (The page's other screens are turned by the
    // page selector, which the mouse and the pad reach as the game's own button.)
    let caption = match chosen_row.map(|row| &row.look) {
        Some(rc2k_core::programs::interface::page_rows::Look::Picture {
            caption: Some(caption),
            ..
        }) => Some(caption),
        _ => None,
    };
    let arrows = caption.map(|text| {
        let bytes = crate::files::ansi_bytes(text);
        let width = crate::text::measure_text::text_width(
            crate::gfx::typefaces::fonts::MEASURE,
            &bytes,
            canvas,
        );
        (bytes, width)
    });
    // The question's text, and the answer chosen with its width.
    let asked = view.asking.as_ref().map(|(question, yes)| {
        let question = crate::files::ansi_bytes(question);
        let answer = own(if *yes { id::YES } else { id::NO });
        let width = crate::text::measure_text::text_width(
            crate::gfx::typefaces::fonts::MEASURE,
            &answer,
            canvas,
        );
        (question, answer, width)
    });
    let mut screen = SettingsScreen::new(canvas, o);
    page_head(
        &mut screen,
        (&title.0, title.1),
        (&by.0, by.1),
        mod_line_y(view.layout),
    )?;
    program_page_lines(&mut screen, &lines, &spots)?;
    if let Some((question, answer, answer_width)) = &asked {
        rc2k_core::screens::settings_pages::program_page_question(
            &mut screen,
            &rc2k_core::screens::settings_pages::PageQuestion {
                question,
                answer: (answer, *answer_width),
                since_key,
            },
        )?;
    }
    if let (Some((range, width)), None) = (&arrows, &asked) {
        rc2k_core::screens::settings_pages::caption_button_with(
            &mut screen,
            range,
            *width,
            since_key,
        )?;
    }
    let notes_at = if shown_rows.iter().any(Row::is_ring) {
        rc2k_core::screens::page_spots::RING_NOTES_Y
    } else {
        notes_y(view.layout, shown_rows.len(), NOTES_BASE_ROWS)
    };
    advanced_notes_at(&mut screen, &notes, notes_at)?;
    Ok(())
}

/// What a row of a program's page draws: its texts cut to their room, in the style its look names.
fn page_line(
    row: &rc2k_core::programs::interface::page_rows::Row,
    spot: &Spot,
    own: &dyn Fn(u32) -> Vec<u8>,
    measure: &mut dyn FnMut(crate::gfx::typefaces::FontId, &[u8]) -> i32,
) -> PageLine {
    use rc2k_core::programs::interface::page_rows::{Act, Look, column_spans};
    fn cut(
        text: &str,
        room: i32,
        measure: &mut dyn FnMut(crate::gfx::typefaces::FontId, &[u8]) -> i32,
    ) -> Vec<u8> {
        crate::files::ansi_bytes(&shorten_words_to_width(text, room, &mut |t: &str| {
            measure(
                crate::gfx::typefaces::fonts::LIST,
                &crate::files::ansi_bytes(t),
            )
        }))
    }
    match &row.look {
        Look::Heading => {
            let text = cut(&row.left, spot.right - spot.left, &mut *measure);
            let width = measure(crate::gfx::typefaces::fonts::BOX_TEXT, &text);
            PageLine::Heading(text, width)
        }
        Look::Gauge { percent } => PageLine::Gauge {
            label: cut(&row.left, spot.value - spot.left - 8, measure),
            percent: *percent,
        },
        Look::Cells(cells) => {
            let spans = column_spans(&cells.columns, spot.left, spot.right, TABLE_GAP);
            let mut placed = Vec::new();
            for ((((&(from, to), text), &(_, right)), kind), colour) in spans
                .iter()
                .zip(&cells.texts)
                .zip(&cells.columns)
                .zip(&cells.kinds)
                .zip(&cells.colours)
            {
                let number = text.parse::<u32>().unwrap_or(0);
                let text_cell = |text: &str,
                                 right: bool,
                                 measure: &mut dyn FnMut(
                    crate::gfx::typefaces::FontId,
                    &[u8],
                ) -> i32| {
                    let bytes = cut(text, to - from, &mut *measure);
                    // A highlighted row has its own colour; a head its own font.
                    let tint = match colour {
                        _ if cells.head || cells.highlight => Tint::Row,
                        ColumnColor::Plain => Tint::Row,
                        ColumnColor::Own => Tint::Own,
                        ColumnColor::Grey => Tint::Grey,
                    };
                    let font = match (cells.head, cells.highlight, tint) {
                        (true, ..) => crate::gfx::typefaces::fonts::SMALL,
                        (_, true, _) | (_, _, Tint::Own) => {
                            crate::gfx::typefaces::fonts::MARKED_NAME
                        }
                        (_, _, Tint::Grey) => crate::gfx::typefaces::fonts::ITEM_GREY,
                        _ => crate::gfx::typefaces::fonts::NAME,
                    };
                    let shown = measure(font, &bytes);
                    let start = if right { to - shown } else { from };
                    // The grey font ends its text where it is drawn.
                    let at = if tint == Tint::Grey {
                        start + shown
                    } else {
                        start
                    };
                    (PageCell::Text(bytes, at, tint), shown)
                };
                match (kind, cells.head) {
                    (ColumnKind::Flag, false) => {
                        placed.push(PageCell::Sprite(flag_sprite(number), from));
                    }
                    (ColumnKind::Car, false) => {
                        placed.push(PageCell::Sprite(
                            car_sprite(crate::gfx::results_glyphs::row_car(number)),
                            from,
                        ));
                    }
                    // Figures end at the column's right edge, in the font of the other cells, so
                    // that the figures of every row line up.
                    (ColumnKind::Figures, _) => {
                        placed.push(text_cell(text, true, &mut *measure).0);
                    }
                    _ => placed.push(text_cell(text, right, &mut *measure).0),
                }
            }
            PageLine::Cells {
                cells: placed,
                head: cells.head,
                marked: cells.highlight,
            }
        }
        Look::Plain | Look::Picture { .. } => {
            let tick = match (&row.act, row.shown.tick) {
                (Act::Toggle { on, .. }, true) => Some(*on),
                _ => None,
            };
            let right = match &row.act {
                Act::Toggle { on, .. } => Some(latin1(&own(if *on { id::ON } else { id::OFF }))),
                _ if row.right.is_empty() => None,
                _ => Some(row.right.clone()),
            };
            let (left_room, right_room) = spot.text_room(right.is_some());
            let left = cut(&row.left, left_room, &mut *measure);
            let right = right.map_or_else(Vec::new, |text| cut(&text, right_room, &mut *measure));
            // A row the program switched off is grey, a font that ends its text where it is
            // drawn.
            let grey = (!row.enabled).then(|| {
                let font = crate::gfx::typefaces::fonts::ITEM_GREY;
                (measure(font, &left), measure(font, &right))
            });
            if let Act::Slider {
                min, max, value, ..
            } = row.act
            {
                return PageLine::Slider {
                    label: left,
                    number: crate::files::ansi_bytes(&value.to_string()),
                    percent: slider_percent(min, max, value),
                    grey,
                    marked: row.shown.highlight,
                };
            }
            PageLine::Split {
                left,
                right,
                grey,
                marked: row.shown.highlight,
                tick,
            }
        }
    }
}

/// `text` with each "{}" put for the next of `numbers`.
fn filled(text: &[u8], numbers: &[usize]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 8);
    let mut numbers = numbers.iter();
    let mut rest = text;
    while let Some(at) = rest.windows(2).position(|pair| pair == b"{}") {
        out.extend_from_slice(&rest[..at]);
        if let Some(number) = numbers.next() {
            out.extend(number.to_string().bytes());
        }
        rest = &rest[at + 2..];
    }
    out.extend_from_slice(rest);
    out
}

/// `text` with its "{}" put for `word`.
fn filled_text(text: &[u8], word: &str) -> Vec<u8> {
    match text.windows(2).position(|pair| pair == b"{}") {
        Some(at) => [&text[..at], word.as_bytes(), &text[at + 2..]].concat(),
        None => text.to_vec(),
    }
}

/// The state of a mod as the list words it.
fn state_text(o: crate::owners::Owners<'static>, status: &crate::mods::Status) -> Vec<u8> {
    let own = |n: u32| own_text(o.strings, n);
    match status {
        crate::mods::Status::On => own(id::ON),
        crate::mods::Status::Off => own(id::OFF),
        crate::mods::Status::Refused(_) => own(id::MODS_REFUSED),
        crate::mods::Status::Missing => own(id::MODS_MISSING),
        crate::mods::Status::SafeMode => own(id::MODS_SAFE),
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
    let refused = matches!(row.status, crate::mods::Status::Refused(_));
    // A refused mod's page has the stages of it that can be put right in place of its settings.
    let repairs = advanced_items::repairs(row);
    let (settings, pieces, entries) = if refused {
        (Vec::new(), Vec::new(), 0)
    } else {
        (
            crate::mods::settings_of(place),
            crate::mods::hud_pieces_at(place),
            advanced_items::menu_rows().0.len(),
        )
    };
    let defaults = !refused && advanced_items::has_defaults(place);
    let lines = 1
        + settings.len()
        + usize::from(!pieces.is_empty())
        + usize::from(entries > 0)
        + repairs.len();
    for slot in 0..ROW_SLOTS {
        let hidden = slot >= lines;
        let name = id::BLANK;
        set_look(o.menus, 2 + slot as u32, shown_look(name), hidden)?;
        crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?
            .update(|item| item.sprites = ItemSprite::Sprite(SETTING_SPRITE));
    }
    set_apply_button(o, defaults, id::MODS_DEFAULTS)?;
    set_turn_button(o, id::MODS_BUTTON)?;
    // The mod's line: its name and its state, as in the list.
    let state = state_text(o, &row.status);
    let starred = row.enabled != row.in_force
        && matches!(
            row.status,
            crate::mods::Status::On | crate::mods::Status::Off
        );
    let mut right = state;
    if starred {
        right.push(b'*');
    }
    let mut texts = vec![(row.name.clone(), right)];
    for setting in &settings {
        let value = match &setting.shown {
            crate::mods::Shown::Switch(true) => own(id::ON),
            crate::mods::Shown::Switch(false) => own(id::OFF),
            crate::mods::Shown::Text(text) => {
                crate::files::ansi_bytes(&shorten(text, MOD_LINE_CHARS))
            }
        };
        texts.push((setting.label.clone(), value));
    }
    // The row that opens the pieces of HUD, and how many there are.
    let mut extra: Vec<(String, Vec<u8>)> = Vec::new();
    if !pieces.is_empty() {
        let on = pieces
            .iter()
            .filter(|piece| crate::programs::hud::choice(piece).is_on())
            .count();
        extra.push((
            latin1(&own(id::MODS_HUD)),
            filled(&own(id::MODS_HUD_COUNT), &[on, pieces.len()]),
        ));
    }
    // The row that opens the mod's menu entries, and how many there are.
    if entries > 0 {
        extra.push((
            latin1(&own(id::MODS_MENU)),
            filled(&own(id::MODS_MENU_COUNT), &[entries]),
        ));
    }
    for repair in &repairs {
        let label = filled_text(&own(id::MODS_REPAIR), &repair.shown);
        extra.push((latin1(&label), own(id::STAGE_EDITOR)));
    }
    texts.extend(extra);
    // The labels are shown whole: the value column and the arrows move right for the widest one
    // (as far as the widest value still fits), and a label that still does not fit is cut between
    // words.
    let mut width = |text: &[u8]| -> i32 {
        crate::text::measure_text::text_width(crate::gfx::typefaces::fonts::LIST, text, canvas)
    };
    let widest_label = texts
        .iter()
        .map(|(label, _)| width(&crate::files::ansi_bytes(label)))
        .max()
        .unwrap_or(0);
    let widest_value = texts
        .iter()
        .map(|(_, value)| width(value))
        .max()
        .unwrap_or(0);
    let columns = split_columns(widest_label, widest_value);
    let values: Vec<(Vec<u8>, Vec<u8>)> = texts
        .iter()
        .map(|(label, value)| {
            let label = shorten_words_to_width(label, columns.label_room, |t| {
                width(&crate::files::ansi_bytes(t))
            });
            (crate::files::ansi_bytes(&label), value.clone())
        })
        .collect();
    for slot in 0..values.len() {
        let item = crate::menu::item_at::item_at(o.menus, 2 + slot as u32)?;
        let arrows_x = (item.fixed().x + columns.shift) as u32;
        item.update(|item| item.sprite_x = Some(arrows_x));
    }
    let mut notes = Vec::new();
    if let crate::mods::Status::Refused(why) = &row.status {
        for line in wrap_note(why, NOTE_CHARS, REFUSED_LINES) {
            notes.push(crate::files::ansi_bytes(&line));
        }
    }
    // The reason has the description's room.
    let description = if refused { 0 } else { DESCRIPTION_LINES };
    for line in wrap_note(&row.description, NOTE_CHARS, description) {
        notes.push(crate::files::ansi_bytes(&line));
    }
    if let Some(code) = &row.texts_in {
        let mut note = own(id::MODS_TEXTS_IN);
        note = filled_text(&note, code);
        notes.push(note);
    }
    // What was left out of the mod's files, the first of them in full.
    if let Some(why) = row.left_out.first() {
        for line in wrap_note(why, NOTE_CHARS, LEFT_OUT_LINES) {
            notes.push(crate::files::ansi_bytes(&line));
        }
    }
    notes.push(own(if !repairs.is_empty() {
        id::MODS_REPAIR_HELP
    } else if refused {
        id::MODS_REFUSED_HELP
    } else if pieces.is_empty() {
        id::MODS_SETTINGS_HELP
    } else {
        id::MODS_SETTINGS_HELP_HUD
    }));
    let mut screen = SettingsScreen::new(canvas, o);
    rc2k_core::screens::settings_pages::advanced_split_shifted(
        &mut screen,
        &values,
        columns.shift,
    )?;
    rc2k_core::screens::settings_pages::advanced_notes(&mut screen, &notes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::filled;

    #[test]
    fn numbers_go_where_the_braces_are() {
        assert_eq!(filled(b"{} of {} shown", &[1, 3]), b"1 of 3 shown");
        assert_eq!(filled(b"no braces", &[1]), b"no braces");
        assert_eq!(filled(b"{} and {}", &[7]), b"7 and ");
    }
}
