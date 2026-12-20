//! The stage panel's body, shared by every page that shows it: the start, finish and total
//! times, the length, the road surface, the weather, the description and the numbered line.

use crate::Invalid;
use crate::math::units::{Units, distance_2dp, hhmm_to_minutes, speed, temperature};
use crate::screens::best_scores::{car_glyph, flag_glyph};
use crate::screens::screen::{Buffer, Screen};
use crate::strings::format::{Pad, clock, decimal, fraction, percent, time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Label,
    Value,
    /// The surface and weather headings.
    Heading,
    /// The rally stage page's headings.
    RallyHeading,
    Description,
    Number,
    /// The stage heading's.
    Title,
    /// The record rows' time (`FontObjects.objects[14].first_char`, the rally headings' record).
    Time,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// The entry's stage number (two of the panels keep it).
    Entry34,
}

/// What the panel shows of the stage's track-pack entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Minutes (from the durations table, by the entry's +8).
    pub duration: u32,
    /// Hundredths of a mile; 0 none.
    pub length: u32,
    /// The first of three description strings.
    pub description: u32,
    /// The weather's string.
    pub weather: u32,
    /// Degrees Celsius.
    pub temperature: i32,
    /// Tenths of a mile per hour.
    pub wind: u32,
    /// The four surface percentages of the entry.
    pub surfaces: [u32; 4],
    /// The entry's stage number (what `race::single_rally` looks the entry up by); kept in
    /// `Work::Entry34` by two of the panels.
    pub stage_number: u32,
    pub number: u32,
    /// The number's label is string 0x358 (else 0x359).
    pub number_label_one: bool,
}

// Columns: a label ends at LABEL_x, its value starts at VALUE_x.
/// The labels of the record rows: the best time's and the top speed's.
const BEST_LABEL: u32 = 0x34B;
const TOP_LABEL: u32 = 0x34C;
const LEFT_LABEL_X: i32 = 0x211;
const LEFT_VALUE_X: i32 = 0x215;
const RIGHT_LABEL_X: i32 = 0x2B8;
const RIGHT_VALUE_X: i32 = 0x2BC;
const CENTRE_X: i32 = 0x266;

/// The strings the panel draws.
pub const LABELS: [u32; 16] = [
    0x34D, 0x34E, 0x356, 0x34F, 0x56F, 0x570, 0x345, 0x346, 0x347, 0x348, 0x349, 0x354, 0x355,
    0x352, 0x358, 0x359,
];

/// A time of day (hours * 100 + minutes) as "H:MM".
fn time_of_day(hhmm: u32) -> Vec<u8> {
    clock(hhmm_to_minutes(hhmm))
}

/// What the page shows in place of the entry's strings, when it has its own (no NUL).
#[derive(Clone, Copy, Debug, Default)]
pub struct OwnTexts<'a> {
    /// The text in place of the entry's three description strings.
    pub description: Option<&'a [u8]>,
    /// The line in place of the entry's weather string, when the stage is run in a look or a
    /// rain or snow given in place of its own (`race::look_words`).
    pub weather: Option<&'a [u8]>,
}

/// What a stage page shows in place of its stage's own: a program's page (`GameScreen::
/// StageDetails`) gives it; the game's own pages show the stage's own throughout
/// (`StagePageView::STAGES_OWN`). Texts are in the game's ANSI bytes, with no NUL.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StagePageView {
    /// The line over the stage's heading, in place of the rally's name.
    pub heading: Option<Vec<u8>>,
    /// The start (hours * 100 + minutes), in place of the stage record's.
    pub start: Option<u32>,
    /// The weather's line.
    pub weather: Option<Vec<u8>>,
    /// The description's text (its lines broken as the description's box wants them).
    pub description: Option<Vec<u8>>,
    /// The best time and top speed rows are left out.
    pub no_records: bool,
}

impl StagePageView {
    /// The stage's own everything, as the game's own pages show it.
    pub const STAGES_OWN: StagePageView = StagePageView {
        heading: None,
        start: None,
        weather: None,
        description: None,
        no_records: false,
    };

    /// The start the page shows: the view's, else the stage record's `record_start`.
    pub fn start_or(&self, record_start: u32) -> u32 {
        self.start.unwrap_or(record_start)
    }

