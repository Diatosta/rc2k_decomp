//! The best scores, class times, stage times and record pages: ten ranked rows of a name, a
//! figure, the rank, the nationality's flag sprite and the car's.

use crate::screens::screen::Screen;
use crate::strings::format::{Pad, decimal, time};

/// The fonts (the highlight ones for the player's own rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Name,
    Rank,
    Time,
    MarkedName,
    MarkedRank,
    MarkedTime,
    /// The page's heading and stage line.
    Heading,
    /// The fastest line's string.
    Fastest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// The row's sprites' y.
    RowY,
    /// The last car's sprite.
    CarGlyph,
}

/// A row: name, figure (a score, or a time in hundredths), nationality, car, own-row flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row<T> {
    pub name: T,
    pub figure: u32,
    pub nation: u32,
    pub car: u32,
    pub marked: bool,
}

/// Row `n` of a list (from 0), and whether the list ends at row `n` (row 0 is never asked).
pub struct Rows<'a, T> {
    pub row: &'a dyn Fn(u32) -> Row<T>,
    pub ends_at: &'a dyn Fn(u32) -> bool,
}

/// What a list keeps of each row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    Nothing,
    /// The row's y.
    Y,
    /// The sprites' y, 4 below the row, and the car's sprite.
    Below4,
}

pub(crate) fn flag_glyph(nation: u32) -> u32 {
    0x1C_u32.wrapping_add(nation)
}

/// A row names a car by a number from here on when the car's picture is a glyph a mod added: the number
/// less this is the glyph.
pub const OWN_GLYPH_BASE: u32 = 0x1000;

/// A car's sprite (cars 0x18 and 0x19 swapped).
pub(crate) fn car_glyph(car: u32) -> u32 {
    if car >= OWN_GLYPH_BASE {
        return car - OWN_GLYPH_BASE;
    }
    let car = if (0x18..=0x19).contains(&car) {
        car ^ 1
    } else {
        car
    };
    car.wrapping_add(0x44)
}

fn fonts(marked: bool) -> (Font, Font, Font) {
    if marked {
        (Font::MarkedName, Font::MarkedTime, Font::MarkedRank)
    } else {
        (Font::Name, Font::Time, Font::Rank)
    }
}

/// A row of a section's best times (read from a 0x9C-byte entry): name, time, nationality,
/// car and player flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionRow<T> {
    pub name: T,
    pub time: u32,
    pub nation: u32,
    pub car: u32,
    pub player: bool,
}

/// A section's best times: ten rows 0x19 apart from y 0xF0, each with a flag and a car sprite.
/// The second, wrong sprite over each car is gone: "The section best times drew a second, wrong
/// sprite" in `wiki/playing/Fixed-bugs.md`.
pub fn section_best_times<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: &[SectionRow<S::Text>; 10],
    show_hours: bool,
) -> Result<(), S::Error> {
    let mut y = 0xF0;
    for (n, r) in (1u32..).zip(rows) {
        let (font, place_font) = if r.player {
            (Font::MarkedName, Font::MarkedRank)
        } else {
            (Font::Name, Font::Rank)
        };
        y = s.text(font, r.name, 0xF0, y)?.y;
        y = s.line(font, &time(r.time, show_hours), 0x1E0, y)?.y;
        let place = s.line(place_font, &decimal(n, Pad::None), 0xC8, y)?;
        y = place.y;
        s.sprite(flag_glyph(r.nation), 0xD2, y)?;
        let car = car_glyph(r.car);
        s.sprite(car, 0x276, y)?;
        y = y.wrapping_add(0x19);
    }
    Ok(())
}

