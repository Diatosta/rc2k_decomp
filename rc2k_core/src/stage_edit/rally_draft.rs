//! A rally of a mod being made in the stage editor: its one to six slots, the stages they hold, the file
//! the rally is saved as, and the check that the file is one the game's own rally reader
//! (`mods::rally::Rally::parse`) accepts, so the editor never writes a rally the game refuses.
//!
//! Only a rally of one to six stages of its own is edited here (the plain form); a rally that names a
//! course program or is made of drives is the mod author's and the editor leaves it alone.

use crate::mods::id::{ContentId, ModId};
use crate::mods::rally::{
    COURSES, Direction, ENDING, FOLDER, MOST_NAME_LEN, Place, Rally, STAGES, Stage, track_of_course,
};

/// The most characters of a rally's id that `suggest_id` makes.
const MOST_ID_LEN: usize = 24;

/// The rally being made: its id (the file's name), its name and its stages in the order driven
/// (at most `STAGES`, the most a rally has; how few the game's reader takes is its own rule, which
/// `Draft::file` asks it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub id: String,
    pub name: String,
    pub slots: Vec<Stage>,
    /// What the rally sets of its arcade level (rivals and clock).
    pub arcade: crate::mods::rally::ArcadeLevel,
}

impl Draft {
    /// A rally with no stage.
    pub fn new(id: &str, name: &str) -> Draft {
        Draft {
            id: id.to_owned(),
            name: name.to_owned(),
            slots: Vec::new(),
            arcade: Default::default(),
        }
    }

    /// The draft that stands for the rally the mod has, or why the editor cannot change it.
    pub fn from_rally(rally: &Rally) -> Result<Draft, String> {
        if rally.course.is_some() || !rally.drives.is_empty() {
            return Err(
                "this rally is built by a course program (or is made of drives): it is not changed here"
                    .to_owned(),
            );
        }
        let mut draft = Draft::new(&rally.id, &rally.name);
        draft.slots = rally.stages.iter().take(STAGES).cloned().collect();
        draft.arcade = rally.arcade;
        Ok(draft)
    }

    /// How many stages the rally has.
    pub fn filled(&self) -> usize {
        self.slots.len()
    }

    /// Whether another stage fits.
    pub fn has_room(&self) -> bool {
        self.slots.len() < STAGES
    }

    /// `place` driven forward as the last stage; the slot it took, or none when there is no room.
    pub fn push(&mut self, place: Place) -> Option<usize> {
        self.has_room().then(|| {
            self.slots.push(Stage::new(place, Direction::Forward));
            self.slots.len() - 1
        })
    }

    /// `place` in slot `slot` (the way the stage there was driven is kept); a slot past the last
    /// adds the stage at the end. The slot it went to, or none when there was no room.
    pub fn set(&mut self, slot: usize, place: Place) -> Option<usize> {
        match self.slots.get_mut(slot) {
            Some(stage) => {
                stage.place = place;
                Some(slot)
            }
            None => self.push(place),
        }
    }

    /// Slot `slot` taken out; the stages after it move up.
    pub fn remove(&mut self, slot: usize) {
        if slot < self.slots.len() {
            self.slots.remove(slot);
        }
    }

    /// The way the stage of slot `slot` is driven.
    pub fn set_direction(&mut self, slot: usize, direction: Direction) {
        if let Some(stage) = self.slots.get_mut(slot) {
            stage.direction = direction;
        }
    }

    /// Slots `a` and `b` exchanged (a drag from one slot onto another).
    pub fn swap(&mut self, a: usize, b: usize) {
        if a < self.slots.len() && b < self.slots.len() {
            self.slots.swap(a, b);
        }
    }

    /// The slot a stage moves to one place earlier, or none at the first.
    pub fn up(&mut self, slot: usize) -> Option<usize> {
        let to = slot.checked_sub(1)?;
        (slot < self.slots.len()).then(|| {
            self.swap(slot, to);
            to
        })
    }

    /// The slot a stage moves to one place later, or none at the last.
    pub fn down(&mut self, slot: usize) -> Option<usize> {
        let to = slot + 1;
        (to < self.slots.len()).then(|| {
            self.swap(slot, to);
            to
        })
    }