    /// The texts the page shows in place of the entry's: the view's, else the stage's own
    /// (`stage`, a mod stage's or a race's look).
    pub fn texts<'a>(&'a self, stage: OwnTexts<'a>) -> OwnTexts<'a> {
        OwnTexts {
            description: self.description.as_deref().or(stage.description),
            weather: self.weather.as_deref().or(stage.weather),
        }
    }
}

/// The body for a stage starting at `start` (hours * 100 + minutes): `entry` reads the stage's
/// entry when the page needs it. `units` is the game's setting (0 imperial). `own` are the texts
/// the page has in place of the entry's.
pub fn body<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    start: u32,
    entry: &dyn Fn() -> Result<Entry, S::Error>,
    units: u32,
    heading: Font,
    keep_entry_34: bool,
    own: OwnTexts<'_>,
) -> Result<(), S::Error> {
    let OwnTexts {
        description,
        weather,
    } = own;
    let setting = || Units::from_setting(units).ok_or(Invalid("a unit setting with no label"));

    s.string(Font::Label, 0x34D, LEFT_LABEL_X, 0xD1)?;
    s.line(Font::Value, &time_of_day(start), LEFT_VALUE_X, 0xD1)?;

    let e = entry()?;
    let finish = e.duration.wrapping_add(start);
    s.line(Font::Value, &time_of_day(finish), RIGHT_VALUE_X, 0xD1)?;
    s.string(Font::Label, 0x34E, RIGHT_LABEL_X, 0xD1)?;

    s.line(Font::Value, &time_of_day(e.duration), LEFT_VALUE_X, 0xE8)?;
    s.string(Font::Label, 0x356, LEFT_LABEL_X, 0xE8)?;
    if keep_entry_34 {
        s.keep(Work::Entry34, e.stage_number);
    }

    // Length and its unit; a length of 0 leaves the line empty (two NULs are written).
    if e.length == 0 {
        s.store(Buffer::Line, &[0, 0])?;
        s.draw(Font::Value, Buffer::Line, RIGHT_VALUE_X, 0xE8)?;
    } else {
        let metric = if units != 0 {
            Units::Metric
        } else {
            Units::Imperial
        };
        let mut line = distance_2dp(e.length, metric).ok_or(Invalid(
            "result does not fit 32 bits: the original's div traps",
        ))?;
        line.extend(s.string_bytes(if units != 0 { 0x570 } else { 0x56F }));
        s.line(Font::Value, &line, RIGHT_VALUE_X, 0xE8)?;
    }
    s.string(Font::Label, 0x34F, RIGHT_LABEL_X, 0xE8)?;

    // The road surface: four percentages, then their labels.
    s.string(heading, 0x345, CENTRE_X, 0x107)?;
    let [a, b, c, d] = e.surfaces;
    for (value, x, y) in [
        (a, LEFT_VALUE_X, 0x120),
        (c, RIGHT_VALUE_X, 0x120),
        (b, LEFT_VALUE_X, 0x137),
        (d, RIGHT_VALUE_X, 0x137),
    ] {
        s.line(Font::Value, &percent(value), x, y)?;
    }
    for (id, x, y) in [
        (0x346, LEFT_LABEL_X, 0x120),
        (0x347, RIGHT_LABEL_X, 0x120),
        (0x348, LEFT_LABEL_X, 0x137),
        (0x349, RIGHT_LABEL_X, 0x137),
    ] {
        s.string(Font::Label, id, x, y)?;
    }

    // The weather: temperature and wind, then the weather's line.
    s.string(heading, 0x354, CENTRE_X, 0x156)?;
    let t = temperature(e.temperature, setting()?);
    let mut line = t.text;
    if let Some(id) = t.label {
        line.extend(s.string_bytes(id as u32));
    }
    s.line(Font::Value, &line, LEFT_VALUE_X, 0x16F)?;
    s.string(Font::Label, 0x355, LEFT_LABEL_X, 0x16F)?;
    let w = speed(e.wind, setting()?).ok_or(Invalid(
        "result does not fit 32 bits: the original's div traps",
    ))?;
    let mut line = w.text;
    if let Some(id) = w.label {
        line.extend(s.string_bytes(id as u32));
    }
    s.line(Font::Value, &line, RIGHT_VALUE_X, 0x16F)?;
    s.string(Font::Label, 0x352, RIGHT_LABEL_X, 0x16F)?;
    match weather {
        Some(line) => s.line(Font::Value, line, 0x198, 0x186)?,
        None => s.string(Font::Value, e.weather, 0x198, 0x186)?,
    };

    // The description: three strings in the text buffer, or the page's own text.
    let description = match description {
        Some(text) => {
            let mut text = text.to_vec();
            text.push(0);
            text
        }
        None => s.strings(e.description, 3)?,
    };
    s.store(Buffer::Text, &description)?;
    s.draw(Font::Description, Buffer::Text, 0x198, 0x1BD)?;

    // The numbered line at the bottom left.
    let mut line = s.string_bytes(if e.number_label_one { 0x358 } else { 0x359 });
    line.push(b' ');
    line.extend(decimal(e.number, Pad::None));
    s.line(Font::Number, &line, 0xC0, 0x206)?;
    Ok(())
}

