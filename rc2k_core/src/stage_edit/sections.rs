//! The sections of a stage as the editor holds them: the stretches the stage is cut into at
//! checkpoints, each with a name, a look (light, fog, sun, lamps, weather) taken whole from the
//! stage's own or from another stage's and then adjusted, a sky slot and an optional blend range.
//! Each step can be undone. What is saved is the stage's `sections.toml` and its `.look` files
//! (`mods::sections`), which the race reads as they are.

use crate::mods::rally::MOST_NAME_LEN;
use crate::mods::sections::{LOOK_ENDING, SectionsDef, is_look_file};
use crate::race::look::{dword, laid_over, set_dword};
use crate::race::sections::{
    Blend, Look, MOST_SECTIONS, OWN_SKY_SLOT, SKY_SLOTS, Section, places_problem,
};

/// The most characters of a look's file name before its ending (`mods::sections` holds it too).
const MOST_LOOK_NAME: usize = 24;

/// A figure of a look the editor lets the player adjust: where it is in the preferences, and the
/// range it moves in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figure {
    pub name: &'static str,
    at: usize,
    pub low: i32,
    pub high: i32,
}

const fn figure(name: &'static str, at: usize, low: i32, high: i32) -> Figure {
    Figure {
        name,
        at,
        low,
        high,
    }
}

/// The most rain or snow a look names.
pub const MOST_FALL: i32 = 999;

/// The colours of a look, three channels each: dark, lit and fog.
pub const COLOURS: [[Figure; 3]; 3] = [
    [
        figure("Dark red", 0x600, 0, 255),
        figure("Dark green", 0x604, 0, 255),
        figure("Dark blue", 0x608, 0, 255),
    ],
    [
        figure("Lit red", 0x60C, 0, 255),
        figure("Lit green", 0x610, 0, 255),
        figure("Lit blue", 0x614, 0, 255),
    ],
    [
        figure("Fog red", 0x618, 0, 255),
        figure("Fog green", 0x61C, 0, 255),
        figure("Fog blue", 0x620, 0, 255),
    ],
];

/// The other figures: the light, the sun and sky, and the amount of rain or snow.
pub const FIGURES: [Figure; 7] = [
    figure("Light level", 0x630, 0, 255),
    figure("Light strength", 0x634, 0, 255),
    figure("Sky turn", 0x680, 0, 255),
    figure("Sun turn", 0x684, 0, 255),
    figure("Sun height", 0x688, -255, 255),
    figure("Weather least", 0x690, 0, MOST_FALL),
    figure("Weather most", 0x694, 0, MOST_FALL),
];

const SNOW_AT: usize = 0x698;
const LIGHTS_AT: usize = 0x6A0;
const LAMPS_AT: usize = 0x69C;

impl Figure {
    /// The figure's value in `prefs`.
    pub fn get(&self, prefs: &[u8]) -> i32 {
        dword(prefs, self.at) as i32
    }

    /// `prefs` with the figure at `value` (held to its range).
    pub fn put(&self, prefs: &mut [u8], value: i32) {
        set_dword(prefs, self.at, value.clamp(self.low, self.high) as u32);
    }
}

/// Whether the look's weather is snow (rain when not).
pub fn snow(prefs: &[u8]) -> bool {
    dword(prefs, SNOW_AT) != 0
}

pub fn set_snow(prefs: &mut [u8], on: bool) {
    set_dword(prefs, SNOW_AT, u32::from(on));
}

/// Whether the cars' lights are on by default in the look.
pub fn cars_lights(prefs: &[u8]) -> bool {
    dword(prefs, LIGHTS_AT) & 1 != 0
}

pub fn set_cars_lights(prefs: &mut [u8], on: bool) {
    let flags = dword(prefs, LIGHTS_AT);
    set_dword(prefs, LIGHTS_AT, (flags & !1) | u32::from(on));
}

/// Whether the lamps along the road are lit in the look.
pub fn lamps(prefs: &[u8]) -> bool {
    dword(prefs, LAMPS_AT) & 1 != 0
}

pub fn set_lamps(prefs: &mut [u8], on: bool) {
    let flags = dword(prefs, LAMPS_AT);
    set_dword(prefs, LAMPS_AT, (flags & !1) | u32::from(on));
}

/// One section as the editor has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionEdit {
    /// Empty: the section has no name of its own (it is shown as "Section 1").
    pub name: String,
    /// The checkpoint it begins at.
    pub start: u32,
    pub blend: Option<Blend>,
    /// The look's preferences; none: the stage's own look.
    pub look: Option<Vec<u8>>,
    /// The look's file in the stage's folder, when it is kept in one. With no `look`: the file
    /// the section names, which the folder does not hold as a look (`SectionsDoc::read_to_mend`).
    pub file: Option<String>,
    pub sky_slot: u32,
}

