//! The frame of the lobby: background, the table's headings, the sorted players one row each
//! (flag, name, car, race time and total, or gaps to the first row when `show_gaps`), the chat's
//! eight lines and input, the two rows of buttons and two lines. More than eight players are refused.

use crate::errors::{BadInput, Refused};
use crate::menu::net_screens::screen_calls::{
    FONT, blit, copy_picture, lock_surface, push_id, store_text,
};
use crate::text::draw_text::GameCanvas;
use rc2k_core::net::chat;
use rc2k_core::net::players;
use rc2k_core::net::screens;

const HEADING_FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::TIME;
const NAME_FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::VALUES;
const READY_FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::READY;
const CHAT_FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::NAME;

/// A time, or its gap to `first` with a '+' over its first character.
fn time_text(
    strings: &crate::strings::owner::Strings,
    time: u32,
    gaps: bool,
    first: u32,
) -> Vec<u8> {
    let (value, plus) = screens::shown_time(time, first, gaps);
    let mut text = crate::strings::append_time::append_time(
        value,
        crate::strings::append_time::show_hours(strings),
    );
    if plus && let Some(first) = text.first_mut() {
        *first = b'+';
    }
    text
}

/// Called through
/// `screens::run_frame` by `menu::net_screens::lobby_loop`.
pub(super) fn lobby_frame(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let (net, strings, gfx) = (o.net, o.strings, o.gfx);
    let text = &strings.text;
    let vars = &net.vars;
    // The logic is in `rc2k_core::net::screens` (`shown_time`, `flag_sprite`, `NO_TIME`,
    // `lobby_buttons`), the ready bit and no time of `rc2k_core::net::players`.
    crate::net::drain_chat::drain_chat(net, gfx)?;
    let Some(locked) = lock_surface(o.gfx, o.system) else {
        return Ok(());
    };
    if net.race_slot.players() > 8 {
        return Err(BadInput("more than eight players").into());
    }
    copy_picture(o.gfx, o.system)?;
    let mut canvas = GameCanvas::new(o.gfx);
    let mut y = 0x6F;
    for (id, x) in [(0x15F, 0x21A), (0x160, 0x2C0)] {
        crate::text::draw_string_by_id::draw_string_by_id_at(
            o.string_owners(),
            id,
            HEADING_FONT,
            x,
            y as i32,
            &mut canvas,
        )?;
    }
    y += 0x1D;
    draw_chosen_stage(o, &mut canvas)?;
    draw_bots_label(o, &mut canvas)?;
    draw_mods_label(o, &mut canvas)?;
    if net.race_slot.players() != 0 {
        let sorted = crate::net::sort_players::sort_players(net)?;
        let gaps = net.lobby().vals().show_gaps;
        let (first_time, first_total) = (sorted[0].record.race_time(), sorted[0].record.total());
        for n in 0..net.race_slot.players() {
            let block = &sorted[n as usize];
            let mut x = 0x18;
            blit(
                screens::flag_sprite(block.record.byte(3)),
                x,
                y,
                o.gfx,
                o.menus,
            )?;
            x += 0x28;
            let name = block.name_text().to_vec();
            if name.len() == block.name.len() {
                return Err(BadInput("a text without its end in its buffer").into());
            }
            let name = store_text(strings, name)?;
            let font = if block.record.state().is_ready() {
                READY_FONT
            } else {
                NAME_FONT
            };
            crate::text::draw_text::draw_text_at(font, &name, x as i32, y as i32, &mut canvas)?;
            // The ping to the host (its round trip in ms) at the end of the name's column.
            let ping = block
                .id
                .zip(net.link.transport())
                .and_then(|(id, transport)| transport.ping_of(id));
            if let Some(ping) = ping {
                let text = store_text(strings, screens::ping_text(ping))?;
                crate::text::draw_text::draw_text_at(
                    CHAT_FONT,
                    &text,
                    PING_X,
                    y as i32 + 2,
                    &mut canvas,
                )?;
            }
            x += 0x14A;
            blit(
                lobby_car_sprite(block.record.car()),
                x,
                y + 1,
                o.gfx,
                o.menus,
            )?;
            x += 0x48;
            let kept_hours = std::mem::replace(&mut strings.settings_mut().show_hours, 1);
            let time = block.record.race_time();
            if time == players::NO_TIME {
                // A player still racing shows how far through the stage it is, when that has
                // been heard of; the others the text for no time.
                let racing = block.record.state().has(players::State::WAITING)
                    && !block.record.state().has(players::State::LEFT_OUT);
                let mut none = Vec::new();
                match block
                    .id
                    .and_then(crate::net::progress::share_of)
                    .filter(|_| racing)
                {
                    Some(share) => none.extend(crate::net::progress::text(share)),
                    None => push_id(o, &mut none, screens::NO_TIME)?,
                }
                let none = store_text(strings, none)?;
                crate::text::draw_text::draw_text_at(
                    NAME_FONT,
                    &none,
                    x as i32,
                    y as i32,
                    &mut canvas,
                )?;
            } else {
                store_text(strings, time_text(strings, time, gaps, first_time))?;
                {
                    crate::text::draw_time_text::draw_time_text(
                        FONT,
                        &text.buffer.text.read(),
                        x,
                        y,
                        o.gfx,
                    )
                }?;
            }
            x += 0xA5;
            let timed = time != players::NO_TIME;
            store_text(
                strings,
                time_text(strings, block.record.total(), gaps && timed, first_total),
            )?;
            {
                crate::text::draw_time_text::draw_time_text(
                    FONT,
                    &text.buffer.text.read(),
                    x,
                    y,
                    o.gfx,
                )
            }?;
            strings.settings_mut().show_hours = kept_hours;
            y = y.wrapping_add(NAME_FONT.object(&o.gfx.fonts.typefaces).line_height());
        }
    }
    y = CHAT_Y;
    {
        let chat = net.lobby().chat.read();
        // Only the newest lines are drawn, from the dividing line down: the oldest of the
        // eight would run under the buttons.
        let shown = chat::newest_lines(&chat, chat::SHOWN_LINES);
        crate::text::draw_text::draw_text_at(CHAT_FONT, shown, 0xA, y as i32, &mut canvas)?;
    }
    y = y.wrapping_add(
        CHAT_FONT
            .object(&o.gfx.fonts.typefaces)
            .line_height()
            .wrapping_mul(chat::SHOWN_LINES as u32),
    );
    crate::menu::net_screens::chat_input_line::chat_input_line(
        o,
        &net.lobby().chat_input.text(),
        3,
        y,
    )?;
    // The two rows of buttons, each drawn right to left: the bottom row, and above it the
    // settings and (when the last network race's replay is kept) the button that saves it.
    let replay_kept = net.lobby().vals().replay_kept;
    let car_item = net.lobby().vals().car_item;
    let rows = [
        (
            BOTTOM_ROW_Y,
            0,
            screens::lobby_buttons(
                car_item,
                vars.stage_item.is_set(),
                net.vars.own.state().is_ready(),
            )
            .to_vec(),
        ),
        (
            UPPER_ROW_Y,
            screens::UPPER_ROW_FIRST,
            screens::upper_buttons(
                replay_kept,
                crate::net::bots::host_setting(net),
                crate::net::bots::host_ghost(net),
                net.vars.own.state().is_host(),
            )
            .to_vec(),
        ),
    ];
    for (y, first_item, buttons) in rows {
        let mut widths = Vec::new();
        for &(id, _) in buttons.iter().filter(|&&(_, shown)| shown) {
            let measured = crate::text::measure_string_by_id::measure_string_by_id_at(
                o.string_owners(),
                id,
                crate::menu::net_screens::screen_calls::PALETTE,
                0,
                &mut GameCanvas::new(o.gfx),
            )?;
            widths.push(measured.width);
        }
        let (mut x, gap) = screens::button_row(&widths);
        for (n, (id, shown)) in buttons.into_iter().enumerate() {
            if !shown {
                continue;
            }
            x = crate::menu::net_screens::lobby_button::lobby_button(
                o.string_owners(),
                net,
                id,
                first_item + n as u32,
                x,
                y,
                gap,
                o.gfx,
                o.menus,
            )?;
        }
    }
    for line_y in [CHAT_RULE_Y as i32, BUTTONS_RULE_Y as i32] {
        crate::gfx::rect::draw_hline(
            0,
            line_y,
            0x320,
            7,
            crate::gfx::rect::Palette::Held(gfx.fonts.font_block.palettes.get()),
            gfx,
        );
    }
    drop(locked);
    crate::shell::frame::show_frame_now(o);
    Ok(())
}