/// The name a stage line shows: a string of the game's (the track pack's), or a text of its own (a
/// stage of a mod names itself).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StageName {
    Text(u32),
    Own(Vec<u8>),
}

/// A stage line: string `label`, " ", the stage's number of `of` (6, or 1 for a mod's rally of one
/// drive), ": ", the stage's name (a string looked up in the track pack after the rest, or its own
/// text), without a NUL. With `of` 0 (a drive that is a whole race of its own, not a stage of a count)
/// the line is the name alone.
pub fn stage_line<E>(
    strings: &mut dyn FnMut(u32) -> Vec<u8>,
    label: u32,
    number: u32,
    of: u32,
    name: &dyn Fn() -> Result<StageName, E>,
) -> Result<Vec<u8>, E> {
    fn text(strings: &mut dyn FnMut(u32) -> Vec<u8>, name: StageName) -> Vec<u8> {
        match name {
            StageName::Text(id) => strings(id),
            StageName::Own(bytes) => bytes,
        }
    }
    if of == 0 {
        let name = name()?;
        return Ok(text(strings, name));
    }
    let mut line = strings(label);
    line.push(b' ');
    line.extend(fraction(number, of));
    line.extend(b": ");
    let name = name()?;
    line.extend(text(strings, name));
    Ok(line)
}

/// The stage heading: the stage line with string 0x481 at (0x2EB, 0x91). Returns its text's
/// `too_wide`.
pub fn heading<S: Screen<Font = Font>>(
    s: &mut S,
    number: u32,
    of: u32,
    name: &dyn Fn() -> Result<StageName, S::Error>,
) -> Result<bool, S::Error> {
    let line = stage_line(&mut |id| s.string_bytes(id), 0x481, number, of, name)?;
    Ok(s.line(Font::Title, &line, 0x2EB, 0x91)?.too_wide)
}

/// A record row's holder: the nationality, the name, the car and the figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holder<T> {
    pub nation: u32,
    pub name: T,
    pub car: u32,
    pub figure: u32,
}

const ROW_1_Y: i32 = 0x1FC;
const ROW_2_Y: i32 = 0x213;

/// The two record rows: "<0x34B>:  <0>" and "<0x34C>:  <0>" (x 0x188), then the best time
/// (y 0x1FC) and the top speed (y 0x213, in tenths of a mile per hour at x 0x2A8). Returns the
/// last text's `too_wide`.
pub fn records<S, T>(
    s: &mut S,
    best: Holder<T>,
    top: Holder<T>,
    show_hours: bool,
    units: u32,
) -> Result<bool, S::Error>
where
    S: Screen<Font = Font, Text = T>,
    T: Copy,
{
    for (id, y) in [(BEST_LABEL, ROW_1_Y), (TOP_LABEL, ROW_2_Y)] {
        let mut line = s.string_bytes(id);
        line.extend(b":  ");
        line.extend(s.string_bytes(0));
        s.line(Font::Label, &line, 0x188, y)?;
        if id == TOP_LABEL {
            s.sprite(flag_glyph(best.nation), 0x18A, ROW_1_Y)?;
        }
    }
    s.text(Font::Value, best.name, 0x1A6, ROW_1_Y)?;
    s.sprite(car_glyph(best.car), 0x266, ROW_1_Y)?;
    s.time_line(Font::Time, &time(best.figure, show_hours), 0x314, ROW_1_Y)?;

    s.sprite(flag_glyph(top.nation), 0x18A, ROW_2_Y)?;
    s.text(Font::Value, top.name, 0x1A6, ROW_2_Y)?;
    s.sprite(car_glyph(top.car), 0x266, ROW_2_Y)?;
    let setting = Units::from_setting(units).ok_or(Invalid("a unit setting with no label"))?;
    let figure = speed(top.figure, setting).ok_or(Invalid(
        "result does not fit 32 bits: the original's div traps",
    ))?;
    let mut line = figure.text;
    if let Some(id) = figure.label {
        line.extend(s.string_bytes(id as u32));
    }
    Ok(s.line(Font::Value, &line, 0x2A8, ROW_2_Y)?.too_wide)
}