impl SectionEdit {
    fn first() -> Self {
        Self {
            name: String::new(),
            start: 0,
            blend: None,
            look: None,
            file: None,
            sky_slot: OWN_SKY_SLOT,
        }
    }

    /// The name shown for section `n` (counted from 0).
    pub fn shown_name(&self, n: usize) -> String {
        if self.name.is_empty() {
            format!("Section {}", n + 1)
        } else {
            self.name.clone()
        }
    }
}

/// The sections of the stage being edited, with their undo and redo.
#[derive(Clone, Debug)]
pub struct SectionsDoc {
    items: Vec<SectionEdit>,
    undo: Vec<Vec<SectionEdit>>,
    redo: Vec<Vec<SectionEdit>>,
    /// What was last saved or loaded, to tell whether there is anything unsaved.
    saved: Vec<SectionEdit>,
    /// The look files the stage's folder had when it was loaded or last saved.
    files: Vec<String>,
    /// The sections as they were when a gesture (a slider being dragged) began: the steps made
    /// until it ends are one step of undo.
    gesture: Option<Vec<SectionEdit>>,
    /// What is wrong in the file the sections were read from, until they are saved.
    faults: Vec<String>,
}

impl Default for SectionsDoc {
    fn default() -> Self {
        let items = vec![SectionEdit::first()];
        Self {
            saved: items.clone(),
            items,
            undo: Vec::new(),
            redo: Vec::new(),
            files: Vec::new(),
            gesture: None,
            faults: Vec::new(),
        }
    }
}

/// The first reason `items` are not a table of sections for a course that finishes at checkpoint
/// `finish`.
fn problem(items: &[SectionEdit], finish: Option<u32>) -> Option<String> {
    for (n, s) in items.iter().enumerate() {
        if s.name.chars().count() > MOST_NAME_LEN {
            return Some(format!(
                "section {}: the name is longer than {MOST_NAME_LEN} characters",
                n + 1
            ));
        }
        if !SKY_SLOTS.contains(&s.sky_slot) {
            return Some(format!(
                "section {}: the sky's slot is {}: from {} to {}",
                n + 1,
                s.sky_slot,
                SKY_SLOTS.start(),
                SKY_SLOTS.end()
            ));
        }
    }
    if let Some((n, file)) = items
        .iter()
        .enumerate()
        .find_map(|(n, s)| Some((n, s.file.as_ref().filter(|_| s.look.is_none())?)))
    {
        return Some(format!(
            "section {}: its look {file} is not there as a look: take another look",
            n + 1
        ));
    }
    let places: Vec<_> = items.iter().map(|s| (s.start, s.blend)).collect();
    if let Some(why) = places_problem(&places) {
        return Some(why);
    }
    match (finish, items.last()) {
        (Some(finish), Some(last)) if last.start >= finish => Some(format!(
            "section {} starts at checkpoint {}, not before the finish ({finish})",
            items.len(),
            last.start
        )),
        _ => None,
    }
}

/// The blend of section `n` taken away when the places of the sections are not a table with it.
fn drop_blend_that_no_longer_fits(items: &mut [SectionEdit], n: usize) {
    let places: Vec<_> = items.iter().map(|s| (s.start, s.blend)).collect();
    if places_problem(&places).is_some()
        && let Some(section) = items.get_mut(n)
    {
        section.blend = None;
    }
}

impl SectionsDoc {
    /// The sections of a stage that has none: its own look in one section.
    pub fn new() -> Self {
        Self::default()
    }

    /// The sections `text` (the stage's `sections.toml`) describes, with each look laid over the
    /// stage's own preferences `own`; `read` gives a look's file. Refused: the reason in words.
    pub fn read(
        stage: &str,
        text: &str,
        own: &[u8],
        read: impl FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        let doc = Self::read_to_mend(stage, text, own, read)?;
        match doc.faults.first() {
            Some(why) => Err(why.clone()),
            None => Ok(doc),
        }
    }

    /// The same for a file the game refuses: everything that is not right is told (`faults`) and
    /// the sections are held as they are written, to be put right. A section whose look cannot be
    /// read keeps the name of its file and has no look until it is given one. An error when the
    /// text is no table of sections at all.
    pub fn read_to_mend(
        stage: &str,
        text: &str,
        own: &[u8],
        mut read: impl FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        let (def, mut faults) = SectionsDef::read(stage, text)?;
        let mut items = Vec::with_capacity(def.sections.len());
        for s in &def.sections {
            // A name that is not a look's file is told by the table, and is not asked for.
            let look = s.look.as_ref().filter(|file| is_look_file(file));
            let look = look.and_then(|file| {
                read(file)
                    .and_then(|bytes| {
                        laid_over(own, &bytes).map_err(|why| format!("{file}: {why}"))
                    })
                    .map_err(|why| faults.push(why))
                    .ok()
            });
            items.push(SectionEdit {
                name: s.name.clone().unwrap_or_default(),
                start: s.start,
                blend: s.blend,
                look,
                file: s.look.clone(),
                sky_slot: s.sky_slot,
            });
        }
        let files = def.look_files().into_iter().map(str::to_owned).collect();
        Ok(Self {
            saved: items.clone(),
            items,
            undo: Vec::new(),
            redo: Vec::new(),
            files,
            gesture: None,
            faults,
        })
    }

