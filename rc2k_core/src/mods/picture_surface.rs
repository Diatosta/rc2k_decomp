//! What an added picture says of its texture record (`surface` and `draw` of a `[[picture]]` in
//! `assets.toml`). The surface: one
//! of the game's surface kinds for the whole texture, or one for each of its four quarters. A
//! texture's record keeps those as four bytes, the surface under a car's wheel there; a picture
//! that names none is made like the texture it is chosen as (the stage editor's rule). The draw: how
//! the picture is drawn when it is a face's second texture (one byte of the record), by name.

use super::clip;
use crate::stage_edit::describe::SURFACE_NAMES;
use toml::Value;

/// The surface kinds a picture may name: 0 (none) to 12 (snow gravel), the kinds the game's
/// textures have (13 to 15 are no surface the game uses).
pub const NAMED_KINDS: std::ops::RangeInclusive<u8> = 0..=12;
/// Where a texture record keeps its four quarters' surface bytes.
pub const CELLS: std::ops::Range<usize> = 0x20..0x24;

/// The four quarters' surface kinds of a texture, in the order of its record's corners: the quarter
/// at the first corner, the second, the third and the fourth (a picture laid on a face unturned:
/// top left, top right, bottom left, bottom right).
pub type Quarters = [u8; 4];

/// The surface kind a name stands for: the game's names (`tarmac`, `gravel`, `mud`, `snow`, `water`,
/// `dust`, `grass`, `rough`, `ice`, `cattlegrid`, `thick snow`, `snow gravel`, and `none`), in any
/// case, with `-` or `_` for a space.
pub fn kind_named(name: &str) -> Result<u8, String> {
    let plain = name.trim().to_lowercase().replace(['-', '_'], " ");
    NAMED_KINDS
        .clone()
        .find(|&k| SURFACE_NAMES[usize::from(k)] == plain)
        .ok_or_else(|| {
            format!(
                "the surface `{}` is not one of the game's ({})",
                clip(name),
                names_list()
            )
        })
}

/// The names `kind_named` takes, for a refusal to say.
fn names_list() -> String {
    NAMED_KINDS
        .clone()
        .map(|k| SURFACE_NAMES[usize::from(k)])
        .collect::<Vec<_>>()
        .join(", ")
}

/// The quarters a `surface` value of a picture gives: a name (all four the same) or a list of
/// four names. Refused, with the reason: a name that is not a surface, a list of another length,
/// anything else.
pub fn parse(value: &Value) -> Result<Quarters, String> {
    match value {
        Value::String(name) => Ok([kind_named(name)?; 4]),
        Value::Array(names) => {
            let names: Vec<&str> = names
                .iter()
                .map(|v| {
                    v.as_str()
                        .ok_or("`surface` lists names of surfaces, as text")
                })
                .collect::<Result<_, _>>()?;
            let four: [&str; 4] = names.as_slice().try_into().map_err(|_| {
                format!(
                    "`surface` lists {} names; it names one surface, or the four of the texture's quarters",
                    names.len()
                )
            })?;
            let mut kinds = [0; 4];
            for (kind, name) in kinds.iter_mut().zip(four) {
                *kind = kind_named(name)?;
            }
            Ok(kinds)
        }
        _ => Err("`surface` is the name of a surface, or a list of four".to_owned()),
    }
}

/// How a texture is drawn when it is a face's second texture (the "picture over"): the record's
/// byte after the four surface cells picks the polygon mode of the face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// Blended over the first texture by its own opacity, as the ordinary picture over is (the
    /// byte's 0).
    Blended,
    /// Drawn as a shadow over it (1: the game's shadow maps); a car on the face is darkened by its
    /// opacity too.
    Shadow,
    /// Its colours added to what is under it, as the light shafts and the water are (2).
    Added,
}

/// Where a texture record keeps how it is drawn as a second texture.
pub const DRAW_AT: usize = 0x24;

