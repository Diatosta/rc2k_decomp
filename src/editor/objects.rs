//! The New object tool's state: the objects of the game's stages (read a few at a frame the first
//! time the tool is up), the one chosen, and the way it is turned (by the slider, by R and the mouse,
//! by typed degrees or by Shift and the wheel).

use super::state::Editor;
use crate::programs::game_files::GameFiles;
use rc2k_core::programs::host::Files;
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::race::stage_files::StagePrefsFile;
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::objects::{
    Model, NATURAL_SIZE, ObjectChoice, StageObjects, Stance, by_picture, catalogue, model_file,
    model_pictures, model_words, new_record, numbered_pictures, picture_of,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The stages the game's numbers run to (a rally's stages are tens and units: 41 .. 46).
const LAST_STAGE: u32 = 79;
/// The longest a frame reads the game's files for the catalogue.
const BUDGET: Duration = Duration::from_millis(12);
/// How many degrees a turn of the mouse by a pixel makes, and the turn of a notch of Shift and the
/// wheel.
pub const DEGREES_PER_PIXEL: f32 = 0.5;
pub const DEGREES_PER_NOTCH: f32 = 15.0;
/// A full turn of an object's record.
const RECORD_TURN: f32 = 256.0;
const FULL: f32 = 360.0;
/// The most characters of degrees typed.
const MOST_TYPED: usize = 8;

/// What a thumbnail of an object is made from.
#[derive(Debug)]
pub struct ThumbSource {
    pub model: Model,
    /// The picture of each face texture the model names that has one: the key is the texture kind,
    /// or `by_picture(n)` for a face that names picture `n` outright.
    pub pictures: Vec<(u32, u32)>,
}

/// An object of the game, ready to be listed and put.
#[derive(Clone, Debug)]
pub struct Entry {
    pub choice: ObjectChoice,
    /// How far across and how high the object is drawn, in metres (its model at its record's size).
    pub size: (f32, f32),
    /// The stage whose pictures draw it, and the picture places it needs filled in a stage that
    /// has none there (texture kind, picture).
    pub source: u32,
    pub skins: Vec<(u16, u32)>,
    /// The pictures the model names outright (loaded with the stage when it has not got them).
    pub places: Vec<u32>,
    pub thumb: Arc<ThumbSource>,
    /// For a model a mod adds: its id and title (a game object has none).
    pub from_mod: Option<(String, String)>,
    /// The group the mod that adds it puts it in (a game's object: none, the hand-sorted table says; a mod's model that names none is in Others).
    pub group: Option<String>,
}

impl Entry {
    /// The line that names the object: its kind and its size.
    pub fn name(&self) -> String {
        match &self.from_mod {
            Some((_, title)) => title.clone(),
            None => format!("Object {}", self.choice.kind),
        }
    }

    /// Where it stands in the game, in a few words.
    pub fn where_it_is(&self) -> String {
        if let Some((id, _)) = &self.from_mod {
            return format!("from mod {}", id.split('/').next().unwrap_or(id));
        }
        let stages: Vec<String> = self
            .choice
            .sources
            .iter()
            .take(4)
            .map(|s| super::words::stage(s.stage))
            .collect();
        let more = self.choice.sources.len().saturating_sub(stages.len());
        if more == 0 {
            format!("in stage {}", stages.join(", "))
        } else {
            format!("in stages {} and {more} more", stages.join(", "))
        }
    }
}

/// The objects of the game, read stage by stage and model by model.
#[derive(Default)]
pub struct Catalogue {
    started: bool,
    /// Stage numbers still to read (the next last).
    waiting: Vec<u32>,
    total: usize,
    stages: Vec<StageObjects>,
    /// The kinds whose model is still to be read (the next last), once the stages are.
    models_waiting: Vec<ObjectChoice>,
    models_total: usize,
    pub entries: Vec<Entry>,
    /// Whether the models the mods add are listed.
    mods_listed: bool,
    /// What could not be read for the list, and why (a stage's course, or an object's model).
    pub unreadable: Vec<String>,
}

impl Catalogue {
    /// Whether every stage and model has been read.
    pub fn is_ready(&self) -> bool {
        self.started
            && self.waiting.is_empty()
            && self.models_waiting.is_empty()
            && self.mods_listed
    }

    /// How far the reading is, for the panel: what it is reading and how many of how many.
    pub fn progress(&self) -> Option<String> {
        if !self.started || self.is_ready() {
            return None;
        }
        Some(if self.waiting.is_empty() {
            format!(
                "Reading the objects' models: {} of {}",
                self.models_total - self.models_waiting.len(),
                self.models_total
            )
        } else {
            format!(
                "Reading the game's stages: {} of {}",
                self.total - self.waiting.len(),
                self.total
            )
        })
    }

