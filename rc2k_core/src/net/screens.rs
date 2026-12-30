//! The network game's screens: the lobby, the settings, the connections' and sessions' lists:
//! what is lit, where buttons and their frames go, which rows a list shows, how the highlight
//! moves, and what a value or a time is shown as.

use crate::Invalid;
use crate::input::key_meaning::KeyMeaning;

/// Whether the blink is in its lit half: bit 3 of the time since the highlight moved clear.
pub fn blink_lit(frame_clock: u32, move_clock: u32) -> bool {
    frame_clock.wrapping_sub(move_clock) & 8 == 0
}

/// Whether item `item` is drawn lit: the highlighted one (`choice`, none when a list was left
/// without choosing: nothing is lit), and being edited (the item `edited`, asked only of the
/// highlighted one) or in the blink's lit half (`blink`, asked only then).
pub fn item_lit(
    item: u32,
    choice: Option<u32>,
    edited: impl FnOnce() -> Option<u32>,
    blink: impl FnOnce() -> bool,
) -> bool {
    Some(item) == choice && (Some(item) == edited() || blink())
}

/// How a button is drawn: where its frame goes against its x, and its font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonStyle {
    /// The frame ends half its width left of x with the text centred in it; else it is
    /// centred on x.
    pub centred: bool,
    /// The dim font.
    pub dim: bool,
}

/// What the network screens are for: the settings, hosting, joining, and the lobby both
/// ways end up in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkMode {
    Settings,
    Host,
    Join,
    Lobby,
}

impl LinkMode {
    /// The own text's number of the title the screens' background carries in this mode.
    pub fn title(self) -> u32 {
        match self {
            LinkMode::Settings => 0x162,
            LinkMode::Host => 0x14B,
            LinkMode::Join | LinkMode::Lobby => 0x14C,
        }
    }
}

/// The sprites of a button's frame: its left end, a 32 pixels' tile, its right end.
pub const LEFT_END: u32 = 0x11;
pub const TILE: u32 = 0x12;
pub const RIGHT_END: u32 = 0x13;
/// A frame's ends' width.
pub const END_WIDTH: u32 = 0x22;
/// A tile's width.
pub const TILE_WIDTH: u32 = 0x20;
/// A frame's width beyond its text's.
pub(crate) const FRAME_MORE: u32 = 0x44;

/// The tiles a frame takes for a text `width` wide: one per 32 pixels, at least one.
pub fn tiles(width: u32) -> u32 {
    let n = width.wrapping_add(0x1F) >> 5;
    if (n as i32) < 1 { 1 } else { n }
}

/// Where a button goes (`menu::net_screens::draw_button`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Button {
    /// Its frame's tiles.
    pub tiles: u32,
    /// Its frame's left end's x.
    pub left: u32,
    /// The x its text is drawn at.
    pub text_x: u32,
}

/// A button of a text `width` wide at `x`: centred on x, or (`centred`) ending half its width
/// left of x with its text centred too.
pub fn button(width: u32, x: u32, centred: bool) -> Button {
    let span = width.wrapping_add(FRAME_MORE);
    let half = ((span as i32) >> 1) as u32;
    if centred {
        Button {
            tiles: tiles(width),
            left: x.wrapping_sub(span),
            text_x: x.wrapping_sub(half),
        }
    } else {
        Button {
            tiles: tiles(width),
            left: x.wrapping_sub(half),
            text_x: x,
        }
    }
}

/// The font a button's text is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonFont {
    Plain,
    Lit,
    Dim,
}

/// A button's font: dim when `dim`, else lit or plain.
pub fn button_font(dim: bool, lit: bool) -> ButtonFont {
    if dim {
        ButtonFont::Dim
    } else if lit {
        ButtonFont::Lit
    } else {
        ButtonFont::Plain
    }
}