impl Draw {
    /// Every way a picture may name, with the names.
    pub const ALL: [(&'static str, Draw); 3] = [
        ("blended", Draw::Blended),
        ("shadow", Draw::Shadow),
        ("added", Draw::Added),
    ];

    /// The record's byte.
    pub const fn byte(self) -> u8 {
        match self {
            Draw::Blended => 0,
            Draw::Shadow => 1,
            Draw::Added => 2,
        }
    }

    /// The way a name stands for (capitals do not matter). The record's fourth byte value, which
    /// draws the face in its plain colour with no texture, is not offered.
    pub fn named(name: &str) -> Result<Draw, String> {
        let plain = name.trim().to_lowercase();
        Draw::ALL
            .iter()
            .find(|(n, _)| *n == plain)
            .map(|&(_, d)| d)
            .ok_or_else(|| {
                let names: Vec<&str> = Draw::ALL.iter().map(|(n, _)| *n).collect();
                format!("`draw` `{}` is not one of {}", clip(name), names.join(", "))
            })
    }
}

/// What a picture says of its record; what it leaves out stays as the texture it is made like has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Says {
    pub surface: Option<Quarters>,
    pub draw: Option<Draw>,
}

impl Says {
    /// What the `surface` and `draw` values of a picture say. Refused, with the reason, a value that
    /// is not a name (or four for a surface).
    pub fn parse(surface: Option<&Value>, draw: Option<&str>) -> Result<Says, String> {
        Ok(Says {
            surface: surface.map(parse).transpose()?,
            draw: draw.map(Draw::named).transpose()?,
        })
    }

    /// `record` (a texture's, `0x80` bytes) with what is said laid over it; the rest of it as it
    /// was.
    pub fn lay_over(&self, record: &mut [u8]) {
        if let Some(quarters) = &self.surface {
            lay_over(record, quarters);
        }
        if let (Some(draw), Some(byte)) = (self.draw, record.get_mut(DRAW_AT)) {
            *byte = draw.byte();
        }
    }

    /// The words for the editor's message.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(q) = &self.surface {
            parts.push(format!("the surface {}", describe(q)));
        }
        if let Some(d) = self.draw {
            let name = Draw::ALL
                .iter()
                .find(|(_, x)| *x == d)
                .map_or("", |(n, _)| n);
            parts.push(format!("drawn {name}"));
        }
        parts.join(" and ")
    }
}

/// The text of the quarters, for the one name or the list of four (what `parse` reads).
pub fn describe(quarters: &Quarters) -> String {
    let name = |k: u8| SURFACE_NAMES[usize::from(k & 0xF)];
    if quarters.iter().all(|&k| k == quarters[0]) {
        name(quarters[0]).to_owned()
    } else {
        quarters.map(name).join(", ")
    }
}

