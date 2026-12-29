//! The figures of a look by name: each figure a section of a course may set
//! (`mods::sections`, `[section.settings]`), where it is in a stage's preferences, its unit, its
//! range and what it does.
//!
//! These are the figures the race takes from a look (`race::look::overlay`), all of them: a test
//! holds the two lists together. The rest of the preferences (textures, objects, the road's wetness,
//! which changes the cars' grip) stay the stage's own.

use crate::race::look::{dword, set_dword};
use crate::race::sections::{OWN_SKY_SLOT, SKY_SLOTS};
use crate::race::view::draw_distance_level;
use crate::strings::nearest::{listed, nearest};

/// The draw distance's levels: the figures that depend on it have one value for each.
pub const LEVELS: usize = 5;
/// Where the preferences keep the draw distance's level in use.
const DRAW_LEVEL_AT: usize = 0x1FD0;

/// The brightest a channel of a colour is, and the most of every figure kept as a byte.
const BYTE: i32 = 255;

/// The form of a figure's value, with its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Red, green and blue, each 0 to 255.
    Colour,
    /// One whole number.
    Number { low: i32, high: i32 },
    /// A whole number for each level of the draw distance; one number stands for all of them.
    /// `in_force`: the place of the value in use, which the race picks from the levels.
    Levels {
        low: i32,
        high: i32,
        in_force: Option<usize>,
    },
    /// On or off: the bits `mask` of the figure.
    Switch { mask: u32 },
    /// Rain or snow.
    Falling,
    /// The object slot of the sky: kept by the section, not in the preferences.
    Sky,
}

/// One figure of a look.
#[derive(Debug, PartialEq, Eq)]
pub struct Setting {
    pub key: &'static str,
    at: usize,
    pub form: Form,
    /// The unit of the value, in a few words.
    pub unit: &'static str,
    /// What it does.
    pub what: &'static str,
}

/// A value of a figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Colour([i32; 3]),
    Number(i32),
    Levels([i32; LEVELS]),
    Switch(bool),
    /// Snow, or rain.
    Snow(bool),
}

const fn setting(
    key: &'static str,
    at: usize,
    form: Form,
    unit: &'static str,
    what: &'static str,
) -> Setting {
    Setting {
        key,
        at,
        form,
        unit,
        what,
    }
}

const fn number(low: i32, high: i32) -> Form {
    Form::Number { low, high }
}

const fn levels(low: i32, high: i32, in_force: Option<usize>) -> Form {
    Form::Levels {
        low,
        high,
        in_force,
    }
}

const COLOUR_UNIT: &str = "red, green, blue";
const TURN_UNIT: &str = "256ths of a full turn (64 is a quarter)";
const STRENGTH_UNIT: &str = "strength";
const FOG_UNIT: &str = "fog (0 clear, 255 solid)";

