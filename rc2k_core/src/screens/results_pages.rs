//! The championship's four results pages (class and overall, rally and stage): a heading, the
//! column headings and ten rows of the ranked times; the class ranking's rows are found in
//! its list (`class_rows`).

use crate::Invalid;
use crate::menu::event::is_no_time;
use crate::screens::best_scores::{car_glyph, flag_glyph};
use crate::screens::screen::Screen;
use crate::strings::format::{Pad, decimal, time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// The title.
    Title,
    /// The stage's name.
    StageName,
    /// The position, name and time fonts.
    Place,
    Name,
    Time,
    /// The same for a player's own row.
    PlayerPlace,
    PlayerName,
    PlayerTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// The championship row being drawn.
    Row,
    /// The championship row after the last.
    RowEnd,
}

/// The string a row shows in place of a missing time ("retired").
const NO_TIME_STRING: u32 = 0x4FA;

/// A time of 0x36EE8A: not timed (string 0x4FB, "did not finish", in place of 0x4FA).
pub const NOT_TIMED: u32 = 0x36EE8A;

/// The rows a results or standings page shows.
pub const PAGE_ROWS: u32 = 10;

/// The heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heading {
    /// The title string at (0x310, 0x30) and the stage's name at (0x2EB, 0x77).
    Titles { title: u32, name: u32 },
    /// Drawn by the caller already (`screens::draw_record_heading`).
    Drawn,
    /// A program's own lines (the game's ANSI bytes, no NUL): the first where the stage's name
    /// is, the second under it where the record heading has its stage line. A program's title
    /// is in the title bar, drawn with the mod's line (`screens::program_screen`).
    Own {
        first: Vec<u8>,
        second: Option<Vec<u8>>,
    },
}

/// Where the record heading's stage line stands: under the stage's name.
const SECOND_LINE_Y: i32 = 0x91;
/// The line under that one.
const THIRD_LINE_Y: i32 = 0xAB;

/// A row: an entry of the ranked times.
#[derive(Clone, Copy, Debug)]
pub struct Row<T> {
    /// A player's own row (highlight fonts).
    pub player: bool,
    pub position: u32,
    pub name: T,
    /// The entry's finished flag is 1.
    pub finished: bool,
    /// The page's "not timed" field is `NOT_TIMED`.
    pub not_timed: bool,
    /// The page's time (the rally's or the stage's, by the record).
    pub time: u32,
    pub nation: u32,
    pub car: u32,
    /// The row's points, drawn when the page has a points column (`ResultsView::points_head`).
    pub points: u32,
}

/// What one results page shows, whether the game's ranked times or a program's table: its
/// heading, the time the gaps are from (`first`), the list's row the page starts at
/// (`first_row`, from 1), the page's rows, at most `PAGE_ROWS`, and the head of a points column
/// (a program's own words, the game's bytes with no NUL) when the page has one: the column stands
/// in the gaps' place.
#[derive(Clone, Debug)]
pub struct ResultsView<T> {
    pub heading: Heading,
    /// The name of the category whose class page this is, under the heading (the game's bytes, no
    /// NUL); none on the pages of the game's classes, which do not say theirs.
    pub category: Option<Vec<u8>>,
    pub first: u32,
    pub first_row: u32,
    pub rows: Vec<Row<T>>,
    pub points_head: Option<Vec<u8>>,
}

/// The most pixels a program's heading line takes: it ends where the game's ends, and starts
/// clear of the line that names the mod at the top left.
pub const HEADING_ROOM: i32 = 520;
/// The most pixels a program's name takes: its column, up to the car's picture.
pub const NAME_ROOM: i32 = 0x1AE - 0xFA - 4;
/// Where a points column's head and figures end (their font ends a text at the x it is given): where
/// the gaps end.
const POINTS_X: i32 = 0x2D5;
/// The most pixels a program's points head takes: the head's row is clear right of the time's
/// head.
pub const POINTS_HEAD_ROOM: i32 = 0x90;

