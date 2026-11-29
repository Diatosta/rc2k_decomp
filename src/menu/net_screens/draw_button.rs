//! A button of the network screens: the string measured, its frame drawn from the menu sprites
//! (a left cap, one middle tile per 32 pixels of width, at least one, and a right cap), then the
//! string on it, in the lit font when it is the highlighted item and either edited or in the
//! blink's lit half, or the dim font with `ButtonStyle::dim`.
//!
//! Takes the string, the style (the frame centred on x, else ending half its width left of x
//! and the text centred too; the dim font), x, y and the item.

use crate::errors::Refused;
use crate::menu::net_screens::screen_calls::PALETTE;
use crate::net::store::Editing;
use rc2k_core::net::screens::{self, ButtonFont, ButtonStyle};

const FONT_PLAIN: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::BUTTON;
const FONT_LIT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::BUTTON_LIT;
const FONT_DIM: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::BUTTON_DIM;

/// The font of item `item`'s text: lit when it is the highlighted item and being edited in
/// `edit`, or in the blink's lit half.
pub(super) fn item_font(
    edit: &Editing,
    list_state: &crate::menu::list_state::ListState,
    item: u32,
    plain: crate::gfx::typefaces::FontId,
    lit: crate::gfx::typefaces::FontId,
) -> crate::gfx::typefaces::FontId {
    // The logic is in `rc2k_core::net::screens::{item_lit, blink_lit}`.
    let blink = || screens::blink_lit(list_state.read().frame_clock, list_state.read().move_clock);
    if screens::item_lit(item, list_state.read().choice, || edit.vals().edited, blink) {
        lit
    } else {
        plain
    }
}
#[allow(
    clippy::too_many_arguments,
    reason = "the button's string, style, place and item, and the owners"
)]
/// Draws the button and returns its text's width.
pub fn draw_button(
    so: crate::strings::append_string_by_id::StringOwners<'static>,
    edit: &Editing,
    string: u32,
    style: ButtonStyle,
    x: u32,
    y: u32,
    item: u32,
    gfx: &'static crate::gfx::owner::Gfx,
    menus: &crate::menu::owner::Menus,
) -> Result<u32, Refused> {
    use crate::text::draw_text::GameCanvas;
    let list_state = &menus.list;
    let measured = crate::text::measure_string_by_id::measure_string_by_id_at(
        so,
        string,
        PALETTE,
        x as i32,
        &mut GameCanvas::new(gfx),
    )?;
    let width = measured.width;
    // The logic is in `rc2k_core::net::screens` (`button`, `item_lit`, `button_font`).
    let place = screens::button(width, x, style.centred);
    let blit = |glyph: u32, at: u32| -> Result<(), Refused> {
        crate::menu::net_screens::screen_calls::blit(glyph, at, y, gfx, menus)
    };
    let mut left = place.left;
    blit(screens::LEFT_END, left)?;
    left = left.wrapping_add(screens::END_WIDTH);
    let kept = left;
    let mut tiles = place.tiles;
    loop {
        blit(screens::TILE, left)?;
        left = left.wrapping_add(screens::TILE_WIDTH);
        tiles = tiles.wrapping_sub(1);
        if tiles == 0 {
            break;
        }
    }
    blit(screens::RIGHT_END, kept.wrapping_add(width))?;
    let lit = screens::item_lit(
        item,
        list_state.read().choice,
        || edit.vals().edited,
        || screens::blink_lit(list_state.read().frame_clock, list_state.read().move_clock),
    );
    let font = match screens::button_font(style.dim, lit) {
        ButtonFont::Plain => FONT_PLAIN,
        ButtonFont::Lit => FONT_LIT,
        ButtonFont::Dim => FONT_DIM,
    };
    crate::text::draw_string_by_id::draw_string_by_id_at(
        so,
        string,
        font,
        place.text_x as i32,
        y as i32,
        &mut GameCanvas::new(gfx),
    )?;
    Ok(width)
}