    /// What is wrong in the file the sections were read from (nothing once they are saved).
    pub fn faults(&self) -> &[String] {
        &self.faults
    }

    /// What of it is still so in the sections as they are now, or none: they can be saved.
    pub fn still_wrong(&self) -> Option<String> {
        problem(&self.items, None)
    }

    /// These sections as a document of a mod that has no files of the stage yet: the same
    /// sections and looks, nothing held in a folder, all of it unsaved, no steps to undo.
    pub fn copied(&self) -> Self {
        Self {
            items: self.items.clone(),
            undo: Vec::new(),
            redo: Vec::new(),
            saved: Vec::new(),
            files: Vec::new(),
            gesture: None,
            faults: Vec::new(),
        }
    }

    pub fn items(&self) -> &[SectionEdit] {
        &self.items
    }

    /// Whether the stage has nothing a `sections.toml` would hold: one section with its own look,
    /// sky and no name.
    pub fn is_plain(&self) -> bool {
        matches!(self.items.as_slice(), [only]
            if only.name.is_empty() && only.look.is_none() && only.sky_slot == OWN_SKY_SLOT)
    }

    /// Whether the sections differ from what was loaded or last saved: also when the file they
    /// were read from is not right and they are.
    pub fn is_changed(&self) -> bool {
        self.items != self.saved || (!self.faults.is_empty() && self.still_wrong().is_none())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// How many steps can be undone.
    pub fn steps(&self) -> usize {
        self.undo.len()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The step before taken back; false when there is none.
    pub fn undo(&mut self) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.items, before));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.items, after));
        true
    }

    /// `change` applied to a copy of the sections, kept when the result is a table for a course
    /// that finishes at `finish` (the step is then one of the undo). Refused: the reason. Sections
    /// that are no table yet (`read_to_mend`) take any step: they are put right one at a time.
    fn step(
        &mut self,
        finish: u32,
        change: impl FnOnce(&mut Vec<SectionEdit>) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut next = self.items.clone();
        change(&mut next)?;
        if let Some(why) = problem(&next, Some(finish))
            && problem(&self.items, Some(finish)).is_none()
        {
            return Err(why);
        }
        if next != self.items {
            let before = std::mem::replace(&mut self.items, next);
            if self.gesture.is_none() {
                self.undo.push(before);
                self.redo.clear();
            }
        }
        Ok(())
    }

    /// The steps made from now until `end_gesture` are one step of undo (a slider is dragged).
    /// Nothing happens when a gesture is on already.
    pub fn begin_gesture(&mut self) {
        if self.gesture.is_none() {
            self.gesture = Some(self.items.clone());
        }
    }

    /// The gesture ends: what it changed is one step of undo.
    pub fn end_gesture(&mut self) {
        if let Some(before) = self.gesture.take()
            && before != self.items
        {
            self.undo.push(before);
            self.redo.clear();
        }
    }

    /// A section added from checkpoint `start` on, with the look `look` (none: the stage's own),
    /// coming in over the `over` checkpoints before `start` where there is room for them (a blend
    /// that does not fit is left out). Returns its number.
    pub fn add(
        &mut self,
        finish: u32,
        start: u32,
        name: &str,
        look: Option<Vec<u8>>,
        over: u32,
    ) -> Result<usize, String> {
        if self.items.len() >= MOST_SECTIONS {
            return Err(format!("a course has at most {MOST_SECTIONS} sections"));
        }
        let at = self.items.partition_point(|s| s.start < start);
        let room = at
            .checked_sub(1)
            .map_or(0, |before| start.saturating_sub(self.held_until(before)));
        let section = |blend| SectionEdit {
            name: name.trim().to_owned(),
            start,
            blend,
            look: look.clone(),
            file: None,
            sky_slot: OWN_SKY_SLOT,
        };
        let over = over.min(room);
        if over > 0 {
            let blend = Blend {
                from: start - over,
                to: start,
            };
            let with = self.step(finish, |items| {
                items.insert(at, section(Some(blend)));
                drop_blend_that_no_longer_fits(items, at + 1);
                Ok(())
            });
            if with.is_ok() {
                return Ok(at);
            }
        }
        self.step(finish, |items| {
            items.insert(at, section(None));
            drop_blend_that_no_longer_fits(items, at + 1);
            Ok(())
        })?;
        Ok(at)
    }

    /// The checkpoint the look of section `n` is in full from: where its blend ends or, with none,
    /// where it starts.
    fn held_until(&self, n: usize) -> u32 {
        self.items
            .get(n)
            .map_or(0, |s| s.blend.map_or(s.start, |b| b.to).max(s.start))
    }

    /// Section `n` taken away; the blend of the one after it is dropped when it no longer fits.
    pub fn remove(&mut self, finish: u32, n: usize) -> Result<(), String> {
        if n == 0 {
            return Err("the first section begins the stage: it cannot be deleted".into());
        }
        if n >= self.items.len() {
            return Err(format!("there is no section {}", n + 1));
        }
        self.step(finish, |items| {
            items.remove(n);
            drop_blend_that_no_longer_fits(items, n);
            Ok(())
        })
    }

    fn section(&self, n: usize) -> Result<&SectionEdit, String> {
        self.items
            .get(n)
            .ok_or_else(|| format!("there is no section {}", n + 1))
    }

    pub fn rename(&mut self, finish: u32, n: usize, name: &str) -> Result<(), String> {
        self.section(n)?;
        self.step(finish, |items| {
            items[n].name = name.trim().to_owned();
            Ok(())
        })
    }

    /// The first section made to begin the stage: at checkpoint 0, with nothing to change from.
    pub fn begin_at_start(&mut self, finish: u32) -> Result<(), String> {
        self.step(finish, |items| {
            items[0].start = 0;
            items[0].blend = None;
            Ok(())
        })
    }

    /// Section `n` begins at checkpoint `start` (its blend, when it has one, ends there too if it
    /// ended at the old start).
    pub fn set_start(&mut self, finish: u32, n: usize, start: u32) -> Result<(), String> {
        let old = self.section(n)?.start;
        if n == 0 {
            return Err("the first section begins at checkpoint 0".into());
        }
        self.step(finish, |items| {
            items[n].start = start;
            if let Some(blend) = &mut items[n].blend
                && blend.to == old
            {
                blend.to = start;
                blend.from = blend.from.min(start);
            }
            Ok(())
        })
    }

    /// The look of section `n` changes into it over `from ..= to` (none: all at once).
    pub fn set_blend(&mut self, finish: u32, n: usize, blend: Option<Blend>) -> Result<(), String> {
        self.section(n)?;
        self.step(finish, |items| {
            items[n].blend = blend;
            Ok(())
        })
    }

    /// The most checkpoints the look of section `n` can take to change in: from the end of what
    /// the section before holds.
    pub fn most_blend(&self, n: usize) -> u32 {
        let (Some(s), Some(before)) = (self.items.get(n), n.checked_sub(1)) else {
            return 0;
        };
        s.start.saturating_sub(self.held_until(before))
    }

    pub fn set_sky(&mut self, finish: u32, n: usize, slot: u32) -> Result<(), String> {
        self.section(n)?;
        self.step(finish, |items| {
            items[n].sky_slot = slot;
            Ok(())
        })
    }

    /// Section `n` takes the look `look` (none: the stage's own).
    pub fn set_look(&mut self, finish: u32, n: usize, look: Option<Vec<u8>>) -> Result<(), String> {
        self.section(n)?;
        self.step(finish, |items| {
            if look.is_none() {
                items[n].file = None;
            }
            items[n].look = look;
            Ok(())
        })
    }

    /// Section `n`'s look changed by `change` (made on the look the section has: its own when it
    /// has none, `own` here). Consecutive changes of one figure are one step of undo.
    pub fn adjust(
        &mut self,
        finish: u32,
        n: usize,
        own: &[u8],
        change: impl FnOnce(&mut [u8]),
    ) -> Result<(), String> {
        let mut prefs = self
            .section(n)?
            .look
            .clone()
            .unwrap_or_else(|| own.to_vec());
        change(&mut prefs);
        self.step(finish, |items| {
            // A look that is the stage's own again is no look at all.
            items[n].look = (prefs != own).then_some(prefs);
            if items[n].look.is_none() {
                items[n].file = None;
            }
            Ok(())
        })
    }

    /// The table the race runs on: each section's look is its own or the stage's `own`.
    pub fn to_race(&self, own: &[u8]) -> Vec<Section> {
        self.items
            .iter()
            .map(|s| Section {
                name: (!s.name.is_empty()).then(|| s.name.clone()),
                start: s.start,
                blend: s.blend,
                look: Look {
                    prefs: s.look.clone().unwrap_or_else(|| own.to_vec()),
                    sky_slot: s.sky_slot,
                },
            })
            .collect()
    }

    /// A table of one section all along the course in section `n`'s look and sky (none: there is
    /// no section `n`): what the editor's view is drawn in to show that section's look wherever the
    /// camera is.
    pub fn to_race_only(&self, n: usize, own: &[u8]) -> Option<Vec<Section>> {
        let s = self.items.get(n)?;
        Some(vec![Section {
            name: None,
            start: 0,
            blend: None,
            look: Look {
                prefs: s.look.clone().unwrap_or_else(|| own.to_vec()),
                sky_slot: s.sky_slot,
            },
        }])
    }

    /// The names the look files get, each section with a look of its own given one (two sections of
    /// one look share a file): the file of each section.
    fn file_names(&self) -> Vec<Option<String>> {
        let mut named: Vec<(usize, String)> = Vec::new();
        let mut out = vec![None; self.items.len()];
        for (n, s) in self.items.iter().enumerate() {
            let Some(look) = &s.look else {
                continue;
            };
            if let Some((_, file)) = named
                .iter()
                .find(|(k, _)| self.items[*k].look.as_ref() == Some(look))
            {
                out[n] = Some(file.clone());
                continue;
            }
            let wanted = s
                .file
                .clone()
                .filter(|f| is_look_file(f) && !named.iter().any(|(_, taken)| taken == f))
                .unwrap_or_else(|| {
                    let stem: String = s
                        .name
                        .to_ascii_lowercase()
                        .chars()
                        .map(|c| {
                            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                                c
                            } else {
                                '_'
                            }
                        })
                        .take(MOST_LOOK_NAME - 3)
                        .collect();
                    let stem = if stem.trim_matches('_').is_empty() {
                        "section".to_owned()
                    } else {
                        stem
                    };
                    (1..)
                        .map(|k| format!("{stem}{k}{LOOK_ENDING}"))
                        .find(|f| !named.iter().any(|(_, taken)| taken == f))
                        .unwrap_or_default()
                });
            named.push((n, wanted.clone()));
            out[n] = Some(wanted);
        }
        out
    }

    /// What saving writes: the text of `sections.toml` and each look's file (named, with its bytes:
    /// the stage's own preferences `own` with the look's fields), and the look files the folder had
    /// that nothing names now. Refused: the reason (the table is not one, a look is not the size of
    /// a stage's).
    pub fn to_files(&self, finish: u32, own: &[u8]) -> Result<Saved, String> {
        if let Some(why) = problem(&self.items, Some(finish)) {
            return Err(why);
        }
        let names = self.file_names();
        let mut text = String::new();
        let mut looks: Vec<(String, Vec<u8>)> = Vec::new();
        for (s, file) in self.items.iter().zip(&names) {
            text.push_str("[[section]]\n");
            if !s.name.is_empty() {
                text.push_str(&format!("name = {}\n", quoted(&s.name)));
            }
            text.push_str(&format!("start = {}\n", s.start));
            if let (Some(file), Some(look)) = (file, &s.look) {
                text.push_str(&format!("look = {}\n", quoted(file)));
                if !looks.iter().any(|(name, _)| name == file) {
                    looks.push((file.clone(), laid_over(own, look)?));
                }
            }
            if s.sky_slot != OWN_SKY_SLOT {
                text.push_str(&format!("sky = {}\n", s.sky_slot));
            }
            if let Some(Blend { from, to }) = s.blend {
                text.push_str(&format!("blend = [{from}, {to}]\n"));
            }
            text.push('\n');
        }
        // The file as the race will read it must be a table the game accepts.
        SectionsDef::parse("stage", &text)?;
        let gone = self
            .files
            .iter()
            .filter(|f| !looks.iter().any(|(name, _)| name == *f))
            .cloned()
            .collect();
        Ok(Saved { text, looks, gone })
    }

    /// The sections written as `saved` says: nothing is unsaved, and the look files are those.
    pub fn mark_saved(&mut self, saved: &Saved) {
        let names = self.file_names();
        for (s, file) in self.items.iter_mut().zip(names) {
            s.file = file;
        }
        self.files = saved.looks.iter().map(|(name, _)| name.clone()).collect();
        self.saved = self.items.clone();
        self.faults.clear();
    }

    /// Whether the sections are those of `other` (a copy taken earlier): no change was made since,
    /// or every one was taken back.
    pub fn same_sections(&self, other: &Self) -> bool {
        self.items == other.items
    }

    /// What is saved is what `written` holds as saved (a copy of these sections taken when a save
    /// began, marked saved when it was written): the changes made since stay unsaved, and the
    /// next save is written over the files that save left.
    pub fn saved_as_in(&mut self, written: &Self) {
        self.saved = written.saved.clone();
        self.files = written.files.clone();
        self.faults = written.faults.clone();
    }

    /// The look files the stage's folder had when the sections were loaded or last saved: all of
    /// them are to go when the sections are left out.
    pub fn files_held(&self) -> &[String] {
        &self.files
    }
}

