//! The answers to a program's `query` calls: for each topic, the records of what the game has
//! (`content::registry`) and where its menus are.
//!
//! Read-only snapshots, copied at once. Each answer is a block whose records carry the topic's tag
//! and the version the program asked for (or the game's newest, when that is older); a call's
//! queries and bytes are counted against the interface's limits (`Budget`). Nothing is
//! invented: a topic the game does not keep, or has no data for now, is refused, not answered
//! empty.

use super::game_tables::StageTimesMiss;
use super::host::{Queries, QueryFailure};
use super::hud::measure::TextFonts;
use super::interface::hud_words::{HudWords, OwnedResolve};
use super::interface::query::{Query, check_query};
use crate::content::registry::Registry;
use crate::mods::setting_def::{Def, Kind, Value};
use crate::mods::setting_values::Resolved;
use rc2k_program::action::{Mode, StageRef};
use rc2k_program::api::HostError;
use rc2k_program::block::{BlockError, BlockWriter};
use rc2k_program::limits::{
    MAX_NAME_BYTES, MAX_QUERIES_PER_CALL, MAX_QUERIES_PER_INIT, MAX_QUERY_BYTES_PER_CALL,
    MAX_QUERY_BYTES_PER_INIT,
};
use rc2k_program::query::{
    QueryArgs, RECORDS_STAGE_TIMES, RecordRow, STAGE_TIMES_NORMAL, STAGE_TIMES_TIME_TRIAL,
    SettingKind, SettingRecord, TextWidthRecord, Topic,
};
use rc2k_program::wire::Out;
use std::fmt;
use std::sync::Arc;

/// A mod's own settings as the `settings` topic holds them: each declared setting with the value
/// the player has chosen (`values`, in the order of `defs`). Refused: a name longer than the
/// interface allows, or a value that is not one the setting can have.
pub fn own_setting_records(defs: &[Def], values: &Resolved) -> Result<Vec<SettingRecord>, String> {
    // Every name a manifest may give a setting is one a program is told of and may set.
    const _: () = assert!(crate::mods::id::MOST_NAME_LEN <= MAX_NAME_BYTES);
    defs.iter()
        .zip(values)
        .map(|(def, (_, value))| {
            if def.id.len() > MAX_NAME_BYTES {
                return Err(format!(
                    "the setting {} has a name of {} bytes, more than the {MAX_NAME_BYTES} a program is told of",
                    def.id,
                    def.id.len()
                ));
            }
            let (kind, number) = match (&def.kind, value) {
                (Kind::Switch, Value::Switch(on)) => (SettingKind::Switch, i64::from(*on)),
                (Kind::Slider { .. }, Value::Number(n)) => (SettingKind::Slider, *n),
                (Kind::Choice(choices), Value::Choice(id)) => (
                    SettingKind::Choice,
                    choices
                        .iter()
                        .position(|(c, _)| c == id)
                        .map(|n| n as i64)
                        .ok_or_else(|| format!("the setting {} has the value {id}, which is none of its choices", def.id))?,
                ),
                _ => return Err(format!("the setting {} has a value of another kind", def.id)),
            };
            Ok(SettingRecord::new(&def.id, kind, number))
        })
        .collect()
}

/// Everything a query is answered from.
#[derive(Clone, Copy)]
pub struct Content<'a> {
    pub registry: &'a Registry,
    /// The mod's own settings and the game's gameplay options a start may name.
    pub settings: &'a [SettingRecord],
    /// The game's fonts, to measure texts in; none while the game has not set them.
    pub text_fonts: Option<&'a TextFonts>,
}

/// Why a query is not answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerError {
    /// The call has made all the queries it may.
    TooManyQueries(u32),
    /// The answers of the call would be more bytes than it may take.
    TooManyBytes(usize),
    /// An argument the topic does not take.
    BadArguments(Topic, &'static str),
    /// An id the game has none of.
    UnknownId(Topic, String),
    /// A mode number the game has none of.
    UnknownMode(i64),
    /// The game does not keep this now.
    NotKept(Topic),
    /// A record that does not fit its fields.
    Encoding(BlockError),
}

impl fmt::Display for AnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnswerError::TooManyQueries(most) => {
                write!(f, "makes more than the {most} queries a call may")
            }
            AnswerError::TooManyBytes(most) => {
                write!(
                    f,
                    "asks for more than the {most} bytes a call's answers may be"
                )
            }
            AnswerError::BadArguments(topic, why) => {
                write!(f, "asks {topic:?} with arguments that {why}")
            }
            AnswerError::UnknownId(topic, id) => {
                write!(f, "asks {topic:?} for {id}, which is none")
            }
            AnswerError::UnknownMode(code) => write!(f, "asks for mode {code}, which is none"),
            AnswerError::NotKept(topic) => {
                write!(f, "asks {topic:?}, which the game does not keep now")
            }
            AnswerError::Encoding(e) => write!(f, "has an answer that does not fit: {e}"),
        }
    }
}

