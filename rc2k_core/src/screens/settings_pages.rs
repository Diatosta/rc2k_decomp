//! The settings pages' drawing (sound, graphics, visual preferences, volume, options
//! checklist): each setting's name (a string by the setting's value) in its place, the volume
//! bars, the options' check marks.

use crate::screens::screen::{BAR_HAS_NO_LENGTH, Bar, Buffer, Drawn, Screen};
use crate::strings::format::{Pad, decimal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// The settings' names.
    Value,
    /// The volume page's ends.
    Small,
    /// The checklist's title.
    Title,
    /// The checklist's heads.
    Head,
    /// The checklist's lines.
    Line,
    /// A row that cannot be used (a program's page: a list row it switched off).
    Grey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {}

/// The names: each string `id` kept and drawn at (0x1D1, y). What the last one leaves.
fn names<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: impl IntoIterator<Item = (u32, i32)>,
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (id, y) in rows {
        last = s.string(Font::Value, id, 0x1D1, y)?;
    }
    Ok(last)
}

/// The sound page's four names (each a string id), from y 0x10B every 0x1B.
pub fn sound<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    ids: [u32; 4],
) -> Result<Drawn, S::Error> {
    names(s, ids.into_iter().zip((0..).map(|n| 0x10B + 0x1B * n)))
}

/// The graphics page's first row (y 0xDC moved up three rows for the rows below the
/// last row, so none lies over the page's buttons).
const GRAPHICS_TOP: i32 = 0xDC - 3 * 0x1B;

/// The graphics page: eight names at rows 0, 2 .. 8 (y 0xDC every 0x1B); after the first,
/// the screen mode "w x h x depth" in the text buffer at (0x1D1, 0xF7). The first name is
/// `card` (the video card's own name, no NUL) where given, else its string.
pub fn graphics<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    ids: [u32; 8],
    card: Option<&[u8]>,
    mode: &[u8],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (n, (id, row)) in ids.into_iter().zip([0, 2, 3, 4, 5, 6, 7, 8]).enumerate() {
        last = match card {
            Some(text) if n == 0 => s.line(Font::Value, text, 0x1D1, GRAPHICS_TOP + 0x1B * row)?,
            _ => names(s, [(id, GRAPHICS_TOP + 0x1B * row)])?,
        };
        if n == 0 {
            let mut line = mode.to_vec();
            line.push(0);
            s.store(Buffer::Text, &line)?;
            s.draw(Font::Value, Buffer::Text, 0x1D1, GRAPHICS_TOP + 0x1B)?;
        }
    }
    Ok(last)
}

/// A value on the graphics page, `text` (no NUL) in the names' column on `row` (counted as
/// `graphics` counts them: row 0 is the first name's, a row every 0x1B pixels). The first part of
/// the page has the screen mode's there, the second its rain and snow, frame limit, 3D
/// resolution, HUD area, anisotropic filtering and anti-aliasing.
pub fn graphics_value<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    row: i32,
    text: &[u8],
) -> Result<Drawn, S::Error> {
    s.line(Font::Value, text, 0x1D1, GRAPHICS_TOP + 0x1B * row)
}

/// The advanced page's values: `texts[n]` (no NUL) in the names' column on row `n`.
pub fn advanced<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    texts: &[Vec<u8>],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (row, text) in texts.iter().enumerate() {
        last = s.line(Font::Value, text, 0x1D1, 0xBE + 0x1B * row as i32)?;
    }
    Ok(last)
}

/// The x of the left texts of `advanced_split` and the most characters one holds: the room before
/// the arrows of the highlighted row (the right texts begin at the names' column).
pub const SPLIT_LEFT_X: i32 = 0x28;
pub const SPLIT_LEFT_CHARS: usize = 30;

/// The advanced page's rows with a text on each side of the arrows: `rows[n].0` (no NUL) from
/// `SPLIT_LEFT_X` and `rows[n].1` in the names' column, on row `n`. The mods' rows use it, so a
/// long name has the room the names' column alone does not give.
pub fn advanced_split<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: &[(Vec<u8>, Vec<u8>)],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (row, (left, right)) in rows.iter().enumerate() {
        let y = 0xBE + 0x1B * row as i32;
        s.line(Font::Value, left, SPLIT_LEFT_X, y)?;
        last = s.line(Font::Value, right, 0x1D1, y)?;
    }
    Ok(last)
}