/// Every figure of a look, in the order they are described.
pub const SETTINGS: [Setting; 33] = [
    setting(
        "light_colour",
        0x60C,
        Form::Colour,
        COLOUR_UNIT,
        "the colour of the course where it is fully lit: white is day, dark grey is night",
    ),
    setting(
        "shade_colour",
        0x600,
        Form::Colour,
        COLOUR_UNIT,
        "the colour of the course where no light reaches it",
    ),
    setting(
        "light_level",
        0x630,
        number(0, BYTE),
        STRENGTH_UNIT,
        "how bright the cars and the objects beside the road are from every side",
    ),
    setting(
        "object_sun",
        0x634,
        number(0, BYTE),
        STRENGTH_UNIT,
        "how much brighter the objects beside the road are on the side of the sun",
    ),
    setting(
        "car_sun",
        0x6A8,
        number(0, BYTE),
        STRENGTH_UNIT,
        "how much brighter the cars are on the side of the sun",
    ),
    setting(
        "shadow",
        0x674,
        number(0, BYTE),
        STRENGTH_UNIT,
        "how dark the cars' shadows are",
    ),
    setting(
        "object_shine",
        0x670,
        number(0, BYTE),
        STRENGTH_UNIT,
        "how strongly shining objects reflect",
    ),
    setting(
        "sun_turn",
        0x684,
        number(0, BYTE),
        TURN_UNIT,
        "which way the sun is, counted from the sky's own turn for the glare",
    ),
    setting(
        "sun_height",
        0x688,
        number(-BYTE, BYTE),
        "height (0 the horizon, 64 high)",
        "how high the sun is; below 0 it lights from below",
    ),
    setting(
        "sun_glare",
        0x6AC,
        number(0, BYTE),
        "strength (0 off, 10 strong)",
        "the glare over the picture when looking towards the sun",
    ),
    setting(
        "sun_glare_colour",
        0x18BC,
        Form::Colour,
        COLOUR_UNIT,
        "the colour of that glare",
    ),
    setting(
        "sun_haze",
        0x65C,
        number(0, BYTE),
        "strength (0 off, 1 light)",
        "extra fog when looking towards the sun",
    ),
    setting(
        "sky",
        0,
        Form::Sky,
        "object slot",
        "the object slot the sky is drawn from; 1 is the stage's own sky",
    ),
    setting(
        "sky_turn",
        0x680,
        number(0, BYTE),
        TURN_UNIT,
        "turns the sky round",
    ),
    setting(
        "sky_height",
        0x664,
        number(-BYTE, BYTE),
        "height",
        "moves the sky up or down",
    ),
    setting(
        "fog_colour",
        0x618,
        Form::Colour,
        COLOUR_UNIT,
        "the colour of the fog and of the background; the sky takes it as far as it is fogged",
    ),
    setting(
        "fog_start",
        0x1FFC,
        levels(-4000, 4000, Some(0x6A4)),
        FOG_UNIT,
        "the fog at the car itself; below 0 the fog only begins further away",
    ),
    setting(
        "fog_least",
        0x2010,
        levels(0, 1000, Some(0x654)),
        "fog added every 32 metres",
        "how fast the fog thickens where it is thinnest (it varies along the course)",
    ),
    setting(
        "fog_most",
        0x2024,
        levels(0, 1000, Some(0x66C)),
        "fog added every 32 metres",
        "how fast the fog thickens where it is thickest",
    ),
    setting(
        "fog_sky",
        0x1FE8,
        levels(-4000, 4000, Some(0x658)),
        FOG_UNIT,
        "added to the fog at the end of the view to give the sky's: -4000 a clear sky, 4000 a hidden one",
    ),
    setting(
        "view_distance",
        0x1FD4,
        levels(1, 16, None),
        "steps of 32 metres",
        "how far the course is drawn",
    ),
    setting(
        "view_stretch",
        0x2038,
        levels(0, 100, None),
        "per cent (more than 10 counts as 10)",
        "draws the far end of the view a little further away",
    ),
    setting(
        "car_lights",
        0x6A0,
        Form::Switch { mask: 1 },
        "true or false",
        "the cars' lights are switched on here (the driver's switch works after that)",
    ),
    setting(
        "rally_lights",
        0x6A0,
        Form::Switch { mask: 2 },
        "true or false",
        "the cars carry the extra lamps in front, lit with their lights",
    ),
    setting(
        "rear_fog_lights",
        0x69C,
        Form::Switch { mask: 1 },
        "true or false",
        "the cars' rear fog lights are lit with their lights",
    ),
    setting(
        "headlight_colour",
        0x18B0,
        Form::Colour,
        COLOUR_UNIT,
        "the colour the cars' headlights light the course in; black is no light",
    ),
    setting(
        "lamp_colour",
        0x1898,
        Form::Colour,
        COLOUR_UNIT,
        "the colour of the lamps along the road, where the course has light of them painted; black is off",
    ),
    setting(
        "lamp_colour_2",
        0x18A4,
        Form::Colour,
        COLOUR_UNIT,
        "the same for the course's second set of lamps",
    ),
    setting(
        "fall",
        0x698,
        Form::Falling,
        "\"rain\" or \"snow\"",
        "what falls",
    ),
    setting(
        "fall_least",
        0x690,
        number(0, 999),
        "amount (255 and more is the heaviest)",
        "the least that falls (it varies along the course)",
    ),
    setting(
        "fall_most",
        0x694,
        number(0, 999),
        "amount (255 and more is the heaviest)",
        "the most that falls; 0 for both is dry",
    ),
    setting(
        "special_objects",
        0x67C,
        Form::Switch { mask: u32::MAX },
        "true or false",
        "the course's objects in the slots 56 and 58 to 63 are drawn",
    ),
    setting(
        "flat_depth",
        0x678,
        Form::Switch { mask: u32::MAX },
        "true or false",
        "draws everything with no perspective, for trying things out; off in every stage of the game",
    ),
];