    /// The entry of object kind `kind`.
    pub fn entry(&self, kind: u32) -> Option<&Entry> {
        self.entries.iter().find(|e| e.choice.kind == kind)
    }

    /// Reads what a frame has time for: the first call starts the reading.
    pub fn step(&mut self) {
        if !self.started {
            self.started = true;
            self.waiting = (1..=LAST_STAGE).rev().collect();
            self.total = self.waiting.len();
        }
        let begun = Instant::now();
        while begun.elapsed() < BUDGET {
            if let Some(stage) = self.waiting.pop() {
                self.read_stage(stage);
                if self.waiting.is_empty() {
                    self.models_waiting = catalogue(&self.stages);
                    self.models_waiting.reverse();
                    self.models_total = self.models_waiting.len();
                    self.stages.clear();
                }
            } else if let Some(choice) = self.models_waiting.pop() {
                self.read_model(choice);
            } else if !self.mods_listed {
                self.mods_listed = true;
                self.list_mod_models();
            } else {
                return;
            }
        }
    }

    /// The models the mods in force add, listed like the game's: each drawn with the pictures its
    /// mod gives its texture kinds (its skins), put with a marker record of any game object.
    fn list_mod_models(&mut self) {
        // Drawn as large as it is modelled.
        let Some(record) = self
            .entries
            .first()
            .map(|e| new_record(&e.choice.record, NATURAL_SIZE))
        else {
            return;
        };
        let assets = crate::mods::assets();
        for asset in &assets.models {
            let key = model_file(asset.kind);
            let loaded = GameFiles
                .load(&key, MAX_FILE_BYTES)
                .map_err(|e| format!("{key}: {e:?}"))
                .and_then(|mut file| {
                    assets.patch_model(asset.kind, &mut file)?;
                    Model::parse(&file, asset.kind).map_err(|e| e.0)
                });
            let model = match loaded {
                Ok(model) => model,
                Err(why) => {
                    let line = format!("the model {}: {why}", asset.id);
                    crate::program_log::log(&format!("editor: the object list: {line}"));
                    self.unreadable.push(line);
                    continue;
                }
            };
            let places = model_pictures(&model);
            let pictures: Vec<(u32, u32)> = model_words(&model)
                .iter()
                .filter_map(|&w| Some((u32::from(w), picture_of(w, &[])?)))
                .chain(places.iter().map(|&n| (by_picture(n), n)))
                .collect();
            let size = model.drawn_size(&Stance::of(&record));
            self.entries.push(Entry {
                choice: ObjectChoice {
                    kind: asset.kind,
                    record,
                    sources: Vec::new(),
                },
                size,
                source: 0,
                skins: Vec::new(),
                places,
                thumb: Arc::new(ThumbSource { model, pictures }),
                from_mod: Some((asset.id.clone(), asset.title.clone())),
                group: asset.group.clone(),
            });
        }
        self.entries.sort_by_key(|e| e.choice.kind);
    }

    /// A stage's settings and the records of its objects, when the game has the stage.
    fn read_stage(&mut self, stage: u32) {
        let Ok(bytes) = GameFiles.load(&format!("srclvls/level{stage:02}/cdat00c"), MAX_FILE_BYTES)
        else {
            return;
        };
        let Ok(prefs) = super::load::stage_prefs_file(stage) else {
            return;
        };
        // Only the objects' records are wanted: a course some of whose faces name points that are
        // not there (the game's unlisted test stages 11, 12, 14, 15 and 16) still gives them.
        match CourseImage::face_records(&bytes) {
            Ok(records) => self.stages.push(StageObjects {
                stage,
                prefs,
                markers: records
                    .into_iter()
                    .filter(rc2k_core::stage_edit::look::is_object)
                    .collect(),
            }),
            Err(why) => {
                // The game's short test stages are in its files but in none of its rallies.
                let unlisted = if rc2k_core::mods::rally::COURSES.contains(&stage) {
                    ""
                } else {
                    " (a test stage the game does not list)"
                };
                let line = format!("stage {stage}{unlisted}: its course is damaged: {}", why.0);
                crate::program_log::log(&format!("editor: the object list: {line}"));
                self.unreadable.push(line);
            }
        }
    }

    /// An object's model, its size and the pictures that draw it.
    fn read_model(&mut self, choice: ObjectChoice) {
        let known = self.unreadable.len();
        self.read_model_inner(choice);
        for why in &self.unreadable[known..] {
            crate::program_log::log(&format!("editor: the object list: {why}"));
        }
    }