/// `advanced_split`'s rows, those of `grey` in the grey font: a page's rows that cannot be used.
/// `grey[n]` is `Some((left, right))` for a grey row, the widths of its two texts in the grey
/// font: that font ends its text at the x it is given (the other rows' fonts start theirs), so a
/// grey row's texts are drawn that far to the right to start where the others do.
pub fn advanced_split_marked<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: &[(Vec<u8>, Vec<u8>)],
    grey: &[Option<(i32, i32)>],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (row, (left, right)) in rows.iter().enumerate() {
        let y = 0xBE + 0x1B * row as i32;
        match grey.get(row).copied().flatten() {
            Some((left_width, right_width)) => {
                s.line(Font::Grey, left, SPLIT_LEFT_X + left_width, y)?;
                last = s.line(Font::Grey, right, 0x1D1 + right_width, y)?;
            }
            None => {
                s.line(Font::Value, left, SPLIT_LEFT_X, y)?;
                last = s.line(Font::Value, right, 0x1D1, y)?;
            }
        }
    }
    Ok(last)
}

/// Where a slider's bar starts in a row of the split rows (the value column), how long it is and
/// how far under the row's text line it sits; the bar is the volume page's, so it looks as the
/// game's own sliders do.
const SLIDER_X: i32 = 0x1D1;
const SLIDER_DY: i32 = 0x02;
/// The gap between the bar and the number beside it.
const SLIDER_GAP: i32 = 0x0C;

/// The bars of the split rows that are sliders: for each row `Some((min, max, value))` draws the
/// volume page's bar background and bar filled to the value's place in its range, with the value as
/// a number beside it.
pub fn advanced_sliders<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: &[Option<(i32, i32, i32)>],
) -> Result<(), S::Error> {
    for (row, slider) in rows.iter().enumerate() {
        let Some(&(min, max, value)) = slider.as_ref() else {
            continue;
        };
        let y = 0xBE + 0x1B * row as i32;
        let span = i64::from(max) - i64::from(min);
        let percent = if span <= 0 {
            0
        } else {
            ((i64::from(value) - i64::from(min)) * 100 / span).clamp(0, 100) as i32
        };
        s.sprite(0x19, SLIDER_X + 1, y + SLIDER_DY)?;
        s.bar(Bar {
            x: SLIDER_X,
            y: y + SLIDER_DY,
            width: 0x76,
            fill_glyph: 0x18,
            end_glyph: 0x87,
            percent,
        })?;
        s.line(
            Font::Value,
            value.to_string().as_bytes(),
            SLIDER_X + 0x76 + SLIDER_GAP,
            y,
        )?;
    }
    Ok(())
}

/// The advanced page's notes (mods: why one was refused, what the keys do): `lines` (no NUL) in
/// the small font from the left, under the six rows.
pub fn advanced_notes<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    lines: &[Vec<u8>],
) -> Result<Drawn, S::Error> {
    advanced_notes_below(s, lines, 0)
}

/// The same, `rows` rows of the page lower (the mods' page has rows of actions under the mods).
pub fn advanced_notes_below<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    lines: &[Vec<u8>],
    rows: usize,
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    // Under the last row, which ends a little above the next row's place.
    let shift = if rows == 0 {
        0
    } else {
        0x1B * rows as i32 - 0x0E
    };
    for (n, text) in lines.iter().enumerate() {
        last = s.line(Font::Small, text, 0x190, 0x170 + shift + 0x16 * n as i32)?;
    }
    Ok(last)
}

/// Where a program's page draws its title (in the head font, as the screens' own titles are) and
/// the line that names the mod, under it in the small font: both end at `PAGE_HEAD_RIGHT`.
pub const PAGE_HEAD_RIGHT: i32 = 0x310;
pub const PAGE_TITLE_Y: i32 = 0x30;
pub const PAGE_MOD_Y: i32 = 0x7A;
/// The most pixels the title may take.
pub const PAGE_TITLE_ROOM: i32 = 0x1E0;

/// A program's page's title and the mod's line, each starting at its own x (the screen measures
/// them to end at `PAGE_HEAD_RIGHT`).
pub fn page_head<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    title: (&[u8], i32),
    by: (&[u8], i32),
) -> Result<Drawn, S::Error> {
    s.line(Font::Head, title.0, title.1, PAGE_TITLE_Y)?;
    s.line(Font::Small, by.0, by.1, PAGE_MOD_Y)
}

/// The visual preferences page: nine names from y 0xC8 every 0x1D. Returns the last name's
/// `too_wide`.
pub fn visual_preferences<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    ids: [u32; 9],
) -> Result<bool, S::Error> {
    Ok(names(s, ids.into_iter().zip((0..).map(|n| 0xC8 + 0x1D * n)))?.too_wide)
}