/// The setting named `key`. Refused: no figure has that name, with the nearest one that is.
pub fn find(key: &str) -> Result<&'static Setting, String> {
    SETTINGS.iter().find(|s| s.key == key).ok_or_else(|| {
        let near = nearest(key, SETTINGS.iter().map(|s| s.key)).unwrap_or_default();
        format!("`{key}` is not a setting of a look; the nearest is `{near}`")
    })
}

impl Setting {
    /// The range of the value, in words (`0 to 255`).
    pub fn range(&self) -> String {
        match self.form {
            Form::Colour => "each 0 to 255".to_owned(),
            Form::Number { low, high } | Form::Levels { low, high, .. } => {
                format!("{low} to {high}")
            }
            Form::Switch { .. } => "true, false".to_owned(),
            Form::Falling => "\"rain\", \"snow\"".to_owned(),
            Form::Sky => format!("{} to {}", SKY_SLOTS.start(), SKY_SLOTS.end()),
        }
    }

    /// The value as the file writes it, checked against the form and the range. Refused: the
    /// setting's name, what is wanted and what was given.
    pub fn read(&self, given: &toml::Value) -> Result<Value, String> {
        let whole = |low: i32, high: i32, given: &toml::Value| {
            given
                .as_integer()
                .and_then(|n| i32::try_from(n).ok())
                .filter(|n| (low..=high).contains(n))
        };
        let row = |low: i32, high: i32| -> Option<Vec<i32>> {
            given
                .as_array()?
                .iter()
                .map(|n| whole(low, high, n))
                .collect()
        };
        let (value, wanted) = match self.form {
            Form::Colour => (
                row(0, BYTE)
                    .and_then(|c| c.try_into().ok())
                    .map(Value::Colour),
                "three whole numbers, red, green and blue, each from 0 to 255 ([200, 200, 210])"
                    .to_owned(),
            ),
            Form::Number { low, high } => (
                whole(low, high, given).map(Value::Number),
                format!("a whole number from {low} to {high}"),
            ),
            Form::Levels { low, high, .. } => (
                whole(low, high, given)
                    .map(|n| Value::Levels([n; LEVELS]))
                    .or_else(|| row(low, high)?.try_into().ok().map(Value::Levels)),
                format!(
                    "a whole number from {low} to {high} (or {LEVELS} of them, one for each level of the draw distance)"
                ),
            ),
            Form::Switch { .. } => (
                given.as_bool().map(Value::Switch),
                "true or false".to_owned(),
            ),
            Form::Falling => (
                match given.as_str() {
                    Some("rain") => Some(Value::Snow(false)),
                    Some("snow") => Some(Value::Snow(true)),
                    _ => None,
                },
                "\"rain\" or \"snow\"".to_owned(),
            ),
            Form::Sky => {
                let (low, high) = (*SKY_SLOTS.start() as i32, *SKY_SLOTS.end() as i32);
                (
                    whole(low, high, given).map(Value::Number),
                    format!("an object slot from {low} to {high}"),
                )
            }
        };
        value.ok_or_else(|| format!("`{}` is {given}: {wanted} is wanted", self.key))
    }