/// What a call may still ask: how many queries and how many bytes of answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    queries: u32,
    bytes: usize,
    most_queries: u32,
    most_bytes: usize,
}

impl Budget {
    /// A handler's call.
    pub fn per_call() -> Budget {
        Budget::new(MAX_QUERIES_PER_CALL, MAX_QUERY_BYTES_PER_CALL)
    }

    /// The start-up call.
    pub fn per_init() -> Budget {
        Budget::new(MAX_QUERIES_PER_INIT, MAX_QUERY_BYTES_PER_INIT)
    }

    fn new(queries: u32, bytes: usize) -> Budget {
        Budget {
            queries,
            bytes,
            most_queries: queries,
            most_bytes: bytes,
        }
    }

    fn start(&mut self) -> Result<(), AnswerError> {
        self.queries = self
            .queries
            .checked_sub(1)
            .ok_or(AnswerError::TooManyQueries(self.most_queries))?;
        Ok(())
    }

    fn take(&mut self, bytes: usize) -> Result<(), AnswerError> {
        self.bytes = self
            .bytes
            .checked_sub(bytes)
            .ok_or(AnswerError::TooManyBytes(self.most_bytes))?;
        Ok(())
    }

    /// The queries left.
    pub fn queries_left(&self) -> u32 {
        self.queries
    }
}

/// The items of `all` the arguments pick: all with no id, else those named, in the order named.
fn picked<'a, T>(
    topic: Topic,
    args: &QueryArgs,
    all: &'a [T],
    id_of: impl Fn(&T) -> &str,
) -> Result<Vec<&'a T>, AnswerError> {
    if !args.ints.is_empty() {
        return Err(AnswerError::BadArguments(
            topic,
            "name numbers; it takes ids",
        ));
    }
    if args.ids.is_empty() {
        return Ok(all.iter().collect());
    }
    args.ids
        .iter()
        .map(|id| {
            all.iter()
                .find(|item| id_of(item) == id)
                .ok_or_else(|| AnswerError::UnknownId(topic, id.clone()))
        })
        .collect()
}

fn no_arguments(topic: Topic, args: &QueryArgs) -> Result<(), AnswerError> {
    if args.ids.is_empty() && args.ints.is_empty() {
        Ok(())
    } else {
        Err(AnswerError::BadArguments(
            topic,
            "name something; it takes none",
        ))
    }
}

/// The class a table's query keeps: one number, or none for every class.
fn class_of(topic: Topic, args: &QueryArgs) -> Result<Option<u32>, AnswerError> {
    if !args.ids.is_empty() {
        return Err(AnswerError::BadArguments(topic, "name ids"));
    }
    match args.ints[..] {
        [] => Ok(None),
        [class] => u32::try_from(class)
            .map(Some)
            .map_err(|_| AnswerError::BadArguments(topic, "name a class below 0")),
        _ => Err(AnswerError::BadArguments(topic, "name more than one class")),
    }
}

fn block(
    topic: Topic,
    version: u16,
    records: usize,
    mut write: impl FnMut(usize, &mut Out),
) -> Result<Vec<u8>, AnswerError> {
    let mut writer = BlockWriter::new();
    for n in 0..records {
        let mut out = Out::new(version);
        write(n, &mut out);
        writer
            .record_out(topic.answer_tag(), out)
            .map_err(AnswerError::Encoding)?;
    }
    Ok(writer.finish())
}

/// The rows of a stage's best times (`Topic::Records`, table `RECORDS_STAGE_TIMES`): the stage by
/// its number and way (0 forwards, 1 backwards) and the list (0 a rally's times, 1 the time
/// trial's).
fn stage_times(
    topic: Topic,
    place: i64,
    backwards: i64,
    list: i64,
) -> Result<Vec<RecordRow>, AnswerError> {
    let place = u32::try_from(place)
        .map_err(|_| AnswerError::BadArguments(topic, "name a stage by a number below 0"))?;
    let backwards = match backwards {
        0 => false,
        1 => true,
        _ => {
            return Err(AnswerError::BadArguments(
                topic,
                "give a stage's way other than 0 (forwards) or 1 (backwards)",
            ));
        }
    };
    let list = match list {
        STAGE_TIMES_NORMAL | STAGE_TIMES_TIME_TRIAL => list as usize,
        _ => {
            return Err(AnswerError::BadArguments(
                topic,
                "name a list of a stage's times other than 0 (a rally's) or 1 (the time trial's)",
            ));
        }
    };
    let stage = StageRef::new(place, backwards);
    super::game_tables::stage_times(stage, list).map_err(|miss| match miss {
        StageTimesMiss::NoStage => AnswerError::UnknownId(
            topic,
            format!("stage {place}{}", if backwards { " backwards" } else { "" }),
        ),
        StageTimesMiss::NotRead => AnswerError::NotKept(topic),
    })
}