/// Where the buttons' rows stand: the y of the bottom row and of the one above it.
const BOTTOM_ROW_Y: u32 = 0x223;
const UPPER_ROW_Y: u32 = 0x1F2;
/// Where a player's ping is drawn: at the right of the name's column (the car's picture starts
/// at 0x18A).
const PING_X: i32 = 0x130;

/// The line between the chat's input and the buttons' rows.
const BUTTONS_RULE_Y: u32 = 0x1EA;

/// The line between the players' table (eight players end at y 0x144) and the chat, and where
/// the chat's first line is drawn: the six lines and the input under them end above the upper
/// row of buttons.
const CHAT_RULE_Y: u32 = 0x148;
const CHAT_Y: u32 = 0x14C;

/// Where the chosen stage's name is drawn: the middle of the line of the table's headings (the
/// text is centred on it), in their font.
const STAGE_AT: (i32, i32) = (0xA8, 0x6F);
/// Where the bots' label is drawn (centred): on the same line, between the stage's name and the headings.
const BOTS_AT: (i32, i32) = (0x178, 0x6F);

/// Where the line about the race's rules starts: over the stage's name, left of the mods' label.
const RULES_AT: (i32, i32) = (0x18, 0x57);

/// The stage the host has chosen, by its name, over the table (nothing while no host is listed
/// or the stage is none of the loaded pack's).
fn draw_chosen_stage(
    o: crate::owners::Owners<'static>,
    canvas: &mut GameCanvas,
) -> Result<(), Refused> {
    use crate::records::stages_store::TrackField;
    let net = o.net;
    let stages = &o.system.records().stage_tables();
    let chosen = (0..net.race_slot.players())
        .map(|n| net.vars.player_block_or_end(n))
        .find(|block| block.record.state().is_host())
        .map(|block| block.record.get().byte(rc2k_core::net::record::STAGE) & 0x7F);
    let Some(stage) = chosen else {
        return Ok(());
    };
    // A course a program builds is named by its rally and drive, not by the stage it starts on.
    let course_name = o
        .net
        .link
        .transport()
        .and_then(|t| t.open_session())
        .and_then(|session| crate::net::course::lobby_name_ids(stages, &session));
    if let Some(names) = course_name {
        let mut text = Vec::new();
        for (n, name) in names.into_iter().enumerate() {
            if n > 0 {
                text.push(b' ');
            }
            push_id(o, &mut text, name)?;
        }
        let text = store_text(o.strings, text)?;
        crate::text::draw_text::draw_text_at(HEADING_FONT, &text, STAGE_AT.0, STAGE_AT.1, canvas)?;
        return Ok(());
    }
    let Some(track) = stages
        .trak_pak
        .tracks
        .iter()
        .find(|track| track.get(TrackField::Stage) == u32::from(stage))
    else {
        return Ok(());
    };
    let mut text = Vec::new();
    push_id(o, &mut text, track.get(TrackField::Name))?;
    let text = store_text(o.strings, text)?;
    crate::text::draw_text::draw_text_at(HEADING_FONT, &text, STAGE_AT.0, STAGE_AT.1, canvas)?;
    Ok(())
}

