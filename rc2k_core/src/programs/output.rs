//! The input a course builder is given and the result it returns, as blocks (`rc2k_program`).
//!
//! The result is decoded into plain typed values; no raw bytes pass on but the course image, which
//! has been through `validate_course`. Every length is exact, every index is checked against what
//! it indexes, and anything outside is refused rather than clamped.

use super::Refusal;
use super::course::{CourseContext, CourseSummary, validate_course};
use super::limits::{
    MAX_INPUT_BYTES, MAX_OUTPUT_BYTES, MAX_REPORT_BYTES, MOST_BANKS, MOST_PLACES, MOST_SECTIONS,
};
use crate::race::stage_files::PREFS_SIZE;
use rc2k_program::block::{Block, BlockError, BlockWriter, Fields};
use rc2k_program::tags::course_builder as tag;

/// A stage of the rally the program is asked to build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageInput {
    /// The game's course number, or the mod stage's number.
    pub place: u32,
    pub backwards: bool,
}

/// A setting's value as the program is given it (only those it declared).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingInput {
    pub name: String,
    pub kind: u8,
    pub value: i64,
}

/// The longest setting name a program is given.
pub const MAX_SETTING_NAME: usize = 255;

/// The input block of a build: the revision asked for, the stages in order, the settings.
pub fn course_builder_input(
    revision: u32,
    stages: &[StageInput],
    settings: &[SettingInput],
) -> Result<Vec<u8>, Refusal> {
    let mut block = BlockWriter::new();
    block.record_u32(tag::IN_REVISION, revision);
    for stage in stages {
        let mut data = stage.place.to_le_bytes().to_vec();
        data.push(u8::from(stage.backwards));
        block.record(tag::IN_STAGE, &data).map_err(too_long)?;
    }
    for setting in settings {
        if setting.name.len() > MAX_SETTING_NAME || !setting.name.is_ascii() {
            return Err(Refusal::new(format!(
                "has a setting named {:?}, which is not a short plain name",
                setting.name
            )));
        }
        if setting.kind > tag::SETTING_CHOICE {
            return Err(Refusal::new(format!(
                "has setting {} of kind {}, which is none",
                setting.name, setting.kind
            )));
        }
        let mut data = vec![setting.name.len() as u8];
        data.extend_from_slice(setting.name.as_bytes());
        data.push(setting.kind);
        data.extend_from_slice(&setting.value.to_le_bytes());
        block.record(tag::IN_SETTING, &data).map_err(too_long)?;
    }
    let bytes = block.finish();
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(Refusal::new(format!(
            "is an input of {} bytes, more than the {MAX_INPUT_BYTES} allowed",
            bytes.len()
        )));
    }
    Ok(bytes)
}

fn too_long(e: BlockError) -> Refusal {
    Refusal::new(format!("is an input block that {e}"))
}

/// A bank: a texture table's preferences and the sky it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bank {
    pub sky_slot: u32,
    /// `PREFS_SIZE` bytes.
    pub prefs: Vec<u8>,
}

/// A stretch of the route, by checkpoints, that uses one bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub first: u32,
    pub last: u32,
    pub bank: u32,
}

/// What a timed place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Start,
    Split,
    Finish,
}

/// A timed place: a role at a checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub role: Role,
    pub checkpoint: u32,
}

/// What the game knows when it checks a result.
#[derive(Clone, Copy, Debug)]
pub struct ResultContext<'a> {
    pub course: CourseContext<'a>,
    /// How many sky slots a bank may name (below this).
    pub sky_slots: u32,
}

/// A course builder's result, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseResult {
    /// The course file (plain or extended), which `validate_course` passed.
    pub course: Vec<u8>,
    pub summary: CourseSummary,
    pub banks: Vec<Bank>,
    pub sections: Vec<Section>,
    pub places: Vec<Place>,
    pub report: String,
}

fn bad(why: impl std::fmt::Display) -> Refusal {
    Refusal::new(format!("is a result that {why}"))
}

/// Reads the `u32` count that heads a table and checks the rest of the record is exactly that
/// many entries of `entry` bytes.
fn table<'a>(
    data: &'a [u8],
    entry: usize,
    most: usize,
    name: &str,
) -> Result<(Fields<'a>, usize), Refusal> {
    let mut fields = Fields::new(data);
    let count = fields
        .u32()
        .ok_or_else(|| bad(format!("has a {name} table without its count")))?
        as usize;
    if count > most {
        return Err(bad(format!(
            "has {count} {name} entries, the game takes at most {most}"
        )));
    }
    if count.checked_mul(entry) != Some(fields.left()) {
        return Err(bad(format!(
            "has a {name} table whose size is not {count} entries"
        )));
    }
    Ok((fields, count))
}