/// Answers `query` from `content`, charging `budget`; the block of its records.
pub fn answer(
    query: &Query,
    content: &Content<'_>,
    budget: &mut Budget,
) -> Result<Vec<u8>, AnswerError> {
    budget.start()?;
    let (topic, version, args) = (query.topic, query.version, &query.args);
    let registry = content.registry;
    let bytes = match topic {
        Topic::Rallies => {
            let items = picked(topic, args, registry.rallies(), |r| &r.id)?;
            block(topic, version, items.len(), |n, out| items[n].write(out))?
        }
        Topic::Stages => {
            let items = picked(topic, args, registry.stages(), |s| &s.id)?;
            block(topic, version, items.len(), |n, out| {
                items[n].record.write(out);
            })?
        }
        Topic::Cars => {
            let items = picked(topic, args, registry.cars(), |c| &c.id)?;
            block(topic, version, items.len(), |n, out| {
                items[n].record.write(out);
            })?
        }
        Topic::Modes => {
            if !args.ids.is_empty() {
                return Err(AnswerError::BadArguments(
                    topic,
                    "name ids; it takes mode numbers",
                ));
            }
            let modes: Vec<_> = if args.ints.is_empty() {
                registry.modes().iter().collect()
            } else {
                args.ints
                    .iter()
                    .map(|&code| {
                        u32::try_from(code)
                            .ok()
                            .and_then(Mode::from_code)
                            .and_then(|mode| registry.mode(mode))
                            .ok_or(AnswerError::UnknownMode(code))
                    })
                    .collect::<Result<_, _>>()?
            };
            block(topic, version, modes.len(), |n, out| modes[n].write(out))?
        }
        Topic::Settings => {
            let items = picked(topic, args, content.settings, |s| &s.name)?;
            block(topic, version, items.len(), |n, out| items[n].write(out))?
        }
        Topic::ServiceTable => {
            let [id] = &args.ids[..] else {
                return Err(AnswerError::BadArguments(
                    topic,
                    "do not name exactly one car",
                ));
            };
            if !args.ints.is_empty() {
                return Err(AnswerError::BadArguments(topic, "name numbers"));
            }
            let table = super::service_tables::table_of(id).ok_or(AnswerError::BadArguments(
                topic,
                "name a car with no service table",
            ))?;
            block(topic, version, 1, |_, out| table.write(out))?
        }
        Topic::Mods => {
            no_arguments(topic, args)?;
            let mods = super::game_tables::mods();
            block(topic, version, mods.len(), |n, out| mods[n].write(out))?
        }
        Topic::Records => {
            if !args.ids.is_empty() {
                return Err(AnswerError::BadArguments(topic, "name ids"));
            }
            let rows = match args.ints[..] {
                [RECORDS_STAGE_TIMES, place, backwards, list] => {
                    stage_times(topic, place, backwards, list)?
                }
                [table, group] => {
                    super::game_tables::records(table, group).ok_or(AnswerError::NotKept(topic))?
                }
                _ => {
                    return Err(AnswerError::BadArguments(
                        topic,
                        "do not name a table and a group, or a stage's times",
                    ));
                }
            };
            block(topic, version, rows.len(), |n, out| rows[n].write(out))?
        }
        Topic::Standings => {
            let class = class_of(topic, args)?;
            let rows = super::game_tables::standings(class).ok_or(AnswerError::NotKept(topic))?;
            block(topic, version, rows.len(), |n, out| rows[n].write(out))?
        }
        Topic::Ranking => {
            let class = class_of(topic, args)?;
            let rows = super::game_tables::ranking(class).ok_or(AnswerError::NotKept(topic))?;
            block(topic, version, rows.len(), |n, out| rows[n].write(out))?
        }
        Topic::ArcadeLevels => {
            no_arguments(topic, args)?;
            let rows = super::game_tables::arcade_levels();
            block(topic, version, rows.len(), |n, out| rows[n].write(out))?
        }
        Topic::GameOptions => {
            no_arguments(topic, args)?;
            let rows = super::game_tables::options();
            block(topic, version, rows.len(), |n, out| rows[n].write(out))?
        }
        Topic::Bindings => {
            no_arguments(topic, args)?;
            let rows = super::game_tables::bindings();
            block(topic, version, rows.len(), |n, out| rows[n].write(out))?
        }
        Topic::Slots => {
            let [kind] = args.ints[..] else {
                return Err(AnswerError::BadArguments(
                    topic,
                    "do not name the kind of list",
                ));
            };
            if !args.ids.is_empty() {
                return Err(AnswerError::BadArguments(topic, "name ids"));
            }
            let rows = super::game_tables::slots(kind).ok_or(AnswerError::NotKept(topic))?;
            block(topic, version, rows.len(), |n, out| rows[n].write(out))?
        }
        Topic::TextWidth => {
            let fonts = content.text_fonts.ok_or(AnswerError::NotKept(topic))?;
            let [font] = args.ints[..] else {
                return Err(AnswerError::BadArguments(
                    topic,
                    "do not name exactly one font number",
                ));
            };
            if args.ids.is_empty() {
                return Err(AnswerError::BadArguments(topic, "name no text"));
            }
            let font = u8::try_from(font)
                .map_err(|_| AnswerError::BadArguments(topic, "name a font that is none"))?;
            let widths = args
                .ids
                .iter()
                .map(|text| {
                    fonts
                        .thousandths(font, text)
                        .map(|thousandths| TextWidthRecord { thousandths })
                        .ok_or(AnswerError::BadArguments(
                            topic,
                            "name a font that is none, or a text the font cannot measure",
                        ))
                })
                .collect::<Result<Vec<_>, _>>()?;
            block(topic, version, widths.len(), |n, out| widths[n].write(out))?
        }
    };
    budget.take(bytes.len())?;
    Ok(bytes)
}