/// The rows a list screen shows.
pub const LIST_ROWS: u32 = 16;
/// How often the session list and the lobby's players are asked for again, in ms.
pub const LIST_REFRESH_MS: u32 = 1000;
/// How often a lobby's sync call to the players not yet synced goes out again, in ms.
pub const SYNC_RESEND_MS: u32 = 1000;
/// The connections' list's title.
pub const CONNECTIONS_TITLE: u32 = 0x14E;

/// The item list row `row` shows from the top `top`, if there is one (unsigned).
pub fn listed(row: u32, top: u32, count: u32) -> Option<u32> {
    let item = row.wrapping_add(top);
    (item < count).then_some(item)
}

/// The sessions' list's title: "choose a session", or "no sessions" with none listed.
pub fn sessions_title(sessions: u32) -> u32 {
    if sessions != 0 { 0x150 } else { 0x152 }
}

/// How a list's highlight moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKey {
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// Enter.
    Enter,
    /// Escape.
    Escape,
    Other,
}

impl ListKey {
    pub fn of(key: u8) -> ListKey {
        match KeyMeaning::of(key) {
            KeyMeaning::Up => ListKey::Up,
            KeyMeaning::Down => ListKey::Down,
            KeyMeaning::Enter => ListKey::Enter,
            KeyMeaning::Escape => ListKey::Escape,
            _ => ListKey::Other,
        }
    }
}

/// The highlight one up (not above 0), the top not below it: (the highlight, the top). With none
/// highlighted it is the first item.
pub fn up(choice: Option<u32>, top: u32) -> (u32, u32) {
    let choice = choice.map_or(0, |item| item.saturating_sub(1));
    (choice, top.min(choice))
}

/// The highlight one down (not past the last of `count`), the top no more than fifteen
/// rows above it: (the highlight, the top). With none highlighted it is the first item; with no
/// item listed there is none to highlight and the top stays.
pub fn down(choice: Option<u32>, top: u32, count: u32) -> (Option<u32>, u32) {
    let Some(last) = count.checked_sub(1) else {
        return (None, top);
    };
    let choice = choice.map_or(0, |item| item.saturating_add(1)).min(last);
    let least = choice.saturating_sub(LIST_ROWS - 1);
    (Some(choice), top.max(least))
}

/// Whether the list's top moves with the highlighted session found again after a new
/// listing: with more than sixteen listed (else it is 0).
pub fn keeps_top(sessions: u32) -> bool {
    sessions > LIST_ROWS
}

/// The list's top once the highlighted session (`choice`) is found again at `found`: moved
/// by as much (signed, not below 0).
pub fn moved_top(found: u32, top: u32, choice: u32) -> u32 {
    let top = top.wrapping_sub(choice).wrapping_add(found);
    if (top as i32) < 0 { 0 } else { top }
}

/// The settings screen's last item's frame and text, right to left from this x.
pub const LAST_ITEM_RIGHT: u32 = 0x311;

/// The settings screen's last item (a text `width` wide): its tiles and its text's x.
/// Refused: a text of no width.
pub fn last_item(width: u32) -> Result<(u32, u32), Invalid> {
    let tiles = width.wrapping_add(0x1F) >> 5;
    if tiles == 0 {
        return Err(Invalid(
            "a last item of no width: the frame's loop never ends",
        ));
    }
    let free = (tiles << 5).wrapping_add(FRAME_MORE).wrapping_sub(width);
    let half = ((free as i32) >> 1) as u32;
    Ok((tiles, LAST_ITEM_RIGHT.wrapping_sub(half)))
}

/// A lobby button's style: centred; dim while this player is ready (`state` bit 0) for the car
/// and the stage (items 1 and 2), and for "ready" (item 0) back from a race. The ready button
/// stays lit while ready: it takes the player's ready back.
pub fn lobby_button_style(
    state: crate::net::players::State,
    item: u32,
    back_from_race: bool,
) -> ButtonStyle {
    ButtonStyle {
        centred: true,
        dim: (state.is_ready() && (1..3).contains(&item)) || (back_from_race && item == 0),
    }
}

/// A player's ping as the lobby shows it: the round trip in ms, held to 999.
pub fn ping_text(ms: u32) -> Vec<u8> {
    format!("{} ms", ms.min(999)).into_bytes()
}

