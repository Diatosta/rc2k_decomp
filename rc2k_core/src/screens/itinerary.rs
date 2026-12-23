//! The itinerary page: its rows one under another, a service with its name and time, a
//! stage with its name, length, number and time, the chosen stage's row in the highlight
//! fonts.

use crate::Invalid;
use crate::math::units::{Units, distance_2dp, hhmm_to_minutes};
use crate::screens::screen::{Buffer, Screen};
use crate::strings::format::{Pad, clock_padded, decimal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Heading,
    Plain,
    Marked,
    Clock,
    MarkedClock,
}

/// The work variables (its counters are kept in them and read back).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// The row's number (from 1).
    Row,
    /// The next stage's number (from 1).
    Stage,
}

/// A record of the section, as the game's itinerary reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    /// A service, at a time of day (hours * 100 + minutes).
    Service { hhmm: u32 },
    /// A stage: its name's string, its length (hundredths of a mile, 0 none), its time.
    Stage { name: u32, length: u32, hhmm: u32 },
    /// Tags 3 and 4: the list ends.
    End,
}

/// Words a page shows: a string of the game's, or a program's own (in the game's ANSI bytes,
/// with no NUL).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Words {
    String(u32),
    Own(Vec<u8>),
}

/// A row of the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// A service at a time of day (hours * 100 + minutes); its name, or none for the game's
    /// own names in turn ("service area A", "B", ...).
    Service { name: Option<Vec<u8>>, hhmm: u32 },
    /// A stage: its name, its length (hundredths of a mile, 0 none), its time of day.
    Stage { name: Words, length: u32, hhmm: u32 },
}

/// What the page shows: the heading (none: no heading), the rows top to bottom, and the row
/// drawn in the marked fonts (`marked`, its number from 1; 0 none; only a stage's row is
/// marked).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItineraryView {
    pub heading: Option<Words>,
    pub rows: Vec<Row>,
    pub marked: u32,
}

impl ItineraryView {
    /// The view of a section of the game's record table: `heading` its string, `record(n)` its
    /// record n (from 1; another tag is its fatal error), until a record that ends the list or
    /// until `ends_at(n)`; `marked` the event's stage.
    pub fn of_records<E>(
        heading: u32,
        record: &dyn Fn(u32) -> Result<Record, E>,
        ends_at: &dyn Fn(u32) -> bool,
        marked: u32,
    ) -> Result<ItineraryView, E> {
        let mut rows = Vec::new();
        let mut n = 1;
        loop {
            match record(n)? {
                Record::End => break,
                Record::Service { hhmm } => rows.push(Row::Service { name: None, hhmm }),
                Record::Stage { name, length, hhmm } => rows.push(Row::Stage {
                    name: Words::String(name),
                    length,
                    hhmm,
                }),
            }
            n += 1;
            if ends_at(n) {
                break;
            }
        }
        Ok(ItineraryView {
            heading: Some(Words::String(heading)),
            rows,
            marked,
        })
    }
}

/// The most pixels the heading takes: it ends where the game's ends, and starts clear of the
/// line that names the mod at the top left.
pub const HEADING_ROOM: i32 = 520;
/// The most pixels a row's name takes: its column, up to the lengths' column.
pub const NAME_ROOM: i32 = 220;

impl ItineraryView {
    /// The view of a program's itinerary (its texts already in the player's language):
    /// `fit(text, font, room)` gives a text's bytes cut to `room` pixels in `font`.
    pub fn of_program(
        itinerary: &rc2k_program::screen::Itinerary,
        fit: &mut dyn FnMut(&str, Font, i32) -> Vec<u8>,
    ) -> ItineraryView {
        use crate::math::units::minutes_to_hhmm;
        use rc2k_program::screen::ItineraryRow;
        let heading = (!itinerary.heading.is_empty())
            .then(|| Words::Own(fit(&itinerary.heading, Font::Heading, HEADING_ROOM)));
        let rows = itinerary
            .rows
            .iter()
            .map(|row| match row {
                ItineraryRow::Stage {
                    name,
                    metres,
                    start,
                } => Row::Stage {
                    name: Words::Own(fit(name, Font::Plain, NAME_ROOM)),
                    length: crate::mods::stage::hundredths_of_a_mile_of_metres(*metres),
                    hhmm: minutes_to_hhmm(*start),
                },
                ItineraryRow::Service { name, start } => Row::Service {
                    name: (!name.is_empty()).then(|| fit(name, Font::Plain, NAME_ROOM)),
                    hhmm: minutes_to_hhmm(*start),
                },
            })
            .collect();
        ItineraryView {
            heading,
            rows,
            // The rows are numbered from 1.
            marked: itinerary.marked.map_or(0, |n| n + 1),
        }
    }
}