    /// Writes the value into a look: its preferences, or the slot of its sky. The value is one
    /// `read` gave for this setting; one of another form is left out.
    pub fn put(&self, value: Value, prefs: &mut [u8], sky_slot: &mut u32) {
        match (self.form, value) {
            (Form::Colour, Value::Colour(channels)) => {
                for (k, channel) in channels.into_iter().enumerate() {
                    set_dword(prefs, self.at + 4 * k, channel as u32);
                }
            }
            (Form::Number { .. }, Value::Number(n)) => set_dword(prefs, self.at, n as u32),
            (Form::Levels { in_force, .. }, Value::Levels(row)) => {
                for (k, n) in row.into_iter().enumerate() {
                    set_dword(prefs, self.at + 4 * k, n as u32);
                }
                if let Some(at) = in_force {
                    set_dword(prefs, at, row[level_in_use(prefs)] as u32);
                }
            }
            (Form::Switch { mask }, Value::Switch(on)) => {
                let kept = dword(prefs, self.at) & !mask;
                let bit = u32::from(on) << mask.trailing_zeros();
                set_dword(prefs, self.at, kept | bit);
            }
            (Form::Falling, Value::Snow(snow)) => set_dword(prefs, self.at, u32::from(snow)),
            (Form::Sky, Value::Number(slot)) => *sky_slot = slot as u32,
            _ => debug_assert!(false, "{}: {value:?} is of another form", self.key),
        }
    }

    /// The value a look holds (its preferences `prefs`, its sky drawn from `sky_slot`).
    pub fn get(&self, prefs: &[u8], sky_slot: u32) -> Value {
        let at = |k: usize| dword(prefs, self.at + 4 * k) as i32;
        match self.form {
            Form::Colour => Value::Colour(std::array::from_fn(at)),
            Form::Number { .. } => Value::Number(at(0)),
            Form::Levels { .. } => {
                let row: [i32; LEVELS] = std::array::from_fn(at);
                // The levels after the first left at 0, as the game's own stages have them, are
                // levels with no value of their own.
                if level_in_use(prefs) == 0 && row[1..].iter().all(|&n| n == 0) {
                    Value::Levels([row[0]; LEVELS])
                } else {
                    Value::Levels(row)
                }
            }
            Form::Switch { mask } => Value::Switch(dword(prefs, self.at) & mask != 0),
            Form::Falling => Value::Snow(dword(prefs, self.at) != 0),
            Form::Sky => Value::Number(sky_slot as i32),
        }
    }

    /// Whether `value` is one `read` takes for this setting.
    pub fn allows(&self, value: Value) -> bool {
        let within = |low: i32, high: i32, n: i32| (low..=high).contains(&n);
        match (self.form, value) {
            (Form::Colour, Value::Colour(c)) => c.iter().all(|&n| within(0, BYTE, n)),
            (Form::Number { low, high }, Value::Number(n)) => within(low, high, n),
            (Form::Levels { low, high, .. }, Value::Levels(row)) => {
                row.iter().all(|&n| within(low, high, n))
            }
            (Form::Switch { .. }, Value::Switch(_)) | (Form::Falling, Value::Snow(_)) => true,
            (Form::Sky, Value::Number(n)) => u32::try_from(n).is_ok_and(|n| SKY_SLOTS.contains(&n)),
            _ => false,
        }
    }
}

/// The draw distance's level a look's preferences are drawn at.
fn level_in_use(prefs: &[u8]) -> usize {
    draw_distance_level(dword(prefs, DRAW_LEVEL_AT)) as usize
}

/// The value as the file writes it.
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Colour(c) => write!(f, "[{}, {}, {}]", c[0], c[1], c[2]),
            Value::Number(n) => write!(f, "{n}"),
            Value::Levels(row) if row.iter().all(|n| *n == row[0]) => write!(f, "{}", row[0]),
            Value::Levels(row) => {
                let row: Vec<String> = row.iter().map(i32::to_string).collect();
                write!(f, "[{}]", row.join(", "))
            }
            Value::Switch(on) => write!(f, "{on}"),
            Value::Snow(snow) => write!(f, "\"{}\"", if *snow { "snow" } else { "rain" }),
        }
    }
}