/// The lobby's rows of buttons: the right edge they start from and the space between two.
const ROW: (u32, u32) = (0x310, 8);
/// The same for a row whose texts are too long for that (the Polish ones): nearer the screen's edge
/// and one another.
const LONG_ROW: (u32, u32) = (0x31E, 0);

/// Where a row of the lobby's buttons with texts `widths` wide starts on the right, and the space
/// between two of them.
pub fn button_row(widths: &[u32]) -> (u32, u32) {
    let (right, gap) = ROW;
    let long: u32 = widths.iter().map(|width| width + FRAME_MORE + gap).sum();
    if long <= right { ROW } else { LONG_ROW }
}

/// The x of the lobby's next button left: past this one (its text `width` wide) and the space
/// `gap`.
pub fn next_button_x(x: u32, width: u32, gap: u32) -> u32 {
    x.wrapping_sub(width.wrapping_add(FRAME_MORE))
        .wrapping_sub(gap)
}

/// The lobby's bottom row of buttons right to left: (the string, shown), items 0 .. 3: ready
/// (once ready, the button that takes it back), the car and the stage when they can be chosen
/// (their switches 1), and the chat.
pub fn lobby_buttons(car_item: bool, stage_item: bool, ready: bool) -> [(u32, bool); 4] {
    [
        (
            if ready {
                crate::strings::own::id::NOT_READY
            } else {
                0x15D
            },
            true,
        ),
        (0x15B, car_item),
        (0x15C, stage_item),
        (0x15E, true),
    ]
}

/// The lobby's bottom row of buttons, left to right in the items' order: the ready button, the car
/// button, the stage button and the chat.
pub const READY_ITEM: u32 = 0;
/// The bottom row's car button (an item only while the car can be chosen).
pub const CAR_ITEM: u32 = 1;
/// The bottom row's stage button (an item only while the stage can be chosen).
pub const STAGE_ITEM: u32 = 2;
/// The bottom row's last item, the chat.
pub const CHAT_ITEM: u32 = 3;

/// The first item of the upper row of buttons, above the bottom row: the settings, then (when
/// the last network race's replay is kept) the button that saves it.
pub const UPPER_ROW_FIRST: u32 = 4;
/// The upper row's rightmost button: the in-race options.
pub const SETTINGS_ITEM: u32 = 4;
/// The upper row's button that saves the last race's replay.
pub const SAVE_REPLAY_ITEM: u32 = 5;
/// The upper row's button of the computer drivers (the host's switch; the others see its state).
pub const BOTS_ITEM: u32 = 6;
/// The upper row's button of ghost mode (the host's switch, beside the bots').
pub const GHOST_ITEM: u32 = 7;

/// The upper row's buttons right to left: (the string, shown), items 4 to 7: the settings, the
/// replay's (when it is kept), the bots' count `bots` (0 = off) and ghost mode (`ghost`: the
/// race's cars pass through each other).
///
/// The last two buttons are the host's switches: the other players are shown the settings by
/// the lobby's label instead, so the buttons are left out for them.
pub fn upper_buttons(replay_kept: bool, bots: u32, ghost: bool, host: bool) -> [(u32, bool); 4] {
    [
        (crate::strings::own::id::LOBBY_SETTINGS, true),
        (crate::strings::own::id::SAVE_REPLAY, replay_kept),
        (
            crate::strings::own::id::BOTS + bots.min(crate::net::bots::MOST_SETTING),
            host,
        ),
        (crate::strings::own::id::GHOST + u32::from(ghost), host),
    ]
}

/// The item an up key (`up`) or a down key moves to from `item`: from the bottom row up to the
/// settings button, from the upper row down to the chat; no move in the row it
/// would leave for.
pub fn other_row_item(item: u32, up: bool) -> u32 {
    match (item >= UPPER_ROW_FIRST, up) {
        (false, true) => SETTINGS_ITEM,
        (true, false) => CHAT_ITEM,
        _ => item,
    }
}