/// `words` in `font` at (`x`, `y`).
fn words_at<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    font: Font,
    words: &Words,
    x: i32,
    y: i32,
) -> Result<(), S::Error> {
    match words {
        Words::String(id) => s.string(font, *id, x, y)?,
        Words::Own(bytes) => s.line(font, bytes, x, y)?,
    };
    Ok(())
}

/// The page: the heading, the column heads, then the rows from y 0xE8, 0x19 apart. `units` is
/// the game's setting (0 imperial).
pub fn itinerary<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    view: &ItineraryView,
    units: u32,
) -> Result<(), S::Error> {
    if let Some(heading) = &view.heading {
        words_at(s, Font::Heading, heading, 0x2EB, 0x77)?;
    }
    for (id, x) in [
        (0x482, 0xBA),
        (0x47E, 0x10A),
        (0x480, 0x1F1),
        (0x47F, 0x257),
    ] {
        s.string(Font::Plain, id, x, 0xD1)?;
    }
    let (mut y, mut number, mut stage, mut service) = (0xE8u32, 1u32, 1u32, 0u32);
    s.keep(Work::Row, number);
    s.keep(Work::Stage, stage);
    for row in &view.rows {
        let at = y as i32;
        match row {
            Row::Service { name, hhmm } => {
                match name {
                    Some(name) => s.line(Font::Plain, name, 0x10A, at)?,
                    None => s.string(Font::Plain, 0x478 + service, 0x10A, at)?,
                };
                service = service.wrapping_add(1);
                clock_at(s, *hhmm, Font::Clock, at)?;
            }
            Row::Stage { name, length, hhmm } => {
                let mark = view.marked == number;
                let font = if mark { Font::Marked } else { Font::Plain };
                words_at(s, font, name, 0x10A, at)?;
                if *length == 0 {
                    // A NUL from each way: two NULs.
                    s.store(Buffer::Line, &[0, 0])?;
                    s.draw(font, Buffer::Line, 0x1F1, at)?;
                } else {
                    let metric = units != 0;
                    let u = if metric {
                        Units::Metric
                    } else {
                        Units::Imperial
                    };
                    let mut line = distance_2dp(*length, u).ok_or(Invalid(
                        "result does not fit 32 bits: the original's div traps",
                    ))?;
                    line.extend(s.string_bytes(if metric { 0x570 } else { 0x56F }));
                    s.line(font, &line, 0x1F1, at)?;
                }
                s.line(font, &decimal(stage, Pad::None), 0xBA, at)?;
                stage = stage.wrapping_add(1);
                s.keep(Work::Stage, stage);
                let clock_font = if mark { Font::MarkedClock } else { Font::Clock };
                clock_at(s, *hhmm, clock_font, at)?;
            }
        }
        y = y.wrapping_add(0x19);
        number = number.wrapping_add(1);
        s.keep(Work::Row, number);
    }
    Ok(())
}