/// The first row of the page a program's table opens on: the page of ten that holds its first
/// marked row, as the game's own results open on the player's page; the first page when no row
/// is marked.
pub fn program_first_row(table: &rc2k_program::screen::ResultsTable) -> u32 {
    let marked = table.rows.iter().position(|row| row.marked);
    marked.map_or(1, |at| (at as u32 / PAGE_ROWS) * PAGE_ROWS + 1)
}

impl<T> ResultsView<T> {
    /// The page from `first_row` (from 1) of a program's table (its texts already in the
    /// player's language): `fit(text, font, room)` gives a text's bytes cut to `room` pixels in
    /// `font`, `row_of(row, name)` the row's name to draw and its car's sprite number (the
    /// game's look-ups). The rows are numbered down the list from 1; the gaps are from the first
    /// row's time; a time is shown in hundredths of a second. With a points head the page has a
    /// points column in the gaps' place.
    pub fn of_program<E>(
        table: &rc2k_program::screen::ResultsTable,
        first_row: u32,
        fit: &mut dyn FnMut(&str, Font, i32) -> Vec<u8>,
        row_of: &mut dyn FnMut(usize, Vec<u8>) -> Result<(T, u32), E>,
    ) -> Result<ResultsView<T>, E> {
        use rc2k_program::screen::ResultTime;
        let hundredths = |ms: u32| ms / 10;
        let first = match table.rows.first().map(|row| row.time) {
            Some(ResultTime::Time(ms)) => hundredths(ms),
            _ => 0,
        };
        let heading = Heading::Own {
            first: fit(&table.heading, Font::StageName, HEADING_ROOM),
            second: (!table.subheading.is_empty())
                .then(|| fit(&table.subheading, Font::StageName, HEADING_ROOM)),
        };
        let start = first_row.saturating_sub(1) as usize;
        let mut rows = Vec::new();
        for (at, row) in table
            .rows
            .iter()
            .enumerate()
            .skip(start)
            .take(PAGE_ROWS as usize)
        {
            let font = if row.marked {
                Font::PlayerName
            } else {
                Font::Name
            };
            let (name, car) = row_of(at, fit(&row.name, font, NAME_ROOM))?;
            let (finished, not_timed, time) = match row.time {
                ResultTime::Time(ms) => (true, false, hundredths(ms)),
                // The game's words: "retired" for a row with no time, "did not finish" for one
                // not timed.
                ResultTime::Retired => (false, false, 0),
                ResultTime::NotFinished => (false, true, 0),
            };
            rows.push(Row {
                player: row.marked,
                position: at as u32 + 1,
                name,
                finished,
                not_timed,
                time,
                nation: u32::from(row.nation),
                car,
                points: row.points,
            });
        }
        let points_head = table
            .points_heading
            .as_ref()
            .map(|head| fit(head, Font::Place, POINTS_HEAD_ROOM));
        Ok(ResultsView {
            category: None,
            heading,
            first,
            first_row,
            rows,
            points_head,
        })
    }
}

