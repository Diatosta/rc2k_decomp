//! The players' stage results pages, with and without the points column, drawn by one loop over
//! the rows each; their differences are the `Layout`. One row per player (up to four). The game's
//! players and a program's table (`of_program`) both become the page's `Page` and rows.

use crate::menu::event::{NO_TIME, is_no_time};
use crate::screens::best_scores::{car_glyph, flag_glyph};
use crate::screens::screen::{Buffer, Screen};
use crate::strings::format::{Pad, decimal, time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Rows,
    /// Speeds and times.
    Small,
    /// The stage.
    Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {}

/// What differs between the two pages.
pub struct Layout {
    /// Added to every column's x but the stage's and the "no time" string's.
    pub dx: i32,
    /// The first row's "no time" test: signed `>= NO_TIME` or `== NO_TIME`.
    pub first_time_signed: bool,
    /// The head string 0x21A at 0x2BB and the points column.
    pub points: bool,
}

pub const WITH_POINTS: Layout = Layout {
    dx: 0,
    first_time_signed: true,
    points: true,
};

pub const WITHOUT_POINTS: Layout = Layout {
    dx: 0x1E,
    first_time_signed: false,
    points: false,
};

/// How many rows a page shows for `players` players: one each, one to four.
pub fn rows(players: u32) -> usize {
    players.clamp(1, 4) as usize
}

/// A row's player.
#[derive(Clone, Debug)]
pub struct Row<T> {
    pub name: T,
    pub nation: u32,
    pub car: u32,
    /// Hundredths.
    pub time: u32,
    /// The top speed as formatted (no NUL); empty for none (a program's row only).
    pub speed: Vec<u8>,
    /// The points (the page with points only).
    pub points: u32,
}

/// The two lines over the rows.
#[derive(Clone, Debug)]
pub enum Heading {
    /// The game's: the section's title string (its first record's title field) and the stage
    /// line, with its NUL.
    Game { section: u32, stage: Vec<u8> },
    /// A program's own lines (the game's bytes, no NUL): the first where the section's title
    /// is, the second, if any, where the stage line is.
    Own {
        first: Vec<u8>,
        second: Option<Vec<u8>>,
    },
}

/// The page's other parts.
#[derive(Clone, Debug)]
pub struct Page {
    pub heading: Heading,
    /// The points column's head: the game's string 0x21A, or a program's own words (the game's
    /// bytes, no NUL). Drawn on the page with points only.
    pub points_head: Option<Vec<u8>>,
    /// The units' head: string 0x574 when true, else 0x573.
    pub units_set: bool,
    pub show_hours: bool,
}

/// Where the lines over the rows end (their font ends a text at the x it is given), and their y.
const HEADING_X: i32 = 0x2EB;
const HEADING_Y: i32 = 0x77;
const HEADING_SECOND_Y: i32 = 0x91;
/// Where the points column's head ends.
const POINTS_X: i32 = 0x2BB;
/// The heads' y.
const HEADS_Y: i32 = 0xE7;

/// The most pixels a program's heading line takes: as on the results table.
pub const HEADING_ROOM: i32 = crate::screens::results_pages::HEADING_ROOM;
/// The most pixels a program's driver's name takes: its column, up to the car's picture, on the
/// page without points (the narrower: its columns stand further right).
pub const NAME_ROOM: i32 = 0x141 - 0x9C - 4;
/// The most pixels a program's points head takes: from the screen's left margin of the column to
/// its end.
pub const POINTS_HEAD_ROOM: i32 = 0x60;

/// The page. Every sprite's palette is taken from where the previous drawing left off.
pub fn players_results<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    layout: &Layout,
    page: &Page,
    rows: &[Row<S::Text>],
) -> Result<(), S::Error> {
    let dx = layout.dx;
    let y = |row: usize| 0xFE + 0x17 * row as i32;
    let mut heads = vec![
        (0x218, 0x55 + dx),
        (0x219, 0x9C + dx),
        (0x21C, 0x176 + dx),
        (if page.units_set { 0x574 } else { 0x573 }, 0x25A + dx),
    ];
    let own_points_head = match (&page.points_head, layout.points) {
        (None, true) => {
            heads.push((0x21A, POINTS_X));
            None
        }
        (Some(words), true) => Some(words),
        (_, false) => None,
    };
    for (id, x) in heads {
        s.string(Font::Rows, id, x, HEADS_Y)?;
    }
    if let Some(words) = own_points_head {
        s.line(Font::Rows, words, POINTS_X, HEADS_Y)?;
    }
    match &page.heading {
        Heading::Game { section, stage } => {
            s.string(Font::Stage, *section, HEADING_X, HEADING_Y)?;
            s.store(Buffer::Line, stage)?;
            s.draw(Font::Stage, Buffer::Line, HEADING_X, HEADING_SECOND_Y)?;
        }
        Heading::Own { first, second } => {
            s.line(Font::Stage, first, HEADING_X, HEADING_Y)?;
            if let Some(second) = second {
                s.line(Font::Stage, second, HEADING_X, HEADING_SECOND_Y)?;
            }
        }
    }
    for (row, r) in rows.iter().enumerate() {
        s.text(Font::Rows, r.name, 0x9C + dx, y(row))?;
    }
    for (row, r) in rows.iter().enumerate() {
        // A program's row may give no top speed; the game's always has one.
        if is_no_time(r.time) || r.speed.is_empty() {
            continue;
        }
        s.spaced(Font::Small, &r.speed, 0x25A + dx, y(row))?;
    }
    for (row, r) in rows.iter().enumerate() {
        s.sprite(flag_glyph(r.nation), 0x7F + dx, y(row))?;
    }
    for (row, r) in rows.iter().enumerate() {
        let none = if row == 0 && layout.first_time_signed {
            r.time as i32 >= NO_TIME as i32
        } else {
            is_no_time(r.time)
        };
        if none {
            s.string(Font::Small, 0x4FA, 0x1B8, y(row))?;
        } else {
            s.time_line(
                Font::Small,
                &time(r.time, page.show_hours),
                0x1E4 + dx,
                y(row),
            )?;
        }
    }
    for (row, r) in rows.iter().enumerate() {
        s.sprite(car_glyph(r.car), 0x141 + dx, y(row))?;
    }
    let first = rows[0].time;
    for (row, r) in rows.iter().enumerate().skip(1) {
        if is_no_time(r.time) {
            continue;
        }
        let gap = r.time.wrapping_sub(first);
        s.string(Font::Rows, 0x579, 0x1DF + dx, y(row))?;
        s.time_line(Font::Small, &time(gap, page.show_hours), 0x257 + dx, y(row))?;
    }
    for row in 0..rows.len() {
        s.string(Font::Rows, 0x4FE + row as u32, 0x55 + dx, y(row))?;
    }
    if layout.points {
        for (row, r) in rows.iter().enumerate() {
            s.line(Font::Rows, &decimal(r.points, Pad::None), POINTS_X, y(row))?;
        }
    }
    Ok(())
}

