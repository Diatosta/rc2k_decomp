//! The load-game screen's preview of the highlighted saved game (empty, or its details), and
//! the frame both start with.

use crate::screens::best_scores::{car_glyph, flag_glyph};
use crate::screens::screen::{Drawn, Screen};
use crate::strings::format::{Pad, decimal, fraction};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// The headings and the rows.
    Rows,
    /// The title line.
    Title,
    /// The row numbers.
    RowNumber,
}

/// The preview keeps nothing in work variables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {}

const HEADINGS: [(u32, i32); 3] = [(0x4E5, 0x8F), (0x4E6, 0x1D0), (0x4E7, 0x271)];
const HEADINGS_Y: i32 = 0x17A;
const TITLE_Y: i32 = 0x161;
const LEFT_X: i32 = 0x8F;
/// The four rows' y.
const ROWS: [i32; 4] = [0x193, 0x1AC, 0x1C5, 0x1DE];
/// The four number columns' x.
const NUMBER_COLUMNS: [i32; 4] = [0x1D0, 0x215, 0x271, 0x2B6];
const NAME_X: i32 = 0xD6;
const FLAG_X: i32 = 0xAF;
const CAR_X: i32 = 0x18B;
/// Where "nothing" is written in place of the two sprites.
const NO_FLAG_X: i32 = 0xB8;
const NO_CAR_X: i32 = 0x1A1;
/// The widest the title line may be, from its start to past the last column of numbers.
pub const TITLE_WIDEST: i32 = 0x2E6 - LEFT_X;
/// "-": where there is no value.
const NOTHING: u32 = 0x57A;
/// "n/d": where there is no name.
const NO_ENTRY: u32 = 0x578;

/// The headings and the row numbers, which both panels start with.
fn frame<S: Screen<Font = Font, Work = Work>>(s: &mut S) -> Result<(), S::Error> {
    for (id, x) in HEADINGS {
        s.string(Font::Rows, id, x, HEADINGS_Y)?;
    }
    for (n, y) in ROWS.into_iter().enumerate() {
        s.line(
            Font::RowNumber,
            &decimal(n as u32 + 1, Pad::None),
            LEFT_X,
            y,
        )?;
    }
    Ok(())
}

/// The panel for a slot with no saved game: "n/d" as the title and every row's name, "-" in
/// the six other places of every row. Returns the last text's `too_wide`.
pub fn empty<S: Screen<Font = Font, Work = Work>>(s: &mut S) -> Result<bool, S::Error> {
    frame(s)?;
    let mut last = s.string(Font::Title, NO_ENTRY, LEFT_X, TITLE_Y)?;
    for y in ROWS {
        s.string(Font::Rows, NO_ENTRY, NAME_X, y)?;
        for x in [NO_FLAG_X, NO_CAR_X].into_iter().chain(NUMBER_COLUMNS) {
            last = s.string(Font::Rows, NOTHING, x, y)?;
        }
    }
    Ok(last.too_wide)
}

/// A saved car as the preview shows it.
#[derive(Clone, Copy, Debug)]
pub struct Car<T> {
    pub name: T,
    pub nation: u32,
    pub car: u32,
    /// The four numbers shown in a row.
    pub numbers: [u32; 4],
    /// Whether the last two are shown (two of the car's fields not 0); "-" in their place if not.
    pub shown: [bool; 2],
}

/// The title line's parts.
#[derive(Clone, Copy, Debug)]
pub struct Title {
    /// The saved event mode is 0x13 (string 0x1DA, else 0x1D9).
    pub a8_mode: bool,
    /// The saved section's title string.
    pub section: u32,
    /// The saved stage's number (its record's stage field): "n/6" after the title unless 0.
    pub stage: u32,
}

/// A number as the rows show it: "-" for a negative one.
fn number<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    value: u32,
    x: i32,
    y: i32,
) -> Result<Drawn, S::Error> {
    let text = if (value as i32) < 0 {
        vec![b'-']
    } else {
        decimal(value, Pad::None)
    };
    s.line(Font::Rows, &text, x, y)
}

