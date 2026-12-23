//! The championship's file, `programs/championship.toml` of the mod: what it holds, and the
//! series the game is asked to run of it.
//!
//! The file names stages by their ids (`game:0`, `sample_track:flat`); the game races stages by
//! their numbers, which a query of the stages gives for the ids.

use rc2k_program::action::{Leg, Series, SeriesRally, SeriesScores, StageRef};
use rc2k_program::guest::{self, Failure};
use rc2k_program::query::{QueryArgs, StageRecord};
use serde::Deserialize;

/// The file's path in the mod.
const FILE: &str = "programs/championship.toml";

/// The most bytes of a query's answer.
const ANSWER_BYTES: usize = 64 << 10;

/// The whole file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Championship {
    /// The picture shown before the first rally.
    pub welcome: Option<String>,
    /// The speech played on that picture's screen (a WAVE file).
    pub welcome_speech: Option<String>,
    /// The table of the mod's best scores the championship enters its players' points into.
    pub best_scores: Option<FileScores>,
    /// The class of the cars the player chooses from (`class0` to `class3`).
    pub player_class: String,
    /// The classes of the game's drivers that race, 0 to 3.
    pub classes: Vec<u8>,
    /// The points of each place, the winner's first.
    pub points: Vec<u32>,
    /// The rallies, in the order they are run.
    #[serde(rename = "rally")]
    pub rallies: Vec<Rally>,
}

/// The best scores table as the file writes it: `{ key = "sample", title = "text:..." }`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileScores {
    pub key: String,
    pub title: String,
}

/// One rally of the file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rally {
    /// Its name: a `text:` key of the mod's language files.
    pub name: String,
    /// Its welcome picture and its logo in the championship tables.
    pub picture: Option<String>,
    pub logo: Option<String>,
    /// The speech played on its welcome screen (a WAVE file).
    pub speech: Option<String>,
    /// The game's finish scene it ends with: the ramp of the game's rally `game:N`, N 0 to 5.
    pub finish_scene: Option<u8>,
    /// Its stages and services, in order.
    pub legs: Vec<FileLeg>,
}

/// A leg of a rally as the file writes it: `{ service = 40 }`, or `{ stage = "game:0" }` with
/// `backwards = true` for a stage driven from its finish to its start.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileLeg {
    pub service: Option<u32>,
    pub stage: Option<String>,
    #[serde(default)]
    pub backwards: bool,
}

/// The championship read from the mod's file.
pub fn read() -> Result<Championship, Failure> {
    let bytes = guest::read_file(FILE)?;
    let text = String::from_utf8(bytes).map_err(|_| Failure(format!("{FILE} is not text")))?;
    toml::from_str(&text).map_err(|e| Failure(format!("{FILE}: {e}")))
}

/// The series the game runs of `championship`, from its start (`resume` none) or from a kept
/// state. The stages' ids are turned into their numbers with one query.
pub fn series(championship: &Championship, resume: Option<Vec<u8>>) -> Result<Series, Failure> {
    // Every stage id the file names, in the file's order.
    let mut ids: Vec<&str> = Vec::new();
    for rally in &championship.rallies {
        for leg in &rally.legs {
            if let Some(id) = &leg.stage {
                ids.push(id);
            }
        }
    }
    // The game answers with a record for each id, in the order asked: `place` is the number a
    // race takes.
    let stages: Vec<StageRecord> = guest::query(&QueryArgs::ids(&ids), ANSWER_BYTES)?;
    if stages.len() != ids.len() {
        return Err(Failure(format!(
            "{FILE} names {} stages, of which the game has {}",
            ids.len(),
            stages.len()
        )));
    }

    let mut next_stage = stages.iter();
    let mut rallies = Vec::new();
    for rally in &championship.rallies {
        let mut series_rally = SeriesRally::new(rally.name.clone());
        series_rally.picture = rally.picture.clone();
        series_rally.logo = rally.logo.clone();
        series_rally.speech = rally.speech.clone();
        series_rally.finish_scene = rally.finish_scene;
        for leg in &rally.legs {
            match (&leg.stage, leg.service) {
                (Some(_), None) => {
                    let stage = next_stage.next().ok_or_else(|| {
                        Failure(format!("{FILE}: a stage the game did not answer"))
                    })?;
                    series_rally
                        .legs
                        .push(Leg::Stage(StageRef::new(stage.place, leg.backwards)));
                }
                (None, Some(minutes)) => series_rally.legs.push(Leg::Service { minutes }),
                _ => {
                    return Err(Failure(format!(
                        "{FILE}: a leg of {} is a stage or a service, not both or neither",
                        rally.name
                    )));
                }
            }
        }
        rallies.push(series_rally);
    }

    let mut series = Series::new(rallies);
    series.points = championship.points.clone();
    series.classes = championship.classes.clone();
    series.welcome = championship.welcome.clone();
    series.welcome_speech = championship.welcome_speech.clone();
    series.best_scores = championship
        .best_scores
        .as_ref()
        .map(|scores| SeriesScores::new(scores.key.clone(), scores.title.clone()));
    series.resume = resume;
    Ok(series)
}
