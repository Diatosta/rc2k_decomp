//! The unlock conditions a mod without code writes in its manifest: a closed grammar the game
//! evaluates itself.
//!
//! ```toml
//! when = { all = [
//!     { rally_finished = "game:2", position_at_most = 3 },
//!     { not = { flag = "cheated" } },
//!     { any = [ { mod_installed = "wales_pack" }, { stage_time_under = { stage = "game:5", seconds = 90.5 } } ] },
//! ] }
//! ```
//!
//! A condition is a table with one of the keys below (`rally_finished` may carry its two
//! qualifiers). Anything else (an unknown key, a wrong type, a value out of range, too deep or too
//! big a tree) is refused with the path to it, never ignored.

use std::fmt;

/// The most nested levels of `all` / `any` / `not`.
pub const MAX_DEPTH: usize = 8;
/// The most conditions of one tree, leaves and combinators together.
pub const MAX_NODES: usize = 64;
/// The longest list of an `all` or an `any`.
pub const MAX_LIST: usize = 32;
/// The longest id or flag name, in bytes.
pub const MAX_NAME_BYTES: usize = 64;
/// The longest time a stage condition may name, in seconds.
pub const MAX_SECONDS: f64 = 86_400.0;
/// The worst position a condition may name.
pub const MAX_POSITION: u8 = 8;

/// A condition.
#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    /// Every one holds (at least one given).
    All(Vec<Condition>),
    /// At least one holds (at least one given).
    Any(Vec<Condition>),
    Not(Box<Condition>),
    /// The player finished the rally (by id), at the position and with the points if given.
    RallyFinished {
        rally: String,
        position_at_most: Option<u8>,
        points_at_least: Option<u32>,
    },
    /// The player's best time on the stage (by id) is under this many milliseconds.
    StageTimeUnder {
        stage: String,
        millis: u32,
    },
    /// A flag in the mod's own store is set.
    Flag(String),
    /// The mod (by id) is installed.
    ModInstalled(String),
}

/// What a rally's progress is, as a condition sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RallyFacts {
    /// The best position the player has finished at (1 is first).
    pub best_position: u8,
    pub points: u32,
}

/// What the game knows, for a condition to be evaluated against.
pub trait Facts {
    /// The player's results in the rally, if they finished it.
    fn rally_finished(&self, rally: &str) -> Option<RallyFacts>;
    /// The player's best time on the stage, in milliseconds.
    fn stage_best_ms(&self, stage: &str) -> Option<u32>;
    fn flag(&self, name: &str) -> bool;
    fn mod_installed(&self, id: &str) -> bool;
}

impl Condition {
    /// Whether the condition holds.
    pub fn holds(&self, facts: &dyn Facts) -> bool {
        match self {
            Condition::All(list) => list.iter().all(|c| c.holds(facts)),
            Condition::Any(list) => list.iter().any(|c| c.holds(facts)),
            Condition::Not(c) => !c.holds(facts),
            Condition::RallyFinished {
                rally,
                position_at_most,
                points_at_least,
            } => facts.rally_finished(rally).is_some_and(|f| {
                position_at_most.is_none_or(|p| f.best_position != 0 && f.best_position <= p)
                    && points_at_least.is_none_or(|p| f.points >= p)
            }),
            Condition::StageTimeUnder { stage, millis } => {
                facts.stage_best_ms(stage).is_some_and(|t| t < *millis)
            }
            Condition::Flag(name) => facts.flag(name),
            Condition::ModInstalled(id) => facts.mod_installed(id),
        }
    }

    /// Reads a condition from a manifest's value.
    pub fn from_toml(value: &toml::Value) -> Result<Condition, BadCondition> {
        let mut nodes = 0;
        parse(value, "when", 1, &mut nodes)
    }

    /// Reads a condition from TOML text that is one condition (a table).
    pub fn from_text(text: &str) -> Result<Condition, BadCondition> {
        let value: toml::Value = text
            .parse::<toml::Table>()
            .map(toml::Value::Table)
            .map_err(|e| BadCondition {
                path: "when".into(),
                why: format!("is not TOML: {}", e.message()),
            })?;
        Self::from_toml(&value)
    }
}