/// A score list: from rank 1 until ten rows or the list's end, rows 0x19 apart. With `keeps_y`
/// the sprites' y is kept.
pub fn scores<S, T>(
    s: &mut S,
    rows: &Rows<T>,
    keeps_y: bool,
    sprite_dy: i32,
) -> Result<(), S::Error>
where
    S: Screen<Font = Font, Text = T, Work = Work>,
    T: Copy,
{
    let mut y = 0xF0;
    for rank in 1..=10u32 {
        let n = rank - 1;
        if n > 0 && (rows.ends_at)(n) {
            break;
        }
        let row = (rows.row)(n);
        let (name_font, _, rank_font) = fonts(row.marked);
        y = s.text(name_font, row.name, 0xF0, y)?.y;
        y = s
            .line(name_font, &decimal(row.figure, Pad::None), 0x21C, y)?
            .y;
        let out = s.line(rank_font, &decimal(rank, Pad::None), 0xC8, y)?;
        y = out.y;
        let sy = y.wrapping_add(sprite_dy);
        if keeps_y {
            s.keep(Work::RowY, sy as u32);
        }
        s.sprite(flag_glyph(row.nation), 0xD2, sy)?;
        s.sprite(car_glyph(row.car), 0x1CC, sy)?;
        y = y.wrapping_add(0x19);
    }
    Ok(())
}

/// A times list: as `scores`, with a time in fixed columns. True when all ten rows were drawn
/// and the list does not end right after them.
pub fn time_rows<S, T>(
    s: &mut S,
    rows: &Rows<T>,
    keep: Keep,
    show_hours: bool,
) -> Result<bool, S::Error>
where
    S: Screen<Font = Font, Text = T, Work = Work>,
    T: Copy,
{
    let mut y = 0xF0;
    for rank in 1..=10u32 {
        let n = rank - 1;
        if n > 0 && (rows.ends_at)(n) {
            return Ok(false);
        }
        let row = (rows.row)(n);
        let (name_font, time_font, rank_font) = fonts(row.marked);
        y = s.text(name_font, row.name, 0xF0, y)?.y;
        s.time_line(time_font, &time(row.figure, show_hours), 0x276, y)?;
        let out = s.line(rank_font, &decimal(rank, Pad::None), 0xC8, y)?;
        y = out.y;
        let sy = if keep == Keep::Below4 {
            y.wrapping_add(4)
        } else {
            y
        };
        if keep != Keep::Nothing {
            s.keep(Work::RowY, sy as u32);
        }
        s.sprite(flag_glyph(row.nation), 0xD2, sy)?;
        let glyph = car_glyph(row.car);
        s.sprite(glyph, 0x1CC, sy)?;
        if keep == Keep::Below4 {
            s.keep(Work::CarGlyph, glyph);
        }
        y = y.wrapping_add(0x19);
    }
    // The entry after the tenth is checked first: a list ending there counts as ended early.
    Ok(!(rows.ends_at)(10))
}

/// Where a page's heading ends (its font ends a text at the x it is given), and the y of its
/// first and second lines.
const HEADING_X: i32 = 0x2EB;
const HEADING_Y: i32 = 0x77;
const HEADING_SECOND_Y: i32 = 0x91;

/// A page's heading string `id`, then the stage line when `line` gives one.
pub fn heading<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    id: u32,
    line: Option<&dyn Fn() -> Result<Vec<u8>, S::Error>>,
) -> Result<(), S::Error> {
    s.string(Font::Heading, id, HEADING_X, HEADING_Y)?;
    if let Some(line) = line {
        s.line(Font::Heading, &line()?, HEADING_X, HEADING_SECOND_Y)?;
    }
    Ok(())
}

/// A program's own heading (the game's bytes, no NUL) where `heading` draws the page's string and
/// its stage line: `first`, then `second` when there is one.
pub fn own_heading<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    first: &[u8],
    second: Option<&[u8]>,
) -> Result<(), S::Error> {
    s.line(Font::Heading, first, HEADING_X, HEADING_Y)?;
    if let Some(second) = second {
        s.line(Font::Heading, second, HEADING_X, HEADING_SECOND_Y)?;
    }
    Ok(())
}

/// The most pixels a program's driver's name takes in a times or score list: its column, up to
/// the car's picture.
pub const NAME_ROOM: i32 = 0x1CC - 0xF0 - 4;

