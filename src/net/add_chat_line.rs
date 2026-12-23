//! Adds a received or own message to the lobby chat (eight lines): "name> text" is cut into
//! lines no wider than the chat's width, each entering at the bottom while the top one drops.
//! Does nothing for an empty message. A character wider than a whole line, or a chat text with
//! no line end, is refused (the cutting would never end). Lines that would not all fit the chat's
//! room empty the oldest ones (`rc2k_core::net::chat::scrolled`).

use crate::errors::{BadInput, Refused};
use crate::gfx::owner::Gfx;
use crate::net::owner::Net;
use crate::text::draw_text::GameCanvas;
use crate::text::measure_text::measure_text_at;

const CHAT_FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::CHAT_LINE;
const LINE_WIDTH: u32 = 0x30C;

/// The room of a line said, its NUL included.
const SAID_ROOM: usize = 128;

/// Byte `i` of `text` (refused past its end).
fn at(text: &[u8], i: usize) -> Result<u8, BadInput> {
    text.get(i)
        .copied()
        .ok_or(BadInput("past the end of a chat buffer"))
}

/// "name> text" and its NUL, cut to the room of a line said (fixed: "A long chat message
/// overruns the chat line" in `wiki/playing/Fixed-bugs.md`).
fn said_text(name: &[u8], message: &[u8]) -> Vec<u8> {
    let mut text = [name, b"> ", message].concat();
    text.truncate(SAID_ROOM - 1);
    text.push(0);
    text
}

/// The text in `bytes`, up to its NUL (refused when none ends it).
pub fn text_in(bytes: &[u8]) -> Result<&[u8], BadInput> {
    bytes
        .iter()
        .position(|&b| b == 0)
        .map(|end| &bytes[..end])
        .ok_or(BadInput("a text without its end in its block"))
}
pub(super) fn add_chat_line(
    net: &Net,
    gfx: &'static Gfx,
    player: u32,
    message: &[u8],
) -> Result<(), Refused> {
    let message = text_in(message)?;
    if message.is_empty() {
        return Ok(());
    }
    let said = said_text(&net.vars.player_block(player)?.name.text(), message);
    let (line, chat) = (&net.lobby().chat_line, &net.lobby().chat);
    let mut text = 0usize;
    let line_room = line.read().len();
    loop {
        // The next line, built as a value: one character more at a time while it fits.
        let mut built: Vec<u8> = Vec::new();
        let mut cut = false;
        loop {
            let c = at(&said, text)?;
            if built.len() >= line_room {
                return Err(BadInput("past the end of a chat buffer").into());
            }
            if c == 0 {
                break;
            }
            if built.len() + 1 >= line_room {
                return Err(BadInput("past the end of a chat buffer").into());
            }
            text += 1;
            built.push(c);
            // Measured as this line's bytes, its NUL, and the bytes earlier lines left after it
            // (a control code's argument may be the NUL).
            let mut shown = built.clone();
            shown.push(0);
            let left = line.read();
            shown.extend_from_slice(left.get(shown.len()..).unwrap_or(&[]));
            let mut canvas = GameCanvas::new(gfx);
            let width = { measure_text_at(CHAT_FONT, &shown, 0, &mut canvas) }?.width;
            if width > LINE_WIDTH {
                built.pop();
                text -= 1;
                cut = true;
                break;
            }
        }
        // The line with its NUL, and a second one where the character that did not fit was.
        built.push(0);
        if cut {
            built.push(0);
        }
        line.write_at(0, &built, "the chat's line")?;
        built.truncate(built.iter().position(|&b| b == 0).unwrap_or(0) + 1);
        if built[0] == 0 && at(&said, text)? != 0 {
            return Err(
                BadInput("a character wider than a chat line: the original never ends").into(),
            );
        }
        // The top line dropped, the rest moved up and the new line at the bottom.
        let scrolled = rc2k_core::net::chat::scrolled(&chat.read(), &built[..built.len() - 1])
            .map_err(BadInput::from)?;
        chat.write_at(0, &scrolled, "the chat's text")?;
        if at(&said, text)? == 0 {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod said_tests {
    use super::said_text;

    #[test]
    fn a_line_is_kept_and_a_long_one_cut_to_its_room() {
        assert_eq!(said_text(b"Ana", b"hi"), b"Ana> hi\0");
        let long = said_text(&[b'n'; 31], &[b'm'; 255]);
        assert_eq!(long.len(), 128);
        assert_eq!(long.last(), Some(&0));
    }
}
