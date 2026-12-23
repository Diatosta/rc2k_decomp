//! The drawing of a game screen a mod's program shows (`menu::program_screen`): its title in the
//! title bar and the line that names the mod under it, as a program's page has them, and a
//! question's words where the game's own question is. Nothing when no such screen is open.

use crate::errors::Refused;
use crate::gfx::typefaces::{FontId, fonts};
use crate::strings::append_string_by_id::own_text;
use crate::text::draw_text::Canvas;
use rc2k_core::options::advanced::shorten_to_width;
use rc2k_core::programs::interface::screen::shown_title;
use rc2k_core::screens::settings_pages::{
    PAGE_HEAD_RIGHT, PAGE_MOD_Y, PAGE_TITLE_ROOM, QUESTION_CENTRE, QUESTION_Y, page_head,
};
use rc2k_core::strings::own::id;

/// The most pixels a question's words take: the screen less a margin at each side.
const QUESTION_ROOM: i32 = 720;

/// Where the mod's line starts when it stands at the top left (the stage choice).
const MOD_LINE_LEFT: i32 = 24;

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// `text` in the game's bytes, in `font` cut to `room` pixels, and its width.
pub fn fit(font: FontId, text: &str, room: i32, canvas: &mut dyn Canvas) -> (Vec<u8>, i32) {
    let width = |t: &str, canvas: &mut dyn Canvas| {
        crate::text::measure_text::text_width(font, &crate::files::ansi_bytes(t), canvas)
    };
    let bytes = crate::files::ansi_bytes(&shorten_to_width(text, room, |t| width(t, canvas)));
    let wide = crate::text::measure_text::text_width(font, &bytes, canvas);
    (bytes, wide)
}

pub fn draw(o: crate::owners::Owners<'static>, canvas: &mut dyn Canvas) -> Result<(), Refused> {
    let Some(view) = crate::menu::program_screen::view() else {
        return Ok(());
    };
    let mut fitted = |font: FontId, text: &str, room: i32| fit(font, text, room, canvas);
    // The head font ends its text at the x it is given, as a game menu's title label does.
    let title = fitted(fonts::HEAD, &shown_title(&view.title), PAGE_TITLE_ROOM).0;
    let by_text = latin1(&own_text(o.strings, id::PAGE_MOD)).replace("{}", &view.mod_name);
    let (by, by_width) = fitted(fonts::SMALL, &by_text, PAGE_TITLE_ROOM);
    let question = view
        .question
        .map(|text| fitted(fonts::TITLE, &text, QUESTION_ROOM).0);
    let mut screen = crate::screens::game_screen::SettingsScreen::new(canvas, o);
    page_head(
        &mut screen,
        (&title, PAGE_HEAD_RIGHT),
        (
            &by,
            // The small font centres its text on the x it is given.
            if view.mod_line_left {
                MOD_LINE_LEFT + by_width / 2
            } else {
                PAGE_HEAD_RIGHT - by_width
            },
        ),
        PAGE_MOD_Y,
    )?;
    // The title font centres its text on the x it is given, as the game's own question is.
    if let Some(words) = question {
        use rc2k_core::screens::screen::Screen;
        screen.line(
            rc2k_core::screens::settings_pages::Font::Question,
            &words,
            QUESTION_CENTRE,
            QUESTION_Y,
        )?;
    }
    Ok(())
}