    fn read_model_inner(&mut self, choice: ObjectChoice) {
        let key = model_file(choice.kind);
        let Ok(file) = GameFiles.load(&key, MAX_FILE_BYTES) else {
            self.unreadable.push(format!(
                "object {}'s model ({key}) is not there",
                choice.kind
            ));
            return;
        };
        let model = match Model::parse(&file, choice.kind) {
            Ok(model) => model,
            Err(why) => {
                self.unreadable
                    .push(format!("object {}: {}", choice.kind, why.0));
                return;
            }
        };
        let words = model_words(&model);
        let Some((source, skins)) = choice.best_source(&words) else {
            return;
        };
        let source_stage = source.stage;
        // The pictures the model names outright, and those its plain words name by their numbers.
        let numbered = numbered_pictures(&words, &source.pictures);
        let outright = model_pictures(&model);
        let mut places = outright.clone();
        places.extend(numbered.iter().copied().filter(|n| !outright.contains(n)));
        let pictures: Vec<(u32, u32)> = words
            .iter()
            .filter_map(|&w| Some((u32::from(w), picture_of(w, &source.pictures)?)))
            .chain(numbered.iter().map(|&n| (n, n)))
            .chain(outright.iter().map(|&n| (by_picture(n), n)))
            .collect();
        let size = model.drawn_size(&Stance::of(&choice.record));
        self.entries.push(Entry {
            choice,
            size,
            source: source_stage,
            skins,
            places,
            thumb: Arc::new(ThumbSource { model, pictures }),
            from_mod: None,
            group: None,
        });
        self.entries.sort_by_key(|e| e.choice.kind);
    }
}

/// An object being turned (R and the mouse): where it was, and the degrees typed so far.
#[derive(Clone, Debug)]
pub struct Turning {
    pub before: f32,
    pub typed: String,
    /// Whether it is the selected objects of the course that are turned (and not the tool's).
    pub of_selection: bool,
}

/// What the New object tool holds.
#[derive(Default)]
pub struct ObjectTool {
    /// The kind of the object the tool puts down.
    pub kind: Option<u32>,
    /// The way it is turned, in degrees from 0 to 360 (not above).
    pub degrees: f32,
    pub turning: Option<Turning>,
    pub catalogue: Catalogue,
    /// The turn the slider of the selected objects is dragged to, kept until it is let go.
    pub slide: Option<i32>,
    /// The kind and the face of the object the list's "show one" flew to last (the next click shows
    /// the next of the kind).
    pub shown: Option<(u32, u32)>,
}

/// A turn in degrees as an object's record has it (a full turn is 256).
pub fn record_yaw(degrees: f32) -> u8 {
    (degrees / FULL * RECORD_TURN).round() as i32 as u8
}

/// The degrees (0 up to 360) of an object's record's turn.
pub fn degrees_of(yaw: u8) -> f32 {
    f32::from(yaw) / RECORD_TURN * FULL
}

impl ObjectTool {
    /// The turn as an object's record has it (a full turn is 256).
    pub fn yaw(&self) -> u8 {
        record_yaw(self.degrees)
    }

    /// The turn made `by` degrees more, kept within a full turn.
    pub fn turn_by(&mut self, by: f32) {
        self.degrees = (self.degrees + by).rem_euclid(FULL);
    }

    /// R: the turn by the mouse begins (of the selected objects of the course, or the tool's).
    pub fn begin_turning(&mut self, of_selection: bool) {
        self.turning = Some(Turning {
            before: self.degrees,
            typed: String::new(),
            of_selection,
        });
    }

    /// The turn kept as it is (Enter or a click).
    pub fn keep_turning(&mut self) {
        self.turning = None;
    }

    /// The turn given up (Escape): the turn it had.
    pub fn cancel_turning(&mut self) {
        if let Some(turning) = self.turning.take() {
            self.degrees = turning.before;
        }
    }

    /// The mouse moved `dx` pixels to the right while turning (a typed number takes the turn over).
    pub fn mouse_turns(&mut self, dx: f32) {
        if let Some(turning) = &self.turning
            && turning.typed.is_empty()
        {
            self.turn_by(dx * DEGREES_PER_PIXEL);
        }
    }

    /// A character typed while turning: a digit, a minus at the start, a point. Others are not taken.
    pub fn type_char(&mut self, c: char) {
        let Some(turning) = &mut self.turning else {
            return;
        };
        let fits = match c {
            '0'..='9' => true,
            '-' => turning.typed.is_empty(),
            '.' => !turning.typed.contains('.'),
            _ => false,
        };
        if fits && turning.typed.len() < MOST_TYPED {
            turning.typed.push(c);
            self.set_from_typed();
        }
    }