/// One page. Sprites take the palette where the last text ended.
pub fn results_page<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    view: &ResultsView<S::Text>,
    show_hours: bool,
) -> Result<(), S::Error> {
    match &view.heading {
        Heading::Titles { title, name } => {
            s.string(Font::Title, *title, 0x310, 0x30)?;
            s.string(Font::StageName, *name, 0x2EB, 0x77)?;
        }
        Heading::Drawn => {}
        Heading::Own { first, second } => {
            s.line(Font::StageName, first, 0x2EB, 0x77)?;
            if let Some(second) = second {
                s.line(Font::StageName, second, 0x2EB, SECOND_LINE_Y)?;
            }
        }
    }
    if let Some(category) = &view.category {
        let y = match view.heading {
            Heading::Titles { .. } => SECOND_LINE_Y,
            Heading::Drawn | Heading::Own { .. } => THIRD_LINE_Y,
        };
        s.line(Font::StageName, category, 0x2EB, y)?;
    }
    let (first, first_row) = (view.first, view.first_row);
    s.string(Font::Place, 0x484, 0xC8, 0xDC)?;
    s.string(Font::Name, 0x485, 0xFA, 0xDC)?;
    s.string(Font::Name, 0x47F, 0x1F4, 0xDC)?;
    if let Some(head) = &view.points_head {
        s.line(Font::Place, head, POINTS_X, 0xDC)?;
    }
    s.keep(Work::Row, first_row);
    s.keep(Work::RowEnd, first_row.wrapping_add(PAGE_ROWS));
    let mut y = 0xF0i32;
    for (n, r) in view.rows.iter().enumerate() {
        let (place, name, time_font) = if r.player {
            (Font::PlayerPlace, Font::PlayerName, Font::PlayerTime)
        } else {
            (Font::Place, Font::Name, Font::Time)
        };
        y = s.line(place, &decimal(r.position, Pad::None), 0xBE, y)?.y;
        y = s.text(name, r.name, 0xFA, y)?.y;
        if !r.finished || is_no_time(r.time) {
            let id = if r.not_timed { 0x4FB } else { 0x4FA };
            y = s.string(name, id, 0x1EF, y)?.y;
        } else {
            s.time_line(time_font, &time(r.time, show_hours), 0x258, y)?;
            if view.points_head.is_none() && r.position != 1 {
                let gap = r.time.wrapping_sub(first);
                y = s.string(place, 0x579, 0x276, y)?.y;
                s.time_line(time_font, &time(gap, show_hours), 0x2E4, y)?;
            }
        }
        if view.points_head.is_some() {
            y = s.line(place, &decimal(r.points, Pad::None), POINTS_X, y)?.y;
        }
        s.sprite(flag_glyph(r.nation), 0xD2, y)?;
        s.sprite(car_glyph(r.car), 0x1AE, y)?;
        y = y.wrapping_add(0x19);
        s.keep(Work::Row, first_row.wrapping_add(n as u32 + 1));
    }
    Ok(())
}

/// The work variables of the class ranking page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankingWork {
    /// The sprites' y.
    SpriteY,
}

/// A class ranking row's name: a driver's string (kind 0) or a text.
#[derive(Clone, Copy, Debug)]
pub enum Name<T> {
    String(u32),
    Text(T),
}

/// A class ranking row.
#[derive(Clone, Copy, Debug)]
pub struct RankedRow<T> {
    pub place: u32,
    /// The player `ChampView.ranked_player` (the highlight fonts).
    pub mine: bool,
    pub name: Name<T>,
    pub time: u32,
    pub nation: u32,
    pub car: u32,
}

/// `class_rows`' answer: each row's entry and place.
pub(crate) type ClassRows = Vec<(u32, u32)>;

/// The most entries `class_rows` walks before it gives up on the list's end.
pub const MOST_ENTRIES: u32 = 0x400;

/// The rows `screens::draw_class_ranking` draws: from the list's first entry on, the class's
/// `first`-th entry and up to nine more of the class, each with its place, and the place left
/// when the list ends while the next row is looked for. `class_of(n)` is entry n's class
/// field, `ends(n)` whether entry n is the end mark. Refused: a list without its end in
/// `MOST_ENTRIES`, a page that starts past the list, a row just before the end mark.
pub fn class_rows(
    class_of: impl Fn(u32) -> u32,
    ends: impl Fn(u32) -> bool,
    class: u32,
    first: u32,
) -> Result<ClassRows, Invalid> {
    let mut n = 0u32;
    let mut steps = 0;
    let mut step = |n: &mut u32| -> Result<bool, Invalid> {
        steps += 1;
        if steps > MOST_ENTRIES {
            return Err(Invalid("a list without its end in 0x400 entries"));
        }
        *n += 1;
        Ok(ends(*n))
    };
    let mut seen = 0u32;
    loop {
        if class_of(n) == class {
            seen = seen.wrapping_add(1);
            if seen == first {
                break;
            }
        }
        if step(&mut n)? {
            return Err(Invalid(
                "a page that starts past the list (the original reads on)",
            ));
        }
    }
    let mut out = Vec::new();
    let mut place = first;
    loop {
        while class_of(n) != class {
            if step(&mut n)? {
                return Ok(out);
            }
        }
        out.push((n, place));
        if step(&mut n)? {
            return Err(Invalid(
                "a row just before the end mark (the original's stack slip)",
            ));
        }
        place = place.wrapping_add(1);
        if place == first.wrapping_add(PAGE_ROWS) {
            return Ok(out);
        }
    }
}