/// A report: UTF-8 text of printable characters and newlines.
fn report_text(data: &[u8]) -> Result<String, Refusal> {
    if data.len() > MAX_REPORT_BYTES {
        return Err(bad(format!(
            "has a report of {} bytes, more than the {MAX_REPORT_BYTES} allowed",
            data.len()
        )));
    }
    let text = std::str::from_utf8(data).map_err(|_| bad("has a report that is not UTF-8"))?;
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return Err(bad("has a report with control characters"));
    }
    Ok(text.to_owned())
}

/// Checks the bytes a course builder returned and takes them into typed values. Refused: anything
/// that is not exactly what the format says; the reasons begin so as to follow "returned".
pub fn decode_course_result(
    bytes: &[u8],
    context: &ResultContext<'_>,
) -> Result<CourseResult, Refusal> {
    if bytes.len() > MAX_OUTPUT_BYTES {
        return Err(bad(format!(
            "is {} bytes, more than the {MAX_OUTPUT_BYTES} allowed",
            bytes.len()
        )));
    }
    let block = Block::parse(bytes).map_err(|e| bad(format!("is not a block: it {e}")))?;
    let one = |tag: u16, name: &str| {
        block
            .required(tag)
            .map_err(|e| bad(format!("has a {name} record that {e}")))
    };
    let course_bytes = one(tag::OUT_COURSE, "course")?;
    let summary = validate_course(course_bytes, &context.course)?;
    let routes = summary.checks_forward.min(summary.checks_backward);

    let banks: Vec<Bank> = block
        .all(tag::OUT_BANK)
        .map(|data| {
            let mut fields = Fields::new(data);
            let sky_slot = fields
                .u32()
                .ok_or_else(|| bad("has a bank without its sky"))?;
            let prefs = fields
                .bytes(PREFS_SIZE)
                .ok_or_else(|| bad("has a bank without its preferences"))?;
            if !fields.is_done() {
                return Err(bad(format!(
                    "has a bank of more than its {PREFS_SIZE} bytes of preferences"
                )));
            }
            if sky_slot >= context.sky_slots {
                return Err(bad(format!(
                    "has a bank with sky {sky_slot}, which the game has not"
                )));
            }
            Ok(Bank {
                sky_slot,
                prefs: prefs.to_vec(),
            })
        })
        .collect::<Result<_, _>>()?;
    if banks.is_empty() || banks.len() > MOST_BANKS {
        return Err(bad(format!(
            "has {} banks, the game takes 1 to {MOST_BANKS}",
            banks.len()
        )));
    }

    let (mut fields, count) = table(
        one(tag::OUT_SECTIONS, "sections")?,
        12,
        MOST_SECTIONS,
        "section",
    )?;
    let mut sections: Vec<Section> = Vec::with_capacity(count);
    for n in 0..count {
        let (Some(first), Some(last), Some(bank)) = (fields.u32(), fields.u32(), fields.u32())
        else {
            unreachable!("the table's size was checked");
        };
        if first > last || last as usize >= routes {
            return Err(bad(format!(
                "has section {n} from checkpoint {first} to {last}, not inside the route of {routes}"
            )));
        }
        if sections.last().is_some_and(|s| first <= s.last) {
            return Err(bad(format!(
                "has section {n} that does not follow the one before"
            )));
        }
        if bank as usize >= banks.len() {
            return Err(bad(format!(
                "has section {n} of bank {bank}, which is not there"
            )));
        }
        sections.push(Section { first, last, bank });
    }
    if sections.is_empty() {
        return Err(bad("has no sections"));
    }

    let (mut fields, count) = table(one(tag::OUT_PLACES, "places")?, 5, MOST_PLACES, "place")?;
    let mut places: Vec<Place> = Vec::with_capacity(count);
    for n in 0..count {
        let (Some(role), Some(checkpoint)) = (fields.u8(), fields.u32()) else {
            unreachable!("the table's size was checked");
        };
        let role = match role {
            tag::ROLE_START => Role::Start,
            tag::ROLE_SPLIT => Role::Split,
            tag::ROLE_FINISH => Role::Finish,
            _ => return Err(bad(format!("has place {n} of role {role}, which is none"))),
        };
        if checkpoint as usize >= routes {
            return Err(bad(format!(
                "has place {n} at checkpoint {checkpoint}, past the route"
            )));
        }
        if places.last().is_some_and(|p| checkpoint <= p.checkpoint) {
            return Err(bad(format!(
                "has place {n} that does not follow the one before"
            )));
        }
        places.push(Place { role, checkpoint });
    }
    let shaped = places.len() >= 2
        && places.first().is_some_and(|p| p.role == Role::Start)
        && places.last().is_some_and(|p| p.role == Role::Finish)
        && places[1..places.len() - 1]
            .iter()
            .all(|p| p.role == Role::Split);
    if !shaped {
        return Err(bad("has places that are not a start, splits and a finish"));
    }

    let report = report_text(block.optional(tag::OUT_REPORT).map_err(bad)?.unwrap_or(&[]))?;
    Ok(CourseResult {
        course: course_bytes.to_vec(),
        summary,
        banks,
        sections,
        places,
        report,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::course::tests::good_course;

    const CONTEXT: ResultContext<'static> = ResultContext {
        course: CourseContext::GAME,
        sky_slots: 4,
    };

    /// What a result is made of, each part replaceable.
    struct Parts {
        course: Option<Vec<u8>>,
        banks: Vec<Vec<u8>>,
        sections: Option<Vec<u8>>,
        places: Option<Vec<u8>>,
        report: Option<Vec<u8>>,
    }

    fn bank(sky: u32, prefs: usize) -> Vec<u8> {
        let mut data = sky.to_le_bytes().to_vec();
        data.resize(4 + prefs, 7);
        data
    }

    fn sections(list: &[[u32; 3]]) -> Vec<u8> {
        let mut data = (list.len() as u32).to_le_bytes().to_vec();
        data.extend(list.iter().flatten().flat_map(|v| v.to_le_bytes()));
        data
    }

    fn places(list: &[(u8, u32)]) -> Vec<u8> {
        let mut data = (list.len() as u32).to_le_bytes().to_vec();
        for (role, at) in list {
            data.push(*role);
            data.extend_from_slice(&at.to_le_bytes());
        }
        data
    }

    fn good() -> Parts {
        Parts {
            course: Some(good_course(6)),
            banks: vec![bank(0, PREFS_SIZE), bank(3, PREFS_SIZE)],
            sections: Some(sections(&[[0, 2, 0], [3, 5, 1]])),
            places: Some(places(&[(0, 0), (1, 2), (2, 5)])),
            report: Some(b"built\nfine\n".to_vec()),
        }
    }

    fn block(parts: &Parts) -> Vec<u8> {
        let mut w = BlockWriter::new();
        if let Some(c) = &parts.course {
            w.record(tag::OUT_COURSE, c).unwrap();
        }
        for b in &parts.banks {
            w.record(tag::OUT_BANK, b).unwrap();
        }
        if let Some(s) = &parts.sections {
            w.record(tag::OUT_SECTIONS, s).unwrap();
        }
        if let Some(p) = &parts.places {
            w.record(tag::OUT_PLACES, p).unwrap();
        }
        if let Some(r) = &parts.report {
            w.record(tag::OUT_REPORT, r).unwrap();
        }
        w.finish()
    }

    fn refused(change: impl FnOnce(&mut Parts)) -> String {
        let mut parts = good();
        change(&mut parts);
        decode_course_result(&block(&parts), &CONTEXT)
            .unwrap_err()
            .0
    }

    #[test]
    fn a_good_result_decodes() {
        let result = decode_course_result(&block(&good()), &CONTEXT).unwrap();
        assert_eq!(result.banks.len(), 2);
        assert_eq!(result.banks[1].sky_slot, 3);
        assert_eq!(result.banks[0].prefs.len(), PREFS_SIZE);
        assert_eq!(
            result.sections,
            [
                Section {
                    first: 0,
                    last: 2,
                    bank: 0
                },
                Section {
                    first: 3,
                    last: 5,
                    bank: 1
                }
            ]
        );
        assert_eq!(
            result.places[1],
            Place {
                role: Role::Split,
                checkpoint: 2
            }
        );
        assert_eq!(result.report, "built\nfine\n");
        assert_eq!(result.summary.checks_forward, 6);
        assert_eq!(result.course, good_course(6));
    }

    #[test]
    fn a_report_is_optional() {
        let mut parts = good();
        parts.report = None;
        assert_eq!(
            decode_course_result(&block(&parts), &CONTEXT)
                .unwrap()
                .report,
            ""
        );
    }

    #[test]
    fn what_is_not_a_block_is_refused() {
        assert!(decode_course_result(&[], &CONTEXT).is_err());
        assert!(decode_course_result(b"RC2P\x01\0\0\0\x81\x01\xFF\xFF\xFF\xFF", &CONTEXT).is_err());
        let too_many = vec![0u8; MAX_OUTPUT_BYTES + 1];
        assert!(
            decode_course_result(&too_many, &CONTEXT)
                .unwrap_err()
                .0
                .contains("more than")
        );
    }

    #[test]
    fn a_missing_or_doubled_record_is_refused() {
        assert!(refused(|p| p.course = None).contains("course"));
        assert!(refused(|p| p.sections = None).contains("sections"));
        assert!(refused(|p| p.places = None).contains("places"));
        assert!(refused(|p| p.banks.clear()).contains("0 banks"));
        assert!(refused(|p| p.banks = vec![bank(0, PREFS_SIZE); MOST_BANKS + 1]).contains("banks"));
        let mut bytes = block(&good());
        let mut w = BlockWriter::new();
        w.record(tag::OUT_REPORT, b"x").unwrap();
        bytes.extend_from_slice(&w.finish()[8..]);
        assert!(
            decode_course_result(&bytes, &CONTEXT)
                .unwrap_err()
                .0
                .contains("twice")
        );
    }

    #[test]
    fn a_bad_course_is_refused_with_its_reason() {
        let why = refused(|p| p.course.as_mut().unwrap().truncate(300));
        assert!(why.contains("not a course file"), "{why}");
    }

    #[test]
    fn a_bank_must_be_exact_and_use_a_sky_the_game_has() {
        assert!(refused(|p| p.banks[0] = bank(0, PREFS_SIZE - 1)).contains("bank"));
        assert!(refused(|p| p.banks[0] = bank(0, PREFS_SIZE + 1)).contains("more than"));
        assert!(refused(|p| p.banks[0] = vec![1, 2]).contains("sky"));
        assert!(refused(|p| p.banks[0] = bank(4, PREFS_SIZE)).contains("sky 4"));
    }

    #[test]
    fn sections_must_be_exact_in_range_and_in_order() {
        assert!(refused(|p| p.sections = Some(vec![1])).contains("count"));
        let mut cut = sections(&[[0, 2, 0]]);
        cut.pop();
        assert!(refused(|p| p.sections = Some(cut)).contains("size"));
        let mut long = sections(&[[0, 2, 0]]);
        long.push(0);
        assert!(refused(|p| p.sections = Some(long)).contains("size"));
        let mut huge = u32::MAX.to_le_bytes().to_vec();
        huge.extend([0; 12]);
        assert!(refused(|p| p.sections = Some(huge)).contains("at most"));
        assert!(refused(|p| p.sections = Some(sections(&[]))).contains("no sections"));
        assert!(refused(|p| p.sections = Some(sections(&[[3, 2, 0]]))).contains("section 0"));
        assert!(refused(|p| p.sections = Some(sections(&[[0, 6, 0]]))).contains("section 0"));
        assert!(
            refused(|p| p.sections = Some(sections(&[[0, 2, 0], [2, 4, 0]]))).contains("section 1")
        );
        assert!(refused(|p| p.sections = Some(sections(&[[0, 2, 2]]))).contains("bank 2"));
    }

    #[test]
    fn places_must_be_a_start_splits_and_a_finish() {
        assert!(refused(|p| p.places = Some(places(&[(0, 0)]))).contains("start, splits"));
        assert!(refused(|p| p.places = Some(places(&[(2, 0), (0, 5)]))).contains("start, splits"));
        assert!(
            refused(|p| p.places = Some(places(&[(0, 0), (0, 2), (2, 5)])))
                .contains("start, splits")
        );
        assert!(refused(|p| p.places = Some(places(&[(0, 0), (3, 2), (2, 5)]))).contains("role 3"));
        assert!(refused(|p| p.places = Some(places(&[(0, 0), (2, 6)]))).contains("past the route"));
        assert!(refused(|p| p.places = Some(places(&[(0, 3), (2, 3)]))).contains("follow"));
        assert!(refused(|p| p.places = Some(places(&[(0, 4), (2, 3)]))).contains("follow"));
        let mut cut = places(&[(0, 0), (2, 5)]);
        cut.pop();
        assert!(refused(|p| p.places = Some(cut)).contains("size"));
        let many: Vec<(u8, u32)> = (0..=MOST_PLACES as u32).map(|n| (1, n)).collect();
        assert!(refused(|p| p.places = Some(places(&many))).contains("at most"));
    }

    #[test]
    fn a_report_is_text_without_control_characters() {
        assert!(refused(|p| p.report = Some(vec![0xFF, 0xFE])).contains("UTF-8"));
        assert!(refused(|p| p.report = Some(b"a\x1b[31m".to_vec())).contains("control"));
        assert!(refused(|p| p.report = Some(b"a\0b".to_vec())).contains("control"));
        assert!(refused(|p| p.report = Some(b"a\tb".to_vec())).contains("control"));
        assert!(refused(|p| p.report = Some(vec![b'x'; MAX_REPORT_BYTES + 1])).contains("report"));
        let mut parts = good();
        parts.report = Some("é ü\n".as_bytes().to_vec());
        assert!(decode_course_result(&block(&parts), &CONTEXT).is_ok());
    }

    #[test]
    fn unknown_records_are_skipped() {
        let mut bytes = block(&good());
        let mut w = BlockWriter::new();
        w.record(0x01F0, &[1, 2, 3]).unwrap();
        bytes.extend_from_slice(&w.finish()[8..]);
        assert!(decode_course_result(&bytes, &CONTEXT).is_ok());
    }

    /// Any bytes at all either decode or are refused: none panics (the fuzz target's property).
    #[test]
    fn corrupted_results_never_panic() {
        let file = block(&good());
        let mut state = 0x9E37_79B9u32;
        for _ in 0..3000 {
            let mut bad = file.clone();
            for _ in 0..1 + state % 4 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let at = (state >> 8) as usize % bad.len();
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                bad[at] = (state >> 24) as u8;
            }
            let cut = (state >> 5) as usize % (bad.len() + 1);
            let _ = decode_course_result(&bad, &CONTEXT);
            let _ = decode_course_result(&bad[..cut], &CONTEXT);
        }
    }

    #[test]
    fn the_input_block_holds_the_stages_and_settings() {
        let stages = [
            StageInput {
                place: 41,
                backwards: false,
            },
            StageInput {
                place: 7,
                backwards: true,
            },
        ];
        let settings = [SettingInput {
            name: "tyres".into(),
            kind: tag::SETTING_CHOICE,
            value: 2,
        }];
        let bytes = course_builder_input(3, &stages, &settings).unwrap();
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(
            block.required(tag::IN_REVISION).unwrap(),
            &3u32.to_le_bytes()
        );
        let listed: Vec<&[u8]> = block.all(tag::IN_STAGE).collect();
        assert_eq!(listed, [&[41, 0, 0, 0, 0][..], &[7, 0, 0, 0, 1][..]]);
        let mut f = Fields::new(block.required(tag::IN_SETTING).unwrap());
        assert_eq!(f.u8(), Some(5));
        assert_eq!(f.bytes(5), Some(&b"tyres"[..]));
        assert_eq!(f.u8(), Some(tag::SETTING_CHOICE));
        assert_eq!(f.i64(), Some(2));
        assert!(f.is_done());
        assert_eq!(bytes, course_builder_input(3, &stages, &settings).unwrap());
    }

    #[test]
    fn a_setting_that_cannot_be_passed_is_refused() {
        let setting = |name: &str, kind| SettingInput {
            name: name.into(),
            kind,
            value: 0,
        };
        assert!(course_builder_input(1, &[], &[setting(&"n".repeat(256), 0)]).is_err());
        assert!(course_builder_input(1, &[], &[setting("é", 0)]).is_err());
        assert!(course_builder_input(1, &[], &[setting("a", 3)]).is_err());
        assert!(course_builder_input(1, &[], &[setting(&"n".repeat(255), 1)]).is_ok());
        let many = vec![
            StageInput {
                place: 1,
                backwards: false
            };
            MAX_INPUT_BYTES / 11 + 1
        ];
        assert!(
            course_builder_input(1, &many, &[])
                .unwrap_err()
                .0
                .contains("more than")
        );
    }

    /// Writes the good course and the good result as seeds for the fuzz targets, into the folder
    /// `RC2K_FUZZ_SEEDS` names. Run with `--ignored`.
    #[test]
    #[ignore = "writes files for the fuzz corpus"]
    fn write_fuzz_seeds() {
        let dir = std::env::var("RC2K_FUZZ_SEEDS").expect("RC2K_FUZZ_SEEDS");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/course"), good_course(6)).unwrap();
        std::fs::write(format!("{dir}/result"), block(&good())).unwrap();
        let input = course_builder_input(
            1,
            &[StageInput {
                place: 41,
                backwards: false,
            }],
            &[SettingInput {
                name: "tyres".into(),
                kind: 2,
                value: 1,
            }],
        )
        .unwrap();
        std::fs::write(format!("{dir}/input"), input).unwrap();
    }
}