/// The sprite the lobby shows for the car numbered `car`, the same as the results rows': the small
/// picture its mod gave it, else its model's (a Clio's stand-in's where its files are missing). A car
/// that is not among those in force here, which another player's record may name, is shown as the first.
fn lobby_car_sprite(car: u32) -> u32 {
    let known = (car as usize) < crate::race::active_cars::count();
    let shown = if known { car } else { 0 };
    rc2k_core::screens::settings_pages::car_sprite(crate::gfx::results_glyphs::row_car(shown))
}

/// Where the line about the session's mods is drawn (centred): above the table's headings.
const MODS_AT: (i32, i32) = (0x190, 0x57);

/// The mods the session is played with, for every player to read ("mods: a, b", "no mods"): the
/// host's play set. Cut to the screen's width.
fn draw_mods_label(
    o: crate::owners::Owners<'static>,
    canvas: &mut GameCanvas,
) -> Result<(), Refused> {
    const MOST_CHARS: usize = 70;
    let mut text = crate::net::mods_online::lobby_text();
    if text.chars().count() > MOST_CHARS {
        text = text.chars().take(MOST_CHARS - 3).collect::<String>() + "...";
    }
    let text = store_text(o.strings, rc2k_core::strings::letters::bytes_of(&text))?;
    crate::text::draw_text::draw_text_at(CHAT_FONT, &text, MODS_AT.0, MODS_AT.1, canvas)?;
    Ok(())
}

/// The computer drivers the race will have ("bots: 3", "bots: off") and, on the line above, what
/// the host has set otherwise than the original ("ghost: on, bots: any car"), for every player to
/// read: the players' table lists the players only, and the host's buttons and advanced page are
/// the host's alone.
fn draw_bots_label(
    o: crate::owners::Owners<'static>,
    canvas: &mut GameCanvas,
) -> Result<(), Refused> {
    use rc2k_core::race::opponents::Which;
    use rc2k_core::strings::own::id;
    let count = crate::net::bots::listed_count(o.net).min(rc2k_core::net::bots::MOST_SETTING);
    let mut text = Vec::new();
    push_id(o, &mut text, id::BOTS + count)?;
    let text = store_text(o.strings, text)?;
    crate::text::draw_text::draw_text_at(HEADING_FONT, &text, BOTS_AT.0, BOTS_AT.1, canvas)?;
    let ghost = crate::net::bots::host_ghost(o.net).then_some(id::GHOST + 1);
    let cars = match crate::net::bots::host_opponents(o.net).which {
        _ if count == 0 => None,
        Which::Original => None,
        Which::Category => Some(id::BOTS_CATEGORY),
        Which::Pace => Some(id::BOTS_PACE),
        Which::Any => Some(id::BOTS_ANY_CAR),
    };
    let mut rules = Vec::new();
    for id in ghost.into_iter().chain(cars) {
        if !rules.is_empty() {
            rules.extend_from_slice(b", ");
        }
        push_id(o, &mut rules, id)?;
    }
    if !rules.is_empty() {
        let rules = store_text(o.strings, rules)?;
        crate::text::draw_text::draw_text_at(CHAT_FONT, &rules, RULES_AT.0, RULES_AT.1, canvas)?;
    }
    Ok(())
}