    /// The text of the rally's file: the slots that hold a stage, in order. A stage of the mod
    /// itself is written by its name, any other mod's as `mod:stage`.
    pub fn text(&self, mod_id: &ModId) -> String {
        let mut text = format!("name = {}\n", toml_string(self.name.trim()));
        for stage in &self.slots {
            text.push_str("\n[[stage]]\n");
            match &stage.place {
                Place::Game { course, .. } => text.push_str(&format!("course = {course}\n")),
                Place::Mod(id) if id.mod_id == *mod_id => {
                    text.push_str(&format!("stage = {}\n", toml_string(id.name())));
                }
                Place::Mod(id) => {
                    text.push_str(&format!("stage = {}\n", toml_string(&id.to_string())));
                }
            }
            if stage.direction == Direction::Reverse {
                text.push_str("direction = \"reverse\"\n");
            }
            // The look and the rain or snow the file gave the stage are kept as they were.
            text.push_str(&crate::mods::rally::conditions_text(&stage.conditions));
        }
        text.push_str(&self.arcade.text());
        text
    }

    /// The file to write: the text, accepted by the game's own reader, with every stage of a mod
    /// among `held` (the stages of the mods in force and of this mod's own folder). The reader's
    /// reason when it is not one the game runs.
    pub fn file(&self, mod_id: &ModId, held: &[ContentId]) -> Result<String, String> {
        let text = self.text(mod_id);
        let rally = Rally::parse(mod_id, &self.id, &text)?;
        if let Some((place, named)) = rally.first_missing_stage(held) {
            let own = named.mod_id == *mod_id;
            return Err(format!(
                "{FOLDER}{}{ENDING}: {place}: the stage {named} is not {}",
                self.id,
                if own {
                    "saved in this mod yet (save the stage first)"
                } else {
                    "in a mod in force (switch its mod on)"
                }
            ));
        }
        Ok(text)
    }
}

/// `text` as a TOML string.
fn toml_string(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

/// The name a new rally starts with for the stage being edited ("<stage> rally"); empty when the
/// stage has no name to go by.
pub fn suggest_name(stage: &str) -> String {
    let stage = stage.trim();
    if stage.is_empty() {
        String::new()
    } else {
        format!("{stage} rally")
    }
}

/// A rally id made from a name: lower-case letters and digits, the rest `_`.
pub fn suggest_id(name: &str) -> String {
    let mut id = String::new();
    for c in name.trim().chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('_') {
            id.push('_');
        }
    }
    id.truncate(MOST_ID_LEN);
    let id = id.trim_end_matches('_');
    if id.is_empty() {
        "rally".to_owned()
    } else {
        id.to_owned()
    }
}

/// The reason a new rally's name or id cannot be taken, before anything is made (the reader says
/// the rest when the file is made).
pub fn new_rally_problem(id: &str, name: &str, taken: &[String]) -> Option<String> {
    if name.trim().is_empty() {
        return Some("the rally needs a name".to_owned());
    }
    if name.trim().chars().count() > MOST_NAME_LEN {
        return Some(format!(
            "the name is longer than {MOST_NAME_LEN} characters"
        ));
    }
    if let Err(e) = crate::mods::id::check_name(id) {
        return Some(format!("the id: {e}"));
    }
    if taken.iter().any(|t| t == id) {
        return Some(format!("the mod has a rally {id} already"));
    }
    None
}

/// What a stage is called in the lists: a stage of the game as its menu shows it (`21 Port
/// Soderick`), a stage of a mod as `name: Display name` (a stage of another mod `mod:name: ...`).
pub fn label(place: &Place, own: &ModId, display: impl Fn(&ContentId) -> Option<String>) -> String {
    match place {
        Place::Game { course, track } => game_label(*course, *track),
        Place::Mod(id) => {
            let key = if id.mod_id == *own {
                id.name().to_owned()
            } else {
                id.to_string()
            };
            match display(id) {
                Some(shown) => format!("{key}: {shown}"),
                None => format!("{key}: (not found)"),
            }
        }
    }
}

/// The first text number of the game's stage names (the stage at track 0).
const FIRST_STAGE_TEXT: u32 = 0x3E8;