/// A page of one class's times, the rows found by the caller.
pub fn class_ranking<S: Screen<Font = Font, Work = RankingWork>>(
    s: &mut S,
    first: u32,
    show_hours: bool,
    rows: &[RankedRow<S::Text>],
) -> Result<(), S::Error> {
    let mut y = 0xF0i32;
    for (k, r) in rows.iter().enumerate() {
        if k > 0 {
            y = y.wrapping_add(0x19);
        }
        let (name, time_font, place) = if r.mine {
            (Font::PlayerName, Font::PlayerTime, Font::PlayerPlace)
        } else {
            (Font::Name, Font::Time, Font::Place)
        };
        y = match r.name {
            Name::String(id) => s.string(name, id, 0xFA, y)?,
            Name::Text(t) => s.text(name, t, 0xFA, y)?,
        }
        .y;
        if is_no_time(r.time) {
            s.string(time_font, NO_TIME_STRING, 0x258, y)?;
        } else {
            s.time_line(time_font, &time(r.time, show_hours), 0x258, y)?;
        }
        y = s.line(place, &decimal(r.place, Pad::None), 0xBE, y)?.y;
        if r.place != 1 && !is_no_time(r.time) {
            let gap = r.time.wrapping_sub(first);
            y = s.string(place, 0x579, 0x276, y)?.y;
            s.time_line(time_font, &time(gap, show_hours), 0x2E4, y)?;
        }
        let sprite_y = y.wrapping_add(4);
        s.keep(RankingWork::SpriteY, sprite_y as u32);
        s.sprite(flag_glyph(r.nation), 0xD2, sprite_y)?;
        s.sprite(car_glyph(r.car), 0x1AE, sprite_y)?;
    }
    Ok(())
}

/// A championship standings row: an entry of the history.
#[derive(Clone, Copy, Debug)]
pub struct StandingRow<T> {
    /// A player's own row (highlight fonts).
    pub player: bool,
    pub position: u32,
    pub name: T,
    /// The six rounds' points and the total (below 0: "-").
    pub points: [u32; 7],
    pub nation: u32,
    pub car: u32,
}