/// The volume page: the race music's switch name `id` at (0x1EA, 0x1CF), in the last row (9); nine
/// bar backgrounds (sprite 0x19 at x 0x222, y 0xDA every 0x1C) for the volumes in rows 0 .. 8, so
/// the sliders are together and the switch is at the bottom; nine bars of the volumes (0 .. 0x40, as
/// percent; a v whose v x 100 wraps to 0 is fatal error 0x80701010); each row's knob (sprite
/// 0x1B) and its two ends (strings 0x547, 0x548).
/// The volume page's rows: the nine volumes (the last the films').
const VOLUME_ROWS: [i32; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];

pub fn volume<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    id: u32,
    volumes: [u32; 9],
) -> Result<(), S::Error> {
    s.string(Font::Value, id, 0x1EA, 0x1B3 + 0x1C)?;
    for n in VOLUME_ROWS {
        s.sprite(0x19, 0x222, 0xDA + 0x1C * n)?;
    }
    for (n, v) in VOLUME_ROWS.into_iter().zip(volumes) {
        let percent = if v == 0 {
            0
        } else {
            let p = v.wrapping_mul(100);
            if p == 0 {
                return Err(s.fatal(BAR_HAS_NO_LENGTH, ""));
            }
            p / 0x40
        };
        s.bar(Bar {
            x: 0x221,
            y: 0xDA + 0x1C * n,
            width: 0x76,
            fill_glyph: 0x18,
            end_glyph: 0x87,
            percent: percent as i32,
        })?;
    }
    for n in VOLUME_ROWS {
        let y = 0xD9 + 0x1C * n;
        s.sprite(0x1B, 0x1E6, y)?;
        s.string(Font::Small, 0x547, 0x203, y + 4)?;
        s.string(Font::Small, 0x548, 0x2B7, y + 4)?;
    }
    Ok(())
}

/// The options checklist's lines: string, x, y, font.
pub(crate) const CHECKLIST_LINES: [(u32, i32, i32, Font); 14] = [
    (0x524, 0x190, 0x64, Font::Title),
    (0x525, 0x186, 0x82, Font::Head),
    (0x526, 0x186, 0x9D, Font::Head),
    (0x527, 0x186, 0xB8, Font::Head),
    (0x528, 0x186, 0xD3, Font::Line),
    (0x529, 0x186, 0xEE, Font::Line),
    (0x52A, 0x186, 0x109, Font::Line),
    (0x52B, 0x186, 0x124, Font::Line),
    (0x52C, 0x186, 0x13F, Font::Line),
    (0x52D, 0x186, 0x15A, Font::Line),
    (0x52E, 0x186, 0x175, Font::Line),
    (0x52F, 0x186, 0x190, Font::Line),
    (0x530, 0x186, 0x1AB, Font::Line),
    (0x531, 0x186, 0x1C6, Font::Line),
];