/// The rows of a program's best times (its texts already in the player's language), as a times
/// list draws them: `fit(text, font, room)` gives a text's bytes cut to `room` pixels in `font`,
/// `row_of(row, name)` the row's name to draw and its car's sprite number (the game's look-ups).
/// A time is shown in hundredths of a second.
pub fn program_times<T, E>(
    table: &rc2k_program::screen::BestTimesTable,
    fit: &mut dyn FnMut(&str, Font, i32) -> Vec<u8>,
    row_of: &mut dyn FnMut(usize, Vec<u8>) -> Result<(T, u32), E>,
) -> Result<Vec<Row<T>>, E> {
    let mut rows = Vec::new();
    for (at, row) in table.rows.iter().enumerate() {
        let (name_font, _, _) = fonts(row.marked);
        let (name, car) = row_of(at, fit(&row.name, name_font, NAME_ROOM))?;
        rows.push(Row {
            name,
            figure: row.time_ms / 10,
            nation: u32::from(row.nation),
            car,
            marked: row.marked,
        });
    }
    Ok(rows)
}

/// A program's best times page: its own heading lines, then its rows as a times list draws the
/// game's (keeping nothing, as the time trial's best times).
pub fn program_times_page<S, T>(
    s: &mut S,
    first: &[u8],
    second: Option<&[u8]>,
    rows: &[Row<T>],
    show_hours: bool,
) -> Result<(), S::Error>
where
    S: Screen<Font = Font, Text = T, Work = Work>,
    T: Copy,
{
    own_heading(s, first, second)?;
    let row = |n: u32| rows[n as usize];
    let ends_at = |n: u32| n as usize >= rows.len();
    time_rows(
        s,
        &Rows {
            row: &row,
            ends_at: &ends_at,
        },
        Keep::Nothing,
        show_hours,
    )?;
    Ok(())
}

/// The rows of a program's best scores (its texts already in the player's language), as a score
/// list draws them: `fit(text, font, room)` gives a text's bytes cut to `room` pixels in `font`,
/// `row_of(row, name)` the row's name to draw and its car's sprite number (the game's look-ups).
pub fn program_scores<T, E>(
    table: &rc2k_program::screen::BestScoresTable,
    fit: &mut dyn FnMut(&str, Font, i32) -> Vec<u8>,
    row_of: &mut dyn FnMut(usize, Vec<u8>) -> Result<(T, u32), E>,
) -> Result<Vec<Row<T>>, E> {
    let mut rows = Vec::new();
    for (at, row) in table.rows.iter().enumerate() {
        let (name_font, _, _) = fonts(row.marked);
        let (name, car) = row_of(at, fit(&row.name, name_font, NAME_ROOM))?;
        rows.push(Row {
            name,
            figure: row.score,
            nation: u32::from(row.nation),
            car,
            marked: row.marked,
        });
    }
    Ok(rows)
}

/// A program's best scores page: its own heading lines, then its rows as a score list draws the
/// game's (keeping nothing).
pub fn program_scores_page<S, T>(
    s: &mut S,
    first: &[u8],
    second: Option<&[u8]>,
    rows: &[Row<T>],
) -> Result<(), S::Error>
where
    S: Screen<Font = Font, Text = T, Work = Work>,
    T: Copy,
{
    own_heading(s, first, second)?;
    let row = |n: u32| rows[n as usize];
    let ends_at = |n: u32| n as usize >= rows.len();
    scores(
        s,
        &Rows {
            row: &row,
            ends_at: &ends_at,
        },
        false,
        0,
    )
}

/// The heading string of the event and overall best scores: the section's in event mode 0x13,
/// else string 0x35E + the group (event) or 0x362 (overall).
pub fn scores_heading(section_string: Option<u32>, event_group: Option<u32>) -> u32 {
    match (section_string, event_group) {
        (Some(id), _) => id,
        (None, Some(group)) => 0x35E + group,
        (None, None) => 0x362,
    }
}

/// The record's fastest line: string 0x1A2, the flag, the name, the car and the speed.
pub fn fastest<S, T>(
    s: &mut S,
    nation: u32,
    name: T,
    car: u32,
    speed: &[u8],
) -> Result<(), S::Error>
where
    S: Screen<Font = Font, Text = T, Work = Work>,
    T: Copy,
{
    s.string(Font::Fastest, 0x1A2, 0x142, 0x1FB)?;
    s.sprite(flag_glyph(nation), 0x14F, 0x1FB)?;
    s.text(Font::Name, name, 0x172, 0x1FB)?;
    s.sprite(car_glyph(car), 0x225, 0x1FB)?;
    s.line(Font::Name, speed, 0x262, 0x1FB)?;
    Ok(())
}