/// The panel of a saved game of `players` players: the title line and a row per car; rows past
/// the players show "n/d" and "-". The first row draws its sprites after its numbers, the
/// others after the name. Returns the last text's `too_wide`.
pub fn details<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    title: Title,
    players: i32,
    cars: &[Car<S::Text>; 4],
) -> Result<bool, S::Error> {
    frame(s)?;
    let mut line = s.string_bytes(if title.a8_mode { 0x1DA } else { 0x1D9 });
    line.extend_from_slice(b" - ");
    line.extend(s.string_bytes(title.section));
    line.push(b' ');
    if title.stage != 0 {
        line.extend(fraction(title.stage, 6));
    }
    s.line(Font::Title, &line, LEFT_X, TITLE_Y)?;
    let mut last = Drawn::default();
    for (row, (y, car)) in ROWS.into_iter().zip(cars).enumerate() {
        let sprites = |s: &mut S| -> Result<(), S::Error> {
            s.sprite(flag_glyph(car.nation), FLAG_X, y)?;
            s.sprite(car_glyph(car.car), CAR_X, y)
        };
        let numbers = |s: &mut S| -> Result<Drawn, S::Error> {
            number(s, car.numbers[0], NUMBER_COLUMNS[0], y)?;
            number(s, car.numbers[1], NUMBER_COLUMNS[1], y)?;
            let mut out = Drawn::default();
            for n in 0..2 {
                let x = NUMBER_COLUMNS[2 + n];
                out = if car.shown[n] {
                    number(s, car.numbers[2 + n], x, y)?
                } else {
                    s.string(Font::Rows, NOTHING, x, y)?
                };
            }
            Ok(out)
        };
        if row == 0 {
            s.text(Font::Rows, car.name, NAME_X, y)?;
            last = numbers(s)?;
            sprites(s)?;
        } else {
            if players > row as i32 {
                s.text(Font::Rows, car.name, NAME_X, y)?;
                sprites(s)?;
            } else {
                s.string(Font::Rows, NO_ENTRY, NAME_X, y)?;
                s.string(Font::Rows, NOTHING, NO_FLAG_X, y)?;
                s.string(Font::Rows, NOTHING, NO_CAR_X, y)?;
            }
            last = numbers(s)?;
        }
    }
    Ok(last.too_wide)
}

/// A player's row of a program's saved state (the load screen's Mods pages), as the panel shows
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedRow {
    /// The name, in the game's characters.
    pub name: Vec<u8>,
    /// The flag's nationality; none draws "-" in its place.
    pub nation: Option<u32>,
    /// The car's sprite number (`car_glyph`'s); none draws "-" in its place.
    pub car: Option<u32>,
    /// The places under the rally heading (class, overall) and the championship's (class,
    /// overall); 0 draws "-".
    pub places: [u32; 4],
}

/// The panel of a program's saved state: the frame, the title line `title` (made to fit, in the
/// game's characters), then a row for each player as `details` draws a saved car's (flag, name,
/// car, the four places, "-" where there is none); the rows past the players are an empty slot's
/// ("n/d" and "-"). Returns the last text's `too_wide`.
pub fn saved_state<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    title: &[u8],
    players: &[SavedRow],
) -> Result<bool, S::Error> {
    frame(s)?;
    s.line(Font::Title, title, LEFT_X, TITLE_Y)?;
    let mut last = Drawn::default();
    for (row, y) in ROWS.into_iter().enumerate() {
        let Some(player) = players.get(row) else {
            s.string(Font::Rows, NO_ENTRY, NAME_X, y)?;
            for x in [NO_FLAG_X, NO_CAR_X].into_iter().chain(NUMBER_COLUMNS) {
                last = s.string(Font::Rows, NOTHING, x, y)?;
            }
            continue;
        };
        match player.nation {
            Some(nation) => s.sprite(flag_glyph(nation), FLAG_X, y)?,
            None => {
                s.string(Font::Rows, NOTHING, NO_FLAG_X, y)?;
            }
        }
        s.line(Font::Rows, &player.name, NAME_X, y)?;
        match player.car {
            Some(car) => s.sprite(car_glyph(car), CAR_X, y)?,
            None => {
                s.string(Font::Rows, NOTHING, NO_CAR_X, y)?;
            }
        }
        for (place, x) in player.places.into_iter().zip(NUMBER_COLUMNS) {
            last = if place == 0 {
                s.string(Font::Rows, NOTHING, x, y)?
            } else {
                s.line(Font::Rows, &decimal(place, Pad::None), x, y)?
            };
        }
    }
    Ok(last.too_wide)
}

/// A text cut to fit: the whole of `text` when `fits` says it fits, else as much of its start as
/// fits with "..." after it (at least its first character). `fits` measures in the screen's
/// font; it says why it cannot when it cannot.
pub fn fitted<E>(
    text: &[u8],
    mut fits: impl FnMut(&[u8]) -> Result<bool, E>,
) -> Result<Vec<u8>, E> {
    if text.is_empty() || fits(text)? {
        return Ok(text.to_vec());
    }
    let mut keep = text.len();
    loop {
        keep -= 1;
        while keep > 1 && text[keep - 1] == b' ' {
            keep -= 1;
        }
        let mut cut = text[..keep].to_vec();
        cut.extend_from_slice(b"...");
        if keep <= 1 || fits(&cut)? {
            return Ok(cut);
        }
    }
}

/// What the load page's preview shows for the highlighted item: above 10 no slot (the empty
/// panel; none remembered), else slot page x 10 + item - 1, read when it is not the
/// one remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preview {
    NoSlot,
    Slot { slot: u32, read: bool },
}