/// A game stage by its course number as the editor names it: `21 Port Soderick`, the number alone
/// for a number no menu stage has.
pub fn stage_label(course: u32) -> String {
    match track_of_course(course) {
        Some(track) => game_label(course, track),
        None => course.to_string(),
    }
}

fn game_label(course: u32, track: u32) -> String {
    match crate::menu::launch::english_name(FIRST_STAGE_TEXT + track) {
        Some(name) => format!("{course} {name}"),
        None => course.to_string(),
    }
}

/// The game's 36 stages as the lists show them, in the order of the game's stage table.
pub fn game_stages() -> Vec<(Place, String)> {
    COURSES
        .iter()
        .map(|&course| {
            let track = track_of_course(course).expect("a course of the table");
            (Place::Game { course, track }, game_label(course, track))
        })
        .collect()
}

/// The indexes of the labels that hold every word of `query`, ignoring case; all of them when
/// nothing is typed.
pub fn filter(query: &str, labels: &[&str]) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    labels
        .iter()
        .enumerate()
        .filter(|(_, label)| {
            let low = label.to_lowercase();
            words.iter().all(|w| low.contains(w.as_str()))
        })
        .map(|(n, _)| n)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mod_id() -> ModId {
        ModId::new("tours").unwrap()
    }

    fn game(course: u32) -> Place {
        Place::Game {
            course,
            track: track_of_course(course).unwrap(),
        }
    }

    #[test]
    fn every_course_of_the_table_has_its_track() {
        assert!(COURSES.iter().all(|&c| track_of_course(c).is_some()));
        assert_eq!(game_stages().len(), COURSES.len());
    }

    fn own(name: &str) -> Place {
        Place::Mod(ContentId::new(mod_id(), name).unwrap())
    }

    fn six() -> Draft {
        let mut d = Draft::new("test", "Test");
        for c in [41, 42, 43, 44, 45, 46] {
            d.push(game(c));
        }
        d
    }

    #[test]
    fn a_full_draft_is_a_rally_the_reader_accepts_and_gives_back() {
        let mut d = six();
        assert_eq!(d.set(2, own("line_stage")), Some(2));
        d.set_direction(3, Direction::Reverse);
        let held = [ContentId::new(mod_id(), "line_stage").unwrap()];
        let text = d.file(&mod_id(), &held).unwrap();
        let rally = Rally::parse(&mod_id(), "test", &text).unwrap();
        assert_eq!(Draft::from_rally(&rally).unwrap(), d);
    }

    #[test]
    fn a_shorter_rally_is_taken_and_an_empty_one_is_refused_with_the_readers_words() {
        let mut d = six();
        d.remove(5);
        let text = d.file(&mod_id(), &[]).unwrap();
        let rally = Rally::parse(&mod_id(), "test", &text).unwrap();
        assert_eq!(Draft::from_rally(&rally).unwrap(), d);
        for slot in (0..5).rev() {
            d.remove(slot);
        }
        let why = d.file(&mod_id(), &[]).unwrap_err();
        assert!(
            why.contains("a rally has 1 to 6 stages; this one has 0"),
            "{why}"
        );
    }

    #[test]
    fn a_stage_no_mod_has_is_refused() {
        let mut d = six();
        d.set(0, own("gone"));
        let why = d.file(&mod_id(), &[]).unwrap_err();
        assert!(
            why.contains("stage 1") && why.contains("save the stage first"),
            "{why}"
        );
        d.set(
            0,
            Place::Mod(ContentId::new(ModId::new("other").unwrap(), "x").unwrap()),
        );
        let why = d.file(&mod_id(), &[]).unwrap_err();
        assert!(
            why.contains("other:x") && why.contains("switch its mod on"),
            "{why}"
        );
    }

    #[test]
    fn a_name_the_menus_cannot_draw_is_refused() {
        let mut d = six();
        d.name = "Tour\u{e9}".to_owned();
        assert!(d.file(&mod_id(), &[]).is_err());
        d.name = "x".repeat(MOST_NAME_LEN + 1);
        assert!(d.file(&mod_id(), &[]).unwrap_err().contains("longer than"));
        d.name = "a \"quoted\" name".to_owned();
        let text = d.file(&mod_id(), &[]).unwrap();
        assert_eq!(
            Rally::parse(&mod_id(), "test", &text).unwrap().name,
            "a \"quoted\" name"
        );
    }

    #[test]
    fn slots_move_by_swap_up_and_down() {
        let mut d = six();
        assert_eq!(d.up(0), None);
        assert_eq!(d.down(5), None);
        assert_eq!(d.down(0), Some(1));
        assert_eq!(d.slots[0].place, game(42));
        assert_eq!(d.slots[1].place, game(41));
        assert_eq!(d.up(1), Some(0));
        assert_eq!(d.slots[0].place, game(41));
        d.swap(0, 5);
        assert_eq!(d.slots[5].place, game(41));
        d.swap(0, 9);
        assert_eq!(d.filled(), 6);
    }

    #[test]
    fn stages_are_added_up_to_six_and_taken_out() {
        let mut d = Draft::new("t", "T");
        assert_eq!(d.push(game(41)), Some(0));
        assert_eq!(d.set(5, game(42)), Some(1), "a slot past the last adds");
        for c in [43, 44, 45, 46] {
            assert!(d.push(game(c)).is_some());
        }
        assert!(!d.has_room());
        assert_eq!(d.push(game(61)), None);
        assert_eq!(d.set(9, game(61)), None);
        d.remove(0);
        assert_eq!(d.filled(), 5);
        assert_eq!(d.slots[0].place, game(42));
        assert!(d.has_room());
    }

    #[test]
    fn the_direction_stays_when_a_slots_stage_is_replaced() {
        let mut d = six();
        d.set_direction(1, Direction::Reverse);
        assert_eq!(d.set(1, game(61)), Some(1));
        assert_eq!(d.slots[1].direction, Direction::Reverse);
    }

    #[test]
    fn a_rally_of_a_course_program_is_not_edited() {
        let text = "name = \"P\"\n[course]\nprogram = \"joined:course_builder\"\n[[stage]]\ncourse = 41\n[[stage]]\ncourse = 42\n";
        let rally = Rally::parse(&mod_id(), "p", text).unwrap();
        assert!(Draft::from_rally(&rally).is_err());
    }

    #[test]
    fn labels_are_the_menus_names() {
        assert_eq!(
            game_label(21, track_of_course(21).unwrap()),
            "21 Port Soderick"
        );
        let stages = game_stages();
        assert_eq!(stages.len(), 36);
        assert!(
            stages.iter().all(|(_, l)| l.contains(' ')),
            "every stage has a name"
        );
        let shown = |_: &ContentId| Some("Line Stage".to_owned());
        assert_eq!(
            label(&own("line_stage"), &mod_id(), shown),
            "line_stage: Line Stage"
        );
        let other = Place::Mod(ContentId::new(ModId::new("other").unwrap(), "x").unwrap());
        assert_eq!(label(&other, &mod_id(), shown), "other:x: Line Stage");
        assert_eq!(label(&other, &mod_id(), |_| None), "other:x: (not found)");
    }

    #[test]
    fn the_filter_wants_every_word_in_any_case() {
        let labels = [
            "21 Port Soderick",
            "41 Clocaenog Mid",
            "line_stage: Line Stage",
        ];
        assert_eq!(filter("", &labels), vec![0, 1, 2]);
        assert_eq!(filter("port 21", &labels), vec![0]);
        assert_eq!(filter("LINE", &labels), vec![2]);
        assert!(filter("zzz", &labels).is_empty());
    }

    #[test]
    fn ids_are_made_from_names_and_checked() {
        assert_eq!(suggest_id("Grand Tour!"), "grand_tour");
        assert_eq!(suggest_id("  "), "rally");
        assert!(crate::mods::id::check_name(&suggest_id("My Rally 2")).is_ok());
        assert_eq!(suggest_name(" Wales 3 "), "Wales 3 rally");
        assert_eq!(suggest_name(" "), "");
        assert!(new_rally_problem("a", "", &[]).is_some());
        assert!(new_rally_problem("A B", "x", &[]).is_some());
        assert!(new_rally_problem("a", "x", &["a".to_owned()]).is_some());
        assert_eq!(new_rally_problem("a", "x", &[]), None);
    }
}