/// Why a condition is refused: where, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadCondition {
    pub path: String,
    pub why: String,
}

impl fmt::Display for BadCondition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.path, self.why)
    }
}

fn bad(path: &str, why: impl Into<String>) -> BadCondition {
    BadCondition {
        path: path.to_string(),
        why: why.into(),
    }
}

fn name(value: &toml::Value, path: &str) -> Result<String, BadCondition> {
    let text = value.as_str().ok_or_else(|| bad(path, "is not text"))?;
    let plain = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '.' | ':' | '/' | '-');
    if text.is_empty() || text.len() > MAX_NAME_BYTES || !text.chars().all(plain) {
        return Err(bad(
            path,
            format!(
                "is {text:?}, not a plain name of 1 to {MAX_NAME_BYTES} lowercase letters, digits and _ . : / -"
            ),
        ));
    }
    Ok(text.to_string())
}

fn whole(value: &toml::Value, path: &str, most: i64) -> Result<i64, BadCondition> {
    match value.as_integer() {
        Some(n) if (0..=most).contains(&n) => Ok(n),
        Some(n) => Err(bad(path, format!("is {n}, not 0 to {most}"))),
        None => Err(bad(path, "is not a whole number")),
    }
}

fn parse(
    value: &toml::Value,
    path: &str,
    depth: usize,
    nodes: &mut usize,
) -> Result<Condition, BadCondition> {
    *nodes += 1;
    if *nodes > MAX_NODES {
        return Err(bad(
            path,
            format!("is past the {MAX_NODES} conditions a tree may have"),
        ));
    }
    if depth > MAX_DEPTH {
        return Err(bad(path, format!("is nested deeper than {MAX_DEPTH}")));
    }
    let table = value
        .as_table()
        .ok_or_else(|| bad(path, "is not a table"))?;
    let at = |key: &str| format!("{path}.{key}");
    let only = |key: &str, allowed: &[&str]| -> Result<(), BadCondition> {
        match table
            .keys()
            .find(|k| *k != key && !allowed.contains(&k.as_str()))
        {
            Some(extra) => Err(bad(&at(extra), "is not allowed beside it")),
            None => Ok(()),
        }
    };
    let keys: Vec<&str> = [
        "all",
        "any",
        "not",
        "rally_finished",
        "stage_time_under",
        "flag",
        "mod_installed",
    ]
    .into_iter()
    .filter(|k| table.contains_key(*k))
    .collect();
    let [key] = keys[..] else {
        return Err(bad(
            path,
            if keys.is_empty() {
                "has none of all, any, not, rally_finished, stage_time_under, flag, mod_installed"
            } else {
                "has more than one of all, any, not, rally_finished, stage_time_under, flag, mod_installed"
            },
        ));
    };
    let inner = &table[key];
    match key {
        "all" | "any" => {
            only(key, &[])?;
            let list = inner
                .as_array()
                .ok_or_else(|| bad(&at(key), "is not a list"))?;
            if list.is_empty() || list.len() > MAX_LIST {
                return Err(bad(
                    &at(key),
                    format!("has {} conditions, not 1 to {MAX_LIST}", list.len()),
                ));
            }
            let mut items = Vec::new();
            for (n, item) in list.iter().enumerate() {
                items.push(parse(item, &format!("{}[{n}]", at(key)), depth + 1, nodes)?);
            }
            Ok(if key == "all" {
                Condition::All(items)
            } else {
                Condition::Any(items)
            })
        }
        "not" => {
            only(key, &[])?;
            Ok(Condition::Not(Box::new(parse(
                inner,
                &at(key),
                depth + 1,
                nodes,
            )?)))
        }
        "rally_finished" => {
            only(key, &["position_at_most", "points_at_least"])?;
            let position_at_most = table
                .get("position_at_most")
                .map(|v| whole(v, &at("position_at_most"), i64::from(MAX_POSITION)))
                .transpose()?
                .map(|n| n as u8);
            if position_at_most == Some(0) {
                return Err(bad(&at("position_at_most"), "is 0: first place is 1"));
            }
            let points_at_least = table
                .get("points_at_least")
                .map(|v| whole(v, &at("points_at_least"), i64::from(u32::MAX)))
                .transpose()?
                .map(|n| n as u32);
            Ok(Condition::RallyFinished {
                rally: name(inner, &at(key))?,
                position_at_most,
                points_at_least,
            })
        }
        "stage_time_under" => {
            only(key, &[])?;
            let t = inner
                .as_table()
                .ok_or_else(|| bad(&at(key), "is not a table of stage and seconds"))?;
            if let Some(extra) = t.keys().find(|k| *k != "stage" && *k != "seconds") {
                return Err(bad(
                    &format!("{}.{extra}", at(key)),
                    "is not stage or seconds",
                ));
            }
            let stage = name(
                t.get("stage")
                    .ok_or_else(|| bad(&at(key), "has no stage"))?,
                &format!("{}.stage", at(key)),
            )?;
            let seconds_path = format!("{}.seconds", at(key));
            let seconds = match t
                .get("seconds")
                .ok_or_else(|| bad(&at(key), "has no seconds"))?
            {
                toml::Value::Float(f) => *f,
                toml::Value::Integer(n) => *n as f64,
                _ => return Err(bad(&seconds_path, "is not a number")),
            };
            if !(seconds.is_finite() && seconds > 0.0 && seconds <= MAX_SECONDS) {
                return Err(bad(
                    &seconds_path,
                    format!("is {seconds}, not above 0 and up to {MAX_SECONDS}"),
                ));
            }
            Ok(Condition::StageTimeUnder {
                stage,
                millis: (seconds * 1000.0).round() as u32,
            })
        }
        "flag" => {
            only(key, &[])?;
            Ok(Condition::Flag(name(inner, &at(key))?))
        }
        _ => {
            only(key, &[])?;
            Ok(Condition::ModInstalled(name(inner, &at(key))?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[derive(Default)]
    struct World {
        rallies: HashMap<&'static str, RallyFacts>,
        times: HashMap<&'static str, u32>,
        flags: HashSet<&'static str>,
        mods: HashSet<&'static str>,
    }

    impl Facts for World {
        fn rally_finished(&self, rally: &str) -> Option<RallyFacts> {
            self.rallies.get(rally).copied()
        }
        fn stage_best_ms(&self, stage: &str) -> Option<u32> {
            self.times.get(stage).copied()
        }
        fn flag(&self, name: &str) -> bool {
            self.flags.contains(name)
        }
        fn mod_installed(&self, id: &str) -> bool {
            self.mods.contains(id)
        }
    }

    fn parse_text(text: &str) -> Result<Condition, BadCondition> {
        Condition::from_text(text)
    }

    #[test]
    fn the_documented_example_parses_and_evaluates() {
        let c = parse_text(
            r#"all = [
                { rally_finished = "game:2", position_at_most = 3 },
                { not = { flag = "cheated" } },
                { any = [ { mod_installed = "wales_pack" }, { stage_time_under = { stage = "game:5", seconds = 90.5 } } ] },
            ]"#,
        )
        .unwrap();
        let mut world = World::default();
        assert!(!c.holds(&world));
        world.rallies.insert(
            "game:2",
            RallyFacts {
                best_position: 3,
                points: 10,
            },
        );
        assert!(!c.holds(&world), "no second branch yet");
        world.times.insert("game:5", 90_499);
        assert!(c.holds(&world));
        world.times.insert("game:5", 90_500);
        assert!(!c.holds(&world), "under means below");
        world.mods.insert("wales_pack");
        assert!(c.holds(&world));
        world.flags.insert("cheated");
        assert!(!c.holds(&world));
    }

    #[test]
    fn rally_qualifiers_are_checked() {
        let c = parse_text(
            r#"rally_finished = "game:1"
position_at_most = 1
points_at_least = 20"#,
        )
        .unwrap();
        let mut world = World::default();
        let mut finish = |position, points| {
            world.rallies.insert(
                "game:1",
                RallyFacts {
                    best_position: position,
                    points,
                },
            );
            c.holds(&world)
        };
        assert!(finish(1, 20));
        assert!(!finish(2, 99));
        assert!(!finish(1, 19));
        assert!(!finish(0, 99), "position 0 is none");
        let plain = parse_text(r#"rally_finished = "game:1""#).unwrap();
        assert!(plain.holds(&world));
    }

    #[test]
    fn refusals_name_the_place() {
        for (text, wanted) in [
            ("", "has none of"),
            ("flag = \"a\"\nmod_installed = \"b\"", "has more than one"),
            ("flag = 3", "when.flag is not text"),
            ("flag = \"Bad Name\"", "when.flag"),
            ("flag = \"\"", "when.flag"),
            ("flag = \"a\"\nextra = 1", "when.extra"),
            ("all = []", "when.all has 0"),
            ("all = \"x\"", "is not a list"),
            (
                "all = [ { flag = \"a\" }, 5 ]",
                "when.all[1] is not a table",
            ),
            ("all = [ { } ]", "when.all[0] has none"),
            ("not = { flag = \"a\", extra = 1 }", "when.not.extra"),
            (
                "rally_finished = \"g\"\nposition_at_most = 0",
                "first place is 1",
            ),
            (
                "rally_finished = \"g\"\nposition_at_most = 9",
                "when.position_at_most",
            ),
            ("rally_finished = \"g\"\npoints_at_least = -1", "is -1"),
            (
                "rally_finished = \"g\"\npoints_at_least = 1.5",
                "not a whole number",
            ),
            ("rally_finished = \"g\"\nbonus = 1", "when.bonus"),
            ("position_at_most = 1", "has none of"),
            ("stage_time_under = { stage = \"s\" }", "has no seconds"),
            ("stage_time_under = { seconds = 3 }", "has no stage"),
            (
                "stage_time_under = { stage = \"s\", seconds = 0 }",
                "not above 0",
            ),
            (
                "stage_time_under = { stage = \"s\", seconds = -2.0 }",
                "not above 0",
            ),
            (
                "stage_time_under = { stage = \"s\", seconds = 100000 }",
                "not above 0",
            ),
            (
                "stage_time_under = { stage = \"s\", seconds = \"9\" }",
                "is not a number",
            ),
            (
                "stage_time_under = { stage = \"s\", seconds = 1, x = 2 }",
                "is not stage or seconds",
            ),
            ("stage_time_under = 5", "is not a table"),
            ("mod_installed = [\"a\"]", "is not text"),
        ] {
            let why = parse_text(text).unwrap_err().to_string();
            assert!(why.contains(wanted), "{text:?}: {why}");
        }
        assert!(parse_text("= = =").is_err());
        let not_a_table = Condition::from_toml(&toml::Value::Integer(3)).unwrap_err();
        assert_eq!(not_a_table.path, "when");
    }

    #[test]
    fn depth_and_size_are_limited() {
        let mut deep = "flag = \"a\"".to_string();
        for _ in 0..MAX_DEPTH - 1 {
            deep = format!("not = {{ {deep} }}");
        }
        assert!(parse_text(&deep).is_ok());
        let too_deep = format!("not = {{ {deep} }}");
        assert!(parse_text(&too_deep).unwrap_err().why.contains("deeper"));
        let leaves = |n: usize| format!("any = [{}]", vec!["{ flag = \"a\" }"; n].join(", "));
        assert!(parse_text(&leaves(MAX_LIST)).is_ok());
        assert!(parse_text(&leaves(MAX_LIST + 1)).is_err());
        let tree = format!(
            "all = [{}]",
            vec![leaves(MAX_LIST).replace("any = ", "{ any = ") + " }"; 3].join(", ")
        );
        assert!(
            parse_text(&tree)
                .unwrap_err()
                .why
                .contains("conditions a tree")
        );
    }
}