/// A look as the settings of a section, a line each, ready to be put into a `sections.toml`: every
/// setting but the sky's slot, which a look's file does not hold. A figure outside what a
/// section may set is written as a comment.
pub fn describe(prefs: &[u8]) -> String {
    let mut text = String::from("[section.settings]\n");
    for setting in SETTINGS.iter().filter(|s| s.form != Form::Sky) {
        let value = setting.get(prefs, OWN_SKY_SLOT);
        if setting.allows(value) {
            text += &format!("{} = {value}\n", setting.key);
        } else {
            text += &format!(
                "# {} = {value} is outside {}: only a look's file can hold it\n",
                setting.key,
                setting.range()
            );
        }
    }
    text
}

// ---- the words ----

/// A figure a word sets.
pub type Figure = (&'static str, Value);

/// One choice of a word, and the figures it stands for.
#[derive(Debug, PartialEq, Eq)]
pub struct Choice {
    pub name: &'static str,
    pub figures: &'static [Figure],
}

/// A word of a look (`time = "night"`): nothing but a set of the figures above.
#[derive(Debug, PartialEq, Eq)]
pub struct Word {
    pub key: &'static str,
    pub choices: &'static [Choice],
}

const fn colour(key: &'static str, red: i32, green: i32, blue: i32) -> Figure {
    (key, Value::Colour([red, green, blue]))
}

const fn figure(key: &'static str, n: i32) -> Figure {
    (key, Value::Number(n))
}

const fn every_level(key: &'static str, n: i32) -> Figure {
    (key, Value::Levels([n; LEVELS]))
}

const fn switch(key: &'static str, on: bool) -> Figure {
    (key, Value::Switch(on))
}

const fn choice(name: &'static str, figures: &'static [Figure]) -> Choice {
    Choice { name, figures }
}

/// An even fall of `amount`; with one, no sun shines through it.
macro_rules! fall {
    ($snow:expr, $amount:expr) => {
        &[
            ("fall", Value::Snow($snow)),
            figure("fall_least", $amount),
            figure("fall_most", $amount),
            figure("sun_glare", 0),
            figure("sun_haze", 0),
        ]
    };
}

/// No fall.
const DRY: &[Figure] = &[figure("fall_least", 0), figure("fall_most", 0)];

/// The words, in the order they are laid over a look: a later one wins over an earlier one that
/// sets the same figure (but see `Choice::is_dry`).
pub const WORDS: [Word; 4] = [
    Word {
        key: "time",
        choices: &[
            choice(
                "day",
                &[
                    colour("light_colour", 255, 255, 255),
                    colour("shade_colour", 0, 0, 0),
                    figure("light_level", 160),
                    figure("object_sun", 120),
                    figure("car_sun", 160),
                    figure("shadow", 200),
                    figure("sun_height", 48),
                    colour("fog_colour", 165, 195, 205),
                    every_level("fog_start", 0),
                    every_level("fog_least", 25),
                    every_level("fog_most", 25),
                    every_level("fog_sky", -4000),
                    every_level("view_distance", 9),
                    switch("car_lights", false),
                    switch("rally_lights", false),
                    colour("lamp_colour", 0, 0, 0),
                    colour("lamp_colour_2", 0, 0, 0),
                ],
            ),
            choice(
                "dawn",
                &[
                    colour("light_colour", 150, 120, 110),
                    colour("shade_colour", 0, 0, 10),
                    figure("light_level", 190),
                    figure("object_sun", 120),
                    figure("car_sun", 200),
                    figure("shadow", 220),
                    figure("sun_height", 4),
                    colour("fog_colour", 95, 75, 85),
                    every_level("fog_start", 0),
                    every_level("fog_least", 27),
                    every_level("fog_most", 27),
                    every_level("fog_sky", -110),
                    every_level("view_distance", 9),
                    switch("car_lights", true),
                    switch("rally_lights", false),
                    colour("headlight_colour", 255, 255, 255),
                    colour("lamp_colour", 255, 155, 100),
                    colour("lamp_colour_2", 0, 0, 0),
                ],
            ),
            choice(
                "dusk",
                &[
                    colour("light_colour", 148, 90, 50),
                    colour("shade_colour", 0, 0, 0),
                    figure("light_level", 205),
                    figure("object_sun", 60),
                    figure("car_sun", 230),
                    figure("shadow", 220),
                    figure("sun_height", 2),
                    colour("fog_colour", 40, 18, 12),
                    every_level("fog_start", 0),
                    every_level("fog_least", 30),
                    every_level("fog_most", 30),
                    every_level("fog_sky", -110),
                    every_level("view_distance", 9),
                    switch("car_lights", true),
                    switch("rally_lights", false),
                    colour("headlight_colour", 255, 255, 255),
                    colour("lamp_colour", 255, 155, 100),
                    colour("lamp_colour_2", 0, 0, 0),
                ],
            ),
            choice(
                "night",
                &[
                    colour("light_colour", 20, 20, 24),
                    colour("shade_colour", 0, 0, 0),
                    figure("light_level", 200),
                    figure("object_sun", 0),
                    figure("car_sun", 0),
                    figure("shadow", 128),
                    figure("sun_height", 64),
                    figure("sun_glare", 0),
                    figure("sun_haze", 0),
                    colour("fog_colour", 0, 0, 3),
                    every_level("fog_start", 40),
                    every_level("fog_least", 40),
                    every_level("fog_most", 40),
                    every_level("fog_sky", 4000),
                    every_level("view_distance", 6),
                    switch("car_lights", true),
                    switch("rally_lights", true),
                    colour("headlight_colour", 255, 255, 255),
                    colour("lamp_colour", 255, 255, 155),
                    colour("lamp_colour_2", 0, 0, 0),
                ],
            ),
        ],
    },
    Word {
        key: "fog",
        choices: &[
            choice(
                "none",
                &[
                    every_level("fog_start", -450),
                    every_level("fog_least", 75),
                    every_level("fog_most", 75),
                    every_level("view_distance", 9),
                    switch("rear_fog_lights", false),
                ],
            ),
            choice(
                "light",
                &[
                    every_level("fog_start", 40),
                    every_level("fog_least", 40),
                    every_level("fog_most", 45),
                    every_level("view_distance", 7),
                    switch("rear_fog_lights", false),
                ],
            ),
            choice(
                "thick",
                &[
                    every_level("fog_start", 100),
                    every_level("fog_least", 180),
                    every_level("fog_most", 200),
                    every_level("fog_sky", 4000),
                    every_level("view_distance", 4),
                    figure("sun_glare", 0),
                    figure("sun_haze", 0),
                    switch("rear_fog_lights", true),
                ],
            ),
        ],
    },
    Word {
        key: "rain",
        choices: &[
            choice("none", DRY),
            choice("light", fall!(false, 70)),
            choice("medium", fall!(false, 140)),
            choice("heavy", fall!(false, 230)),
        ],
    },
    Word {
        key: "snow",
        choices: &[
            choice("none", DRY),
            choice("light", fall!(true, 70)),
            choice("medium", fall!(true, 140)),
            choice("heavy", fall!(true, 230)),
        ],
    },
];

/// The word `key` with the choice `name`. Refused: neither is known, with the nearest that is.
pub fn word(key: &str, name: &str) -> Result<&'static Choice, String> {
    let Some(word) = WORDS.iter().find(|w| w.key == key) else {
        let near = nearest(key, WORDS.iter().map(|w| w.key)).unwrap_or_default();
        return Err(format!(
            "`{key}` is not a word of a look ({}); the nearest is `{near}`",
            listed(WORDS.iter().map(|w| w.key))
        ));
    };
    word.choices.iter().find(|c| c.name == name).ok_or_else(|| {
        let near = nearest(name, word.choices.iter().map(|c| c.name)).unwrap_or_default();
        format!(
            "`{key}` is \"{name}\": {} are its choices; the nearest is \"{near}\"",
            listed(word.choices.iter().map(|c| c.name))
        )
    })
}