/// `record` (a texture's, `0x80` bytes) with its four quarters' surfaces set to `quarters`. The rest
/// of the record is as it was. Nothing changes in a record too short to hold them.
pub fn lay_over(record: &mut [u8], quarters: &Quarters) {
    if let Some(cells) = record.get_mut(CELLS) {
        cells.copy_from_slice(quarters);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> Value {
        toml::from_str::<toml::Table>(&format!("surface = {text}"))
            .unwrap()
            .remove("surface")
            .unwrap()
    }

    #[test]
    fn one_name_is_every_quarter() {
        assert_eq!(parse(&value("\"gravel\"")), Ok([2; 4]));
        assert_eq!(parse(&value("\"Tarmac\"")), Ok([1; 4]));
    }

    #[test]
    fn four_names_are_the_quarters_in_order() {
        assert_eq!(
            parse(&value("[\"tarmac\", \"tarmac\", \"grass\", \"grass\"]")),
            Ok([1, 1, 7, 7])
        );
    }

    #[test]
    fn names_take_any_case_and_dashes() {
        assert_eq!(kind_named("Thick-Snow"), Ok(11));
        assert_eq!(kind_named("snow_gravel"), Ok(12));
        assert_eq!(kind_named(" cattlegrid "), Ok(10));
        assert_eq!(kind_named("none"), Ok(0));
    }

    #[test]
    fn every_named_kind_reads_back_as_itself() {
        for k in NAMED_KINDS {
            assert_eq!(kind_named(SURFACE_NAMES[usize::from(k)]), Ok(k));
        }
    }

    #[test]
    fn bad_input_is_refused_with_a_reason() {
        for bad in [
            "\"lava\"",
            "\"\"",
            "\"13\"",
            "3",
            "true",
            "[]",
            "[\"mud\"]",
            "[1, 2, 3, 4]",
        ] {
            assert!(parse(&value(bad)).is_err(), "{bad}");
        }
        let five = value("[\"mud\", \"mud\", \"mud\", \"mud\", \"mud\"]");
        assert!(parse(&five).unwrap_err().contains("5 names"));
        assert!(
            parse(&value("\"lava\""))
                .unwrap_err()
                .contains("tarmac, gravel")
        );
        let table = value("{ a = 1 }");
        assert!(parse(&table).is_err());
    }

    #[test]
    fn a_hostile_name_is_quoted_short() {
        let long = "x".repeat(10_000);
        let why = kind_named(&long).unwrap_err();
        assert!(why.len() < 600, "{}", why.len());
        assert!(!kind_named("a\u{0}b\n").unwrap_err().contains('\n'));
    }

    #[test]
    fn the_quarters_go_into_the_record_and_nothing_else() {
        let mut record = [0xAA; 0x80];
        lay_over(&mut record, &[1, 2, 3, 7]);
        assert_eq!(&record[0x20..0x24], &[1, 2, 3, 7]);
        assert_eq!(record[0x1F], 0xAA);
        assert_eq!(record[0x24], 0xAA);
        let mut short = [0xAA; 0x22];
        lay_over(&mut short, &[1; 4]);
        assert_eq!(short, [0xAA; 0x22]);
    }

    #[test]
    fn the_quarters_read_back_through_the_editors_reading() {
        let mut record = [0; 0x80];
        lay_over(&mut record, &[1, 1, 7, 7]);
        assert_eq!(
            crate::stage_edit::default_lists::surfaces_of(&record),
            vec![1, 7]
        );
    }

    #[test]
    fn draw_names_are_the_records_bytes() {
        assert_eq!(Draw::named("Added").map(Draw::byte), Ok(2));
        assert_eq!(Draw::named("shadow").map(Draw::byte), Ok(1));
        assert_eq!(Draw::named("blended").map(Draw::byte), Ok(0));
        for bad in ["", "plain", "3", "additive"] {
            assert!(Draw::named(bad).is_err(), "{bad}");
        }
        assert!(
            Draw::named("x")
                .unwrap_err()
                .contains("blended, shadow, added")
        );
    }

    #[test]
    fn what_is_said_is_laid_over_and_the_rest_stays() {
        let mut record = [0xAA; 0x80];
        Says::default().lay_over(&mut record);
        assert_eq!(record, [0xAA; 0x80]);
        let says = Says::parse(Some(&value("\"mud\"")), Some("added")).unwrap();
        says.lay_over(&mut record);
        assert_eq!(&record[0x20..0x25], &[3, 3, 3, 3, 2]);
        assert_eq!(record[0x25], 0xAA);
        let only_draw = Says::parse(None, Some("shadow")).unwrap();
        only_draw.lay_over(&mut record);
        assert_eq!(&record[0x20..0x25], &[3, 3, 3, 3, 1]);
        assert!(Says::parse(Some(&value("\"lava\"")), None).is_err());
        assert!(Says::parse(None, Some("lava")).is_err());
        assert_eq!(says.describe(), "the surface mud and drawn added");
    }

    #[test]
    fn describing_gives_what_parse_reads() {
        for q in [[2; 4], [1, 1, 7, 7], [0, 12, 11, 10]] {
            let text = describe(&q);
            let v = if text.contains(',') {
                let names: Vec<String> = text.split(", ").map(|n| format!("\"{n}\"")).collect();
                value(&format!("[{}]", names.join(", ")))
            } else {
                value(&format!("\"{text}\""))
            };
            assert_eq!(parse(&v), Ok(q));
        }
    }
}