/// The replays' range caption: n-m, n the page x 20, m n + 19; the Auto page's is
/// `auto_caption` (the word in the game's language).
pub fn range_caption(page: u32, auto_caption: &[u8]) -> Vec<u8> {
    if page == crate::saves::auto_slots::REPLAY_PAGE {
        return auto_caption.to_vec();
    }
    let n = page.wrapping_mul(0x14);
    let mut text = decimal(n, Pad::None);
    text.push(b'-');
    text.extend(decimal(n.wrapping_add(0x13), Pad::None));
    text
}

/// The caption of a list on the replays' screen: the page and the pages, `2/3`.
pub fn list_caption(page: u32, pages: u32) -> Vec<u8> {
    let mut text = decimal(page.wrapping_add(1), Pad::None);
    text.push(b'/');
    text.extend(decimal(pages.max(1), Pad::None));
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Invalid;
    use crate::screens::screen::{Buffer, Drawn};

    #[derive(Default)]
    struct Record(Vec<String>, String);

    impl Screen for Record {
        type Font = Font;
        type Text = u32;
        type Work = Work;
        type Error = Invalid;
        fn text(&mut self, f: Font, t: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("text {f:?} {t} {x} {y}"));
            Ok(Drawn {
                y: y + 1,
                too_wide: false,
            })
        }
        fn store(&mut self, _: Buffer, b: &[u8]) -> Result<(), Invalid> {
            self.1 = String::from_utf8_lossy(&b[..b.len() - 1]).into_owned();
            Ok(())
        }
        fn draw(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("line {f:?} {} {x} {y}", self.1));
            Ok(Drawn { y, too_wide: false })
        }
        fn draw_clock(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!("clock {f:?} {x:#x} {y:#x}"));
            Ok(())
        }
        fn draw_time(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!("time {f:?} {} {x} {y}", self.1));
            Ok(())
        }
        fn string(&mut self, f: Font, id: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("string {f:?} {id:#x} {x} {y}"));
            Ok(Drawn { y, too_wide: false })
        }
        fn string_bytes(&mut self, id: u32) -> Vec<u8> {
            format!("s{id:x}").into_bytes()
        }
        fn strings(&mut self, first: u32, _: u32) -> Result<Vec<u8>, Invalid> {
            Ok(format!("t{first:x}\0").into_bytes())
        }
        fn sprite(&mut self, g: u32, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!("sprite {g:#x} {x} {y}"));
            Ok(())
        }
        fn bar(&mut self, b: crate::screens::screen::Bar) -> Result<(), Invalid> {
            self.0.push(format!("bar {b:?}"));
            Ok(())
        }
        fn fatal(&mut self, _: u32, message: &'static str) -> Invalid {
            Invalid(message)
        }
        fn keep(&mut self, w: Work, v: u32) {
            self.0.push(format!("keep {w:?} {v}"));
        }
    }

    #[test]
    fn lists() {
        let row = |n: u32| Row {
            name: n,
            figure: 100 + n,
            nation: 2,
            car: 0x18,
            marked: n == 1,
        };
        let mut s = Record::default();
        scores(
            &mut s,
            &Rows {
                row: &row,
                ends_at: &|n| n == 2,
            },
            true,
            0,
        )
        .unwrap();
        assert_eq!(s.0[0], "text Name 0 240 240");
        assert_eq!(s.0[1], "line Name 100 540 241");
        assert_eq!(s.0[4], "sprite 0x1e 210 241");
        assert_eq!(s.0[5], "sprite 0x5d 460 241");
        assert_eq!(s.0[6], "text MarkedName 1 240 266");
        assert_eq!(s.0.len(), 12);
        let mut s = Record::default();
        assert!(
            time_rows(
                &mut s,
                &Rows {
                    row: &row,
                    ends_at: &|_| false
                },
                Keep::Below4,
                false
            )
            .unwrap()
        );
        assert_eq!(
            s.0[1],
            "time Time 0\"01.00 630 241"
                .replace("0\"01.00", &String::from_utf8_lossy(&time(100, false)))
        );
        assert_eq!(range_caption(2, b"Auto"), b"40-59");
        assert_eq!(range_caption(5, b"Auto"), b"Auto");
        assert_eq!(list_caption(1, 3), b"2/3");
    }

    #[test]
    fn a_program_times_page_has_its_own_lines_and_only_its_rows() {
        use rc2k_program::screen::{BestTimeRow, BestTimesTable};
        let mut mine = BestTimeRow::new("Me", 3, "game:2", 61_239);
        mine.marked = true;
        let table = BestTimesTable::new(
            "Best",
            "Cup",
            vec![BestTimeRow::new("Ann", 2, "game:4", 60_000), mine],
        );
        let mut fonts_asked = Vec::new();
        let rows = program_times(
            &table,
            &mut |t, f, room| {
                fonts_asked.push((f, room));
                t.as_bytes().to_vec()
            },
            &mut |at, name| Ok::<_, Invalid>((name.len() as u32, 40 + at as u32)),
        )
        .unwrap();
        assert_eq!(
            fonts_asked,
            [(Font::Name, NAME_ROOM), (Font::MarkedName, NAME_ROOM)]
        );
        assert_eq!(
            (rows[1].figure, rows[1].car, rows[1].marked),
            (6_123, 41, true)
        );
        let mut s = Record::default();
        program_times_page(&mut s, b"Cup", None, &rows, false).unwrap();
        assert_eq!(s.0[0], "line Heading Cup 747 119");
        assert_eq!(s.0[1], "text Name 3 240 240");
        assert_eq!(s.0.iter().filter(|l| l.starts_with("text ")).count(), 2);
        assert!(!s.0.iter().any(|l| l.starts_with("keep")));
    }

    #[test]
    fn a_program_scores_page_has_its_own_lines_and_only_its_rows() {
        use rc2k_program::screen::{BestScoreRow, BestScoresTable};
        let mut mine = BestScoreRow::new("Me", 3, "game:2", 120);
        mine.marked = true;
        let mut table = BestScoresTable::new(
            "Best",
            "Cup",
            vec![BestScoreRow::new("Ann", 2, "game:4", 9_999_999), mine],
        );
        table.subheading = "Class A".into();
        let mut fonts_asked = Vec::new();
        let rows = program_scores(
            &table,
            &mut |t, f, room| {
                fonts_asked.push((f, room));
                t.as_bytes().to_vec()
            },
            &mut |at, name| Ok::<_, Invalid>((name.len() as u32, 40 + at as u32)),
        )
        .unwrap();
        assert_eq!(
            fonts_asked,
            [(Font::Name, NAME_ROOM), (Font::MarkedName, NAME_ROOM)]
        );
        assert_eq!(
            (rows[0].figure, rows[1].figure, rows[1].car, rows[1].marked),
            (9_999_999, 120, 41, true)
        );
        let mut s = Record::default();
        program_scores_page(&mut s, b"Cup", Some(b"Class A"), &rows).unwrap();
        assert_eq!(s.0[0], "line Heading Cup 747 119");
        assert_eq!(s.0[1], "line Heading Class A 747 145");
        assert_eq!(s.0[2], "text Name 3 240 240");
        assert_eq!(s.0[3], "line Name 9999999 540 241");
        assert_eq!(s.0[7], "text MarkedName 2 240 266");
        assert_eq!(s.0.iter().filter(|l| l.starts_with("text ")).count(), 2);
        assert!(!s.0.iter().any(|l| l.starts_with("keep")));
        // The same rows as the game's score list draws them, but for the heading.
        let row = |n: u32| rows[n as usize];
        let ends_at = |n: u32| n as usize >= rows.len();
        let mut game = Record::default();
        scores(
            &mut game,
            &Rows {
                row: &row,
                ends_at: &ends_at,
            },
            false,
            0,
        )
        .unwrap();
        assert_eq!(s.0[2..], game.0[..]);
    }
}