/// A program's players' results (its texts already in the player's language) as the page draws
/// it: the layout (with the points column when the program gives its head), the page and its
/// rows. `fit(text, font, room)` gives a text's bytes cut to `room` pixels in `font`,
/// `row_of(row, name)` the row's name to draw and its car's sprite number, `speed_of(tenths)` a
/// top speed as the page shows it (the game's look-ups). A time is shown in hundredths of a
/// second; none is the game's "no time".
pub fn of_program<T, E>(
    table: &rc2k_program::screen::PlayersTable,
    units_set: bool,
    show_hours: bool,
    fit: &mut dyn FnMut(&str, Font, i32) -> Vec<u8>,
    row_of: &mut dyn FnMut(usize, Vec<u8>) -> Result<(T, u32), E>,
    speed_of: &mut dyn FnMut(u32) -> Result<Vec<u8>, E>,
) -> Result<(&'static Layout, Page, Vec<Row<T>>), E> {
    let layout = if table.points_heading.is_some() {
        &WITH_POINTS
    } else {
        &WITHOUT_POINTS
    };
    let page = Page {
        heading: Heading::Own {
            first: fit(&table.heading, Font::Stage, HEADING_ROOM),
            second: (!table.subheading.is_empty())
                .then(|| fit(&table.subheading, Font::Stage, HEADING_ROOM)),
        },
        points_head: table
            .points_heading
            .as_ref()
            .map(|head| fit(head, Font::Rows, POINTS_HEAD_ROOM)),
        units_set,
        show_hours,
    };
    let mut rows = Vec::new();
    for (at, row) in table.rows.iter().enumerate() {
        let (name, car) = row_of(at, fit(&row.name, Font::Rows, NAME_ROOM))?;
        rows.push(Row {
            name,
            nation: u32::from(row.nation),
            car,
            time: crate::screens::player_result::program_time(row.time_ms),
            speed: match row.top_speed_tenths_mph {
                Some(tenths) => speed_of(tenths)?,
                None => Vec::new(),
            },
            points: row.points,
        });
    }
    Ok((layout, page, rows))
}