/// Everything the queries of one mod's program are answered from, taken once and shared by the
/// calls (`QueryService`): so every query of a call sees the same game.
pub struct Sources {
    registry: Registry,
    settings: Vec<SettingRecord>,
}

impl Sources {
    pub fn new(registry: Registry, settings: Vec<SettingRecord>) -> Self {
        Self { registry, settings }
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// The answer to `query`, charged to `budget`.
    pub fn answer(&self, query: &Query, budget: &mut Budget) -> Result<Vec<u8>, AnswerError> {
        let text_fonts = super::hud::measure::fonts();
        let content = Content {
            registry: &self.registry,
            settings: &self.settings,
            text_fonts: text_fonts.as_deref(),
        };
        answer(query, &content, budget)
    }
}

/// The code a program sees for an answer that is refused.
fn code_of(e: &AnswerError) -> HostError {
    match e {
        AnswerError::TooManyQueries(_) | AnswerError::TooManyBytes(_) => HostError::Quota,
        AnswerError::BadArguments(..) | AnswerError::UnknownMode(_) => HostError::BadArgument,
        AnswerError::UnknownId(..) => HostError::NotFound,
        AnswerError::NotKept(_) => HostError::NotKept,
        AnswerError::Encoding(_) => HostError::TooBig,
    }
}

/// The `query` import's answerer for one instance: checks the query, answers
/// from the shared sources and counts the call's queries and bytes (the start-up call has the
/// larger budget).
pub struct QueryService {
    sources: Arc<Sources>,
    budget: Budget,
    /// The words of the mod's texts, for the keys a text-width ask names.
    words: Option<TextWords>,
}

/// The mod's texts in the player's language, and the keys looked up so far.
struct TextWords {
    resolve: OwnedResolve,
    kept: HudWords,
}

impl QueryService {
    pub fn new(sources: Arc<Sources>) -> Self {
        Self {
            sources,
            budget: Budget::per_call(),
            words: None,
        }
    }

    /// The service for a mod that has texts: a `text:<key>` a text-width ask names is measured as
    /// the words `resolve` gives, the ones its HUD draws.
    pub fn with_texts(mut self, resolve: OwnedResolve) -> Self {
        self.words = Some(TextWords {
            resolve,
            kept: HudWords::default(),
        });
        self
    }
}

impl Queries for QueryService {
    fn begin_call(&mut self, setup: bool) {
        self.budget = if setup {
            Budget::per_init()
        } else {
            Budget::per_call()
        };
    }