    /// The last character typed taken back.
    pub fn backspace(&mut self) {
        if let Some(turning) = &mut self.turning {
            turning.typed.pop();
            if turning.typed.is_empty() {
                self.degrees = turning.before;
            } else {
                self.set_from_typed();
            }
        }
    }

    fn set_from_typed(&mut self) {
        let typed = self.turning.as_ref().map(|t| t.typed.as_str());
        if let Some(degrees) = typed.and_then(|t| t.parse::<f32>().ok()) {
            self.degrees = degrees.rem_euclid(FULL);
        }
    }
}

/// The entries of the objects of `kinds`, read from the game's stage `stage` (stage 21, the first
/// of the first rally, for a kind it has not): what a part of the editor that puts objects of its own
/// accord needs when the tool's catalogue has not been read. Refused, with the reason, a kind the
/// game's stages do not have.
pub fn entries_of(stage: u32, kinds: &[u32]) -> Result<Vec<Entry>, String> {
    const FIRST_STAGE: u32 = 21;
    let mut found: Vec<Entry> = Vec::new();
    for from in [stage, FIRST_STAGE] {
        let mut read = Catalogue::default();
        read.read_stage(from);
        let wanted: Vec<ObjectChoice> = catalogue(&read.stages)
            .into_iter()
            .filter(|c| kinds.contains(&c.kind) && !found.iter().any(|e| e.choice.kind == c.kind))
            .collect();
        for choice in wanted {
            read.read_model(choice);
        }
        found.append(&mut read.entries);
    }
    kinds
        .iter()
        .map(|&kind| {
            found
                .iter()
                .find(|e| e.choice.kind == kind)
                .cloned()
                .ok_or_else(|| format!("the game's stages have no object of kind {kind}"))
        })
        .collect()
}

/// The stage's settings as the editor has them (as the scene was made, with the tables its edits
/// add).
pub fn stage_prefs(editor: &Editor) -> Option<StagePrefsFile> {
    let mut prefs = StagePrefsFile::from_held(&editor.prefs_bytes).ok()?;
    prefs.add_objects(&editor.extras_with_numbers()).ok()?;
    Some(prefs)
}

/// The kind of the objects a slot of the stage holds, for the markers of the course the editor has.
pub fn kinds_here(editor: &Editor) -> std::collections::BTreeMap<u32, usize> {
    let mut counts = std::collections::BTreeMap::new();
    let Some(prefs) = stage_prefs(editor) else {
        return counts;
    };
    for face in editor
        .image
        .faces
        .iter()
        .filter(|f| rc2k_core::stage_edit::look::is_object(f))
    {
        if let Some(kind) = prefs.slot_kind(face[1]).filter(|&k| k != 0) {
            *counts.entry(kind).or_default() += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_stays_within_a_full_turn_and_is_the_records_byte() {
        let mut tool = ObjectTool::default();
        tool.turn_by(-90.0);
        assert!((tool.degrees - 270.0).abs() < 1e-3);
        assert_eq!(tool.yaw(), 192);
        tool.turn_by(15.0 * 24.0);
        assert!((tool.degrees - 270.0).abs() < 1e-3);
        tool.degrees = 359.9;
        assert_eq!(tool.yaw(), 0);
    }

    #[test]
    fn the_mouse_turns_until_degrees_are_typed_and_escape_gives_it_back() {
        let mut tool = ObjectTool {
            degrees: 10.0,
            ..ObjectTool::default()
        };
        tool.mouse_turns(100.0);
        assert!((tool.degrees - 10.0).abs() < 1e-3, "not turning yet");
        tool.begin_turning(false);
        tool.mouse_turns(100.0);
        assert!((tool.degrees - 60.0).abs() < 1e-3);
        for c in "45x".chars() {
            tool.type_char(c);
        }
        assert!((tool.degrees - 45.0).abs() < 1e-3);
        // The mouse does nothing once a number is typed.
        tool.mouse_turns(50.0);
        assert!((tool.degrees - 45.0).abs() < 1e-3);
        tool.backspace();
        assert!((tool.degrees - 4.0).abs() < 1e-3);
        tool.type_char('-');
        tool.type_char('5');
        assert!((tool.degrees - 45.0).abs() < 1e-3);
        tool.backspace();
        tool.backspace();
        tool.backspace();
        assert!((tool.degrees - 10.0).abs() < 1e-3);
        tool.type_char('9');
        tool.type_char('0');
        tool.cancel_turning();
        assert!((tool.degrees - 10.0).abs() < 1e-3);
        assert!(tool.turning.is_none());
        tool.begin_turning(false);
        tool.type_char('-');
        tool.type_char('9');
        tool.type_char('0');
        tool.keep_turning();
        assert!((tool.degrees - 270.0).abs() < 1e-3);
    }
}