/// A time of day as "09:05" in fixed columns ending at x 0x2C2.
fn clock_at<S: Screen<Font = Font>>(
    s: &mut S,
    hhmm: u32,
    font: Font,
    y: i32,
) -> Result<(), S::Error> {
    let mut text = clock_padded(hhmm_to_minutes(hhmm));
    text.push(0);
    s.store(Buffer::Line, &text)?;
    s.draw_clock(font, Buffer::Line, 0x2C2, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::screen::Drawn;

    #[derive(Default)]
    struct Calls(Vec<String>, Vec<u8>);

    impl Screen for Calls {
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
        fn draw_clock(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!(
                "clock {f:?} {:?} {x:#x} {y:#x}",
                String::from_utf8_lossy(&self.1)
            ));
            Ok(())
        }
        fn string(&mut self, f: Font, id: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("{f:?} s{id:x} {x:#x} {y:#x}"));
            Ok(Drawn::default())
        }
        fn string_bytes(&mut self, id: u32) -> Vec<u8> {
            format!("<{id:x}>").into_bytes()
        }
        fn strings(&mut self, _: u32, _: u32) -> Result<Vec<u8>, Invalid> {
            unreachable!()
        }
        fn sprite(&mut self, _: u32, _: i32, _: i32) -> Result<(), Invalid> {
            unreachable!()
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
    fn rows() {
        let records = [
            Record::Stage {
                name: 0x99,
                length: 1234,
                hhmm: 905,
            },
            Record::Service { hhmm: 1030 },
            Record::Stage {
                name: 0x98,
                length: 0,
                hhmm: 1100,
            },
            Record::End,
        ];
        let view = ItineraryView::of_records(
            0x77,
            &|n| Ok::<_, Invalid>(records[n as usize - 1]),
            &|_| false,
            3,
        )
        .unwrap();
        assert_eq!(view.rows.len(), 3);
        let mut s = Calls::default();
        itinerary(&mut s, &view, 0).unwrap();
        let has = |l: &str| s.0.iter().any(|x| x == l);
        assert!(has("Heading s77 0x2eb 0x77"));
        assert!(has("Plain s99 0x10a 0xe8"));
        assert!(has("Plain \"12.34<56f>\\0\" 0x1f1 0xe8"));
        assert!(has("Plain \"1\\0\" 0xba 0xe8"));
        assert!(has("clock Clock \"09:05\\0\" 0x2c2 0xe8"));
        assert!(has("Plain s478 0x10a 0x101"));
        assert!(has("Marked s98 0x10a 0x11a"));
        assert!(has("Marked \"\\0\\0\" 0x1f1 0x11a"));
        assert!(has("Marked \"2\\0\" 0xba 0x11a"));
        assert!(has("clock MarkedClock \"11:00\\0\" 0x2c2 0x11a"));
        assert_eq!(s.0.last().unwrap(), "keep Row 4");
    }

    #[test]
    fn the_list_ends_where_the_records_say() {
        let stage = Record::Stage {
            name: 1,
            length: 1,
            hhmm: 0,
        };
        let ends =
            ItineraryView::of_records(0, &|_| Ok::<_, Invalid>(stage), &|n| n == 3, 0).unwrap();
        assert_eq!(ends.rows.len(), 2);
        let refused = ItineraryView::of_records(
            0,
            &|n| {
                if n == 2 {
                    Err(Invalid("tag"))
                } else {
                    Ok(stage)
                }
            },
            &|_| false,
            0,
        );
        assert_eq!(refused, Err(Invalid("tag")));
    }

    #[test]
    fn a_programs_itinerary_is_in_the_pages_units() {
        use rc2k_program::screen::{Itinerary, ItineraryRow};
        let mut itinerary = Itinerary::new(vec![
            ItineraryRow::Service {
                name: String::new(),
                start: 9 * 60 + 5,
            },
            ItineraryRow::Stage {
                name: "Hill".into(),
                metres: 16_093,
                start: 10 * 60,
            },
        ]);
        itinerary.marked = Some(1);
        let mut fitted = Vec::new();
        let view = ItineraryView::of_program(&itinerary, &mut |text, font, room| {
            fitted.push((text.to_owned(), font, room));
            text.as_bytes().to_vec()
        });
        assert_eq!(view.heading, None);
        assert_eq!(
            view.rows,
            [
                Row::Service {
                    name: None,
                    hhmm: 905
                },
                Row::Stage {
                    name: Words::Own(b"Hill".to_vec()),
                    length: 1000,
                    hhmm: 1000
                }
            ]
        );
        assert_eq!(view.marked, 2);
        assert_eq!(fitted, [("Hill".to_owned(), Font::Plain, NAME_ROOM)]);
    }

    #[test]
    fn a_programs_rows_draw_its_own_words() {
        let view = ItineraryView {
            heading: Some(Words::Own(b"Cup rally".to_vec())),
            rows: vec![
                Row::Service {
                    name: Some(b"Camp".to_vec()),
                    hhmm: 900,
                },
                Row::Service {
                    name: None,
                    hhmm: 930,
                },
                Row::Stage {
                    name: Words::Own(b"Hill".to_vec()),
                    length: 100,
                    hhmm: 1000,
                },
            ],
            marked: 3,
        };
        let mut s = Calls::default();
        itinerary(&mut s, &view, 1).unwrap();
        let has = |l: &str| s.0.iter().any(|x| x == l);
        assert!(has("Heading \"Cup rally\\0\" 0x2eb 0x77"));
        assert!(has("Plain \"Camp\\0\" 0x10a 0xe8"));
        // The second service has the game's second name.
        assert!(has("Plain s479 0x10a 0x101"));
        assert!(has("Marked \"Hill\\0\" 0x10a 0x11a"));
        assert!(has("Marked \"1\\0\" 0xba 0x11a"));
    }
}