    fn query(&mut self, topic: u32, version: u32, args: &[u8]) -> Result<Vec<u8>, QueryFailure> {
        let mut query = check_query(topic, version, args).map_err(|e| QueryFailure {
            error: HostError::BadArgument,
            why: format!("a query that {e}"),
        })?;
        if query.topic == Topic::TextWidth
            && let Some(texts) = &mut self.words
        {
            for text in &mut query.args.ids {
                let words = texts
                    .kept
                    .words(text, true, &*texts.resolve)
                    .map_err(|why| QueryFailure {
                        error: HostError::BadArgument,
                        why: format!("a query that {why}"),
                    })?;
                if let Some(words) = words {
                    *text = words.to_owned();
                }
            }
        }
        self.sources
            .answer(&query, &mut self.budget)
            .map_err(|e| QueryFailure {
                error: code_of(&e),
                why: format!("a query that {e}"),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::registry::{GameCar, GameContent, GameStage, ModRows};
    use rc2k_program::block::Block;
    use rc2k_program::query::{CarRecord, RallyRecord, StageRecord};
    use rc2k_program::wire::Rec;

    fn registry() -> Registry {
        let game = GameContent {
            rally_names: (0..6).map(|n| format!("Rally {n}")).collect(),
            stages: (0..36)
                .map(|n| GameStage {
                    name: format!("Stage {n}"),
                    length_hundredth_miles: 500,
                })
                .collect(),
            cars: (0..34)
                .map(|n| GameCar {
                    name: format!("Car {n}"),
                    class: 1,
                    drive_kind: 0,
                    power_tenths_bhp: 3000,
                    weight_tenths_lb: 22_000,
                })
                .collect(),
        };
        Registry::build(&game, &ModRows::default()).unwrap()
    }

    fn query(topic: Topic, ids: &[&str], ints: &[i64]) -> Query {
        Query {
            topic,
            version: 1,
            args: QueryArgs {
                ids: ids.iter().map(|s| (*s).to_owned()).collect(),
                ints: ints.to_vec(),
            },
        }
    }

    fn records(bytes: &[u8]) -> Vec<Vec<u8>> {
        Block::parse(bytes)
            .unwrap()
            .records()
            .map(|r| r.data.to_vec())
            .collect()
    }

    fn content(registry: &Registry) -> Content<'_> {
        Content {
            registry,
            settings: &[],
            text_fonts: None,
        }
    }

    #[test]
    fn the_content_topics_answer_with_the_registrys_records() {
        let registry = registry();
        let content = content(&registry);
        let mut budget = Budget::per_call();
        let rallies = answer(&query(Topic::Rallies, &[], &[]), &content, &mut budget).unwrap();
        let read: Vec<RallyRecord> = records(&rallies)
            .iter()
            .map(|r| RallyRecord::read(&mut Rec::open(r).unwrap().fields).unwrap())
            .collect();
        assert_eq!(read, registry.rallies());
        let stages = answer(
            &query(Topic::Stages, &["game:7"], &[]),
            &content,
            &mut budget,
        )
        .unwrap();
        let read: Vec<StageRecord> = records(&stages)
            .iter()
            .map(|r| StageRecord::read(&mut Rec::open(r).unwrap().fields).unwrap())
            .collect();
        assert_eq!(read, vec![registry.stage("game:7").unwrap().record.clone()]);
        let cars = answer(
            &query(Topic::Cars, &["game:2", "game:0"], &[]),
            &content,
            &mut budget,
        )
        .unwrap();
        let read: Vec<CarRecord> = records(&cars)
            .iter()
            .map(|r| CarRecord::read(&mut Rec::open(r).unwrap().fields).unwrap())
            .collect();
        assert_eq!(
            read.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["game:2", "game:0"]
        );
        let modes = answer(&query(Topic::Modes, &[], &[2]), &content, &mut budget).unwrap();
        assert_eq!(records(&modes).len(), 1);
    }

    #[test]
    fn what_the_game_does_not_have_or_keep_is_refused() {
        let registry = registry();
        let content = content(&registry);
        let mut budget = Budget::per_call();
        let asked = |q: Query, budget: &mut Budget| answer(&q, &content, budget).unwrap_err();
        assert_eq!(
            asked(query(Topic::Rallies, &["game:9"], &[]), &mut budget),
            AnswerError::UnknownId(Topic::Rallies, "game:9".into())
        );
        assert_eq!(
            asked(query(Topic::Modes, &[], &[9]), &mut budget),
            AnswerError::UnknownMode(9)
        );
        assert_eq!(
            asked(query(Topic::TextWidth, &["x"], &[0]), &mut budget),
            AnswerError::NotKept(Topic::TextWidth)
        );
        assert!(matches!(
            asked(query(Topic::Mods, &["x"], &[]), &mut budget),
            AnswerError::BadArguments(..)
        ));
        assert!(matches!(
            asked(query(Topic::Cars, &[], &[1]), &mut budget),
            AnswerError::BadArguments(..)
        ));
    }

    #[test]
    fn the_settings_topic_answers_from_what_is_given() {
        let registry = registry();
        let settings = [SettingRecord::new("damage", SettingKind::Switch, 1)];
        let content = Content {
            registry: &registry,
            settings: &settings,
            text_fonts: None,
        };
        let mut budget = Budget::per_init();
        let n = |topic, ids: &[&str], ints: &[i64], budget: &mut Budget| {
            records(&answer(&query(topic, ids, ints), &content, budget).unwrap()).len()
        };
        assert_eq!(n(Topic::Settings, &["damage"], &[], &mut budget), 1);
    }

    #[test]
    fn a_call_is_held_to_its_queries_and_bytes() {
        let registry = registry();
        let content = content(&registry);
        let q = query(Topic::Modes, &[], &[]);
        let mut budget = Budget::per_call();
        for _ in 0..MAX_QUERIES_PER_CALL {
            answer(&q, &content, &mut budget).unwrap();
        }
        assert_eq!(budget.queries_left(), 0);
        assert_eq!(
            answer(&q, &content, &mut budget),
            Err(AnswerError::TooManyQueries(MAX_QUERIES_PER_CALL))
        );
        // The stages are 36 records: 256 KB of them is not reached, a budget of a few bytes is.
        let mut small = Budget::new(8, 10);
        assert_eq!(
            answer(&query(Topic::Stages, &[], &[]), &content, &mut small),
            Err(AnswerError::TooManyBytes(10))
        );
        assert!(Budget::per_init().queries_left() > Budget::per_call().queries_left());
    }

    #[test]
    fn a_setting_of_the_longest_name_a_manifest_takes_is_told_and_may_be_set() {
        let name = "s".repeat(crate::mods::id::MOST_NAME_LEN);
        assert!(crate::mods::id::check_name(&name).is_ok());
        let defs = vec![Def {
            id: name.clone(),
            label: "Long".into(),
            kind: Kind::Switch,
            default: Value::Switch(false),
            changes_play: false,
        }];
        let values: Resolved = vec![(name.clone(), Value::Switch(true))];
        let told = own_setting_records(&defs, &values).unwrap();
        assert_eq!(told[0].name, name);
        assert!(crate::programs::interface::text::check_name("a setting name", &name).is_ok());
    }

    #[test]
    fn a_mods_settings_are_told_with_their_kinds() {
        let defs = vec![
            Def {
                id: "night".into(),
                label: "Night".into(),
                kind: Kind::Switch,
                default: Value::Switch(false),
                changes_play: false,
            },
            Def {
                id: "length".into(),
                label: "Length".into(),
                kind: Kind::Slider {
                    min: 1,
                    max: 9,
                    step: 2,
                },
                default: Value::Number(1),
                changes_play: false,
            },
            Def {
                id: "season".into(),
                label: "Season".into(),
                kind: Kind::Choice(vec![
                    ("dry".into(), "Dry".into()),
                    ("wet".into(), "Wet".into()),
                ]),
                default: Value::Choice("dry".into()),
                changes_play: false,
            },
        ];
        let values: Resolved = vec![
            ("night".into(), Value::Switch(true)),
            ("length".into(), Value::Number(5)),
            ("season".into(), Value::Choice("wet".into())),
        ];
        let told = own_setting_records(&defs, &values).unwrap();
        let held: Vec<_> = told
            .iter()
            .map(|s| (s.name.as_str(), s.kind, s.value))
            .collect();
        assert_eq!(
            held,
            [
                ("night", SettingKind::Switch, 1),
                ("length", SettingKind::Slider, 5),
                ("season", SettingKind::Choice, 1)
            ]
        );
        let wrong: Resolved = vec![
            ("night".into(), Value::Number(1)),
            ("length".into(), Value::Number(5)),
            ("season".into(), Value::Choice("wet".into())),
        ];
        assert!(own_setting_records(&defs, &wrong).is_err());
        let missing: Resolved = vec![
            ("night".into(), Value::Switch(true)),
            ("length".into(), Value::Number(5)),
            ("season".into(), Value::Choice("snow".into())),
        ];
        assert!(own_setting_records(&defs, &missing).is_err());
    }

    #[test]
    fn the_games_tables_are_answered_filtered_and_refused_when_not_held() {
        use super::super::game_tables::{self as held, StageTimes, Tables};
        use rc2k_program::query::{ModRecord, StandingRow};
        let standing = |class| StandingRow {
            position: 1,
            name: "A".into(),
            nation: 0,
            car: String::new(),
            class,
            own: false,
            overall: [0; 7],
            stages: [0; 7],
        };
        // The only test that sets the shared tables.
        held::set(Tables {
            mods: vec![ModRecord {
                id: "m".into(),
                name: "M".into(),
                version: "1.0.0".into(),
                author: String::new(),
                enabled: true,
                in_force: true,
            }],
            scores: vec![
                Some(vec![RecordRow {
                    name: "X".into(),
                    figure: 5,
                    nation: 1,
                    car: "game:1".into(),
                    own: false,
                }]),
                None,
            ],
            stage_times: vec![StageTimes {
                stage: StageRef::new(41, true),
                lists: [
                    Some(vec![
                        RecordRow {
                            name: "A".into(),
                            figure: 30_000,
                            nation: 2,
                            car: "game:0".into(),
                            own: true,
                        },
                        RecordRow {
                            name: "B".into(),
                            figure: 31_000,
                            nation: 2,
                            car: String::new(),
                            own: false,
                        },
                    ]),
                    None,
                ],
            }],
            standings: Some(vec![standing(0), standing(1), standing(1)]),
            arcade_levels: vec![rc2k_program::query::ArcadeLevelRecord {
                level: 1,
                name: "L".into(),
                stages: 6,
                open: true,
                records_key: "arcade:1".into(),
            }],
            bindings: vec![rc2k_program::query::BindingRecord {
                action: "left".into(),
                key: "Left".into(),
            }],
            savegames: Some(vec![rc2k_program::query::SlotRecord {
                slot: 0,
                name: String::new(),
                date: String::new(),
                taken: false,
                writable: true,
            }]),
            ..Tables::default()
        });
        let registry = registry();
        let content = content(&registry);
        let ask = |topic, ints: &[i64]| {
            answer(&query(topic, &[], ints), &content, &mut Budget::per_call())
        };
        let count = |bytes: Vec<u8>, topic: Topic| {
            rc2k_program::block::Block::parse(&bytes)
                .unwrap()
                .all(topic.answer_tag())
                .count()
        };
        assert_eq!(count(ask(Topic::Mods, &[]).unwrap(), Topic::Mods), 1);
        assert!(ask(Topic::Mods, &[1]).is_err());
        assert_eq!(
            count(ask(Topic::Records, &[0, 0]).unwrap(), Topic::Records),
            1
        );
        assert_eq!(
            ask(Topic::Records, &[0, 1]),
            Err(AnswerError::NotKept(Topic::Records))
        );
        assert_eq!(
            ask(Topic::Records, &[1, 0]),
            Err(AnswerError::NotKept(Topic::Records))
        );
        assert!(matches!(
            ask(Topic::Records, &[0]),
            Err(AnswerError::BadArguments(..))
        ));
        // A stage's best times: by the stage's number and way, and the list.
        assert_eq!(
            count(ask(Topic::Records, &[2, 41, 1, 0]).unwrap(), Topic::Records),
            2
        );
        assert_eq!(
            ask(Topic::Records, &[2, 41, 1, 1]),
            Err(AnswerError::NotKept(Topic::Records))
        );
        assert!(matches!(
            ask(Topic::Records, &[2, 41, 0, 0]),
            Err(AnswerError::UnknownId(Topic::Records, _))
        ));
        for wrong in [[2, 41, 2, 0], [2, 41, 1, 2], [2, -1, 0, 0]] {
            assert!(matches!(
                ask(Topic::Records, &wrong),
                Err(AnswerError::BadArguments(..))
            ));
        }
        assert!(matches!(
            ask(Topic::Records, &[2, 41, 1]),
            Err(AnswerError::BadArguments(..))
        ));
        assert_eq!(
            count(ask(Topic::Standings, &[]).unwrap(), Topic::Standings),
            3
        );
        assert_eq!(
            count(ask(Topic::Standings, &[1]).unwrap(), Topic::Standings),
            2
        );
        assert!(ask(Topic::Standings, &[-1]).is_err());
        assert!(ask(Topic::Standings, &[1, 2]).is_err());
        assert_eq!(
            ask(Topic::Ranking, &[]),
            Err(AnswerError::NotKept(Topic::Ranking))
        );
        assert_eq!(
            count(ask(Topic::ArcadeLevels, &[]).unwrap(), Topic::ArcadeLevels),
            1
        );
        assert!(ask(Topic::ArcadeLevels, &[1]).is_err());
        assert_eq!(
            count(ask(Topic::Bindings, &[]).unwrap(), Topic::Bindings),
            1
        );
        assert_eq!(
            count(ask(Topic::GameOptions, &[]).unwrap(), Topic::GameOptions),
            0
        );
        assert_eq!(count(ask(Topic::Slots, &[0]).unwrap(), Topic::Slots), 1);
        // A list the game does not hold, or that is no list, or a query naming none.
        assert_eq!(
            ask(Topic::Slots, &[1]),
            Err(AnswerError::NotKept(Topic::Slots))
        );
        assert_eq!(
            ask(Topic::Slots, &[2]),
            Err(AnswerError::NotKept(Topic::Slots))
        );
        assert!(matches!(
            ask(Topic::Slots, &[]),
            Err(AnswerError::BadArguments(..))
        ));
        held::set(Tables::default());
    }

    #[test]
    fn text_widths_are_answered_in_the_order_asked_and_widest_is_found_by_comparing() {
        use crate::programs::hud::measure::FontMetrics;
        use crate::strings::text::Font;
        let mut table: Vec<u8> = (0..3u32).flat_map(|i| (12 + i * 4).to_le_bytes()).collect();
        for w in [5u8, 6, 7] {
            table.extend_from_slice(&[0, 0, w, 0]);
        }
        let font = FontMetrics::new(
            Font {
                first_char: b'A',
                last_char: b'C',
                spacing: 1,
                line_height: 10,
                ..Font::default()
            },
            Arc::new(table),
            0,
        );
        let fonts = TextFonts::new([font.clone(), font]);
        let registry = registry();
        let measuring = Content {
            text_fonts: Some(&fonts),
            ..content(&registry)
        };
        let ask = |ids: &[&str], ints: &[i64]| {
            answer(
                &query(Topic::TextWidth, ids, ints),
                &measuring,
                &mut Budget::per_call(),
            )
        };
        let widths = |bytes: Vec<u8>| -> Vec<u32> {
            rc2k_program::block::Block::parse(&bytes)
                .unwrap()
                .all(Topic::TextWidth.answer_tag())
                .map(|data| {
                    let mut rec = rc2k_program::wire::Rec::open(data).unwrap();
                    TextWidthRecord::read(&mut rec.fields).unwrap().thousandths
                })
                .collect()
        };
        assert_eq!(
            widths(ask(&["ABC", "AB", "A"], &[1]).unwrap()),
            [2000, 1200, 500]
        );
        assert!(matches!(
            ask(&["A"], &[]),
            Err(AnswerError::BadArguments(..))
        ));
        assert!(matches!(
            ask(&["A"], &[0, 1]),
            Err(AnswerError::BadArguments(..))
        ));
        assert!(matches!(
            ask(&["A"], &[2]),
            Err(AnswerError::BadArguments(..))
        ));
        assert!(matches!(
            ask(&["A"], &[-1]),
            Err(AnswerError::BadArguments(..))
        ));
        assert!(matches!(ask(&[], &[0]), Err(AnswerError::BadArguments(..))));
        // Before the game has its fonts there is nothing to measure in.
        let none = content(&registry);
        assert_eq!(
            answer(
                &query(Topic::TextWidth, &["A"], &[0]),
                &none,
                &mut Budget::per_call()
            ),
            Err(AnswerError::NotKept(Topic::TextWidth))
        );
    }

    #[test]
    fn the_service_answers_by_class_and_budget_and_names_why_it_refuses() {
        let sources = Arc::new(Sources::new(registry(), Vec::new()));
        let args = |ids: &[&str]| {
            let mut out = Out::new(1);
            QueryArgs {
                ids: ids.iter().map(|s| (*s).to_owned()).collect(),
                ints: Vec::new(),
            }
            .write(&mut out);
            out.finish().unwrap()
        };
        let mut service = QueryService::new(sources.clone());
        service.begin_call(false);
        let rallies = service.query(Topic::Rallies.code(), 1, &args(&[])).unwrap();
        assert_eq!(records(&rallies).len(), 6);
        let refused = |e: Result<Vec<u8>, QueryFailure>| e.unwrap_err();
        assert_eq!(
            refused(service.query(99, 1, &args(&[]))).error,
            HostError::BadArgument
        );
        assert_eq!(
            refused(service.query(Topic::Rallies.code(), 1, &args(&["game:99"]))).error,
            HostError::NotFound
        );
        service.begin_call(false);
        assert!(service.query(Topic::Mods.code(), 1, &args(&[])).is_ok());
        // The call's queries are counted; the set-up has more; a new call starts again.
        service.begin_call(false);
        for _ in 0..MAX_QUERIES_PER_CALL {
            service
                .query(Topic::Rallies.code(), 1, &args(&["game:0"]))
                .unwrap();
        }
        let over = refused(service.query(Topic::Rallies.code(), 1, &args(&["game:0"])));
        assert_eq!(over.error, HostError::Quota);
        assert!(over.why.contains("queries"), "{}", over.why);
        service.begin_call(true);
        for _ in 0..MAX_QUERIES_PER_CALL + 1 {
            service
                .query(Topic::Rallies.code(), 1, &args(&["game:0"]))
                .unwrap();
        }
        service.begin_call(false);
        assert!(
            service
                .query(Topic::Rallies.code(), 1, &args(&["game:0"]))
                .is_ok()
        );
    }
}