/// A standings row's player.
#[derive(Clone, Copy, Debug)]
pub struct Standing<T> {
    pub name: T,
    pub nation: u32,
    pub car: u32,
    pub points: u32,
}

/// The players' standings: the heads, then per row the name, the nationality's and the car's
/// sprites, the place (strings 0x4FE ..) and the points; rows 0x17 apart from y 0xFE.
pub fn standings<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: &[Standing<S::Text>],
) -> Result<(), S::Error> {
    for (id, x) in [(0x218u32, 0xEA), (0x219, 0x132), (0x21B, 0x217)] {
        s.string(Font::Rows, id, x, 0xE7)?;
    }
    let y = |row: usize| 0xFE + 0x17 * row as i32;
    for (row, r) in rows.iter().enumerate() {
        s.text(Font::Rows, r.name, 0x132, y(row))?;
    }
    for (row, r) in rows.iter().enumerate() {
        s.sprite(flag_glyph(r.nation), 0x114, y(row))?;
    }
    for (row, r) in rows.iter().enumerate() {
        s.sprite(car_glyph(r.car), 0x1DA, y(row))?;
    }
    for row in 0..rows.len() {
        s.string(Font::Rows, 0x4FE + row as u32, 0xEA, y(row))?;
    }
    for (row, r) in rows.iter().enumerate() {
        s.line(Font::Rows, &decimal(r.points, Pad::None), 0x217, y(row))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Invalid;
    use crate::screens::screen::{Bar, Drawn};

    #[derive(Default)]
    struct Record(Vec<String>, Vec<u8>);

    impl Screen for Record {
        type Font = Font;
        type Text = u32;
        type Work = Work;
        type Error = Invalid;
        fn text(&mut self, f: Font, t: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("{f:?} n{t} {x:#x} {y:#x}"));
            Ok(Drawn::default())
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
        fn draw_time(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!(
                "time {f:?} {:?} {x:#x} {y:#x}",
                String::from_utf8_lossy(&self.1)
            ));
            Ok(())
        }
        fn draw_clock(&mut self, _: Font, _: Buffer, _: i32, _: i32) -> Result<(), Invalid> {
            unreachable!()
        }
        fn string(&mut self, f: Font, id: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("{f:?} s{id:x} {x:#x} {y:#x}"));
            Ok(Drawn { ..Drawn::default() })
        }
        fn string_bytes(&mut self, _: u32) -> Vec<u8> {
            unreachable!()
        }
        fn strings(&mut self, _: u32, _: u32) -> Result<Vec<u8>, Invalid> {
            unreachable!()
        }
        fn sprite(&mut self, g: u32, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!("sprite {g:#x} {x:#x} {y:#x}"));
            Ok(())
        }
        fn keep(&mut self, w: Work, v: u32) {
            self.0.push(format!("keep {w:?} {v}"));
        }
        fn bar(&mut self, _: Bar) -> Result<(), Invalid> {
            unreachable!()
        }
        fn fatal(&mut self, _: u32, m: &'static str) -> Invalid {
            Invalid(m)
        }
        fn spaced(&mut self, f: Font, b: &[u8], x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!(
                "spaced {f:?} {:?} {x:#x} {y:#x}",
                String::from_utf8_lossy(b)
            ));
            Ok(())
        }
    }

    #[test]
    fn pages() {
        assert_eq!((rows(2), rows(3), rows(4)), (2, 3, 4));
        let row = |n: u32, time: u32| Row {
            name: n,
            nation: n,
            car: n,
            time,
            speed: b"123".to_vec(),
            points: 10 - n,
        };
        let rows = [row(0, 1000), row(1, NO_TIME), row(2, 1500)];
        let page = Page {
            heading: Heading::Game {
                section: 0x300,
                stage: b"stage\0".to_vec(),
            },
            points_head: None,
            units_set: false,
            show_hours: false,
        };
        let mut s = Record::default();
        players_results(&mut s, &WITHOUT_POINTS, &page, &rows).unwrap();
        assert!(s.0.contains(&"sprite 0x1c 0x9d 0xfe".to_string()));
        assert!(s.0.contains(&"Small s4fa 0x1b8 0x115".to_string()));
        assert!(s.0.contains(&"sprite 0x46 0x15f 0x12c".to_string()));
        assert!(!s.0.contains(&"sprite 0x77 0x15f 0x12c".to_string()));
        assert!(!s.0.iter().any(|l| l.contains("0x2bb")));
        let mut s = Record::default();
        players_results(&mut s, &WITH_POINTS, &page, &rows).unwrap();
        assert!(
            s.0.contains(&"time Small \"00:15.00\\0\" 0x1e4 0x12c".to_string()),
            "{:?}",
            s.0
        );
        assert_eq!(s.0.last().unwrap(), "Rows \"8\\0\" 0x2bb 0x12c");
    }

    #[test]
    fn a_program_page_has_its_own_lines_points_head_and_no_speed_where_it_gives_none() {
        use rc2k_program::screen::{PlayersRow, PlayersTable};
        let mut first = PlayersRow::new("Ann", 2, "game:4");
        first.time_ms = Some(61_239);
        first.top_speed_tenths_mph = Some(1_234);
        first.points = 12;
        let mut second = PlayersRow::new("Bo", 3, "game:5");
        second.time_ms = Some(62_000);
        let third = PlayersRow::new("Cy", 4, "game:6");
        let mut table = PlayersTable::new("Results", "Cup", vec![first, second, third]);
        let fit = &mut |t: &str, _: Font, _: i32| t.as_bytes().to_vec();
        let row_of =
            &mut |at: usize, name: Vec<u8>| Ok::<_, Invalid>((name.len() as u32, at as u32 + 7));
        let speed_of = &mut |tenths: u32| Ok::<_, Invalid>(format!("{tenths}").into_bytes());
        let (layout, page, rows) = of_program(&table, false, false, fit, row_of, speed_of).unwrap();
        assert!(!layout.points);
        assert!(matches!(&page.heading, Heading::Own { first, second: None } if first == b"Cup"));
        assert_eq!((rows[0].time, rows[0].car, rows[0].points), (6_123, 7, 12));
        assert_eq!(rows[0].speed, b"1234");
        assert!(rows[1].speed.is_empty());
        assert!(is_no_time(rows[2].time));
        let mut s = Record::default();
        players_results(&mut s, layout, &page, &rows).unwrap();
        assert!(
            s.0.contains(&"Stage \"Cup\\0\" 0x2eb 0x77".to_string()),
            "{:?}",
            s.0
        );
        assert_eq!(s.0.iter().filter(|l| l.starts_with("spaced")).count(), 1);
        table.points_heading = Some("Pts".into());
        table.subheading = "Stage 1".into();
        let (layout, page, rows) = of_program(&table, false, false, fit, row_of, speed_of).unwrap();
        assert!(layout.points);
        let mut s = Record::default();
        players_results(&mut s, layout, &page, &rows).unwrap();
        assert!(
            s.0.contains(&"Rows \"Pts\\0\" 0x2bb 0xe7".to_string()),
            "{:?}",
            s.0
        );
        assert!(!s.0.iter().any(|l| l.contains("s21a")));
        assert!(s.0.contains(&"Stage \"Stage 1\\0\" 0x2eb 0x91".to_string()));
        assert_eq!(s.0.last().unwrap(), "Rows \"0\\0\" 0x2bb 0x12c");
    }

    /// The game's own pages draw exactly what they drew before a program's page shared their
    /// code (the calls recorded from the page as it was): their pixels are the same.
    #[test]
    fn the_games_pages_draw_as_before() {
        let row = |n: u32, time: u32| Row {
            name: n,
            nation: n,
            car: n,
            time,
            speed: b"123.4".to_vec(),
            points: 10 - n,
        };
        let rows = [row(0, 1000), row(1, 1500), row(2, NO_TIME), row(3, 2500)];
        let page = Page {
            heading: Heading::Game {
                section: 0x300,
                stage: b"stage\0".to_vec(),
            },
            points_head: None,
            units_set: true,
            show_hours: false,
        };
        let without: &[&str] = &[
            "Rows s218 0x73 0xe7",
            "Rows s219 0xba 0xe7",
            "Rows s21c 0x194 0xe7",
            "Rows s574 0x278 0xe7",
            "Stage s300 0x2eb 0x77",
            "Stage \"stage\\0\" 0x2eb 0x91",
            "Rows n0 0xba 0xfe",
            "Rows n1 0xba 0x115",
            "Rows n2 0xba 0x12c",
            "Rows n3 0xba 0x143",
            "spaced Small \"123.4\" 0x278 0xfe",
            "spaced Small \"123.4\" 0x278 0x115",
            "spaced Small \"123.4\" 0x278 0x143",
            "sprite 0x1c 0x9d 0xfe",
            "sprite 0x1d 0x9d 0x115",
            "sprite 0x1e 0x9d 0x12c",
            "sprite 0x1f 0x9d 0x143",
            "time Small \"00:10.00\\0\" 0x202 0xfe",
            "time Small \"00:15.00\\0\" 0x202 0x115",
            "Small s4fa 0x1b8 0x12c",
            "time Small \"00:25.00\\0\" 0x202 0x143",
            "sprite 0x44 0x15f 0xfe",
            "sprite 0x45 0x15f 0x115",
            "sprite 0x46 0x15f 0x12c",
            "sprite 0x47 0x15f 0x143",
            "Rows s579 0x1fd 0x115",
            "time Small \"00:05.00\\0\" 0x275 0x115",
            "Rows s579 0x1fd 0x143",
            "time Small \"00:15.00\\0\" 0x275 0x143",
            "Rows s4fe 0x73 0xfe",
            "Rows s4ff 0x73 0x115",
            "Rows s500 0x73 0x12c",
            "Rows s501 0x73 0x143",
        ];
        let with: &[&str] = &[
            "Rows s218 0x55 0xe7",
            "Rows s219 0x9c 0xe7",
            "Rows s21c 0x176 0xe7",
            "Rows s574 0x25a 0xe7",
            "Rows s21a 0x2bb 0xe7",
            "Stage s300 0x2eb 0x77",
            "Stage \"stage\\0\" 0x2eb 0x91",
            "Rows n0 0x9c 0xfe",
            "Rows n1 0x9c 0x115",
            "Rows n2 0x9c 0x12c",
            "Rows n3 0x9c 0x143",
            "spaced Small \"123.4\" 0x25a 0xfe",
            "spaced Small \"123.4\" 0x25a 0x115",
            "spaced Small \"123.4\" 0x25a 0x143",
            "sprite 0x1c 0x7f 0xfe",
            "sprite 0x1d 0x7f 0x115",
            "sprite 0x1e 0x7f 0x12c",
            "sprite 0x1f 0x7f 0x143",
            "time Small \"00:10.00\\0\" 0x1e4 0xfe",
            "time Small \"00:15.00\\0\" 0x1e4 0x115",
            "Small s4fa 0x1b8 0x12c",
            "time Small \"00:25.00\\0\" 0x1e4 0x143",
            "sprite 0x44 0x141 0xfe",
            "sprite 0x45 0x141 0x115",
            "sprite 0x46 0x141 0x12c",
            "sprite 0x47 0x141 0x143",
            "Rows s579 0x1df 0x115",
            "time Small \"00:05.00\\0\" 0x257 0x115",
            "Rows s579 0x1df 0x143",
            "time Small \"00:15.00\\0\" 0x257 0x143",
            "Rows s4fe 0x55 0xfe",
            "Rows s4ff 0x55 0x115",
            "Rows s500 0x55 0x12c",
            "Rows s501 0x55 0x143",
            "Rows \"10\\0\" 0x2bb 0xfe",
            "Rows \"9\\0\" 0x2bb 0x115",
            "Rows \"8\\0\" 0x2bb 0x12c",
            "Rows \"7\\0\" 0x2bb 0x143",
        ];
        for (layout, calls) in [(&WITHOUT_POINTS, without), (&WITH_POINTS, with)] {
            let mut s = Record::default();
            players_results(&mut s, layout, &page, &rows).unwrap();
            assert_eq!(s.0, calls);
        }
    }
}