impl Choice {
    /// Whether it only says that nothing falls. Such a word is laid before the others: a look with
    /// `rain = "light", snow = "none"` has its rain.
    pub fn is_dry(&self) -> bool {
        self.figures == DRY
    }

    /// Lays the figures the word stands for over a look.
    pub fn put(&self, prefs: &mut [u8], sky_slot: &mut u32) {
        for (key, value) in self.figures {
            if let Some(setting) = SETTINGS.iter().find(|s| s.key == *key) {
                setting.put(*value, prefs, sky_slot);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::look::overlay;
    use crate::race::look_words::{Amount, Falling, Light, LookWords};
    use crate::race::stage_files::PREFS_SIZE;

    /// A value of the setting's form, with whole numbers `n`.
    fn sample(setting: &Setting, n: i32) -> Value {
        match setting.form {
            Form::Colour => Value::Colour([n, n + 1, n + 2]),
            Form::Number { .. } | Form::Sky => Value::Number(n),
            Form::Levels { .. } => Value::Levels(std::array::from_fn(|k| n + k as i32)),
            Form::Switch { .. } => Value::Switch(true),
            Form::Falling => Value::Snow(true),
        }
    }

    #[test]
    fn every_setting_is_read_put_and_got_back_as_the_file_writes_it() {
        for setting in &SETTINGS {
            let (mut prefs, mut sky) = (vec![0u8; PREFS_SIZE], OWN_SKY_SLOT);
            let value = sample(setting, 7);
            let written: toml::Table = format!("x = {value}").parse().unwrap();
            assert_eq!(setting.read(&written["x"]), Ok(value), "{}", setting.key);
            assert!(setting.allows(value));
            setting.put(value, &mut prefs, &mut sky);
            assert_eq!(setting.get(&prefs, sky), value, "{}", setting.key);
            // Nothing else is touched.
            for other in SETTINGS.iter().filter(|s| s.key != setting.key) {
                let bare = other.get(&vec![0u8; PREFS_SIZE], OWN_SKY_SLOT);
                assert_eq!(
                    other.get(&prefs, sky),
                    bare,
                    "{} by {}",
                    other.key,
                    setting.key
                );
            }
        }
    }

    /// The settings reach every byte the race takes from a look, and none it does not.
    #[test]
    fn the_settings_are_all_the_figures_of_a_look() {
        let (mut set, mut sky) = (vec![0u8; PREFS_SIZE], OWN_SKY_SLOT);
        for setting in &SETTINGS {
            let value = match setting.form {
                // Every bit of a flag's figure has a setting of its own.
                Form::Colour => Value::Colour([9; 3]),
                Form::Levels { .. } => Value::Levels([9; LEVELS]),
                _ => sample(setting, 9),
            };
            setting.put(value, &mut set, &mut sky);
        }
        let mut taken = vec![0u8; PREFS_SIZE];
        overlay(&mut taken, &vec![0xFF; PREFS_SIZE], &[], 0.0);
        for at in (0..PREFS_SIZE).step_by(4) {
            assert_eq!(
                dword(&set, at) != 0,
                dword(&taken, at) != 0,
                "the figure at {at:#x}"
            );
        }
    }

    #[test]
    fn a_value_that_is_not_right_is_refused_with_the_name_and_the_range() {
        for (key, given, wanted) in [
            ("fog_start", "5000", "-4000 to 4000"),
            ("fog_start", "[1, 2]", "5 of them"),
            ("light_colour", "[1, 2, 300]", "0 to 255"),
            ("light_colour", "20", "red, green and blue"),
            ("shadow", "256", "0 to 255"),
            ("shadow", "1.5", "whole number"),
            ("car_lights", "1", "true or false"),
            ("fall", "\"hail\"", "\"rain\" or \"snow\""),
            ("sky", "64", "1 to 63"),
            ("view_distance", "0", "1 to 16"),
        ] {
            let table: toml::Table = format!("x = {given}").parse().unwrap();
            let why = find(key).unwrap().read(&table["x"]).unwrap_err();
            assert!(
                why.contains(&format!("`{key}`")) && why.contains(wanted),
                "{why}"
            );
        }
        let why = find("fog_strat").unwrap_err();
        assert!(
            why.contains("`fog_strat`") && why.contains("`fog_start`"),
            "{why}"
        );
    }

    /// One number is the figure at every level, and the one in force; a look whose other levels
    /// are empty (the game's stages) reads as one number, another as a row.
    #[test]
    fn a_figure_of_the_draw_distance_has_a_value_for_each_level() {
        let setting = find("fog_start").unwrap();
        let (mut prefs, mut sky) = (vec![0u8; PREFS_SIZE], OWN_SKY_SLOT);
        set_dword(&mut prefs, DRAW_LEVEL_AT, 2);
        setting.put(Value::Levels([1, 2, 3, 4, 5]), &mut prefs, &mut sky);
        assert_eq!(dword(&prefs, 0x6A4), 3);
        let mut game = vec![0u8; PREFS_SIZE];
        set_dword(&mut game, 0x1FFC, -30i32 as u32);
        assert_eq!(setting.get(&game, 1).to_string(), "-30");
        set_dword(&mut game, 0x1FFC + 4, 5);
        assert_eq!(setting.get(&game, 1).to_string(), "[-30, 5, 0, 0, 0]");
    }

    #[test]
    fn a_look_described_and_read_again_is_the_same_look() {
        let (mut prefs, mut sky) = (vec![0u8; PREFS_SIZE], OWN_SKY_SLOT);
        for setting in SETTINGS.iter().filter(|s| s.form != Form::Sky) {
            setting.put(sample(setting, 11), &mut prefs, &mut sky);
        }
        let table: toml::Table = describe(&prefs).parse().unwrap();
        let settings = table["section"]["settings"].as_table().unwrap();
        assert_eq!(settings.len(), SETTINGS.len() - 1);
        let mut again = vec![0u8; PREFS_SIZE];
        for (key, value) in settings {
            let setting = find(key).unwrap();
            setting.put(setting.read(value).unwrap(), &mut again, &mut sky);
        }
        assert_eq!(prefs, again);
        // What a section may not set is said, not left out silently.
        set_dword(&mut prefs, 0x690, 5000);
        assert!(describe(&prefs).contains("# fall_least = 5000 is outside 0 to 999"));
    }

    #[test]
    fn a_word_is_a_set_of_settings_each_with_a_value_it_takes() {
        for word in &WORDS {
            for choice in word.choices {
                assert!(!choice.figures.is_empty());
                for (n, (key, value)) in choice.figures.iter().enumerate() {
                    let at = format!("{} = {}: {key}", word.key, choice.name);
                    assert!(find(key).unwrap().allows(*value), "{at}");
                    assert!(
                        choice.figures[..n].iter().all(|(k, _)| k != key),
                        "{at} twice"
                    );
                }
            }
        }
        assert!(word("tiem", "day").unwrap_err().contains("`time`"));
        assert!(word("time", "nihgt").unwrap_err().contains("\"night\""));
    }

    /// The words say of a look what the stage page reads from its figures.
    #[test]
    fn a_look_made_of_words_reads_as_those_words() {
        let made = |words: &[(&str, &str)]| {
            let (mut prefs, mut sky) = (vec![0u8; PREFS_SIZE], OWN_SKY_SLOT);
            for (key, name) in words {
                word(key, name).unwrap().put(&mut prefs, &mut sky);
            }
            LookWords::of(&prefs, None)
        };
        for (time, light) in [
            ("day", Light::Day),
            ("dawn", Light::Dusk),
            ("dusk", Light::Dusk),
            ("night", Light::Night),
        ] {
            let look = made(&[("time", time)]);
            assert_eq!(
                (look.light, look.fog, look.falling),
                (light, false, Falling::Dry)
            );
        }
        assert!(made(&[("time", "day"), ("fog", "thick")]).fog);
        for fog in ["none", "light"] {
            assert!(!made(&[("time", "day"), ("fog", fog)]).fog, "{fog}");
        }
        for (name, amount) in [
            ("light", Amount::Light),
            ("medium", Amount::Steady),
            ("heavy", Amount::Heavy),
        ] {
            assert_eq!(made(&[("rain", name)]).falling, Falling::Rain(amount));
            assert_eq!(made(&[("snow", name)]).falling, Falling::Snow(amount));
        }
        assert_eq!(
            made(&[("rain", "heavy"), ("rain", "none")]).falling,
            Falling::Dry
        );
    }
}