pub fn preview(item: u32, page: u32, shown: Option<u32>) -> Preview {
    if (item as i32) > 10 {
        return Preview::NoSlot;
    }
    let slot = page.wrapping_mul(10).wrapping_add(item).wrapping_sub(1);
    Preview::Slot {
        slot,
        read: shown != Some(slot),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Invalid;
    use crate::screens::screen::{Bar, Buffer};

    #[derive(Default)]
    struct Record(Vec<String>, Vec<u8>);

    impl Screen for Record {
        type Font = Font;
        type Text = u32;
        type Work = Work;
        type Error = Invalid;
        fn text(&mut self, f: Font, t: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("{f:?} n{t} {x:#x} {y:#x}"));
            Ok(Drawn { ..Drawn::default() })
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
            Ok(Drawn { ..Drawn::default() })
        }
        fn draw_time(&mut self, _: Font, _: Buffer, _: i32, _: i32) -> Result<(), Invalid> {
            unreachable!()
        }
        fn draw_clock(&mut self, _: Font, _: Buffer, _: i32, _: i32) -> Result<(), Invalid> {
            unreachable!()
        }
        fn string(&mut self, f: Font, id: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("{f:?} s{id:x} {x:#x} {y:#x}"));
            Ok(Drawn {
                too_wide: id == NOTHING,
                ..Drawn::default()
            })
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
        fn keep(&mut self, _: Work, _: u32) {
            unreachable!()
        }
        fn bar(&mut self, _: Bar) -> Result<(), Invalid> {
            unreachable!()
        }
        fn fatal(&mut self, _: u32, m: &'static str) -> Invalid {
            Invalid(m)
        }
    }

    #[test]
    fn a_saved_state_shows_its_players_and_empty_rows_past_them() {
        let mut s = Record::default();
        let players = [
            SavedRow {
                name: b"Ana".to_vec(),
                nation: Some(4),
                car: Some(0x18),
                places: [2, 0, 1, 7],
            },
            SavedRow {
                name: b"Rui".to_vec(),
                nation: None,
                car: None,
                places: [0; 4],
            },
        ];
        assert!(saved_state(&mut s, b"Moor Rally 2/3", &players).unwrap());
        assert_eq!(s.0[7], "Title \"Moor Rally 2/3\\0\" 0x8f 0x161");
        for drawn in [
            "sprite 0x20 0xaf 0x193",
            "Rows \"Ana\\0\" 0xd6 0x193",
            "sprite 0x5d 0x18b 0x193",
            "Rows \"2\\0\" 0x1d0 0x193",
            "Rows s57a 0x215 0x193",
            "Rows \"7\\0\" 0x2b6 0x193",
            "Rows s57a 0xb8 0x1ac",
            "Rows s57a 0x1a1 0x1ac",
            "Rows s57a 0x2b6 0x1ac",
            "Rows s578 0xd6 0x1c5",
            "Rows s57a 0x2b6 0x1de",
        ] {
            assert!(s.0.contains(&drawn.to_string()), "{drawn}: {:?}", s.0);
        }
        // The frame, the title, then seven texts a row.
        assert_eq!(s.0.len(), 7 + 1 + 4 * 7);
    }

    #[test]
    fn a_text_too_wide_is_cut_with_dots() {
        let narrow = |most: usize| move |t: &[u8]| Ok::<_, ()>(t.len() <= most);
        assert_eq!(fitted(b"Moor Rally", narrow(20)).unwrap(), b"Moor Rally");
        assert_eq!(fitted(b"Moor Rally", narrow(8)).unwrap(), b"Moor...");
        // A space before the cut is no letter worth keeping.
        assert_eq!(fitted(b"Moor Rally", narrow(7)).unwrap(), b"Moor...");
        assert_eq!(fitted(b"Moor Rally", narrow(0)).unwrap(), b"M...");
    }

    #[test]
    fn panels() {
        let mut s = Record::default();
        assert!(empty(&mut s).unwrap());
        assert_eq!(s.0.len(), 3 + 4 + 1 + 4 * 7);
        assert_eq!(s.0[3], "RowNumber \"1\\0\" 0x8f 0x193");
        let car = |n: u32| Car {
            name: n,
            nation: n,
            car: 0x18,
            numbers: [1, u32::MAX, 3, 4],
            shown: [true, n != 1],
        };
        let cars = [car(0), car(1), car(2), car(3)];
        let mut s = Record::default();
        let title = Title {
            a8_mode: true,
            section: 0x300,
            stage: 2,
        };
        assert!(!details(&mut s, title, 2, &cars).unwrap());
        assert_eq!(s.0[7], "Title \"<1da> - <300> 2/6\\0\" 0x8f 0x161");
        assert!(s.0.contains(&"sprite 0x1c 0xaf 0x193".to_string()));
        assert!(s.0.contains(&"sprite 0x5d 0x18b 0x193".to_string()));
        assert!(s.0.contains(&"sprite 0x1d 0xaf 0x1ac".to_string()));
        assert!(s.0.contains(&"Rows \"-\\0\" 0x215 0x1ac".to_string()));
        assert!(s.0.contains(&"Rows s57a 0x2b6 0x1ac".to_string()));
        assert!(s.0.contains(&"Rows s578 0xd6 0x1c5".to_string()));
    }
}