/// What saving writes (see `SectionsDoc::to_files`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub text: String,
    pub looks: Vec<(String, Vec<u8>)>,
    /// Look files of the folder nothing names any more.
    pub gone: Vec<String>,
}

/// `text` as a TOML basic string.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::stage_files::PREFS_SIZE;

    const FINISH: u32 = 300;

    fn own() -> Vec<u8> {
        let mut p = vec![0u8; PREFS_SIZE];
        FIGURES[0].put(&mut p, 200);
        p
    }

    fn night() -> Vec<u8> {
        let mut p = own();
        FIGURES[0].put(&mut p, 40);
        COLOURS[2][2].put(&mut p, 90);
        p
    }

    #[test]
    fn a_new_doc_is_one_plain_section() {
        let doc = SectionsDoc::new();
        assert!(doc.is_plain() && !doc.is_changed());
        assert_eq!(doc.items()[0].shown_name(0), "Section 1");
    }

    #[test]
    fn a_copy_for_a_new_mod_holds_the_sections_and_all_of_them_unsaved() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 100, "Night", Some(night()), 0).unwrap();
        let saved = doc.to_files(FINISH, &own()).unwrap();
        doc.mark_saved(&saved);
        assert!(!doc.is_changed() && !doc.files_held().is_empty());
        let copy = doc.copied();
        assert_eq!(copy.items(), doc.items());
        assert!(copy.is_changed() && copy.files_held().is_empty());
        assert!(!copy.can_undo() && !copy.can_redo());
        // Saving it writes every look file, and takes none away.
        let again = copy.to_files(FINISH, &own()).unwrap();
        assert_eq!(again.looks, saved.looks);
        assert!(again.gone.is_empty());
    }

    #[test]
    fn a_section_is_added_in_order_and_undone() {
        let mut doc = SectionsDoc::new();
        let late = doc.add(FINISH, 200, "Late", Some(night()), 0).unwrap();
        let mid = doc.add(FINISH, 100, "Mid", None, 0).unwrap();
        assert_eq!((late, mid), (1, 1));
        assert_eq!(
            doc.items().iter().map(|s| s.start).collect::<Vec<_>>(),
            [0, 100, 200]
        );
        assert!(doc.is_changed() && !doc.is_plain());
        assert!(doc.undo() && doc.undo());
        assert!(doc.is_plain() && !doc.is_changed());
        assert!(doc.redo());
        assert_eq!(doc.items().len(), 2);
    }

    #[test]
    fn what_is_not_a_table_is_refused_with_the_reason() {
        let mut doc = SectionsDoc::new();
        assert!(
            doc.add(FINISH, 0, "", None, 0)
                .unwrap_err()
                .contains("not after")
        );
        assert!(
            doc.add(FINISH, 300, "", None, 0)
                .unwrap_err()
                .contains("finish")
        );
        assert!(
            doc.add(FINISH, 400, "", None, 0)
                .unwrap_err()
                .contains("finish")
        );
        doc.add(FINISH, 150, "", None, 0).unwrap();
        assert!(
            doc.set_blend(FINISH, 1, Some(Blend { from: 120, to: 170 }))
                .unwrap_err()
                .contains("after the section has begun")
        );
        assert!(doc.remove(FINISH, 0).is_err());
        assert!(doc.set_start(FINISH, 0, 3).is_err());
        assert!(
            doc.rename(FINISH, 1, &"x".repeat(40))
                .unwrap_err()
                .contains("longer")
        );
        assert!(doc.set_sky(FINISH, 1, 0).unwrap_err().contains("sky"));
        assert_eq!(doc.items().len(), 2, "a refusal changes nothing");
    }

    #[test]
    fn a_blend_has_a_most_and_a_removal_drops_a_blend_that_no_longer_fits() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 100, "A", Some(night()), 0).unwrap();
        doc.add(FINISH, 250, "B", None, 0).unwrap();
        assert_eq!(doc.most_blend(1), 100);
        assert_eq!(doc.most_blend(2), 150);
        doc.set_blend(FINISH, 1, Some(Blend { from: 0, to: 100 }))
            .unwrap();
        doc.set_blend(FINISH, 2, Some(Blend { from: 100, to: 250 }))
            .unwrap();
        assert_eq!(doc.most_blend(2), 150);
        doc.remove(FINISH, 1).unwrap();
        assert_eq!(doc.items().len(), 2);
        assert_eq!(doc.items()[1].blend, Some(Blend { from: 100, to: 250 }));
    }

    #[test]
    fn a_section_comes_in_over_as_many_checkpoints_as_there_is_room_for_in_one_step() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 100, "A", None, 20).unwrap();
        assert_eq!(doc.items()[1].blend, Some(Blend { from: 80, to: 100 }));
        // Room for ten more only: the section before's own change holds until 100.
        doc.add(FINISH, 110, "B", None, 20).unwrap();
        assert_eq!(doc.items()[2].blend, Some(Blend { from: 100, to: 110 }));
        // A section put before another whose blend begins too early takes that blend away.
        doc.add(FINISH, 105, "C", None, 20).unwrap();
        assert_eq!(doc.items()[2].blend, Some(Blend { from: 100, to: 105 }));
        assert_eq!((doc.items()[3].start, doc.items()[3].blend), (110, None));
        // The whole add is one step of undo.
        assert!(doc.undo());
        assert_eq!(doc.items().len(), 3);
        assert_eq!(doc.items()[2].blend, Some(Blend { from: 100, to: 110 }));
    }

    #[test]
    fn adjusting_a_figure_makes_the_look_and_putting_it_back_unmakes_it() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 100, "", None, 0).unwrap();
        doc.adjust(FINISH, 1, &own(), |p| FIGURES[0].put(p, 10))
            .unwrap();
        let look = doc.items()[1].look.clone().unwrap();
        assert_eq!(FIGURES[0].get(&look), 10);
        doc.adjust(FINISH, 1, &own(), |p| FIGURES[0].put(p, 200))
            .unwrap();
        assert_eq!(doc.items()[1].look, None);
        // Held to the range.
        doc.adjust(FINISH, 1, &own(), |p| FIGURES[0].put(p, 9999))
            .unwrap();
        assert_eq!(FIGURES[0].get(doc.items()[1].look.as_ref().unwrap()), 255);
    }

    #[test]
    fn the_steps_of_a_gesture_are_one_step_of_undo() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 100, "", None, 0).unwrap();
        doc.begin_gesture();
        for light in [10, 20, 30] {
            doc.adjust(FINISH, 1, &own(), |p| FIGURES[0].put(p, light))
                .unwrap();
        }
        doc.end_gesture();
        assert!(doc.undo());
        assert_eq!(doc.items()[1].look, None);
        assert!(doc.undo() && doc.items().len() == 1);
    }

    #[test]
    fn the_flags_and_weather_are_read_and_written() {
        let mut p = own();
        assert!(!snow(&p) && !cars_lights(&p));
        set_snow(&mut p, true);
        set_cars_lights(&mut p, true);
        assert!(snow(&p) && cars_lights(&p));
        set_cars_lights(&mut p, false);
        assert!(!cars_lights(&p) && snow(&p));
        set_lamps(&mut p, true);
        assert!(lamps(&p) && !cars_lights(&p));
    }

    #[test]
    fn the_files_written_are_read_back_the_same_and_the_game_accepts_them() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 150, "Night \"one\"", Some(night()), 0)
            .unwrap();
        doc.set_blend(FINISH, 1, Some(Blend { from: 50, to: 150 }))
            .unwrap();
        doc.set_sky(FINISH, 1, 2).unwrap();
        doc.add(FINISH, 250, "Night again", Some(night()), 0)
            .unwrap();
        let saved = doc.to_files(FINISH, &own()).unwrap();
        // The two sections of one look share a file.
        assert_eq!(saved.looks.len(), 1);
        assert!(saved.looks[0].0.ends_with(".look") && is_look_file(&saved.looks[0].0));
        assert!(saved.text.contains("blend = [50, 150]") && saved.text.contains("sky = 2"));
        let back = SectionsDoc::read("stage", &saved.text, &own(), |file| {
            assert_eq!(file, saved.looks[0].0);
            Ok(saved.looks[0].1.clone())
        })
        .unwrap();
        assert_eq!(back.items().len(), 3);
        assert_eq!(back.items()[1].name, "Night \"one\"");
        assert_eq!(
            back.items()[1].look.as_ref().map(|l| FIGURES[0].get(l)),
            Some(40)
        );
        assert_eq!(back.items()[1].blend, doc.items()[1].blend);
        assert!(!back.is_changed());
        // Saved again with nothing changed, the same files come out.
        assert_eq!(back.to_files(FINISH, &own()).unwrap(), saved);
        // A save written from a copy while a section is renamed: the name stays unsaved, and
        // the files that save left are the ones the next is written over.
        let mut live = doc.clone();
        let mut written = doc.clone();
        live.rename(FINISH, 1, "Dusk").unwrap();
        assert!(!live.same_sections(&written));
        written.mark_saved(&saved);
        live.saved_as_in(&written);
        assert!(live.is_changed());
        assert_eq!(live.files_held(), written.files_held());
        assert!(live.undo());
        assert!(live.same_sections(&doc));
        // A section's look put away leaves its file to be taken away when no section names it.
        doc.mark_saved(&saved);
        doc.set_look(FINISH, 1, None).unwrap();
        doc.set_look(FINISH, 2, None).unwrap();
        let after = doc.to_files(FINISH, &own()).unwrap();
        assert!(after.looks.is_empty());
        assert_eq!(after.gone, [saved.looks[0].0.clone()]);
    }

    #[test]
    fn a_table_for_the_race_has_each_look_or_the_stages_own() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 100, "N", Some(night()), 0).unwrap();
        let table = doc.to_race(&own());
        assert_eq!(table[0].look.prefs, own());
        assert_eq!(table[1].look.prefs, night());
        assert_eq!(table[1].name.as_deref(), Some("N"));
        assert!(crate::race::sections::Sections::new(table, FINISH).is_ok());
    }

    #[test]
    fn one_sections_look_all_along_the_course() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 100, "N", Some(night()), 0).unwrap();
        doc.set_sky(FINISH, 1, 7).unwrap();
        let only = doc.to_race_only(1, &own()).unwrap();
        assert_eq!(only.len(), 1);
        assert_eq!((only[0].start, only[0].blend), (0, None));
        assert_eq!(only[0].look.prefs, night());
        assert_eq!(only[0].look.sky_slot, 7);
        let table = crate::race::sections::Sections::new(only, FINISH).unwrap();
        let whole = crate::race::sections::Mix {
            from: 0,
            to: 0,
            t: 0.0,
        };
        assert_eq!(table.look_at(0), whole);
        assert_eq!(table.look_at(FINISH), whole);
        // The first section keeps the stage's own look; there is no third.
        assert_eq!(doc.to_race_only(0, &own()).unwrap()[0].look.prefs, own());
        assert!(doc.to_race_only(2, &own()).is_none());
    }

    #[test]
    fn a_look_that_is_not_a_stages_preferences_is_refused_on_saving() {
        let mut doc = SectionsDoc::new();
        doc.add(FINISH, 100, "", Some(vec![0; 10]), 0).unwrap();
        assert!(doc.to_files(FINISH, &own()).is_err());
    }

    #[test]
    fn sections_that_are_not_right_are_held_and_put_right_one_step_at_a_time() {
        let text = "[[section]]\nstart = 0\n[[section]]\nstart = 90\nlook = \"dusk.look\"\n[[section]]\nstart = 60\nsky = 90\n";
        let missing = |file: &str| Err(format!("no {file}"));
        assert!(SectionsDoc::read("s", text, &own(), missing).is_err());
        let mut doc = SectionsDoc::read_to_mend("s", text, &own(), missing).unwrap();
        assert_eq!(doc.faults().len(), 3, "{:?}", doc.faults());
        assert!(!doc.is_changed(), "opening it changes nothing");
        assert!(doc.to_files(FINISH, &own()).is_err());
        doc.set_start(FINISH, 2, 120).unwrap();
        assert!(doc.still_wrong().unwrap().contains("sky"));
        doc.set_sky(FINISH, 2, 1).unwrap();
        assert!(doc.still_wrong().unwrap().contains("dusk.look"));
        // The stage's own look is a look too, once it is said.
        doc.set_look(FINISH, 1, None).unwrap();
        assert_eq!(doc.still_wrong(), None);
        // Now it is a table, a step that breaks it is refused as ever.
        assert!(doc.set_start(FINISH, 2, 10).is_err());
        let saved = doc.to_files(FINISH, &own()).unwrap();
        doc.mark_saved(&saved);
        assert!(doc.faults().is_empty() && !doc.is_changed());
    }

    #[test]
    fn a_first_section_that_begins_late_is_made_to_begin_the_stage() {
        let text = "[[section]]\nstart = 5\nblend = [1, 5]\n";
        let mut doc = SectionsDoc::read_to_mend("s", text, &own(), |_| Err(String::new())).unwrap();
        assert!(doc.still_wrong().is_some());
        doc.begin_at_start(FINISH).unwrap();
        assert_eq!(doc.still_wrong(), None);
        assert!(doc.is_plain());
    }

    #[test]
    fn a_fault_that_leaves_nothing_to_change_is_still_to_be_saved() {
        let text = "[[section]]\nstart = 0\nname = \"\"\n[[section]]\nstart = 9\n";
        let doc = SectionsDoc::read_to_mend("s", text, &own(), |_| Err(String::new())).unwrap();
        assert!(doc.is_changed());
    }
}