/// The championship standings: the column headings, the six rounds' sprites (0x90 .. in event
/// mode 0x13, else 0x8A ..), then the rows from y 0xF0, 0x19 apart.
pub fn championship_standings<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    first_row: u32,
    heads: &[crate::screens::championship_table::RoundHead; 6],
    rows: &[StandingRow<S::Text>],
) -> Result<(), S::Error> {
    use crate::screens::championship_table::RoundHead;
    s.string(Font::Place, 0x484, 0x73, 0xDC)?;
    s.string(Font::Name, 0x485, 0x9C, 0xDC)?;
    s.string(Font::Name, 0x4F9, 0x2DE, 0xDC)?;
    for (n, head) in (0..6i32).zip(heads) {
        if let RoundHead::Sprite(sprite) = *head {
            s.sprite(sprite, 0x196 + 0x36 * n, 0x8C)?;
        }
    }
    s.keep(Work::Row, first_row);
    s.keep(Work::RowEnd, first_row.wrapping_add(PAGE_ROWS));
    let mut y = 0xF0i32;
    for (n, r) in rows.iter().enumerate() {
        let (place, font) = if r.player {
            (Font::PlayerPlace, Font::PlayerName)
        } else {
            (Font::Place, Font::Name)
        };
        y = s.line(place, &decimal(r.position, Pad::None), 0x73, y)?.y;
        let mut o = s.text(font, r.name, 0x9C, y)?;
        y = o.y;
        for (k, &v) in r.points.iter().enumerate() {
            let text = if (v as i32) < 0 {
                b"-".to_vec()
            } else {
                decimal(v, Pad::None)
            };
            o = s.line(font, &text, 0x19A + 0x36 * k as i32, y)?;
            y = o.y;
        }
        s.sprite(flag_glyph(r.nation), 0x7E, y)?;
        s.sprite(car_glyph(r.car), 0x154, y)?;
        y = y.wrapping_add(0x19);
        s.keep(Work::Row, first_row.wrapping_add(n as u32 + 1));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Invalid;
    use crate::screens::screen::Buffer;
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
            Ok(Drawn {
                y,
                ..Drawn::default()
            })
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
            Ok(Drawn {
                y,
                ..Drawn::default()
            })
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
            Ok(Drawn {
                y,
                ..Drawn::default()
            })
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
    }

    #[test]
    fn page() {
        let row = |n: u32, player: bool, finished: bool| Row {
            player,
            position: n + 1,
            name: n,
            finished,
            not_timed: !finished && n == 2,
            time: 1000 + 100 * n,
            nation: n,
            car: 0x18,
            points: 0,
        };
        let rows = [
            row(0, false, true),
            row(1, true, true),
            row(2, false, false),
        ];
        let mut s = Record::default();
        let view = ResultsView {
            heading: Heading::Titles {
                title: 0x4EA,
                name: 0x300,
            },
            first: 1000,
            first_row: 3,
            rows: rows.to_vec(),
            category: None,
            points_head: None,
        };
        results_page(&mut s, &view, false).unwrap();
        assert_eq!(s.0[0], "Title s4ea 0x310 0x30");
        assert!(s.0.contains(&"keep RowEnd 13".to_string()));
        assert!(s.0.contains(&"PlayerPlace s579 0x276 0x109".to_string()));
        assert!(s.0.contains(&"sprite 0x5d 0x1ae 0xf0".to_string()));
        assert!(s.0.contains(&"Name s4fb 0x1ef 0x122".to_string()));
        assert!(s.0.contains(&"sprite 0x1e 0xd2 0x122".to_string()));
        assert_eq!(s.0.last().unwrap(), "keep Row 6");
    }

    #[test]
    fn a_programs_table_opens_on_its_marked_page_with_its_own_lines() {
        use rc2k_program::screen::{ResultRow, ResultTime, ResultsTable};
        let mut rows: Vec<ResultRow> = (0..14)
            .map(|n| {
                ResultRow::new(
                    format!("D{n}"),
                    n as u8,
                    "game:1",
                    ResultTime::Time(60_000 + n * 1_005),
                )
            })
            .collect();
        rows.push(ResultRow::new("Late", 3, "game:2", ResultTime::Retired));
        rows.push(ResultRow::new("Gone", 4, "game:2", ResultTime::NotFinished));
        rows[12].marked = true;
        let mut table = ResultsTable::new("Results", "Cup rally", rows);
        assert_eq!(program_first_row(&table), 11);
        table.rows[12].marked = false;
        assert_eq!(
            program_first_row(&table),
            1,
            "no row marked: the first page"
        );
        table.rows[9].marked = true;
        assert_eq!(program_first_row(&table), 1);
        table.rows[9].marked = false;
        table.rows[12].marked = true;
        table.subheading = "Stage 1/6".into();
        let mut fitted = Vec::new();
        let view = ResultsView::of_program(
            &table,
            11,
            &mut |text, font, room| {
                fitted.push((text.to_owned(), font, room));
                text.as_bytes().to_vec()
            },
            &mut |at, name| Ok::<_, ()>((at as u32 * 100 + name.len() as u32, 0x18)),
        )
        .unwrap();
        assert_eq!(
            view.heading,
            Heading::Own {
                first: b"Cup rally".to_vec(),
                second: Some(b"Stage 1/6".to_vec())
            }
        );
        assert_eq!(view.first, 6_000, "the first row's time, in hundredths");
        assert_eq!(view.first_row, 11);
        assert_eq!(view.rows.len(), 6, "rows 11 to 16 of 16");
        let marked = view.rows[2];
        assert!(marked.player && marked.position == 13 && marked.finished);
        assert_eq!(
            marked.time,
            6_000 + 12 * 100 + 6,
            "12 060 ms cut to hundredths"
        );
        assert_eq!(marked.name, 12 * 100 + 3);
        assert_eq!(marked.nation, 12);
        let (late, gone) = (view.rows[4], view.rows[5]);
        assert!(
            !late.finished && !late.not_timed,
            "retired: the game's word for a row with no time"
        );
        assert!(
            !gone.finished && gone.not_timed,
            "did not finish: the game's word for a row not timed"
        );
        assert!(fitted.contains(&("D12".to_owned(), Font::PlayerName, NAME_ROOM)));
        assert!(fitted.contains(&("D11".to_owned(), Font::Name, NAME_ROOM)));
        assert!(fitted.contains(&("Cup rally".to_owned(), Font::StageName, HEADING_ROOM)));
        // Drawn: the program's two lines, no title of the game's (the title bar is the program's).
        let mut s = Record::default();
        let view = ResultsView {
            rows: Vec::new(),
            ..view
        };
        results_page(&mut s, &view, false).unwrap();
        assert_eq!(s.0[0], "StageName \"Cup rally\\0\" 0x2eb 0x77");
        assert_eq!(s.0[1], "StageName \"Stage 1/6\\0\" 0x2eb 0x91");
        assert!(!s.0.iter().any(|line| line.starts_with("Title")));
    }

    #[test]
    fn a_programs_points_column_stands_in_the_gaps_place_under_its_own_head() {
        use rc2k_program::screen::{ResultRow, ResultTime, ResultsTable};
        let mut rows = vec![
            ResultRow::new("Ann", 0, "game:1", ResultTime::Time(70_000)),
            ResultRow::new("Bo", 1, "game:1", ResultTime::Time(60_000)),
            ResultRow::new("Cy", 2, "game:1", ResultTime::Retired),
        ];
        for (row, points) in rows.iter_mut().zip([25, 18, 0]) {
            row.points = points;
        }
        let mut table = ResultsTable::new("Standings", "Cup", rows);
        table.points_heading = Some("Pts".into());
        let mut fitted = Vec::new();
        let view = ResultsView::of_program(
            &table,
            1,
            &mut |text, font, room| {
                fitted.push((text.to_owned(), font, room));
                text.as_bytes().to_vec()
            },
            &mut |at, _| Ok::<_, ()>((at as u32, 0x18)),
        )
        .unwrap();
        assert_eq!(view.points_head.as_deref(), Some(&b"Pts"[..]));
        assert!(fitted.contains(&("Pts".to_owned(), Font::Place, POINTS_HEAD_ROOM)));
        assert_eq!(view.rows[1].points, 18);
        let mut s = Record::default();
        results_page(&mut s, &view, false).unwrap();
        assert!(s.0.contains(&"Place \"Pts\\0\" 0x2d5 0xdc".to_string()));
        assert!(s.0.contains(&"Place \"25\\0\" 0x2d5 0xf0".to_string()));
        assert!(s.0.contains(&"Place \"18\\0\" 0x2d5 0x109".to_string()));
        assert!(s.0.contains(&"Place \"0\\0\" 0x2d5 0x122".to_string()));
        assert!(
            !s.0.iter().any(|line| line.contains("s579")),
            "no gap: the points stand in its place"
        );
        // Without a head the page is the game's: gaps, no points.
        let view = ResultsView {
            category: None,
            points_head: None,
            ..view
        };
        let mut s = Record::default();
        results_page(&mut s, &view, false).unwrap();
        assert!(s.0.iter().any(|line| line.contains("s579")));
        assert!(!s.0.iter().any(|line| line.contains("0x2d5")));
    }

    #[test]
    fn class_list() {
        // Classes of entries 0 .. 7, then the end mark at 8.
        let classes = [1, 2, 1, 1, 2, 1, 2, 2];
        let class_of = |n: u32| classes.get(n as usize).copied().unwrap_or(9);
        let ends = |n: u32| n as usize >= classes.len();
        assert_eq!(
            class_rows(class_of, ends, 1, 2),
            Ok(vec![(2, 2), (3, 3), (5, 4)])
        );
        assert_eq!(
            class_rows(class_of, ends, 2, 1),
            Err(Invalid(
                "a row just before the end mark (the original's stack slip)"
            ))
        );
        assert!(class_rows(class_of, ends, 1, 5).is_err());
        let all = |_| 1;
        assert_eq!(class_rows(all, |_| false, 1, 1).unwrap().len(), 10);
    }
}