/// The two record rows of a stage nothing is recorded on: each label as `records` draws it, and
/// `none` (no NUL) where the holder's name goes. Returns the last text's `too_wide`.
pub fn records_none<S: Screen<Font = Font>>(s: &mut S, none: &[u8]) -> Result<bool, S::Error> {
    let mut too_wide = false;
    for (id, y) in [(BEST_LABEL, ROW_1_Y), (TOP_LABEL, ROW_2_Y)] {
        let mut line = s.string_bytes(id);
        line.extend(b":  ");
        s.line(Font::Label, &line, 0x188, y)?;
        too_wide = s.line(Font::Value, none, 0x1A6, y)?.too_wide;
    }
    Ok(too_wide)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_page_view_puts_its_own_over_the_stages() {
        use super::{OwnTexts, StagePageView};
        let own = StagePageView::STAGES_OWN;
        assert_eq!(own.start_or(1300), 1300);
        let stage = OwnTexts {
            description: Some(b"mod's"),
            weather: None,
        };
        let texts = own.texts(stage);
        assert_eq!(texts.description, Some(&b"mod's"[..]));
        assert_eq!(texts.weather, None);
        let program = StagePageView {
            start: Some(905),
            weather: Some(b"Dry".to_vec()),
            description: Some(b"Program's".to_vec()),
            ..StagePageView::default()
        };
        assert_eq!(program.start_or(1300), 905);
        let texts = program.texts(stage);
        assert_eq!(texts.description, Some(&b"Program's"[..]));
        assert_eq!(texts.weather, Some(&b"Dry"[..]));
    }

    use super::*;
    use crate::screens::screen::Drawn;

    #[test]
    fn stage_lines() {
        let mut strings = |id: u32| format!("<{id}>").into_bytes();
        let mut line = |of| {
            stage_line::<()>(&mut strings, 1, 2, of, &|| Ok(StageName::Text(7)))
                .map(|l| String::from_utf8(l).unwrap())
        };
        assert_eq!(line(6), Ok("<1> 2/6: <7>".to_string()));
        assert_eq!(line(0), Ok("<7>".to_string()));
        let own = stage_line::<()>(&mut strings, 1, 2, 6, &|| {
            Ok(StageName::Own(b"My Stage".to_vec()))
        });
        assert_eq!(own, Ok(b"<1> 2/6: My Stage".to_vec()));
    }

    #[derive(Default)]
    struct Record(Vec<String>, Vec<u8>);

    impl Screen for Record {
        type Font = Font;
        type Text = u32;
        type Work = Work;
        type Error = Invalid;
        fn text(&mut self, f: Font, t: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("{f:?} t{t} {x:#x} {y:#x}"));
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
            Ok(Drawn::default())
        }
        fn draw_clock(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!("clock {f:?} {x:#x} {y:#x}"));
            Ok(())
        }
        fn draw_time(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!(
                "time {f:?} {:?} {x:#x} {y:#x}",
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
        fn strings(&mut self, first: u32, n: u32) -> Result<Vec<u8>, Invalid> {
            Ok(format!("d{first:x}x{n}\0").into_bytes())
        }
        fn sprite(&mut self, g: u32, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!("sprite {g:#x} {x:#x} {y:#x}"));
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
    fn panel() {
        let entry = Entry {
            duration: 90,
            length: 1234,
            surfaces: [1, 2, 3, 4],
            number: 7,
            ..Entry::default()
        };
        let mut s = Record::default();
        body(
            &mut s,
            1330,
            &|| Ok(entry),
            0,
            Font::Heading,
            true,
            OwnTexts::default(),
        )
        .unwrap();
        assert_eq!(s.0[1], "Value \"13:30\\0\" 0x215 0xd1");
        assert!(s.0.contains(&"Value \"12.34<56f>\\0\" 0x2bc 0xe8".to_string()));
        assert!(s.0.contains(&"Value \"3%\\0\" 0x2bc 0x120".to_string()));
        assert_eq!(s.0.last().unwrap(), "Number \"<359> 7\\0\" 0xc0 0x206");
        let mut s = Record::default();
        let none = Entry { length: 0, ..entry };
        body(
            &mut s,
            0,
            &|| Ok(none),
            0,
            Font::Heading,
            false,
            OwnTexts::default(),
        )
        .unwrap();
        assert!(s.0.contains(&"Value \"\\0\\0\" 0x2bc 0xe8".to_string()));
        let mut s = Record::default();
        assert!(
            body(
                &mut s,
                0,
                &|| Ok(entry),
                2,
                Font::Heading,
                false,
                OwnTexts::default(),
            )
            .is_err()
        );
    }

    #[test]
    fn a_given_looks_words_replace_the_weather_string() {
        let entry = Entry {
            weather: 0x123,
            ..Entry::default()
        };
        let mut s = Record::default();
        body(
            &mut s,
            0,
            &|| Ok(entry),
            0,
            Font::Heading,
            false,
            OwnTexts::default(),
        )
        .unwrap();
        assert!(
            s.0.contains(&"Value s123 0x198 0x186".to_string()),
            "{:?}",
            s.0
        );
        let mut s = Record::default();
        let words = b"Night. Rain.";
        body(
            &mut s,
            0,
            &|| Ok(entry),
            0,
            Font::Heading,
            false,
            OwnTexts {
                description: None,
                weather: Some(words),
            },
        )
        .unwrap();
        assert!(
            s.0.contains(&"Value \"Night. Rain.\\0\" 0x198 0x186".to_string()),
            "{:?}",
            s.0
        );
        assert!(!s.0.iter().any(|l| l.contains("s123")));
    }

    #[test]
    fn empty_records_say_none_where_the_holder_goes() {
        let mut s = Record::default();
        records_none(&mut s, b"none").unwrap();
        assert_eq!(
            s.0,
            [
                "Label \"<34b>:  \\0\" 0x188 0x1fc",
                "Value \"none\\0\" 0x1a6 0x1fc",
                "Label \"<34c>:  \\0\" 0x188 0x213",
                "Value \"none\\0\" 0x1a6 0x213",
            ]
        );
    }

    #[test]
    fn a_page_s_own_description_replaces_the_strings() {
        let entry = Entry::default();
        let mut s = Record::default();
        body(
            &mut s,
            0,
            &|| Ok(entry),
            0,
            Font::Heading,
            false,
            OwnTexts {
                description: Some(b"one\ntwo"),
                weather: None,
            },
        )
        .unwrap();
        assert!(
            s.0.iter()
                .any(|l| l == "Description \"one\\ntwo\\0\" 0x198 0x1bd"),
            "{:?}",
            s.0
        );
    }

    #[test]
    fn records_and_heading() {
        let mut s = Record::default();
        heading(&mut s, 3, 6, &|| Ok(StageName::Text(0x99))).unwrap();
        assert_eq!(s.0, ["Title \"<481> 3/6: <99>\\0\" 0x2eb 0x91"]);
        let best = Holder {
            nation: 1,
            name: 10,
            car: 0x19,
            figure: 6000,
        };
        let top = Holder {
            nation: 2,
            name: 20,
            car: 3,
            figure: 1234,
        };
        let mut s = Record::default();
        records(&mut s, best, top, false, 0).unwrap();
        assert_eq!(s.0[0], "Label \"<34b>:  <0>\\0\" 0x188 0x1fc");
        assert_eq!(s.0[2], "sprite 0x1d 0x18a 0x1fc");
        assert_eq!(s.0[4], "sprite 0x5c 0x266 0x1fc");
        assert_eq!(s.0[6], "sprite 0x1e 0x18a 0x213");
        assert_eq!(s.0[8], "sprite 0x47 0x266 0x213");
        assert_eq!(s.0[9], "Value \"123.4<573>\\0\" 0x2a8 0x213");
    }
}