/// The options checklist: the title (string 0x190, " ", the player's number from 1) at (0x190,
/// 0x14), the lines, the progress bar at `percent` with its end sprite 0x88 and labels (0x4AE,
/// 0x4AF), then a check mark (sprite 0x9E + (v ^ 1)) for each of `ticks` from y 0x82 every 0x1B.
pub fn options_checklist<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    player: u32,
    percent: i32,
    ticks: &[u32],
) -> Result<(), S::Error> {
    let mut title = s.string_bytes(0x190);
    title.push(b' ');
    title.extend(decimal(player.wrapping_add(1), Pad::None));
    title.push(0);
    s.store(Buffer::Cells, &title)?;
    s.draw(Font::Title, Buffer::Cells, 0x190, 0x14)?;
    for (id, x, y, font) in CHECKLIST_LINES {
        s.string(font, id, x, y)?;
    }
    s.bar(Bar {
        x: 0x128,
        y: 0x1E3,
        width: 0xD0,
        fill_glyph: 0x89,
        end_glyph: 0x87,
        percent,
    })?;
    s.sprite(0x88, 0xEC, 0x1E2)?;
    s.string(Font::Small, 0x4AE, 0x10A, 0x1E6)?;
    s.string(Font::Small, 0x4AF, 0x217, 0x1E6)?;
    let mut y = 0x82u32;
    for &t in ticks {
        let v = t ^ 1;
        let glyph = 0x9E_u32.wrapping_add(v);
        s.sprite(glyph, 0x190, y as i32)?;
        y += 0x1B;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Invalid;

    #[derive(Default)]
    struct Record(Vec<String>, Vec<u8>);

    impl Screen for Record {
        type Font = Font;
        type Text = u32;
        type Work = Work;
        type Error = Invalid;
        fn text(&mut self, _: Font, _: u32, _: i32, _: i32) -> Result<Drawn, Invalid> {
            unreachable!()
        }
        fn store(&mut self, _: Buffer, b: &[u8]) -> Result<(), Invalid> {
            self.1 = b.to_vec();
            Ok(())
        }
        fn draw(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!(
                "{f:?} {:?} {x:#x} {y:#x}",
                String::from_utf8_lossy(&self.1)
            ));
            Ok(Drawn::default())
        }
        fn draw_time(&mut self, _: Font, _: Buffer, _: i32, _: i32) -> Result<(), Invalid> {
            unreachable!()
        }
        fn draw_clock(&mut self, _: Font, _: Buffer, _: i32, _: i32) -> Result<(), Invalid> {
            unreachable!()
        }
        fn string(&mut self, f: Font, id: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("{f:?} s{id:x} {x:#x} {y:#x}"));
            Ok(Drawn { ..Drawn::default() })
        }
        fn string_bytes(&mut self, id: u32) -> Vec<u8> {
            format!("<{id:x}>").into_bytes()
        }
        fn strings(&mut self, _: u32, _: u32) -> Result<Vec<u8>, Invalid> {
            unreachable!()
        }
        fn sprite(&mut self, g: u32, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!("sprite {g:#x} {x:#x} {y:#x}"));
            Ok(())
        }
        fn keep(&mut self, w: Work, v: u32) {
            self.0.push(format!("keep {w:?} {v:#x}"));
        }
        fn bar(&mut self, b: Bar) -> Result<(), Invalid> {
            self.0.push(format!("bar {} {}", b.y, b.percent));
            Ok(())
        }
        fn fatal(&mut self, _: u32, m: &'static str) -> Invalid {
            Invalid(m)
        }
    }

    #[test]
    fn a_slider_row_has_its_bar_at_the_value_and_its_number() {
        let mut s = Record::default();
        advanced_sliders(&mut s, &[None, Some((0, 100, 70)), Some((0, 4, 1))]).unwrap();
        // Rows 1 and 2 are 0x1B lines apart from 0xBE; the bar sits a little under the line.
        assert!(s.0.contains(&"bar 219 70".to_string()));
        assert!(s.0.contains(&"bar 246 25".to_string()));
        assert!(!s.0.iter().any(|l| l.starts_with("bar 190 ")));
    }

    #[test]
    fn pages() {
        let mut s = Record::default();
        sound(&mut s, [1, 2, 3, 4]).unwrap();
        assert_eq!(s.0[3], "Value s4 0x1d1 0x15c");
        let mut s = Record::default();
        graphics(&mut s, [1, 2, 3, 4, 5, 6, 7, 8], None, b"640 x 480 (4:3)").unwrap();
        assert_eq!(s.0[1], "Value \"640 x 480 (4:3)\\0\" 0x1d1 0xa6");
        assert_eq!(s.0[2], "Value s2 0x1d1 0xc1");
        // The card's own name takes the first row in place of its string.
        let mut s = Record::default();
        graphics(&mut s, [1, 2, 3, 4, 5, 6, 7, 8], Some(b"GeForce"), b"640").unwrap();
        assert_eq!(s.0[0], "Value \"GeForce\\0\" 0x1d1 0x8b");
        let mut s = Record::default();
        volume(&mut s, 0x56D, [0x40, 0, 0x20, 0, 0, 0, 0, 1, 0x10]).unwrap();
        assert!(s.0.contains(&"bar 218 100".to_string()));
        assert!(s.0.contains(&"bar 274 50".to_string()));
        assert!(s.0.contains(&"bar 414 1".to_string()));
        // The films' volume is the last slider (row 8); the music switch's row 9 has no bar.
        assert!(s.0.contains(&"bar 442 25".to_string()));
        assert!(!s.0.iter().any(|l| l.starts_with("bar 470")));
        let mut s = Record::default();
        assert!(volume(&mut s, 0, [0x0290_0000, 0, 0, 0, 0, 0, 0, 0, 0]).is_ok());
        let mut s = Record::default();
        options_checklist(&mut s, 1, 30, &[1, 0]).unwrap();
        assert_eq!(s.0[0], "Title \"<190> 2\\0\" 0x190 0x14");
        assert!(s.0.contains(&"sprite 0x9e 0x190 0x82".to_string()));
        assert!(s.0.contains(&"sprite 0x9f 0x190 0x9d".to_string()));
    }
}