/// The lobby's bottom row item one step on from `item` (`step` +1 or -1), skipping the car item
/// while the car cannot be chosen and the stage item while the stage cannot; below the
/// first item the result is -1.
fn bottom_row_step(item: u32, step: i32, car_item: bool, stage_item: bool) -> i32 {
    let mut item = item as i32;
    loop {
        item += step;
        if (item == CAR_ITEM as i32 && !car_item) || (item == STAGE_ITEM as i32 && !stage_item) {
            continue;
        }
        return item;
    }
}

/// The bottom row item the key to the right moves to (towards the first item): past the first
/// it stays there, or, after a race, where the ready button is not an item, on the car item.
pub fn bottom_row_right(item: u32, car_item: bool, stage_item: bool, after_race: bool) -> u32 {
    let stepped = bottom_row_step(item, -1, car_item, stage_item);
    let first = if after_race { CAR_ITEM } else { READY_ITEM } as i32;
    stepped.max(first) as u32
}

/// The bottom row item the key to the left moves to (towards the chat item, the last).
pub fn bottom_row_left(item: u32, car_item: bool, stage_item: bool) -> u32 {
    bottom_row_step(item, 1, car_item, stage_item).min(CHAT_ITEM as i32) as u32
}

/// An item of the upper row moved one button: `to_next` toward the next item (the left), else
/// back; held to the shown buttons (the replay's only when it is kept, the bots' and ghost
/// mode's only for the host).
pub fn upper_row_step(item: u32, to_next: bool, replay_kept: bool, host: bool) -> u32 {
    let shown = |n: u32| match n {
        SAVE_REPLAY_ITEM => replay_kept,
        BOTS_ITEM | GHOST_ITEM => host,
        _ => true,
    };
    let mut to = item;
    loop {
        let next = if to_next {
            (to + 1).min(GHOST_ITEM)
        } else {
            to.saturating_sub(1).max(UPPER_ROW_FIRST)
        };
        if next == to {
            return item;
        }
        to = next;
        if shown(to) {
            return to;
        }
    }
}

/// The furthest a time may be behind the first row's to be shown as a gap with a '+'.
pub(crate) const MOST_GAP: u32 = 0x36_EE7F;

/// A lobby row's time shown: the value written, and whether a '+' goes over its first
/// character. With gaps on, a time not the first row's is its difference from it, a '+'
/// when within `MOST_GAP` (unsigned).
pub fn shown_time(time: u32, first: u32, gaps: bool) -> (u32, bool) {
    if gaps && time != first {
        let gap = time.wrapping_sub(first);
        (gap, gap <= MOST_GAP)
    } else {
        (time, false)
    }
}

/// A nationality's flag's sprite.
pub fn flag_sprite(nationality: u8) -> u32 {
    nationality as u32 + 0x1C
}

/// The string shown for a value or a time there is none of.
pub const NOTHING: u32 = 0x16E;
/// The string shown for a race with no time.
pub const NO_TIME: u32 = 0x161;
/// The caret's string after a text being edited.
pub const CARET: u32 = 4;

/// What a setting's value is shown as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    /// The item being edited: its text and the caret.
    Edited,
    /// An empty text: `NOTHING`.
    Nothing,
    /// The text as it is.
    AsIs,
}

/// A text value (`first` its first byte; read only when not edited).
pub fn text_value(edited: bool, first: impl FnOnce() -> u8) -> Value {
    if edited {
        Value::Edited
    } else if first() == 0 {
        Value::Nothing
    } else {
        Value::AsIs
    }
}

/// What a number setting is written as before it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    /// The item being edited: the number's text as typed.
    Typed,
    /// 0: `NOTHING`.
    Nothing,
    /// The number in figures.
    Figures,
}

pub fn number_value(edited: bool, number: u32) -> Number {
    if edited {
        Number::Typed
    } else if number == 0 {
        Number::Nothing
    } else {
        Number::Figures
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::scan_codes;
    use crate::net::players::State;

    #[test]
    fn lit() {
        assert!(blink_lit(0x1000, 0x1000));
        assert!(!blink_lit(0x1008, 0x1000));
        assert!(blink_lit(0x1010, 0x1000));
        assert!(item_lit(1, Some(1), || None, || true));
        assert!(!item_lit(1, Some(1), || None, || false));
        assert!(item_lit(1, Some(1), || Some(1), || unreachable!()));
        assert!(!item_lit(2, Some(1), || unreachable!(), || unreachable!()));
        assert!(!item_lit(0, None, || unreachable!(), || unreachable!()));
    }

    #[test]
    fn buttons() {
        assert_eq!(tiles(0), 1);
        assert_eq!(tiles(0x20), 1);
        assert_eq!(tiles(0x21), 2);
        assert_eq!(tiles(0xFFFF_FFF0), 1);
        assert_eq!(
            button(0x40, 0x310, false),
            Button {
                tiles: 2,
                left: 0x310 - 0x42,
                text_x: 0x310
            }
        );
        assert_eq!(
            button(0x40, 0x310, true),
            Button {
                tiles: 2,
                left: 0x310 - 0x84,
                text_x: 0x310 - 0x42
            }
        );
        assert_eq!(button(0xFFFF_FFF0, 0, false).left, 0xFFFF_FFE6);
        assert_eq!(button_font(true, true), ButtonFont::Dim);
        assert_eq!(button_font(false, true), ButtonFont::Lit);
        assert_eq!(button_font(false, false), ButtonFont::Plain);
        let style = |centred, dim| ButtonStyle { centred, dim };
        assert_eq!(
            lobby_button_style(State::READY, 0, false),
            style(true, false)
        );
        assert_eq!(
            lobby_button_style(State::READY, 1, false),
            style(true, true)
        );
        assert_eq!(
            lobby_button_style(State::READY, 3, false),
            style(true, false)
        );
        assert_eq!(
            lobby_button_style(State::default(), 0, true),
            style(true, true)
        );
        assert_eq!(
            lobby_button_style(State::default(), 1, true),
            style(true, false)
        );
        assert_eq!(LinkMode::Settings.title(), 0x162);
        assert_eq!(LinkMode::Host.title(), 0x14B);
        assert_eq!(LinkMode::Join.title(), 0x14C);
        assert_eq!(LinkMode::Lobby.title(), 0x14C);
        assert_eq!(ping_text(42), b"42 ms".to_vec());
        assert_eq!(ping_text(5000), b"999 ms".to_vec());
        assert_eq!(next_button_x(0x310, 0x40, 8), 0x310 - 0x84 - 8);
        // A row that fits stands as it always did; one that does not is drawn closer, all of it
        // on the screen.
        assert_eq!(button_row(&[0x40, 0x60, 0x50, 0x30]), (0x310, 8));
        let polish = [108, 194, 136, 88];
        let (right, gap) = button_row(&polish);
        let left = polish
            .iter()
            .fold(right as i32, |x, &w| next_button_x(x as u32, w, gap) as i32);
        assert!(gap < 8 && right < 800 && left >= 0, "{left}");
        assert_eq!(lobby_buttons(true, false, false)[2], (0x15C, false));
        assert!(
            !upper_buttons(false, 0, false, true)[1].1 && upper_buttons(true, 0, false, true)[1].1
        );
        assert!(upper_buttons(false, 0, false, true)[0].1);
        assert_eq!(
            upper_buttons(false, 3, false, true)[2],
            (crate::strings::own::id::BOTS + 3, true)
        );
        assert_eq!(
            upper_buttons(false, 99, false, true)[2].0,
            crate::strings::own::id::BOTS + 7
        );
        assert_eq!(
            upper_buttons(false, 3, true, true)[3],
            (crate::strings::own::id::GHOST + 1, true)
        );
        assert_eq!(upper_row_step(BOTS_ITEM, true, false, true), GHOST_ITEM);
        assert_eq!(upper_row_step(GHOST_ITEM, true, false, true), GHOST_ITEM);
        assert_eq!(other_row_item(3, true), SETTINGS_ITEM);
        assert_eq!(other_row_item(0, false), 0);
        assert_eq!(other_row_item(5, false), 3);
        // The replay's button is passed over when it is not shown.
        assert_eq!(upper_row_step(4, true, false, true), BOTS_ITEM);
        assert_eq!(upper_row_step(4, true, true, true), 5);
        assert_eq!(upper_row_step(5, true, true, true), BOTS_ITEM);
        assert_eq!(upper_row_step(BOTS_ITEM, true, true, true), GHOST_ITEM);
        assert_eq!(upper_row_step(BOTS_ITEM, false, false, true), 4);
        assert_eq!(upper_row_step(5, false, true, true), 4);
        // The others have neither the bots' button nor ghost mode's.
        assert_eq!(upper_row_step(4, true, false, false), 4);
        assert!(!upper_buttons(false, 3, false, false)[2].1);
        assert_eq!(upper_row_step(4, false, true, true), 4);
        assert_eq!(
            last_item(0),
            Err(Invalid(
                "a last item of no width: the frame's loop never ends"
            ))
        );
        assert_eq!(last_item(1), Ok((1, 0x311 - 0x31)));
        assert_eq!(last_item(0x45), Ok((3, 0x311 - 0x2F)));
    }

    #[test]
    fn lists() {
        assert_eq!(listed(3, 4, 20), Some(7));
        assert_eq!(listed(3, 4, 7), None);
        assert_eq!(sessions_title(0), 0x152);
        assert_eq!(sessions_title(2), 0x150);
        assert_eq!(ListKey::of(scan_codes::DOWN), ListKey::Down);
        assert_eq!(up(Some(0), 0), (0, 0));
        assert_eq!(up(Some(5), 5), (4, 4));
        assert_eq!(up(Some(5), 2), (4, 2));
        assert_eq!(up(None, 3), (0, 0));
        assert_eq!(down(Some(2), 0, 3), (Some(2), 0));
        assert_eq!(down(Some(16), 0, 30), (Some(17), 2));
        assert_eq!(down(Some(0), 0, 0), (None, 0));
        assert_eq!(down(None, 0, 3), (Some(0), 0));
        assert!(!keeps_top(16) && keeps_top(17));
        assert_eq!(moved_top(9, 3, 4), 8);
        assert_eq!(moved_top(0, 0, 4), 0);
    }

    #[test]
    fn the_bottom_row_steps_over_the_items_that_are_off() {
        assert_eq!(bottom_row_right(3, true, true, false), 2);
        assert_eq!(bottom_row_right(3, true, false, false), 1);
        assert_eq!(bottom_row_right(3, false, false, false), 0);
        assert_eq!(bottom_row_right(0, true, true, false), 0);
        assert_eq!(bottom_row_right(0, true, true, true), 1);
        assert_eq!(bottom_row_right(2, false, true, true), 1);
        assert_eq!(bottom_row_left(0, false, true), 2);
        assert_eq!(bottom_row_left(0, false, false), 3);
        assert_eq!(bottom_row_left(3, true, true), 3);
    }

    #[test]
    fn values() {
        assert_eq!(shown_time(500, 500, true), (500, false));
        assert_eq!(shown_time(700, 500, true), (200, true));
        assert_eq!(
            shown_time(500, 700, true),
            (500u32.wrapping_sub(700), false)
        );
        assert_eq!(shown_time(700, 500, false), (700, false));
        assert_eq!(flag_sprite(2), 0x1E);
        assert_eq!(text_value(true, || unreachable!()), Value::Edited);
        assert_eq!(text_value(false, || 0), Value::Nothing);
        assert_eq!(text_value(false, || b'a'), Value::AsIs);
        assert_eq!(number_value(false, 0), Number::Nothing);
        assert_eq!(number_value(false, 4), Number::Figures);
        assert_eq!(number_value(true, 0), Number::Typed);
    }
}
